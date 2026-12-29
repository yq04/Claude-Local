# [INPUT]: scripts/claude-relay.ps1 and built claude-local.exe exposing --relay-engine / --sentinel-hook (CLAUDE_LOCAL_BIN or target/debug/claude-local.exe).
# [OUTPUT]: Differential parity verification comparing PowerShell relay/sentinel behavior against the native Rust engine across 15+ edge-case inputs.
# [POS]: Offline Wave 3B native-engine differential regression test; never modifies live %APPDATA% or running processes.
# [PROTOCOL]: Keep test cases aligned with src-tauri/src/identities/orchestrator/{mod,relay_engine,sentinel_hook}.rs.
"""Differential tests comparing claude-relay.ps1 against native Rust --relay-engine / --sentinel-hook."""

import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPTS_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPTS_DIR.parent
RELAY_PS1 = SCRIPTS_DIR / "claude-relay.ps1"


def _find_candidate_binary() -> Path | None:
    env_bin = os.environ.get("CLAUDE_LOCAL_BIN", "").strip()
    if env_bin:
        p = Path(env_bin)
        return p if p.is_file() else None
    candidates = [
        REPO_ROOT / "src-tauri" / "target" / "debug" / "claude-local.exe",
        REPO_ROOT / "src-tauri" / "target" / "release" / "claude-local.exe",
    ]
    for c in candidates:
        if c.is_file():
            return c
    return None


def _run_ps_snippet(code: str) -> str:
    pwsh = shutil.which("pwsh") or shutil.which("powershell.exe")
    if not pwsh:
        raise unittest.SkipTest("PowerShell not available")
    res = subprocess.run([pwsh, "-NoProfile", "-Command", code], capture_output=True, text=True, encoding="utf-8", timeout=30)
    if res.returncode != 0:
        raise AssertionError(f"PowerShell failed rc={res.returncode}\nstderr={res.stderr}\nstdout={res.stdout}")
    return res.stdout.strip()


def _extract_ps_fn(text: str, name: str) -> str:
    lines = text.splitlines()
    start = next(i for i, ln in enumerate(lines) if ln.startswith(f"function {name}"))
    end = next(i for i in range(start + 1, len(lines)) if lines[i] == "}")
    return "\n".join(lines[start:end + 1])


def _extract_ps_block(text: str, prefix: str) -> str:
    lines = text.splitlines()
    start = next(i for i, ln in enumerate(lines) if ln.startswith(prefix))
    if "@(" in lines[start] and ")" not in lines[start]:
        end = next(i for i in range(start + 1, len(lines)) if lines[i].strip() == ")")
        return "\n".join(lines[start:end + 1])
    return lines[start]


def _relay_engine_call(binary: Path, payload: dict) -> dict:
    r = subprocess.run(
        [str(binary), "--relay-engine"],
        input=(json.dumps(payload) + "\n").encode("utf-8"),
        capture_output=True,
        timeout=30,
    )
    if r.returncode != 0:
        raise AssertionError(f"--relay-engine failed rc={r.returncode}: {r.stderr.decode('utf-8', 'replace')}\n{r.stdout.decode('utf-8', 'replace')}")
    return json.loads(r.stdout.decode("utf-8"))


class RelayEngineDifferentialTests(unittest.TestCase):
    """Compares PS1 relay/sentinel outputs against native Rust --relay-engine & --sentinel-hook."""

    def setUp(self):
        self.binary = _find_candidate_binary()
        if self.binary is None:
            self.fail("claude-local.exe not found; build target/debug/claude-local.exe or set CLAUDE_LOCAL_BIN")
        self.relay_text = RELAY_PS1.read_text(encoding="utf-8-sig")

    def test_differential_build_settings_no_proxy_and_canonical_proxy(self):
        ps_prelude = "\n".join([
            _extract_ps_block(self.relay_text, "$script:FullSafeNoProxy"),
            "$script:RelayFullNoProxy = $script:FullSafeNoProxy",
            _extract_ps_block(self.relay_text, "$script:ProtectedNoProxyDomains"),
            "$script:RelayProtectedNoProxyDomains = $script:ProtectedNoProxyDomains",
            _extract_ps_block(self.relay_text, "$script:AnthropicOfficialIpv4Cidrs"),
            "$script:RelayProtectedIpv4Ranges = @(foreach ($c in $script:AnthropicOfficialIpv4Cidrs) { $p = $c -split '/'; ,@([string]$p[0], [int]$p[1]) })",
            _extract_ps_fn(self.relay_text, "Normalize-HttpProxyUri"),
            _extract_ps_fn(self.relay_text, "Get-CanonicalProxyEndpointKey"),
            _extract_ps_fn(self.relay_text, "Test-RelayProtectedIpToken"),
            _extract_ps_fn(self.relay_text, "Merge-RelaySafeNoProxy"),
        ])
        unsafe_inputs = [
            "claude.ai.",
            "cloudflare.net",
            ".b-cdn.net",
            "160.79.104.5",
            "153.61.208.0/24",
            "*",
            "corp.internal",
        ]
        ps_merged = _run_ps_snippet(
            ps_prelude + "\nMerge-RelaySafeNoProxy @('" + ",".join(unsafe_inputs) + "')"
        )
        rs_resp = _relay_engine_call(
            self.binary,
            {
                "op": "build_settings",
                "proxy": "http://localhost:7899/",
                "existing_no_proxy": unsafe_inputs,
                "extra_env": {
                    "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
                    "CLAUDE_LOCAL_RELAY_ACTIVE": "1",
                },
            },
        )
        rs_env = rs_resp["settings"]["env"]
        self.assertEqual(rs_env["NO_PROXY"], ps_merged)
        self.assertEqual(rs_env["no_proxy"], ps_merged)
        self.assertNotIn("claude.ai", rs_env["NO_PROXY"])
        self.assertNotIn("160.79.104.5", rs_env["NO_PROXY"])
        self.assertIn("corp.internal", rs_env["NO_PROXY"])
        self.assertNotIn("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", rs_env)
        self.assertNotIn("CLAUDE_LOCAL_RELAY_ACTIVE", rs_env)
        self.assertEqual(rs_env["DISABLE_FEEDBACK_COMMAND"], "1")
        self.assertEqual(rs_env["CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY"], "1")
        ps_canon = _run_ps_snippet(ps_prelude + "\nGet-CanonicalProxyEndpointKey 'http://localhost:7899/'")
        self.assertEqual(rs_resp["canonical_proxy"], ps_canon)

    def test_differential_tail_truncation_and_sentinel_hook_cases(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            huge = root / "huge-4m.jsonl"
            huge.write_text(
                '{"type":"assistant","isApiErrorMessage":true,"message":{"content":"'
                + ("x" * 4_300_000)
                + ' rate_limit_error authentication_error"}}\n',
                encoding="utf-8",
            )
            rs_tail = _relay_engine_call(self.binary, {"op": "classify_tail", "path": str(huge)})
            self.assertEqual(rs_tail["signal"], "none")
            self.assertTrue(rs_tail["any_truncated"])

            rl_file = root / "rl.jsonl"
            rl_file.write_text(
                '{"type":"assistant","isApiErrorMessage":true,"error":"rate_limit","message":{"content":"You\'ve hit your limit"}}\n',
                encoding="utf-8",
            )
            self.assertEqual(
                _relay_engine_call(self.binary, {"op": "classify_tail", "path": str(rl_file)})["signal"],
                "rate_limit",
            )

            # Differential StopFailure/Stop vs embedded sentinel_hook.py (prose, short banners, CJK UTF-8, >1.1 MiB PostToolUse).
            py_match = re.search(r"\$pyCode\s*=\s*@'\r?\n(.*?)\r?\n'@", self.relay_text, re.S)
            self.assertIsNotNone(py_match)
            py_hook = root / "sentinel_hook.py"
            py_hook.write_text(py_match.group(1) + "\n", encoding="utf-8")

            cases = [
                ("prose", "StopFailure", json.dumps({"hook_event_name": "StopFailure", "last_assistant_message": "说明 unsupported country 与 rate_limit " * 25}), None),
                ("rl_banner", "StopFailure", json.dumps({"hook_event_name": "StopFailure", "last_assistant_message": "API Error: 429 rate_limit_error"}), "rate_limit"),
                ("auth_err", "StopFailure", json.dumps({"hook_event_name": "StopFailure", "error": "invalid_grant"}), "auth_failure"),
                ("cjk_utf8", "Stop", json.dumps({"hook_event_name": "Stop", "session_id": "会话-中文-1", "background_tasks": []}), "turn_end"),
            ]
            for name, event, payload, expect in cases:
                py_dir, rs_dir = root / f"py-{name}", root / f"rs-{name}"
                py_dir.mkdir()
                rs_dir.mkdir()
                subprocess.run(
                    [os.sys.executable, str(py_hook), str(py_dir / "trigger.json"), str(py_dir / "turn_end.json"), str(py_dir / "pro.json"), str(py_dir / "armed.json"), event],
                    input=payload.encode("utf-8"),
                    capture_output=True,
                    timeout=20,
                )
                r_rs = subprocess.run(
                    [str(self.binary), "--sentinel-hook", event, str(rs_dir)],
                    input=payload.encode("utf-8"),
                    capture_output=True,
                    timeout=20,
                )
                self.assertEqual(r_rs.returncode, 0, r_rs.stderr.decode("utf-8", "replace"))
                if expect is None:
                    self.assertFalse((py_dir / "trigger.json").exists())
                    self.assertFalse((rs_dir / "trigger.json").exists())
                elif expect == "turn_end":
                    self.assertEqual(
                        json.loads((py_dir / "turn_end.json").read_text(encoding="utf-8"))["session_id"],
                        json.loads((rs_dir / "turn_end.json").read_text(encoding="utf-8"))["session_id"],
                    )
                else:
                    self.assertEqual(
                        json.loads((py_dir / "trigger.json").read_text(encoding="utf-8"))["reason"],
                        json.loads((rs_dir / "trigger.json").read_text(encoding="utf-8"))["reason"],
                    )

            # >1.1 MiB armed PostToolUse with background_tasks in tail defers identically.
            pad = "x" * 1_150_000
            huge_bg = '{"hook_event_name":"PostToolUse","session_id":"s-bg","tool_response":"' + pad + '","background_tasks":[{"id":"b1"}]}'
            for label in ("py", "rs"):
                d = root / f"{label}-huge-bg"
                d.mkdir()
                (d / "armed.json").write_text(json.dumps({"armed": True, "threshold_pct": 90, "hard_cap_pct": 95, "used_5h": 91}), encoding="utf-8")
                (d / "threshold_armed.json").write_text(json.dumps({"armed": True, "threshold_pct": 90, "hard_cap_pct": 95, "used_5h": 91}), encoding="utf-8")
                (d / "pro.json").write_text(json.dumps({"stage": "wrapping_up", "post_notice_tools": 1, "max_wrapup_tools": 2}), encoding="utf-8")
                (d / "proactive_handoff.json").write_text(json.dumps({"stage": "wrapping_up", "post_notice_tools": 1, "max_wrapup_tools": 2}), encoding="utf-8")
                if label == "py":
                    subprocess.run([os.sys.executable, str(py_hook), str(d / "trigger.json"), str(d / "turn_end.json"), str(d / "pro.json"), str(d / "armed.json"), "PostToolUse"], input=huge_bg.encode("utf-8"), capture_output=True, timeout=20)
                else:
                    subprocess.run([str(self.binary), "--sentinel-hook", "PostToolUse", str(d)], input=huge_bg.encode("utf-8"), capture_output=True, timeout=20)
            py_stage = json.loads((root / "py-huge-bg" / "pro.json").read_text(encoding="utf-8"))["stage"]
            rs_stage = json.loads((root / "rs-huge-bg" / "proactive_handoff.json").read_text(encoding="utf-8"))["stage"]
            self.assertEqual(py_stage, "wrapping_up")
            self.assertEqual(rs_stage, py_stage)

    def test_differential_fork_scrub_relay_live_sweep_and_rich_status(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            app_data = root / "appdata"
            src = root / "52282a34-c890-4e44-8911-48094d6dfd7f.jsonl"
            src.write_text(
                json.dumps({
                    "type": "user",
                    "uuid": "11111111-1111-4111-8111-111111111111",
                    "logicalParentUuid": "99999999-9999-4999-8999-999999999999",
                    "sourceToolAssistantUUID": "88888888-8888-4888-8888-888888888888",
                    "message": {"role": "user", "content": "sk-ant-SECRET Bearer abcdef12345678 C:\\Users\\Alice\\x.py /home/alice/y.py AcctAlpha"},
                }) + "\n",
                encoding="utf-8",
            )
            fork_rs = _relay_engine_call(self.binary, {"op": "scrub_fork", "source_jsonl": str(src), "app_data_dir": str(app_data), "aliases": ["AcctAlpha"]})
            fork_text = Path(fork_rs["path"]).read_text(encoding="utf-8")
            for leak in ("sk-ant-SECRET", "abcdef12345678", "Alice", "alice", "AcctAlpha"):
                self.assertNotIn(leak, fork_text)
            row0 = json.loads(fork_text.splitlines()[0])
            self.assertIsNone(row0["logicalParentUuid"])
            self.assertNotIn("sourceToolAssistantUUID", row0)
            reg = json.loads((app_data / "handoff" / "fork-ignore-sessions.json").read_text(encoding="utf-8"))
            self.assertEqual(reg["schema"], 1)
            self.assertEqual(reg["entries"][0]["session_id"], fork_rs["session_id"])

            live_rs = _relay_engine_call(self.binary, {"op": "write_live_ipc", "app_data_dir": str(app_data), "threshold_pct": 90})
            live_obj = json.loads(Path(live_rs["path"]).read_text(encoding="utf-8"))
            self.assertGreater(live_obj["relay_start_filetime"], 130_000_000_000_000_000)

            sweep_rs = _relay_engine_call(self.binary, {"op": "sweep_live_ipc", "app_data_dir": str(app_data)})
            self.assertEqual(sweep_rs["removed"], 0)

            dash = _relay_engine_call(self.binary, {"op": "rich_status", "now_sec": 1000, "last_request_ts_sec": 960, "accounts": []})
            self.assertIn("HOT", dash["text"])
            self.assertIn("4m 20s", dash["prompt_cache"])


if __name__ == "__main__":
    unittest.main()
