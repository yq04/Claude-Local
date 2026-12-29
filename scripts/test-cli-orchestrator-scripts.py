# [INPUT]: scripts/claude-relay.ps1, scripts/claude-subagent.ps1, and temporary mock claude/claude-local shims.
# [OUTPUT]: Encoding/BOM/LF/PS5.1+PS7 AST checks and end-to-end synthetic relay, flag-preservation, Ctrl+C rescue, StopFailure/Stop/PostToolUse sentinels (2-stage proactive threshold wrap-up, defer_forced_stop silent deferral & forced_stop via quota_ledger.json watcher), continued-in background session resume, adaptive bounded FileStream-seek oversized-line JSONL tail reading, O(N) PS 5.1/7 anchored redaction, deduplicated subagent classification, stale/429/main-resolved subagent meta filtering, turn_duration aborted tool_use clearing, /exit retry deadlock reset, verified-native-handoff fast path, <=2400-char inline checkpoint digest, v2.1.358-hardened fork_resume ID remapping & unpaired tool repair, Claude Code 2.1.354 3-phase Base64 AST sidecar exclusion, 1200-char progress digest, proxy preflight, worker gating, scoped handoff validation, TUN proxy clearing, and streaming O(1)-memory subagent 429 replay guards.
# [POS]: Offline orchestrator script tests; never runs real claude.exe, modifies %APPDATA%, or stops live processes.
# [PROTOCOL]: Update scripts/CLAUDE.md when adding or altering orchestrator wrapper flags or protocol fields.
"""Synthetic end-to-end tests for claude-relay.ps1 and claude-subagent.ps1."""
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

SCRIPTS_DIR = Path(__file__).resolve().parent
RELAY_PS1 = SCRIPTS_DIR / "claude-relay.ps1"
SUBAGENT_PS1 = SCRIPTS_DIR / "claude-subagent.ps1"

DEFAULT_CONT_PROMPT = (
    "Continue the unfinished part of the user's latest task from this session history. "
    "Keep completed work and recorded tool results. Check existing files before deciding "
    "what remains. Do not repeat completed commands or external actions. "
    "Do not write session pause or checkpoint notes into project files or auto-memory (MEMORY.md / memory/)."
)
CLEAN_CONT_PROMPT = (
    "Continue the user's latest task in this fresh session. First read the local workspace checkpoint note "
    "named in your system prompt, then check existing files before deciding what remains. Do not repeat "
    "completed commands or external actions. Do not write session pause or checkpoint notes into project "
    "files or auto-memory (MEMORY.md / memory/)."
)
SENSITIVE_MODEL_MARKERS = (
    "Claude-Local",
    "claude-local",
    "ai.local.claude-local",
    "pro-pool-worker",
    "Pro Pool",
    "Account Switch",
    "account-switch",
    "Anti-Ban",
    "another account",
    "different account",
    "foreign account",
    "switch accounts",
    "automatic handoff",
    "5h limit",
    "RELAY-HANDOFF",
    "RELAY-SUBAGENT-RECOVERY",
    "CL-SLOT-TRACE",
    "standby:",
    "secondary-account",
    "secondary Claude",
    "Same-Exit",
    "latest-handoff.md",
)
# Synthetic UUID assembled at runtime so no UUID literal is tracked in the repository.
FAKE_UUID = "-".join(["123e4567", "e89b", "12d3", "a456", "426614174000"])


def _write_mock_shims(root: Path, scenario: dict) -> tuple[Path, Path, Path, Path]:
    """Create temporary Python-backed mock claude-local.cmd and claude.cmd shims."""
    state_file = root / "mock_state.json"
    trace_file = root / "mock_trace.json"
    state_file.write_text(json.dumps(scenario), encoding="utf-8")
    trace_file.write_text(json.dumps({"orchestrate_calls": [], "claude_calls": []}), encoding="utf-8")

    driver = root / "mock_driver.py"
    driver.write_text(
        r'''import contextlib, json, os, subprocess, sys, time
from pathlib import Path

mode = sys.argv[1]
state_path = Path(sys.argv[2])
trace_path = Path(sys.argv[3])
args = sys.argv[4:]

@contextlib.contextmanager
def trace_lock():
    lock_path = trace_path.with_suffix(".lock")
    deadline = time.monotonic() + 5.0
    acquired = False
    while not acquired:
        try:
            fd = os.open(str(lock_path), os.O_CREAT | os.O_EXCL | os.O_WRONLY)
            os.close(fd)
            acquired = True
        except FileExistsError:
            if time.monotonic() >= deadline:
                try:
                    os.unlink(str(lock_path))
                except OSError:
                    pass
                break
            time.sleep(0.01)
    try:
        yield
    finally:
        if acquired:
            try:
                os.unlink(str(lock_path))
            except OSError:
                pass

def read_trace():
    return json.loads(trace_path.read_text(encoding="utf-8"))

def write_trace(obj):
    tmp = trace_path.with_suffix(".tmp." + str(os.getpid()))
    tmp.write_text(json.dumps(obj), encoding="utf-8")
    os.replace(str(tmp), str(trace_path))

state = json.loads(state_path.read_text(encoding="utf-8"))

if mode == "orchestrate":
    if "--orchestrate" not in args:
        sys.stderr.write("missing --orchestrate flag\n")
        sys.exit(2)
    req = json.loads(sys.stdin.read() or "{}")
    op = req.get("op")
    with trace_lock():
        trace = read_trace()
        trace["orchestrate_calls"].append(req)
        responses = state.get("orchestrate", {}).get(op, [])
        if isinstance(responses, list):
            idx = sum(1 for c in trace["orchestrate_calls"] if c.get("op") == op) - 1
            resp = responses[idx] if idx < len(responses) else responses[-1]
        else:
            resp = responses
        if isinstance(resp, dict) and resp.pop("_same_account", False):
            # Legacy resume-mechanics fixtures model a same-account relay (from == target record).
            resp["from_record_id"] = resp["target_id"] = "f" * 32
        write_trace(trace)
    sys.stdout.write(json.dumps(resp))
    sys.exit(int(resp.get("_exit", 0)) if isinstance(resp, dict) else 0)

elif mode == "claude":
    stdin_text = ""
    if "--output-format" in args:
        try:
            if not sys.stdin.isatty():
                stdin_text = sys.stdin.read()
        except Exception:
            stdin_text = ""

    settings_snapshot = None
    if "--settings" in args:
        s_idx = args.index("--settings")
        if s_idx + 1 < len(args):
            sp = Path(args[s_idx + 1])
            if sp.is_file():
                try:
                    settings_snapshot = json.loads(sp.read_text(encoding="utf-8"))
                except Exception:
                    settings_snapshot = None

    env_snap = {
        k: os.environ.get(k)
        for k in (
            "CLAUDE_CONFIG_DIR",
            "CLAUDE_LOCAL_RELAY_ACTIVE",
            "CLAUDE_LOCAL_RELAY_THRESHOLD",
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "GRPC_PROXY",
            "NO_PROXY",
            "DISABLE_TELEMETRY",
            "DISABLE_ERROR_REPORTING",
            "DO_NOT_TRACK",
            "CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY",
            "DISABLE_FEEDBACK_COMMAND",
            "ANTHROPIC_API_KEY",
            "ANTHROPIC_AUTH_TOKEN",
            "ANTHROPIC_BASE_URL",
            "CLAUDE_CODE_OAUTH_TOKEN",
            "CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR",
            "CLAUDE_CODE_API_KEY_FILE_DESCRIPTOR",
            "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC",
            "CLAUDE_CODE_USE_BEDROCK",
            "CLAUDE_CODE_USE_VERTEX",
            "CLAUDE_CODE_USE_FOUNDRY",
            "CLAUDE_CODE_USE_GATEWAY",
            "CLAUDE_CODE_SIMPLE",
            "CLAUDECODE",
            "CLAUDE_CODE_ENTRYPOINT",
        )
    }
    staged_checkpoint_path = None
    staged_checkpoint_text = None
    staged_subagent_outputs = {}
    if "--append-system-prompt" in args:
        asp_idx = args.index("--append-system-prompt")
        if asp_idx + 1 < len(args):
            asp_text = args[asp_idx + 1]
            import re as _re
            m_path = _re.search(r"\(path:\s*([^)]+)\)", asp_text)
            if m_path:
                cp = Path(m_path.group(1).strip())
                staged_checkpoint_path = str(cp)
                if cp.is_file():
                    try:
                        staged_checkpoint_text = cp.read_text(encoding="utf-8")
                    except Exception:
                        staged_checkpoint_text = None
                sub_dir = cp.parent / "subagent-outputs"
                if sub_dir.is_dir():
                    for sf in sorted(sub_dir.glob("sub-*.md")):
                        if sf.is_file():
                            try:
                                staged_subagent_outputs[sf.name] = sf.read_text(encoding="utf-8")
                            except Exception:
                                pass

    with trace_lock():
        relay_live_snap = {}
        ap_env = os.environ.get("APPDATA", "")
        if ap_env:
            rl_dir = Path(ap_env) / "ai.local.claude-local" / "relay-live"
            if rl_dir.is_dir():
                for rlf in sorted(rl_dir.glob("relay-*.json")):
                    try:
                        relay_live_snap[rlf.name] = json.loads(rlf.read_text(encoding="utf-8"))
                    except Exception:
                        pass
        trace = read_trace()
        run_idx = len(trace["claude_calls"])
        trace["claude_calls"].append({
            "argv": args,
            "stdin": stdin_text,
            "env": env_snap,
            "relay_live": relay_live_snap,
            "ephemeral_settings": settings_snapshot,
            "staged_checkpoint_path": staged_checkpoint_path,
            "staged_checkpoint_text": staged_checkpoint_text,
            "staged_subagent_outputs": staged_subagent_outputs,
        })
        write_trace(trace)

    runs = state.get("claude_runs", [])
    run_spec = runs[run_idx] if run_idx < len(runs) else (runs[-1] if runs else {})

    def patch_call(**updates):
        with trace_lock():
            tr = read_trace()
            tr["claude_calls"][run_idx].update(updates)
            write_trace(tr)

    home = Path(os.environ.get("USERPROFILE", ""))
    appdata = Path(os.environ.get("APPDATA", ""))
    def apply_writes(spec_obj):
        for rel_path, content in (spec_obj.get("write_files") or {}).items():
            fp = home / rel_path
            fp.parent.mkdir(parents=True, exist_ok=True)
            fp.write_text(content, encoding="utf-8")
        if str(appdata):
            for rel_path, content in (spec_obj.get("write_appdata_files") or {}).items():
                fp = appdata / rel_path
                fp.parent.mkdir(parents=True, exist_ok=True)
                fp.write_text(content, encoding="utf-8")

    apply_writes(run_spec)

    captured = {}
    for pattern in run_spec.get("capture_globs", []):
        for cap in sorted(home.glob(pattern)):
            if cap.is_file():
                captured[cap.relative_to(home).as_posix()] = cap.read_text(encoding="utf-8")
    if captured:
        patch_call(captured_files=captured)

    pre_ptu_sleep_ms = int(run_spec.get("sleep_before_post_tool_use_ms") or 0)
    if pre_ptu_sleep_ms > 0:
        time.sleep(pre_ptu_sleep_ms / 1000.0)

    def wait_armed_if_requested(timeout_ms):
        if timeout_ms > 0 and "--settings" in args:
            s_idx = args.index("--settings")
            if s_idx + 1 < len(args):
                armed_p = Path(args[s_idx + 1]).parent / "threshold_armed.json"
                deadline = time.monotonic() + (timeout_ms / 1000.0)
                while (not armed_p.is_file()) and (time.monotonic() < deadline):
                    time.sleep(0.05)

    wait_armed_if_requested(int(run_spec.get("wait_for_armed_timeout_ms") or 0))

    ptu_items = run_spec.get("fire_post_tool_use")
    if isinstance(ptu_items, list) and isinstance(settings_snapshot, dict):
        ptu_list = (settings_snapshot.get("hooks") or {}).get("PostToolUse") or []
        bash_exe = run_spec.get("hook_bash_exe")
        ptu_outputs = []
        for item in ptu_items:
            raw_stdin_override = None
            if isinstance(item, dict) and ("payload" in item or "raw_stdin" in item):
                apply_writes(item)
                step_sleep_ms = int(item.get("sleep_ms") or 0)
                if step_sleep_ms > 0:
                    time.sleep(step_sleep_ms / 1000.0)
                wait_armed_if_requested(int(item.get("wait_for_armed_timeout_ms") or 0))
                if "raw_stdin" in item:
                    raw_stdin_override = str(item["raw_stdin"])
                ptu_payload = item.get("payload")
            else:
                ptu_payload = item
            ptu_input = raw_stdin_override if raw_stdin_override is not None else json.dumps(ptu_payload, ensure_ascii=False)
            for group in ptu_list:
                for hk in (group.get("hooks") or []):
                    if hk.get("type") == "command" and hk.get("command"):
                        if bash_exe:
                            hk_res = subprocess.run(
                                [bash_exe, "-c", hk["command"]],
                                input=ptu_input.encode("utf-8"),
                                capture_output=True,
                                timeout=10,
                            )
                        else:
                            hk_res = subprocess.run(
                                hk["command"],
                                input=ptu_input.encode("utf-8"),
                                shell=True,
                                capture_output=True,
                                timeout=10,
                            )
                        raw_out = (hk_res.stdout or b"").decode("utf-8", errors="replace")
                        raw_err = (hk_res.stderr or b"").decode("utf-8", errors="replace")
                        parsed_out = None
                        if raw_out.strip():
                            try:
                                parsed_out = json.loads(raw_out.strip())
                            except Exception:
                                parsed_out = None
                        ptu_outputs.append({
                            "returncode": hk_res.returncode,
                            "stdout": raw_out,
                            "stderr": raw_err,
                            "parsed": parsed_out,
                        })
        updates = {"post_tool_use_outputs": ptu_outputs}
        if "--settings" in args:
            s_idx = args.index("--settings")
            if s_idx + 1 < len(args):
                s_dir = Path(args[s_idx + 1]).parent
                for snap_key, fname in (
                    ("threshold_armed_snapshot", "threshold_armed.json"),
                    ("proactive_handoff_snapshot", "proactive_handoff.json"),
                    ("trigger_snapshot", "trigger.json"),
                ):
                    sp_file = s_dir / fname
                    if sp_file.is_file():
                        try:
                            updates[snap_key] = json.loads(sp_file.read_text(encoding="utf-8"))
                        except Exception:
                            pass
        patch_call(**updates)

    hook_payload = run_spec.get("fire_stop_failure")
    if isinstance(hook_payload, dict) and isinstance(settings_snapshot, dict):
        sf_list = (settings_snapshot.get("hooks") or {}).get("StopFailure") or []
        for group in sf_list:
            for hk in (group.get("hooks") or []):
                if hk.get("type") == "command" and hk.get("command"):
                    subprocess.run(
                        hk["command"],
                        input=json.dumps(hook_payload),
                        text=True,
                        encoding="utf-8",
                        shell=True,
                        capture_output=True,
                        timeout=10,
                    )
        if "--settings" in args:
            s_idx = args.index("--settings")
            if s_idx + 1 < len(args):
                trig_p = Path(args[s_idx + 1]).parent / "trigger.json"
                if trig_p.is_file():
                    try:
                        patch_call(trigger_snapshot=json.loads(trig_p.read_text(encoding="utf-8")))
                    except Exception:
                        pass

    stop_payload = run_spec.get("fire_stop")
    if isinstance(stop_payload, dict) and isinstance(settings_snapshot, dict):
        stop_list = (settings_snapshot.get("hooks") or {}).get("Stop") or []
        bash_exe = run_spec.get("hook_bash_exe")
        for group in stop_list:
            for hk in (group.get("hooks") or []):
                if hk.get("type") == "command" and hk.get("command"):
                    if bash_exe:
                        hk_res = subprocess.run(
                            [bash_exe, "-c", hk["command"]],
                            input=json.dumps(stop_payload),
                            text=True,
                            encoding="utf-8",
                            capture_output=True,
                            timeout=10,
                        )
                    else:
                        hk_res = subprocess.run(
                            hk["command"],
                            input=json.dumps(stop_payload),
                            text=True,
                            encoding="utf-8",
                            shell=True,
                            capture_output=True,
                            timeout=10,
                        )
                    updates = {
                        "stop_hook_result": {
                            "returncode": hk_res.returncode,
                            "stderr": hk_res.stderr,
                        }
                    }
                    if "--settings" in args:
                        s_idx = args.index("--settings")
                        if s_idx + 1 < len(args):
                            te_p = Path(args[s_idx + 1]).parent / "turn_end.json"
                            if te_p.is_file():
                                try:
                                    updates["turn_end_snapshot"] = json.loads(te_p.read_text(encoding="utf-8"))
                                except Exception:
                                    pass
                            tr_p = Path(args[s_idx + 1]).parent / "trigger.json"
                            if tr_p.is_file():
                                try:
                                    updates["trigger_snapshot"] = json.loads(tr_p.read_text(encoding="utf-8"))
                                except Exception:
                                    pass
                    patch_call(**updates)

    sleep_ms = int(run_spec.get("sleep_after_hook_ms") or 0)
    if sleep_ms > 0:
        time.sleep(sleep_ms / 1000.0)

    if run_spec.get("capture_ephemeral_after_sleep") and "--settings" in args:
        s_idx = args.index("--settings")
        if s_idx + 1 < len(args):
            s_dir = Path(args[s_idx + 1]).parent
            patch_call(ephemeral_after_sleep={
                "threshold_armed_exists": (s_dir / "threshold_armed.json").is_file(),
                "proactive_handoff_exists": (s_dir / "proactive_handoff.json").is_file(),
                "turn_end_exists": (s_dir / "turn_end.json").is_file(),
            })

    if run_spec.get("stdout"):
        sys.stdout.write(run_spec["stdout"])
    if run_spec.get("stderr"):
        sys.stderr.write(run_spec["stderr"])
    sys.exit(int(run_spec.get("exit_code", 0)))
''',
        encoding="utf-8",
    )

    py_exe = sys.executable
    local_cmd = root / "claude-local.cmd"
    local_cmd.write_text(
        f'@echo off\r\n"{py_exe}" "{driver}" orchestrate "{state_file}" "{trace_file}" %*\r\n',
        encoding="utf-8",
    )
    claude_cmd = root / "claude.cmd"
    claude_cmd.write_text(
        f'@echo off\r\n"{py_exe}" "{driver}" claude "{state_file}" "{trace_file}" %*\r\n',
        encoding="utf-8",
    )
    return local_cmd, claude_cmd, trace_file, driver


def _mock_env(home: Path, local_cmd: Path, claude_cmd: Path, **extra: str) -> dict[str, str]:
    proxy_keys = {"http_proxy", "https_proxy", "all_proxy", "grpc_proxy", "no_proxy"}
    base = {
        **{key: value for key, value in os.environ.items() if key.lower() not in proxy_keys},
        "USERPROFILE": str(home),
        "APPDATA": str(home / "AppData" / "Roaming"),
        "CLAUDE_LOCAL_EXE": str(local_cmd),
        "CLAUDE_EXE": str(claude_cmd),
        "CLAUDE_LOCAL_SKIP_PROXY_PREFLIGHT": "1",
        "CLAUDE_RELAY_TEST_FAST": "1",
    }
    base.update(extra)
    return base


def _run_ps(
    ps_exe: str,
    script: Path,
    script_args: list[str],
    env: dict[str, str],
    cwd: Path,
    stdin_data: str | None = None,
) -> subprocess.CompletedProcess:
    cmd = [ps_exe, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(script), *script_args]
    return subprocess.run(
        cmd,
        cwd=str(cwd),
        env=env,
        input=stdin_data,
        stdin=subprocess.DEVNULL if stdin_data is None else None,
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=45,
    )


def _run_relay_with_external_worker(
    ps_exe: str, root: Path, args: list[str], env: dict[str, str], cwd: Path
) -> subprocess.CompletedProcess:
    """Inject a descendant snapshot in the test shell, including when CIM is unavailable."""
    harness = root / "worker-snapshot.ps1"
    harness.write_text(r"""
function Get-CimInstance {
    [CmdletBinding()]
    param([string]$ClassName)
    if ($ClassName -eq 'Win32_Process' -and $RootPid -gt 0) {
        [pscustomobject]@{
            ProcessId = $RootPid + 1
            ParentProcessId = $RootPid
            Name = 'pwsh.exe'
            CommandLine = 'pwsh -NoProfile -Command Start-Sleep # external worker'
        }
    }
}
& $env:TRACK_A_RELAY_SCRIPT @args
exit $LASTEXITCODE
""", encoding="utf-8")
    return _run_ps(ps_exe, harness, args, {**env, "TRACK_A_RELAY_SCRIPT": str(RELAY_PS1)}, cwd)


class CliOrchestratorScriptsTests(unittest.TestCase):
    def test_encoding_bom_lf_and_control_bytes(self):
        for ps1 in (RELAY_PS1, SUBAGENT_PS1):
            with self.subTest(ps1=ps1.name):
                raw = ps1.read_bytes()
                self.assertTrue(raw.startswith(b"\xef\xbb\xbf"), f"{ps1.name} must have UTF-8 BOM")
                self.assertNotIn(b"\r", raw, f"{ps1.name} must use pure LF (CR=0)")
                text = raw[3:].decode("utf-8")
                bad_ctrl = [hex(ord(ch)) for ch in text if ord(ch) < 0x20 and ch not in ("\t", "\n")]
                self.assertEqual(bad_ctrl, [], f"{ps1.name} has unexpected control bytes: {bad_ctrl}")

        for utf8_nobom in (
            SCRIPTS_DIR / "claude_quota.py",
            SCRIPTS_DIR / "test-claude-quota-local.py",
            SCRIPTS_DIR / "test-cli-orchestrator-scripts.py",
            SCRIPTS_DIR / "CLAUDE.md",
        ):
            with self.subTest(file=utf8_nobom.name):
                raw = utf8_nobom.read_bytes()
                self.assertFalse(raw.startswith(b"\xef\xbb\xbf"), f"{utf8_nobom.name} must not have UTF-8 BOM")
                self.assertNotIn(b"\r", raw, f"{utf8_nobom.name} must use pure LF (CR=0)")
                raw.decode("utf-8")

    def test_ast_parse_zero_errors_in_ps51_and_pwsh7(self):
        shells = [shutil.which("powershell.exe"), shutil.which("pwsh")]
        available = [s for s in shells if s]
        self.assertGreaterEqual(len(available), 1, "At least one PowerShell engine must be installed")
        for shell in available:
            for ps1 in (RELAY_PS1, SUBAGENT_PS1):
                with self.subTest(shell=Path(shell).name, ps1=ps1.name):
                    expr = (
                        f"$t=$null;$e=$null;"
                        f"[System.Management.Automation.Language.Parser]::ParseFile('{ps1}',[ref]$t,[ref]$e)|Out-Null;"
                        f"if($e.Count -gt 0){{$e|ForEach-Object{{Write-Error $_}};exit 1}};"
                        f"Write-Output 'AST_OK'"
                    )
                    res = subprocess.run([shell, "-NoProfile", "-Command", expr], capture_output=True, text=True, timeout=20)
                    self.assertEqual(res.returncode, 0, f"{shell} AST failed for {ps1.name}: {res.stderr}\n{res.stdout}")
                    self.assertIn("AST_OK", res.stdout)

    def test_relay_status_and_ctrl_c_rescue_vs_abort_and_ephemeral_injection(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home = root / "home"
            work = root / "work"
            home.mkdir()
            work.mkdir()

            status_payload = {
                "ok": True,
                "cli_running": False,
                "should_relay_now": False,
                "active": "a" * 32,
                "active_name": "Acct-A",
                "config": {"strategy": "reset_harvest", "spentThresholdPct": 98, "autoContinueOnRelay": False, "maxSameExitConcurrency": 2},
                "pool": {"readyCount": 2, "lowCount": 0, "spentCount": 1, "unavailableCount": 0, "totalManualResetsRemaining": 3},
                "accounts": [
                    {"id": "a" * 32, "name": "Acct-A", "is_current": True, "tier": "ready", "rem_5h": 80, "rem_7d": 70, "effective_rem": 70, "manual_resets_remaining": 0},
                    {"id": "b" * 32, "name": "Acct-B", "is_current": False, "tier": "ready", "rem_5h": 95, "rem_7d": 88, "effective_rem": 88, "manual_resets_remaining": 3},
                ],
                "awaiting_reset_accounts": [{"id": "c" * 32, "name": "Acct-C", "manual_resets_remaining": 2, "used_7d": 99}],
            }
            local_cmd, claude_cmd, trace_file, _ = _write_mock_shims(root, {
                "orchestrate": {"status": status_payload},
                "claude_runs": [{"exit_code": 0, "stdout": "normal done\n"}],
            })
            env = _mock_env(home, local_cmd, claude_cmd)

            # 1. -Status (in both pwsh and powershell.exe 5.1 when available)
            for sh in [s for s in (shutil.which("pwsh"), shutil.which("powershell.exe")) if s]:
                res_status = _run_ps(sh, RELAY_PS1, ["-Status"], env, work)
                self.assertEqual(res_status.returncode, 0, res_status.stderr)
                self.assertIn("Acct-A", res_status.stdout)
                self.assertIn("Acct-B", res_status.stdout)
                self.assertIn("Reset Card ready", res_status.stdout)

            # 2. Normal interactive exit: injects ephemeral --settings + --agents, exports env, prints banner, cleans up temp dir
            res_norm = _run_ps(ps_exe, RELAY_PS1, ["--model", "sonnet"], env, work)
            self.assertEqual(res_norm.returncode, 0, res_norm.stderr)
            self.assertIn("[Claude-Local Relay] Active: Acct-A | Standby: Acct-B (88%) | Mode: reset_harvest (98%) | /exit to relay", res_norm.stdout)
            self.assertFalse((home / ".claude" / "settings.json").exists())
            trace = json.loads(trace_file.read_text(encoding="utf-8"))
            self.assertEqual(len(trace["claude_calls"]), 1)
            call0 = trace["claude_calls"][0]
            argv0 = call0["argv"]
            self.assertEqual(argv0[:2], ["--model", "sonnet"])
            self.assertIn("--settings", argv0)
            settings_path = Path(argv0[argv0.index("--settings") + 1])
            self.assertFalse(settings_path.exists(), "ephemeral settings file must be cleaned up in finally")
            self.assertIsNotNone(call0["ephemeral_settings"])
            self.assertIn("StopFailure", call0["ephemeral_settings"]["hooks"])
            self.assertIn("--agents", argv0)
            agents_parsed = json.loads(argv0[argv0.index("--agents") + 1])
            self.assertIn("local-task-worker", agents_parsed)
            self.assertNotIn("pro-pool-worker", agents_parsed)
            agents_blob = json.dumps(agents_parsed)
            for forbidden in SENSITIVE_MODEL_MARKERS:
                self.assertNotIn(forbidden, agents_blob, f"--agents leaked {forbidden!r}: {agents_blob}")
            self.assertIsNone(call0["env"]["CLAUDE_LOCAL_RELAY_ACTIVE"])
            self.assertIsNone(call0["env"]["CLAUDE_LOCAL_RELAY_THRESHOLD"])
            self.assertEqual(call0["env"]["CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY"], "1")
            self.assertEqual(call0["env"]["DISABLE_FEEDBACK_COMMAND"], "1")
            self.assertEqual(call0["ephemeral_settings"]["env"]["CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY"], "1")
            self.assertEqual(call0["ephemeral_settings"]["env"]["DISABLE_FEEDBACK_COMMAND"], "1")
            rl_entries = list((call0.get("relay_live") or {}).values())
            self.assertEqual(len(rl_entries), 1, f"expected live relay-live state file during claude run: {call0.get('relay_live')}")
            self.assertEqual(rl_entries[0].get("schema"), 1)
            self.assertEqual(rl_entries[0].get("threshold_pct"), 98)
            rl_dir_after = Path(env["APPDATA"]) / "ai.local.claude-local" / "relay-live"
            self.assertEqual(list(rl_dir_after.glob("relay-*.json")), [], "relay-live file must be cleaned up in finally")
            self.assertFalse(any(c.get("op") == "relay_switch" for c in trace["orchestrate_calls"]))

            # 3. Ctrl+C (130) WITHOUT rate-limit exits immediately without switching
            ctrlc_dir = root / "ctrlc"
            ctrlc_dir.mkdir(exist_ok=True)
            local_cmd2, claude_cmd2, trace_file2, _ = _write_mock_shims(ctrlc_dir, {
                "orchestrate": {"status": status_payload},
                "claude_runs": [{"exit_code": 130}],
            })
            env2 = _mock_env(home, local_cmd2, claude_cmd2)
            res_ctrlc = _run_ps(ps_exe, RELAY_PS1, [], env2, work)
            self.assertEqual(res_ctrlc.returncode, 130, res_ctrlc.stderr)
            trace2 = json.loads(trace_file2.read_text(encoding="utf-8"))
            self.assertEqual([c.get("op") for c in trace2["orchestrate_calls"]], ["status"])

            # 4. Ctrl+C (-1073741510 / 130) WITH StopFailure rate-limit sentinel rescues session and relays!
            rescue_dir = root / "ctrlc_rescue"
            rescue_dir.mkdir(exist_ok=True)
            local_cmd3, claude_cmd3, trace_file3, _ = _write_mock_shims(rescue_dir, {
                "orchestrate": {
                    "status": status_payload,
                    "relay_switch": {
                        "_same_account": True,
                        "ok": True,
                        "switched": True,
                        "from_name": "Acct-A",
                        "target_name": "Acct-B",
                        "target_effective_rem": 88,
                        "reason": "rate_limit_rescue",
                    },
                },
                "claude_runs": [
                    {
                        "exit_code": -1073741510,
                        "fire_stop_failure": {
                            "hook_event_name": "StopFailure",
                            "error": "rate_limit",
                            "error_details": "You've hit your limit",
                            "session_id": "sess-ctrlc-rescue-77",
                        },
                    },
                    {"exit_code": 0, "stdout": "rescued after ctrl+c\n"},
                ],
            })
            env3 = _mock_env(home, local_cmd3, claude_cmd3)
            res_rescue = _run_ps(ps_exe, RELAY_PS1, ["--model", "opus"], env3, work)
            self.assertEqual(res_rescue.returncode, 0, res_rescue.stderr + "\n" + res_rescue.stdout)
            self.assertIn("rescuing session via SmartRelay", res_rescue.stdout)
            trace3 = json.loads(trace_file3.read_text(encoding="utf-8"))
            self.assertEqual(len(trace3["claude_calls"]), 2)
            sw_calls = [c for c in trace3["orchestrate_calls"] if c.get("op") == "relay_switch"]
            self.assertEqual(len(sw_calls), 1)
            self.assertTrue(sw_calls[0].get("rate_limited"))
            self.assertEqual(sw_calls[0].get("from_record_id"), "a" * 32)
            argv_resumed = trace3["claude_calls"][1]["argv"]
            self.assertEqual(argv_resumed[:4], ["--resume", "sess-ctrlc-rescue-77", "--model", "opus"])

    def test_relay_preserves_persistent_flags_and_handles_bare_resume(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home = root / "home"
            work = root / "work-flags"
            home.mkdir()
            work.mkdir()
            # Pre-create local-task-worker.md so --agents injection is skipped when already installed
            agents_dir = home / ".claude" / "agents"
            agents_dir.mkdir(parents=True)
            (agents_dir / "local-task-worker.md").write_text("---\nname: local-task-worker\n---\n", encoding="utf-8")

            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
            rate_jsonl = json.dumps({
                "type": "assistant",
                "isApiErrorMessage": True,
                "error": "rate_limit",
                "message": {"content": "You've hit your limit · resets 5pm"},
            }) + "\n"

            local_cmd, claude_cmd, trace_file, _ = _write_mock_shims(root, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "config": {"autoContinueOnRelay": False}},
                    "relay_switch": {
                        "_same_account": True,
                        "ok": True,
                        "switched": True,
                        "from_name": "Acct-A",
                        "target_name": "Acct-B",
                        "target_effective_rem": 91,
                        "reason": "higher_headroom",
                    },
                },
                "claude_runs": [
                    {
                        "exit_code": 130,  # Ctrl+C rescue via transcript rate_limit
                        "write_files": {
                            f".claude/projects/{slug}/sess-bare-55.jsonl": rate_jsonl,
                        },
                    },
                    {"exit_code": 0, "stdout": "resumed with persistent flags\n"},
                ],
            })
            env = _mock_env(home, local_cmd, claude_cmd)
            cli_args = [
                "--resume",
                "--model", "opus",
                "--effort", "high",
                "--permission-mode", "acceptEdits",
                "--dangerously-skip-permissions",
                "--add-dir", str(work),
                "--allowedTools", "Bash,Read",
                "--settings", '{"custom":true}',
            ]
            res = _run_ps(ps_exe, RELAY_PS1, cli_args, env, work)
            self.assertEqual(res.returncode, 0, res.stderr + "\n" + res.stdout)
            tr = json.loads(trace_file.read_text(encoding="utf-8"))
            self.assertEqual(len(tr["claude_calls"]), 2)
            # Run 0 passed user args as-is (no duplicate --settings or --agents)
            self.assertEqual(tr["claude_calls"][0]["argv"], cli_args)
            # Run 1 stripped bare --resume, discovered sess-bare-55 (NOT "--model"!), and kept all persistent flags
            self.assertEqual(
                tr["claude_calls"][1]["argv"],
                [
                    "--resume", "sess-bare-55",
                    "--model", "opus",
                    "--effort", "high",
                    "--permission-mode", "acceptEdits",
                    "--dangerously-skip-permissions",
                    "--add-dir", str(work),
                    "--allowedTools", "Bash,Read",
                    "--settings", '{"custom":true}',
                ],
            )

    def test_relay_interactive_resume_and_auto_continue_modes(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home = root / "home"
            work = root / "work-proj"
            home.mkdir()
            work.mkdir()

            # Case A: --print run (no -AutoContinue), rate limit detected from .jsonl
            case_a = root / "case_a"
            case_a.mkdir()
            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
            rate_jsonl = json.dumps({
                "type": "assistant",
                "isApiErrorMessage": True,
                "error": "rate_limit",
                "message": {"content": "You've hit your limit · resets 5pm"},
            }) + "\n"
            local_a, claude_a, trace_a, _ = _write_mock_shims(case_a, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "config": {"autoContinueOnRelay": False}},
                    "relay_switch": {
                        "_same_account": True,
                        "ok": True,
                        "switched": True,
                        "from_name": "Acct-A",
                        "target_name": "Acct-B",
                        "target_effective_rem": 92,
                        "reason": "higher_headroom",
                        "awaiting_reset_accounts": [{"name": "Acct-C", "manual_resets_remaining": 1, "used_7d": 99}],
                    },
                },
                "claude_runs": [
                    {
                        "exit_code": 1,
                        "write_files": {
                            ".claude/sessions/99999.json": json.dumps({"pid": 99999, "sessionId": "sess-1111", "cwd": str(work)}),
                            f".claude/projects/{slug}/sess-1111.jsonl": rate_jsonl,
                        },
                    },
                    {"exit_code": 0, "stdout": "resumed interactive ok\n"},
                ],
            })
            env_a = _mock_env(home, local_a, claude_a)
            res_a = _run_ps(ps_exe, RELAY_PS1, ["--print", "start task"], env_a, work)
            self.assertEqual(res_a.returncode, 0, res_a.stderr + "\n" + res_a.stdout)
            self.assertIn("[Claude-Local Relay] Switched Acct-A -> Acct-B", res_a.stdout)
            self.assertIn("Acct-C has 1 reset card(s)", res_a.stdout)
            tr_a = json.loads(trace_a.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_a["claude_calls"]), 2)
            self.assertEqual(tr_a["claude_calls"][1]["argv"], ["--resume", "sess-1111"])
            sw_a = [c for c in tr_a["orchestrate_calls"] if c.get("op") == "relay_switch"]
            self.assertEqual(len(sw_a), 1)
            self.assertTrue(sw_a[0].get("rate_limited"))

            # Case B: pre-launch switch + -AutoContinue + idempotent Claude-Cage prompt + --session-id=<id>
            case_b = root / "case_b"
            case_b.mkdir()
            home_b = root / "home_b"
            (home_b / ".claude" / "agents").mkdir(parents=True)
            (home_b / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            local_b, claude_b, trace_b, _ = _write_mock_shims(case_b, {
                "orchestrate": {
                    "status": [
                        {"ok": True, "cli_running": False, "should_relay_now": True, "config": {"autoContinueOnRelay": False}},
                        {"ok": True, "cli_running": False, "should_relay_now": True, "config": {"autoContinueOnRelay": False}},
                        {"ok": True, "cli_running": False, "should_relay_now": False, "config": {"autoContinueOnRelay": False}},
                    ],
                    "relay_switch": {
                        "_same_account": True,
                        "ok": True,
                        "switched": True,
                        "from_name": "Acct-A",
                        "target_name": "Acct-B",
                        "target_effective_rem": 88,
                        "reason": "reset_harvest",
                    },
                },
                "claude_runs": [
                    {
                        "exit_code": 0,
                        "write_files": {
                            f".claude/projects/{slug}/sess-2222.jsonl": rate_jsonl,
                        },
                    },
                    {"exit_code": 0, "stdout": "auto continued ok\n"},
                ],
            })
            env_b = _mock_env(home_b, local_b, claude_b)
            res_b = _run_ps(
                ps_exe,
                RELAY_PS1,
                ["-AutoContinue", "-Strategy", "reset_harvest", "-ThresholdPct", "95", "--settings", "{}", "--session-id=sess-2222"],
                env_b,
                work,
            )
            self.assertEqual(res_b.returncode, 0, res_b.stderr + "\n" + res_b.stdout)
            tr_b = json.loads(trace_b.read_text(encoding="utf-8"))
            switch_calls = [c for c in tr_b["orchestrate_calls"] if c.get("op") == "relay_switch"]
            self.assertEqual(len(switch_calls), 2)
            self.assertEqual(switch_calls[0].get("strategy"), "reset_harvest")
            self.assertEqual(switch_calls[0].get("threshold_pct"), 95)
            self.assertEqual(
                tr_b["claude_calls"][1]["argv"],
                ["--resume", "sess-2222", "--settings", "{}", "--", DEFAULT_CONT_PROMPT],
            )
            self.assertIsNone(tr_b["claude_calls"][0]["env"]["CLAUDE_LOCAL_RELAY_ACTIVE"])
            self.assertIsNone(tr_b["claude_calls"][0]["env"]["CLAUDE_LOCAL_RELAY_THRESHOLD"])
            rl_b_entries = list((tr_b["claude_calls"][0].get("relay_live") or {}).values())
            self.assertEqual(len(rl_b_entries), 1)
            self.assertEqual(rl_b_entries[0].get("threshold_pct"), 95)

            # Case C: config.autoContinueOnRelay=True + custom -ContinuationPrompt + anti-spin stops before MaxRelays=5
            case_c = root / "case_c"
            case_c.mkdir()
            home_c = root / "home_c"
            (home_c / ".claude" / "agents").mkdir(parents=True)
            (home_c / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            local_c, claude_c, trace_c, _ = _write_mock_shims(case_c, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": True, "relay_trigger_kind": "threshold_reached", "config": {"autoContinueOnRelay": True}},
                    "relay_switch": {
                        "_same_account": True,
                        "ok": True,
                        "switched": True,
                        "from_name": "Acct-A",
                        "target_name": "Acct-B",
                        "target_effective_rem": 75,
                        "reason": "pace",
                    },
                },
                "claude_runs": [
                    {
                        "exit_code": 1,
                        "write_files": {
                            f".claude/projects/{slug}/sess-3333.jsonl": rate_jsonl,
                        },
                    }
                ],
            })
            env_c = _mock_env(home_c, local_c, claude_c)
            res_c = _run_ps(ps_exe, RELAY_PS1, ["-MaxRelays", "5", "-ContinuationPrompt", "Keep auditing", "--settings", "{}"], env_c, work)
            self.assertNotEqual(res_c.returncode, 0)
            self.assertIn("Anti-spin guard", res_c.stdout)
            tr_c = json.loads(trace_c.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_c["claude_calls"]), 3)
            self.assertEqual(tr_c["claude_calls"][1]["argv"], ["--resume", "sess-3333", "--settings", "{}", "--", "Keep auditing"])

            # Case D: StopFailure with error_details=None + last_assistant_message + unlisted boolean flag + variadic --allowedTools
            case_d = root / "case_d"
            case_d.mkdir()
            home_d = root / "home_d"
            (home_d / ".claude" / "agents").mkdir(parents=True)
            (home_d / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            local_d, claude_d, trace_d, _ = _write_mock_shims(case_d, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "config": {"autoContinueOnRelay": False}},
                    "relay_switch": {
                        "_same_account": True,
                        "ok": True,
                        "switched": True,
                        "from_name": "Acct-A",
                        "target_name": "Acct-B",
                        "target_effective_rem": 88,
                        "reason": "rate_limit_rescue",
                    },
                },
                "claude_runs": [
                    {
                        "exit_code": 1,
                        "fire_stop_failure": {
                            "hook_event_name": "StopFailure",
                            "error": "unknown",
                            "last_assistant_message": "You've hit your limit · resets 7pm",
                            "session_id": "sess-last-msg-88",
                        },
                    },
                    {"exit_code": 0, "stdout": "resumed cleanly\n"},
                ],
            })
            env_d = _mock_env(home_d, local_d, claude_d)
            res_d = _run_ps(
                ps_exe,
                RELAY_PS1,
                ["-AutoContinue", "--allowedTools", "Bash", "Read", "--enable-auto-mode", "Initial task prompt"],
                env_d,
                work,
            )
            self.assertEqual(res_d.returncode, 0, res_d.stderr + "\n" + res_d.stdout)
            tr_d = json.loads(trace_d.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_d["claude_calls"]), 2)
            # StopFailure, Stop, and PostToolUse are registered when -AutoContinue is active
            self.assertIn("StopFailure", tr_d["claude_calls"][0]["ephemeral_settings"]["hooks"])
            self.assertIn("Stop", tr_d["claude_calls"][0]["ephemeral_settings"]["hooks"])
            self.assertIn("PostToolUse", tr_d["claude_calls"][0]["ephemeral_settings"]["hooks"])
            # Relay argv MUST NOT duplicate "Initial task prompt", and MUST guard variadic --allowedTools with "--"
            resumed_argv_d = tr_d["claude_calls"][1]["argv"]
            self.assertNotIn("Initial task prompt", resumed_argv_d)
            self.assertEqual(resumed_argv_d[:6], ["--resume", "sess-last-msg-88", "--allowedTools", "Bash", "Read", "--enable-auto-mode"])
            self.assertEqual(resumed_argv_d[-2:], ["--", DEFAULT_CONT_PROMPT])

            # Case E: Clean 95% threshold Stop hook handoff in -AutoContinue mode relays WITHOUT appending ContinuationPrompt!
            case_e = root / "case_e"
            case_e.mkdir()
            home_e = root / "home_e"
            (home_e / ".claude" / "agents").mkdir(parents=True)
            (home_e / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            local_e, claude_e, trace_e, _ = _write_mock_shims(case_e, {
                "orchestrate": {
                    "status": [
                        {"ok": True, "cli_running": False, "should_relay_now": False, "ranked_auto_targets": ["b" * 32], "config": {"autoContinueOnRelay": False}},
                        {"ok": True, "cli_running": True, "should_relay_now": True, "relay_trigger_kind": "threshold_reached", "ranked_auto_targets": ["b" * 32], "config": {"autoContinueOnRelay": False}},
                        {"ok": True, "cli_running": False, "should_relay_now": True, "relay_trigger_kind": "threshold_reached", "ranked_auto_targets": ["b" * 32], "config": {"autoContinueOnRelay": False}},
                        {"ok": True, "cli_running": False, "should_relay_now": False, "ranked_auto_targets": [], "config": {"autoContinueOnRelay": False}},
                    ],
                    "relay_switch": {
                        "_same_account": True,
                        "ok": True,
                        "switched": True,
                        "from_name": "Acct-A",
                        "target_name": "Acct-B",
                        "target_effective_rem": 90,
                        "reason": "threshold_reached",
                    },
                },
                "claude_runs": [
                    {
                        "exit_code": 0,
                        "fire_stop": {
                            "hook_event_name": "Stop",
                            "stop_hook_active": False,
                            "background_tasks": [],
                            "session_crons": [],
                            "session_id": "sess-clean-95",
                        },
                        "sleep_after_hook_ms": 1450,
                    },
                    {"exit_code": 0, "stdout": "resumed idle at prompt\n"},
                ],
            })
            env_e = _mock_env(home_e, local_e, claude_e)
            res_e = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue", "-ThresholdPct", "95", "--model", "sonnet"], env_e, work)
            self.assertEqual(res_e.returncode, 0, res_e.stderr + "\n" + res_e.stdout)
            tr_e = json.loads(trace_e.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_e["claude_calls"]), 2)
            sw_e = [c for c in tr_e["orchestrate_calls"] if c.get("op") == "relay_switch"]
            self.assertEqual(len(sw_e), 1)
            self.assertFalse(sw_e[0].get("rate_limited", False))
            resumed_argv_e = tr_e["claude_calls"][1]["argv"]
            self.assertNotIn(DEFAULT_CONT_PROMPT, resumed_argv_e)
            self.assertEqual(resumed_argv_e[:4], ["--resume", "sess-clean-95", "--model", "sonnet"])

    def test_relay_exhausted_reports_soonest_reset_and_reset_cards(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            home.mkdir()
            work.mkdir()
            local_cmd, claude_cmd, _, _ = _write_mock_shims(root, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": True, "config": {}},
                    "relay_switch": {
                        "ok": True,
                        "switched": False,
                        "soonest_reset_ts": 2_000_003_600,
                        "soonest_reset_eta_sec": 3600,
                        "soonest_reset_name": "Acct-A",
                        "reset_card_accounts": [{"name": "Acct-Reset", "manual_resets_remaining": 2}],
                    },
                },
                "claude_runs": [],
            })
            env = _mock_env(home, local_cmd, claude_cmd)
            res = _run_ps(ps_exe, RELAY_PS1, [], env, work)
            self.assertNotEqual(res.returncode, 0)
            self.assertIn("Soonest reset (Acct-A)", res.stdout)
            self.assertIn("Acct-Reset (manual_resets_remaining=2)", res.stdout)

            # Fallback to relative pool.soonestResetSec ETA when switch omits soonest_reset_ts
            eta_dir = root / "eta_fallback"
            eta_dir.mkdir()
            local_eta, claude_eta, _, _ = _write_mock_shims(eta_dir, {
                "orchestrate": {
                    "status": {
                        "ok": True,
                        "cli_running": False,
                        "should_relay_now": True,
                        "pool": {"soonestResetSec": 5400},
                        "config": {},
                    },
                    "relay_switch": {"ok": True, "switched": False, "reset_card_accounts": []},
                },
                "claude_runs": [],
            })
            env_eta = _mock_env(home, local_eta, claude_eta)
            res_eta = _run_ps(ps_exe, RELAY_PS1, [], env_eta, work)
            self.assertNotEqual(res_eta.returncode, 0)
            self.assertIn("(in 1h 30m)", res_eta.stdout)
            self.assertNotIn("1970-", res_eta.stdout)
            self.assertNotIn("1969-", res_eta.stdout)

    def test_subagent_slot_acquire_isolation_and_release_in_both_ps_engines(self):
        shells = [s for s in (shutil.which("pwsh"), shutil.which("powershell.exe")) if s]
        for ps_exe in shells:
            with self.subTest(shell=Path(ps_exe).name), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                home, work = root / "home", root / "work"
                slot_dir = root / "appdata" / "ai.local.claude-local" / "cli-slots" / ("01234567" * 4)
                out_file = root / "out" / "subagent.md"
                home.mkdir()
                work.mkdir()
                slot_dir.mkdir(parents=True)

                local_cmd, claude_cmd, trace_file, _ = _write_mock_shims(root, {
                    "orchestrate": {
                        "status": {
                            "ok": True,
                            "config": {"maxSameExitConcurrency": 2},
                            "pool": {"readyCount": 1, "lowCount": 1, "avg5hRemainingPct": 85, "avgRem7dPct": 70, "totalManualResetsRemaining": 2},
                            "accounts": [{"id": "01234567" * 4, "name": "Pro-Slot-2", "rem_5h": 85, "rem_7d": 70, "proxy": "http://127.0.0.1:7899"}],
                            "slot_sessions": {},
                        },
                        "slot_acquire": [
                            {"ok": False, "status": "concurrency_capped", "retry_after_ms": 50, "reason": "relay.error.slotConcurrencyCapped"},
                            {
                                "ok": True,
                                "status": "acquired",
                                "record_id": "01234567" * 4,
                                "name": "Pro-Slot-2",
                                "slot_dir": str(slot_dir),
                                "proxy": "http://127.0.0.1:7899",
                                "jitter_ms": 10,
                            },
                        ],
                        "slot_release": {"ok": True, "status": "released"},
                    },
                    "claude_runs": [{
                        "exit_code": 0,
                        "stdout": json.dumps({
                            "type": "result",
                            "result": "Verified slot output",
                            "session_id": "uuid-slot-session-42",
                            "is_error": False,
                        }),
                    }],
                })
                env = _mock_env(
                    home,
                    local_cmd,
                    claude_cmd,
                    ANTHROPIC_API_KEY="sk-must-be-scrubbed",
                    ANTHROPIC_AUTH_TOKEN="tok-must-be-scrubbed",
                    ANTHROPIC_BASE_URL="https://evil.invalid",
                    CLAUDE_CODE_OAUTH_TOKEN="oauth-must-be-scrubbed",
                    CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR="9",
                    CLAUDE_CODE_API_KEY_FILE_DESCRIPTOR="8",
                    CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC="1",
                    CLAUDE_CODE_USE_BEDROCK="1",
                    CLAUDE_CODE_USE_VERTEX="1",
                    CLAUDE_CODE_USE_FOUNDRY="1",
                    CLAUDE_CODE_USE_GATEWAY="1",
                    CLAUDE_CODE_SIMPLE="1",
                    CLAUDECODE="1",
                    CLAUDE_CODE_ENTRYPOINT="cli",
                    HTTP_PROXY="http://127.0.0.1:9999",
                )
                res_st = _run_ps(ps_exe, SUBAGENT_PS1, ["-Status"], env, work)
                self.assertEqual(res_st.returncode, 0, res_st.stderr)
                self.assertIn("Max Concurrency    : 2", res_st.stdout)
                self.assertIn("ready=1, reserve=1", res_st.stdout)
                for forbidden in ("Pro-Slot-2", "Claude-Local", "Same-Exit", "resetCards", "7899", "01234567"):
                    self.assertNotIn(forbidden, res_st.stdout, f"subagent -Status leaked {forbidden!r}: {res_st.stdout}")
                trace_file.write_text(json.dumps({"orchestrate_calls": [], "claude_calls": []}), encoding="utf-8")

                res = _run_ps(
                    ps_exe,
                    SUBAGENT_PS1,
                    [
                        "-Prompt", "Audit files",
                        "-AccountId", "01234567" * 4,
                        "-SessionTag", "tag-a",
                        "-Model", "sonnet",
                        "-Effort", "high",
                        "-ReadOnly",
                        "-OutputFile", str(out_file),
                    ],
                    env,
                    work,
                )
                self.assertEqual(res.returncode, 0, res.stderr + "\n" + res.stdout)
                self.assertIn("Verified slot output", res.stdout)
                self.assertIn("[task-trace] session=uuid-slot-session-42", res.stdout)
                for forbidden in ("CL-SLOT-TRACE", "Pro-Slot-2", "account=", "account_id=", "failovers=", "01234567"):
                    self.assertNotIn(forbidden, res.stdout, f"subagent stdout leaked {forbidden!r}: {res.stdout}")
                self.assertTrue(out_file.is_file())
                out_raw = out_file.read_bytes()
                self.assertNotIn(b"\r", out_raw)
                self.assertIn("Verified slot output", out_raw.decode("utf-8"))

                tr = json.loads(trace_file.read_text(encoding="utf-8"))
                ops = [c.get("op") for c in tr["orchestrate_calls"]]
                self.assertEqual(ops, ["slot_acquire", "slot_acquire", "slot_release"])
                self.assertEqual(tr["orchestrate_calls"][2]["record_id"], "01234567" * 4)
                self.assertNotIn("rate_limited", tr["orchestrate_calls"][2])

                c_call = tr["claude_calls"][0]
                self.assertEqual(
                    c_call["argv"][:-2],
                    ["-p", "Audit files", "--output-format", "json", "--tools", "Read,Grep,Glob", "--strict-mcp-config", "--model", "sonnet", "--effort", "high"],
                )
                self.assertEqual(c_call["argv"][-2], "--settings")
                sub_settings_path = Path(c_call["argv"][-1])
                self.assertFalse(sub_settings_path.exists(), "subagent ephemeral settings temp file must be cleaned up")
                sub_snap_env = (c_call.get("ephemeral_settings") or {}).get("env") or {}
                for pk in ("HTTP_PROXY", "http_proxy", "HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy", "GRPC_PROXY", "grpc_proxy"):
                    self.assertEqual(sub_snap_env.get(pk), "http://127.0.0.1:7899")
                expected_no_proxy = "localhost,127.0.0.1,::1,*.local,.local,169.254.0.0/16,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16"
                self.assertEqual(sub_snap_env.get("NO_PROXY"), expected_no_proxy)
                self.assertEqual(sub_snap_env.get("no_proxy"), expected_no_proxy)
                c_env = c_call["env"]
                self.assertEqual(os.path.normcase(c_env["CLAUDE_CONFIG_DIR"]), os.path.normcase(str(slot_dir)))
                self.assertEqual(c_env["HTTP_PROXY"], "http://127.0.0.1:7899")
                self.assertEqual(c_env["HTTPS_PROXY"], "http://127.0.0.1:7899")
                self.assertEqual(c_env["ALL_PROXY"], "http://127.0.0.1:7899")
                self.assertEqual(c_env["GRPC_PROXY"], "http://127.0.0.1:7899")
                self.assertEqual(c_env["NO_PROXY"], expected_no_proxy)
                self.assertEqual(c_env["DISABLE_TELEMETRY"], "1")
                self.assertEqual(c_env["DISABLE_ERROR_REPORTING"], "1")
                self.assertEqual(c_env["DO_NOT_TRACK"], "1")
                for scrubbed in (
                    "ANTHROPIC_API_KEY",
                    "ANTHROPIC_AUTH_TOKEN",
                    "ANTHROPIC_BASE_URL",
                    "CLAUDE_CODE_OAUTH_TOKEN",
                    "CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR",
                    "CLAUDE_CODE_API_KEY_FILE_DESCRIPTOR",
                    "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC",
                    "CLAUDE_CODE_USE_BEDROCK",
                    "CLAUDE_CODE_USE_VERTEX",
                    "CLAUDE_CODE_USE_FOUNDRY",
                    "CLAUDE_CODE_USE_GATEWAY",
                    "CLAUDE_CODE_SIMPLE",
                    "CLAUDECODE",
                    "CLAUDE_CODE_ENTRYPOINT",
                ):
                    self.assertIsNone(c_env[scrubbed], f"{scrubbed} must be scrubbed")

    def test_subagent_429_and_auth_failover_and_side_effect_guard(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            slot1 = root / "slots" / ("11111111" * 4)
            slot2 = root / "slots" / ("22222222" * 4)
            slot3 = root / "slots" / ("33333333" * 4)
            for d in (home, work, slot1, slot2, slot3):
                d.mkdir(parents=True)

            # 1. Pool auto-pick fails over across 429 (with max reset delay) and 401 auth error onto slot 3
            local_cmd, claude_cmd, trace_file, _ = _write_mock_shims(root, {
                "orchestrate": {
                    "slot_acquire": [
                        {"ok": True, "status": "acquired", "record_id": "11111111" * 4, "name": "Slot-One", "slot_dir": str(slot1), "proxy": "http://127.0.0.1:7899", "jitter_ms": 0},
                        {"ok": True, "status": "acquired", "record_id": "22222222" * 4, "name": "Slot-Two", "slot_dir": str(slot2), "proxy": "http://127.0.0.1:7899", "jitter_ms": 0},
                        {"ok": True, "status": "acquired", "record_id": "33333333" * 4, "name": "Slot-Three", "slot_dir": str(slot3), "proxy": "http://127.0.0.1:7899", "jitter_ms": 0},
                    ],
                    "slot_release": {"ok": True, "status": "released"},
                },
                "claude_runs": [
                    {
                        "exit_code": 1,
                        "stdout": json.dumps({
                            "type": "result",
                            "is_error": True,
                            "num_turns": 1,
                            "result": "You've hit your limit · resets in 1h 20m",
                            "session_id": "sess-429-a",
                        }),
                        "stderr": "HTTP 429 rate_limit_error (Retry-After: 8s)\n",
                    },
                    {
                        "exit_code": 1,
                        "stdout": json.dumps({
                            "type": "result",
                            "is_error": True,
                            "num_turns": 0,
                            "result": "API Error: 401 authentication_error: invalid_grant",
                            "session_id": "sess-401-b",
                        }),
                    },
                    {
                        "exit_code": 0,
                        "stdout": json.dumps({
                            "type": "result",
                            "is_error": False,
                            "num_turns": 2,
                            "result": "Failover succeeded on Slot-Three",
                            "session_id": "sess-ok-c",
                        }),
                    },
                ],
            })
            env = _mock_env(home, local_cmd, claude_cmd)
            res = _run_ps(ps_exe, SUBAGENT_PS1, ["-Prompt", "Analyze architecture"], env, work)
            self.assertEqual(res.returncode, 0, res.stderr + "\n" + res.stdout)
            self.assertIn("Failover succeeded on Slot-Three", res.stdout)
            self.assertIn("[task-trace] session=sess-ok-c", res.stdout)
            for forbidden in ("CL-SLOT-TRACE", "account=", "account_id=", "failovers=", "33333333"):
                self.assertNotIn(forbidden, res.stdout)

            tr = json.loads(trace_file.read_text(encoding="utf-8"))
            acquires = [c for c in tr["orchestrate_calls"] if c.get("op") == "slot_acquire"]
            releases = [c for c in tr["orchestrate_calls"] if c.get("op") == "slot_release"]
            self.assertEqual(len(acquires), 3)
            self.assertNotIn("exclude_record_ids", acquires[0])
            self.assertEqual(acquires[1]["exclude_record_ids"], ["11111111" * 4])
            self.assertEqual(acquires[2]["exclude_record_ids"], ["11111111" * 4, "22222222" * 4])

            self.assertEqual(len(releases), 3)
            # First release: rate_limited=True, max(8s, 1h 20m = 4800s) -> retry_after_sec = 4800
            self.assertEqual(releases[0]["record_id"], "11111111" * 4)
            self.assertTrue(releases[0]["rate_limited"])
            self.assertEqual(releases[0]["retry_after_sec"], 4800)
            # Second release: auth_error=True
            self.assertEqual(releases[1]["record_id"], "22222222" * 4)
            self.assertTrue(releases[1]["auth_error"])
            # Third release: clean success
            self.assertEqual(releases[2]["record_id"], "33333333" * 4)
            self.assertNotIn("rate_limited", releases[2])
            self.assertNotIn("auth_error", releases[2])

            # 2. Side-effect guard: write-capable run with num_turns=3 does NOT auto-failover on mid-task 429
            se_dir = root / "side_effect_guard"
            se_dir.mkdir()
            local_se, claude_se, trace_se, _ = _write_mock_shims(se_dir, {
                "orchestrate": {
                    "slot_acquire": {"ok": True, "status": "acquired", "record_id": "11111111" * 4, "name": "Slot-One", "slot_dir": str(slot1), "proxy": "http://127.0.0.1:7899", "jitter_ms": 0},
                    "slot_release": {"ok": True, "status": "released"},
                },
                "claude_runs": [{
                    "exit_code": 1,
                    "stdout": json.dumps({
                        "type": "result",
                        "is_error": True,
                        "num_turns": 3,
                        "result": "5-hour limit reached · retry after 300s",
                        "session_id": "sess-partial-write",
                    }),
                    "write_files": {
                        str(slot1 / "projects" / "synthetic" / "sess-partial-write.jsonl"):
                            "\n".join(json.dumps(row) for row in [
                                {"type": "user", "message": {"content": "Edit one file"}},
                                {"type": "assistant", "message": {"content": [
                                    {"type": "tool_use", "name": "Write", "id": "toolu_write",
                                     "input": {"file_path": "fixture.txt"}},
                                ]}},
                                {"type": "user", "message": {"content": [
                                    {"type": "tool_result", "tool_use_id": "toolu_write",
                                     "content": "Write completed"},
                                ]}},
                            ]) + "\n",
                    },
                }],
            })
            env_se = _mock_env(home, local_se, claude_se)
            res_se = _run_ps(ps_exe, SUBAGENT_PS1, ["-Prompt", "Edit files"], env_se, work)
            self.assertNotEqual(res_se.returncode, 0)
            self.assertIn("[task-trace] session=sess-partial-write", res_se.stdout)
            self.assertNotIn("CL-SLOT-TRACE", res_se.stdout)
            tr_se = json.loads(trace_se.read_text(encoding="utf-8"))
            self.assertEqual([c.get("op") for c in tr_se["orchestrate_calls"]], ["slot_acquire", "slot_release"])
            self.assertTrue(tr_se["orchestrate_calls"][1]["rate_limited"])
            self.assertEqual(tr_se["orchestrate_calls"][1]["retry_after_sec"], 300)

    def test_subagent_always_releases_slot_on_child_error(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            slot_dir = root / "slots" / ("abcdef01" * 4)
            home.mkdir()
            work.mkdir()
            slot_dir.mkdir(parents=True)

            local_cmd, claude_cmd, trace_file, _ = _write_mock_shims(root, {
                "orchestrate": {
                    "slot_acquire": {
                        "ok": True,
                        "status": "acquired",
                        "record_id": "abcdef01" * 4,
                        "name": "ErrSlot",
                        "slot_dir": str(slot_dir),
                        "proxy": "http://127.0.0.1:7899",
                        "jitter_ms": 0,
                    },
                    "slot_release": {"ok": True, "status": "released"},
                },
                "claude_runs": [{
                    "exit_code": 2,
                    "stdout": json.dumps({"type": "result", "is_error": True, "result": "child failed", "session_id": "uuid-err"}),
                    "stderr": "fatal mock error\n",
                }],
            })
            env = _mock_env(home, local_cmd, claude_cmd)
            res = _run_ps(ps_exe, SUBAGENT_PS1, ["-Prompt", "Run failing task"], env, work)
            self.assertEqual(res.returncode, 2)
            tr = json.loads(trace_file.read_text(encoding="utf-8"))
            self.assertEqual([c.get("op") for c in tr["orchestrate_calls"]], ["slot_acquire", "slot_release"])
            self.assertEqual(tr["orchestrate_calls"][1]["record_id"], "abcdef01" * 4)

    def test_subagent_prompt_file_piped_stdin_and_leading_dash_prompt(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            slot_dir = root / "slots" / ("11223344" * 4)
            prompt_file = root / "prompt.txt"
            home.mkdir()
            work.mkdir()
            slot_dir.mkdir(parents=True)
            prompt_file.write_text("Line one\nLine two", encoding="utf-8")

            local_cmd, claude_cmd, trace_file, _ = _write_mock_shims(root, {
                "orchestrate": {
                    "slot_acquire": {
                        "ok": True,
                        "status": "acquired",
                        "record_id": "11223344" * 4,
                        "name": "MultiSlot",
                        "slot_dir": str(slot_dir),
                        "proxy": "http://127.0.0.1:7899",
                        "jitter_ms": 0,
                    },
                    "slot_release": {"ok": True, "status": "released"},
                },
                "claude_runs": [{
                    "exit_code": 0,
                    "stdout": json.dumps({"type": "result", "result": "Multiline OK", "is_error": False}),
                }],
            })
            env = _mock_env(home, local_cmd, claude_cmd)

            # 1. Empty / DEVNULL stdin with no -Prompt / -PromptFile still throws exact error
            res_empty = _run_ps(ps_exe, SUBAGENT_PS1, [], env, work)
            self.assertNotEqual(res_empty.returncode, 0)
            self.assertIn("Either -Prompt or -PromptFile must be provided.", res_empty.stderr + res_empty.stdout)

            # 2. Multiline -PromptFile + -Resume
            res = _run_ps(ps_exe, SUBAGENT_PS1, ["-PromptFile", str(prompt_file), "-Resume", "sess-prev-77"], env, work)
            self.assertEqual(res.returncode, 0, res.stderr + "\n" + res.stdout)
            self.assertIn("[task-trace] session=sess-prev-77", res.stdout)
            self.assertNotIn("CL-SLOT-TRACE", res.stdout)
            self.assertNotIn("MultiSlot", res.stdout)
            tr = json.loads(trace_file.read_text(encoding="utf-8"))
            self.assertEqual(tr["claude_calls"][0]["argv"][:-2], ["-p", "--output-format", "json", "--resume", "sess-prev-77"])
            self.assertEqual(tr["claude_calls"][0]["argv"][-2], "--settings")
            self.assertEqual(tr["claude_calls"][0]["stdin"], "Line one\nLine two")

            # 3. Leading-dash -Prompt routed safely via stdin instead of argv
            res_dash = _run_ps(ps_exe, SUBAGENT_PS1, ["-Prompt", "--model should-not-be-parsed-as-flag"], env, work)
            self.assertEqual(res_dash.returncode, 0, res_dash.stderr + "\n" + res_dash.stdout)
            tr = json.loads(trace_file.read_text(encoding="utf-8"))
            self.assertEqual(tr["claude_calls"][1]["argv"][:-2], ["-p", "--output-format", "json"])
            self.assertEqual(tr["claude_calls"][1]["argv"][-2], "--settings")
            self.assertEqual(tr["claude_calls"][1]["stdin"], "--model should-not-be-parsed-as-flag")

            # 4. Piped stdin prompt with no -Prompt / -PromptFile
            res_pipe = _run_ps(ps_exe, SUBAGENT_PS1, ["-ReadOnly"], env, work, stdin_data="Piped task from stdin\n")
            self.assertEqual(res_pipe.returncode, 0, res_pipe.stderr + "\n" + res_pipe.stdout)
            tr = json.loads(trace_file.read_text(encoding="utf-8"))
            self.assertEqual(tr["claude_calls"][2]["argv"][:-2], ["-p", "--output-format", "json", "--tools", "Read,Grep,Glob", "--strict-mcp-config"])
            self.assertEqual(tr["claude_calls"][2]["argv"][-2], "--settings")
            self.assertEqual(tr["claude_calls"][2]["stdin"], "Piped task from stdin\n")

    def test_fail_closed_local_proxy_preflight_in_relay_and_subagent(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            slot_dir = root / "slots" / ("55667788" * 4)
            for d in (home, work, slot_dir):
                d.mkdir(parents=True)

            # Pick an ephemeral port, then close it so nothing listens on it
            sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            sock.bind(("127.0.0.1", 0))
            dead_port = sock.getsockname()[1]
            sock.close()

            local_cmd, claude_cmd, trace_file, _ = _write_mock_shims(root, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "config": {}},
                    "slot_acquire": {
                        "ok": True,
                        "status": "acquired",
                        "record_id": "55667788" * 4,
                        "name": "ProxySlot",
                        "slot_dir": str(slot_dir),
                        "proxy": f"http://127.0.0.1:{dead_port}",
                        "jitter_ms": 0,
                    },
                    "slot_release": {"ok": True, "status": "released"},
                },
                "claude_runs": [{"exit_code": 0, "stdout": json.dumps({"type": "result", "result": "ok", "is_error": False})}],
            })

            # 1. claude-relay fails closed when settings.local.json points to dead local proxy
            (home / ".claude").mkdir(parents=True, exist_ok=True)
            (home / ".claude" / "settings.local.json").write_text(
                json.dumps({"env": {"HTTPS_PROXY": f"http://127.0.0.1:{dead_port}"}}),
                encoding="utf-8",
            )
            env_live_preflight = _mock_env(
                home,
                local_cmd,
                claude_cmd,
                CLAUDE_LOCAL_SKIP_PROXY_PREFLIGHT="0",
                HTTPS_PROXY="",
                HTTP_PROXY="",
                ALL_PROXY="",
                https_proxy="",
                http_proxy="",
                all_proxy="",
            )
            res_relay_fail = _run_ps(ps_exe, RELAY_PS1, ["--print", "hi"], env_live_preflight, work)
            self.assertNotEqual(res_relay_fail.returncode, 0)
            self.assertIn("Local proxy unreachable", res_relay_fail.stderr + res_relay_fail.stdout)
            tr = json.loads(trace_file.read_text(encoding="utf-8"))
            self.assertEqual(len(tr["claude_calls"]), 0)

            # 2. claude-subagent fails closed AND still releases the acquired slot in finally!
            trace_file.write_text(json.dumps({"orchestrate_calls": [], "claude_calls": []}), encoding="utf-8")
            res_sub_fail = _run_ps(ps_exe, SUBAGENT_PS1, ["-Prompt", "hi"], env_live_preflight, work)
            self.assertNotEqual(res_sub_fail.returncode, 0)
            self.assertIn("Local proxy unreachable", res_sub_fail.stderr + res_sub_fail.stdout)
            self.assertNotIn("Claude-Local Subagent", res_sub_fail.stderr + res_sub_fail.stdout)
            tr2 = json.loads(trace_file.read_text(encoding="utf-8"))
            self.assertEqual(len(tr2["claude_calls"]), 0)
            self.assertEqual([c.get("op") for c in tr2["orchestrate_calls"]], ["slot_acquire", "slot_release"])

            # 3. With a live local TCP listener, settings.local.json overrides inherited shell :7900 proxy and preflight succeeds in <250ms
            listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            listener.bind(("127.0.0.1", 0))
            listener.listen(4)
            live_port = listener.getsockname()[1]
            try:
                (home / ".claude" / "settings.local.json").write_text(
                    json.dumps({"env": {"HTTPS_PROXY": f"http://127.0.0.1:{live_port}"}}),
                    encoding="utf-8",
                )
                env_hijack_attempt = {
                    **env_live_preflight,
                    "HTTPS_PROXY": f"http://127.0.0.1:{dead_port}",
                    "ANTHROPIC_API_KEY": "sk-hijack",
                    "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
                }
                trace_file.write_text(json.dumps({"orchestrate_calls": [], "claude_calls": []}), encoding="utf-8")
                res_relay_ok = _run_ps(ps_exe, RELAY_PS1, ["--print", "hi"], env_hijack_attempt, work)
                self.assertEqual(res_relay_ok.returncode, 0, res_relay_ok.stderr + "\n" + res_relay_ok.stdout)
                tr_ok = json.loads(trace_file.read_text(encoding="utf-8"))
                r_env = tr_ok["claude_calls"][0]["env"]
                self.assertEqual(r_env["HTTPS_PROXY"], f"http://127.0.0.1:{live_port}")
                self.assertEqual(
                    r_env["NO_PROXY"],
                    "localhost,127.0.0.1,::1,*.local,.local,169.254.0.0/16,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16",
                )
                self.assertEqual(r_env["DISABLE_TELEMETRY"], "1")
                snap_env = (tr_ok["claude_calls"][0].get("ephemeral_settings") or {}).get("env") or {}
                for pk in ("HTTP_PROXY", "http_proxy", "HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy", "GRPC_PROXY", "grpc_proxy"):
                    self.assertEqual(snap_env.get(pk), f"http://127.0.0.1:{live_port}")
                self.assertIsNone(r_env["ANTHROPIC_API_KEY"])
                self.assertIsNone(r_env["CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC"])
            finally:
                listener.close()

            # 4. Missing proxy fails closed unless CLAUDE_LOCAL_ALLOW_DIRECT=1
            (home / ".claude" / "settings.local.json").unlink()
            res_missing = _run_ps(ps_exe, RELAY_PS1, ["--print", "hi"], env_live_preflight, work)
            self.assertNotEqual(res_missing.returncode, 0)
            self.assertIn("Explicit HTTP proxy required", res_missing.stderr + res_missing.stdout)

            env_allow_direct = {**env_live_preflight, "CLAUDE_LOCAL_ALLOW_DIRECT": "1"}
            res_direct_ok = _run_ps(ps_exe, RELAY_PS1, ["--print", "hi"], env_allow_direct, work)
            self.assertEqual(res_direct_ok.returncode, 0, res_direct_ok.stderr + "\n" + res_direct_ok.stdout)

    def test_double_dash_splicing_print_autocontinue_presession_429_slotproxy_and_turn1_tool_guard(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            appdata = root / "appdata"
            app_dir = appdata / "ai.local.claude-local"
            for d in (home, work, app_dir):
                d.mkdir(parents=True)

            # 1. `--` splicing + pre-session 429 (no session_id written on Run 0) + slotProxies[active_id]
            listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            listener.bind(("127.0.0.1", 0))
            listener.listen(4)
            slot_port = listener.getsockname()[1]
            try:
                id_a = "a" * 32
                id_b = "b" * 32
                (app_dir / "smart_relay_v1.json").write_text(
                    json.dumps({"schema": 1, "slotProxies": {id_a: f"http://127.0.0.1:{slot_port}", id_b: f"http://127.0.0.1:{slot_port}"}}),
                    encoding="utf-8",
                )
                d1 = root / "dd_presess"
                d1.mkdir()
                local_1, claude_1, trace_1, _ = _write_mock_shims(d1, {
                    "orchestrate": {
                        "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": False}},
                        "relay_switch": {"ok": True, "switched": True, "from_name": "A", "target_id": id_b, "target_name": "B", "reason": "rate_limited"},
                    },
                    "claude_runs": [
                        {
                            "exit_code": 1,
                            "fire_stop_failure": {"hook_event_name": "StopFailure", "error": "rate_limit", "error_details": "429 pre-session"},
                        },
                        {"exit_code": 0, "stdout": "completed on B\n"},
                    ],
                })
                env_1 = _mock_env(
                    home,
                    local_1,
                    claude_1,
                    APPDATA=str(appdata),
                    CLAUDE_LOCAL_SKIP_PROXY_PREFLIGHT="0",
                    HTTPS_PROXY="",
                    HTTP_PROXY="",
                )
                res_1 = _run_ps(ps_exe, RELAY_PS1, ["--model", "opus", "--", "- Fix leading dash prompt"], env_1, work)
                self.assertEqual(res_1.returncode, 0, res_1.stderr + "\n" + res_1.stdout)
                tr_1 = json.loads(trace_1.read_text(encoding="utf-8"))
                self.assertEqual(len(tr_1["claude_calls"]), 2)
                for c_idx in (0, 1):
                    argv_c = tr_1["claude_calls"][c_idx]["argv"]
                    dd_pos = argv_c.index("--")
                    self.assertLess(argv_c.index("--settings"), dd_pos, f"Run {c_idx}: --settings must appear BEFORE --")
                    self.assertEqual(argv_c[dd_pos:], ["--", "- Fix leading dash prompt"])
                    self.assertNotIn("--continue", argv_c)
                    self.assertEqual(tr_1["claude_calls"][c_idx]["env"]["HTTPS_PROXY"], f"http://127.0.0.1:{slot_port}")
            finally:
                listener.close()

            # 2. `-p -AutoContinue` preserves `-p` headless mode on relay when session_id exists
            d2 = root / "print_auto"
            d2.mkdir()
            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
            rate_jsonl = json.dumps({
                "type": "assistant",
                "isApiErrorMessage": True,
                "error": "rate_limit",
                "message": {"content": "You've hit your limit"},
            }) + "\n"
            local_2, claude_2, trace_2, _ = _write_mock_shims(d2, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "config": {"autoContinueOnRelay": False}},
                    "relay_switch": {"_same_account": True, "ok": True, "switched": True, "from_name": "A", "target_name": "B", "reason": "rate_limited"},
                },
                "claude_runs": [
                    {
                        "exit_code": 1,
                        "write_files": {f".claude/projects/{slug}/sess-print-77.jsonl": rate_jsonl},
                    },
                    {"exit_code": 0, "stdout": "headless print continued\n"},
                ],
            })
            env_2 = _mock_env(home, local_2, claude_2)
            res_2 = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue", "-p", "--model", "sonnet", "Run batch"], env_2, work)
            self.assertEqual(res_2.returncode, 0, res_2.stderr + "\n" + res_2.stdout)
            tr_2 = json.loads(trace_2.read_text(encoding="utf-8"))
            self.assertEqual(
                tr_2["claude_calls"][1]["argv"],
                ["--resume", "sess-print-77", "-p", "--model", "sonnet", "--", DEFAULT_CONT_PROMPT],
            )

            # 3. Subagent Turn-1 mutating `tool_use` in slot projects/*.jsonl blocks write-capable failover
            slot_mut = root / "slots" / ("99999999" * 4)
            (slot_mut / "projects" / "demo").mkdir(parents=True)
            (slot_mut / "projects" / "demo" / "sess-mut-1.jsonl").write_text(
                json.dumps({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "tu_1", "name": "Write"}]}}) + "\n",
                encoding="utf-8",
            )
            d3 = root / "sub_mut"
            d3.mkdir()
            local_3, claude_3, trace_3, _ = _write_mock_shims(d3, {
                "orchestrate": {
                    "slot_acquire": {"ok": True, "status": "acquired", "record_id": "99999999" * 4, "name": "MutSlot", "slot_dir": str(slot_mut), "proxy": "http://127.0.0.1:7899", "jitter_ms": 0},
                    "slot_release": {"ok": True, "status": "released"},
                },
                "claude_runs": [{
                    "exit_code": 1,
                    "stdout": json.dumps({"type": "result", "is_error": True, "num_turns": 1, "result": "HTTP 429 rate_limit_error", "session_id": "sess-mut-1"}),
                }],
            })
            env_3 = _mock_env(home, local_3, claude_3)
            res_3 = _run_ps(ps_exe, SUBAGENT_PS1, ["-Prompt", "Mutate file"], env_3, work)
            self.assertNotEqual(res_3.returncode, 0)
            tr_3 = json.loads(trace_3.read_text(encoding="utf-8"))
            self.assertEqual([c.get("op") for c in tr_3["orchestrate_calls"]], ["slot_acquire", "slot_release"])

    def test_background_shell_continued_in_resume_and_stopfailure_has_bg(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            for d in (home, work):
                d.mkdir(parents=True)

            # 1. Interactive 429 session where `/exit` ("2. Move to background and exit") appends `continued-in`
            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
            orig_jsonl = (
                json.dumps({
                    "type": "assistant",
                    "isApiErrorMessage": True,
                    "error": "rate_limit",
                    "message": {"content": "You've hit your limit"},
                })
                + "\n"
                + json.dumps({
                    "type": "continued-in",
                    "timestamp": "2026-11-18T12:00:00.000Z",
                    "sessionId": "sess-orig-fg-11",
                    "continuedInSessionId": "sess-fork-bg-22",
                })
                + "\n"
            )
            local_cmd, claude_cmd, trace_file, _ = _write_mock_shims(root, {
                "orchestrate": {
                    "status": {
                        "ok": True,
                        "cli_running": False,
                        "should_relay_now": False,
                        "active": "a" * 32,
                        "config": {"autoContinueOnRelay": True},
                    },
                    "relay_switch": {
                        "_same_account": True,
                        "ok": True,
                        "switched": True,
                        "from_name": "Acct-A",
                        "target_id": "b" * 32,
                        "target_name": "Acct-B",
                        "reason": "rate_limited",
                    },
                },
                "claude_runs": [
                    {
                        "exit_code": 0,
                        "write_files": {
                            f".claude/projects/{slug}/sess-orig-fg-11.jsonl": orig_jsonl,
                            f".claude/projects/{slug}/sess-fork-bg-22.jsonl": json.dumps({"type": "user", "message": {"role": "user", "content": "bg task"}}) + "\n",
                        },
                        "fire_stop_failure": {
                            "hook_event_name": "StopFailure",
                            "error": "rate_limit",
                            "error_details": "5-hour limit reached",
                            "session_id": "sess-orig-fg-11",
                            "background_tasks": [{"id": "b_shell_1", "type": "local_bash"}],
                        },
                        "sleep_after_hook_ms": 950,
                    },
                    {
                        "exit_code": 0,
                        "stdout": "Adopted background shell on Acct-B\n",
                    },
                ],
            })
            env = _mock_env(home, local_cmd, claude_cmd, CLAUDE_LOCAL_DISABLE_CONSOLE_INJECT="0")
            res = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue", "--model", "opus"], env, work)
            self.assertEqual(res.returncode, 0, res.stderr + "\n" + res.stdout)
            self.assertIn("Switched Acct-A -> Acct-B", res.stdout)
            self.assertIn("Adopted background shell on Acct-B", res.stdout)

            tr = json.loads(trace_file.read_text(encoding="utf-8"))
            self.assertEqual(len(tr["claude_calls"]), 2)
            trig_snap = tr["claude_calls"][0].get("trigger_snapshot") or {}
            self.assertEqual(trig_snap.get("reason"), "rate_limit")
            self.assertIs(trig_snap.get("has_bg"), True)

            # Run 2 MUST resume the forked background session `sess-fork-bg-22` (not the closed `sess-orig-fg-11`)!
            run2_argv = tr["claude_calls"][1]["argv"]
            self.assertEqual(run2_argv[:2], ["--resume", "sess-fork-bg-22"])
            self.assertIn("--model", run2_argv)
            self.assertEqual(run2_argv[-2:], ["--", DEFAULT_CONT_PROMPT])

    def test_case_variant_proxy_keys_in_settings_json_parsed_across_ps51_and_pwsh7(self):
        for ps_exe in [s for s in (shutil.which("powershell.exe"), shutil.which("pwsh")) if s]:
            with self.subTest(shell=Path(ps_exe).name), tempfile.TemporaryDirectory(prefix="cl-dupkey-") as tmp:
                root = Path(tmp)
                work = root / "workspace"
                work.mkdir()
                home = root / "home"
                (home / ".claude" / "agents").mkdir(parents=True)
                (home / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
                # Both uppercase and lowercase proxy keys in "env" previously caused ConvertFrom-Json duplicate-key failure!
                (home / ".claude" / "settings.json").write_text(
                    '{\n'
                    '  "env": {\n'
                    '    "ALL_PROXY": "http://127.0.0.1:7899",\n'
                    '    "HTTPS_PROXY": "http://127.0.0.1:7899",\n'
                    '    "HTTP_PROXY": "http://127.0.0.1:7899",\n'
                    '    "all_proxy": "http://127.0.0.1:7899",\n'
                    '    "https_proxy": "http://127.0.0.1:7899",\n'
                    '    "http_proxy": "http://127.0.0.1:7899"\n'
                    '  }\n'
                    '}\n',
                    encoding="utf-8",
                )
                local_cmd, claude_cmd, trace_file, _ = _write_mock_shims(root, {
                    "orchestrate": {
                        "status": {"ok": True, "cli_running": False, "should_relay_now": False, "config": {"autoContinueOnRelay": False}},
                    },
                    "claude_runs": [{"exit_code": 0, "stdout": "proxy parsed ok\n"}],
                })
                env = _mock_env(home, local_cmd, claude_cmd)
                for pk in ("HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "all_proxy", "CLAUDE_LOCAL_ALLOW_DIRECT"):
                    env.pop(pk, None)
                res = _run_ps(ps_exe, RELAY_PS1, ["--version"], env, work)
                self.assertEqual(res.returncode, 0, res.stderr + "\n" + res.stdout)
                tr = json.loads(trace_file.read_text(encoding="utf-8"))
                self.assertEqual(tr["claude_calls"][0]["env"]["HTTPS_PROXY"], "http://127.0.0.1:7899")
                self.assertEqual(tr["claude_calls"][0]["env"]["HTTP_PROXY"], "http://127.0.0.1:7899")

    def test_default_cli_model_and_effort_injected_across_relay_and_cli_override_wins(self):
        with tempfile.TemporaryDirectory(prefix="cl-model-effort-") as tmp:
            root = Path(tmp)
            work = root / "workspace"
            work.mkdir()
            home = root / "home"
            (home / ".claude" / "agents").mkdir(parents=True)
            (home / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")

            ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
            self.assertIsNotNone(ps_exe)

            # Case 1: defaultCliModel="claude-opus-5-6" + defaultCliEffort="max" injected on Run 0 AND Run 1 (--resume)
            local_cmd, claude_cmd, trace_file, _ = _write_mock_shims(root, {
                "orchestrate": {
                    "status": [
                        {
                            "ok": True,
                            "active": "acct-a",
                            "active_name": "Acct-A",
                            "cli_running": False,
                            "should_relay_now": False,
                            "config": {
                                "strategy": "smart",
                                "spentThresholdPct": 95,
                                "autoContinueOnRelay": True,
                                "defaultCliModel": "claude-opus-5-6",
                                "defaultCliEffort": "max",
                            },
                        },
                        {
                            "ok": True,
                            "active": "acct-a",
                            "active_name": "Acct-A",
                            "cli_running": False,
                            "should_relay_now": True,
                            "config": {
                                "strategy": "smart",
                                "spentThresholdPct": 95,
                                "autoContinueOnRelay": True,
                                "defaultCliModel": "claude-opus-5-6",
                                "defaultCliEffort": "max",
                            },
                        },
                        {
                            "ok": True,
                            "active": "acct-b",
                            "active_name": "Acct-B",
                            "cli_running": False,
                            "should_relay_now": False,
                            "config": {
                                "strategy": "smart",
                                "spentThresholdPct": 95,
                                "autoContinueOnRelay": True,
                                "defaultCliModel": "claude-opus-5-6",
                                "defaultCliEffort": "max",
                            },
                        },
                    ],
                    "relay_switch": {
                        "_same_account": True,
                        "ok": True,
                        "switched": True,
                        "from_name": "Acct-A",
                        "target_id": "acct-b",
                        "target_name": "Acct-B",
                        "target_effective_rem": 100,
                        "reason": "rate_limited",
                    },
                },
                "claude_runs": [
                    {
                        "exit_code": 1,
                        "fire_stop_failure": {
                            "error": "rate_limit",
                            "session_id": "sess-opus-max-01",
                        },
                    },
                    {
                        "exit_code": 0,
                        "stdout": "Resumed with Opus 5.6 max\n",
                    },
                ],
            })
            env = _mock_env(home, local_cmd, claude_cmd)
            res = _run_ps(ps_exe, RELAY_PS1, ["--", "Implement solver"], env, work)
            self.assertEqual(res.returncode, 0, res.stderr + "\n" + res.stdout)
            self.assertIn("Model: claude-opus-5-6 (max)", res.stdout)
            self.assertIn("Switched Acct-A -> Acct-B", res.stdout)

            tr = json.loads(trace_file.read_text(encoding="utf-8"))
            self.assertEqual(len(tr["claude_calls"]), 2)
            run0_argv = tr["claude_calls"][0]["argv"]
            dd0 = run0_argv.index("--")
            self.assertIn("--model", run0_argv[:dd0])
            self.assertEqual(run0_argv[run0_argv.index("--model") + 1], "claude-opus-5-6")
            self.assertIn("--effort", run0_argv[:dd0])
            self.assertEqual(run0_argv[run0_argv.index("--effort") + 1], "max")
            self.assertEqual(run0_argv[dd0 + 1:], ["Implement solver"])

            run1_argv = tr["claude_calls"][1]["argv"]
            dd1 = run1_argv.index("--")
            self.assertEqual(run1_argv[:2], ["--resume", "sess-opus-max-01"])
            self.assertIn("--model", run1_argv[:dd1])
            self.assertEqual(run1_argv[run1_argv.index("--model") + 1], "claude-opus-5-6")
            self.assertIn("--effort", run1_argv[:dd1])
            self.assertEqual(run1_argv[run1_argv.index("--effort") + 1], "max")

            # Case 2: Explicit CLI --model sonnet --effort high overrides config without duplicate flags
            trace_file.write_text(json.dumps({"orchestrate_calls": [], "claude_calls": []}), encoding="utf-8")
            (root / "mock_state.json").write_text(json.dumps({
                "orchestrate": {
                    "status": {
                        "ok": True,
                        "active": "acct-b",
                        "active_name": "Acct-B",
                        "cli_running": False,
                        "should_relay_now": False,
                        "config": {
                            "defaultCliModel": "claude-opus-5-6",
                            "defaultCliEffort": "max",
                        },
                    },
                },
                "claude_runs": [{"exit_code": 0, "stdout": "override ok\n"}],
            }), encoding="utf-8")
            res2 = _run_ps(ps_exe, RELAY_PS1, ["--model", "sonnet", "--effort", "high"], env, work)
            self.assertEqual(res2.returncode, 0, res2.stderr + "\n" + res2.stdout)
            tr2 = json.loads(trace_file.read_text(encoding="utf-8"))
            override_argv = tr2["claude_calls"][0]["argv"]
            self.assertEqual(override_argv.count("--model"), 1)
            self.assertEqual(override_argv[override_argv.index("--model") + 1], "sonnet")
            self.assertEqual(override_argv.count("--effort"), 1)
            self.assertEqual(override_argv[override_argv.index("--effort") + 1], "high")

    def test_ephemeral_hook_command_is_git_bash_safe_without_backslashes(self):
        with tempfile.TemporaryDirectory(prefix="cl-bash-hook-") as tmp:
            root = Path(tmp)
            work = root / "workspace"
            work.mkdir()
            home = root / "home"
            (home / ".claude" / "agents").mkdir(parents=True)
            (home / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")

            git_bash = os.environ.get("CLAUDE_CODE_GIT_BASH_PATH")
            if not git_bash or not Path(git_bash).is_file():
                git_exe = shutil.which("git")
                git_bash = None
                if git_exe:
                    gp = Path(git_exe).resolve()
                    for cand in (gp.parent.parent / "usr" / "bin" / "bash.exe", gp.parent.parent / "bin" / "bash.exe"):
                        if cand.is_file():
                            git_bash = str(cand)
                            break

            ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
            self.assertIsNotNone(ps_exe)

            run_spec = {
                "exit_code": 0,
                "fire_stop": {
                    "hook_event_name": "Stop",
                    "session_id": "sess-gitbash-01",
                    "transcript_path": "",
                    "stop_hook_active": False,
                },
            }
            if git_bash:
                run_spec["hook_bash_exe"] = git_bash

            local_cmd, claude_cmd, trace_file, _ = _write_mock_shims(root, {
                "orchestrate": {
                    "status": {
                        "ok": True,
                        "active": "acct-a",
                        "active_name": "Acct-A",
                        "cli_running": False,
                        "should_relay_now": False,
                        "config": {"autoContinueOnRelay": True},
                    },
                },
                "claude_runs": [run_spec],
            })
            env = _mock_env(home, local_cmd, claude_cmd)
            res = _run_ps(ps_exe, RELAY_PS1, [], env, work)
            self.assertEqual(res.returncode, 0, res.stderr + "\n" + res.stdout)

            tr = json.loads(trace_file.read_text(encoding="utf-8"))
            call0 = tr["claude_calls"][0]
            hooks = call0["ephemeral_settings"]["hooks"]
            for event_key in ("Stop", "StopFailure", "PostToolUse"):
                cmd_str = hooks[event_key][0]["hooks"][0]["command"]
                self.assertNotIn("\\", cmd_str, f"{event_key} hook command must use forward slashes for Git Bash: {cmd_str}")
                self.assertTrue(cmd_str.startswith('"'), f"{event_key} hook command should quote executable path: {cmd_str}")

            hook_res = call0.get("stop_hook_result") or {}
            self.assertEqual(hook_res.get("returncode"), 0, hook_res)
            self.assertEqual(hook_res.get("stderr"), "", hook_res)
            turn_end = call0.get("turn_end_snapshot") or {}
            self.assertEqual(turn_end.get("event"), "Stop")
            self.assertEqual(turn_end.get("session_id"), "sess-gitbash-01")

    def test_relay_autocontinue_false_overrides_config_and_preferred_recovered_no_yank(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        with tempfile.TemporaryDirectory(prefix="cl-ac-override-") as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            appdata = root / "appdata"
            appdata.mkdir()
            (home / ".claude" / "agents").mkdir(parents=True)
            (home / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            work.mkdir()

            # 1. Explicit -AutoContinue:$false overrides config.autoContinueOnRelay=True
            d1 = root / "override_false"
            d1.mkdir()
            local_1, claude_1, trace_1, _ = _write_mock_shims(d1, {
                "orchestrate": {
                    "status": {
                        "ok": True,
                        "cli_running": False,
                        "should_relay_now": False,
                        "active": "a" * 32,
                        "active_name": "Acct-A",
                        "config": {"autoContinueOnRelay": True, "spentThresholdPct": 98},
                    },
                    "relay_switch": {
                        "_same_account": True,
                        "ok": True,
                        "switched": True,
                        "from_name": "Acct-A",
                        "target_id": "b" * 32,
                        "target_name": "Acct-B",
                        "reason": "rate_limited",
                    },
                },
                "claude_runs": [
                    {
                        "exit_code": 1,
                        "fire_stop_failure": {
                            "hook_event_name": "StopFailure",
                            "error": "rate_limit",
                            "session_id": "sess-ac-false-01",
                        },
                    },
                    {"exit_code": 0, "stdout": "resumed interactively without prompt\n"},
                ],
            })
            env_1 = _mock_env(home, local_1, claude_1)
            res_1 = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue:$false"], env_1, work)
            self.assertEqual(res_1.returncode, 0, res_1.stderr + "\n" + res_1.stdout)
            self.assertNotIn("auto-continue", res_1.stdout)
            tr_1 = json.loads(trace_1.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_1["claude_calls"]), 2)
            self.assertNotIn("Stop", tr_1["claude_calls"][0]["ephemeral_settings"]["hooks"])
            self.assertNotIn("PostToolUse", tr_1["claude_calls"][0]["ephemeral_settings"]["hooks"])
            self.assertNotIn(DEFAULT_CONT_PROMPT, tr_1["claude_calls"][1]["argv"])

            # 2. relay_trigger_kind == "preferred_recovered" must NEVER yank on clean Stop or manual /exit!
            d2 = root / "pref_no_yank"
            d2.mkdir()
            local_2, claude_2, trace_2, _ = _write_mock_shims(d2, {
                "orchestrate": {
                    "status": [
                        {"ok": True, "cli_running": False, "should_relay_now": False, "ranked_auto_targets": ["b" * 32], "config": {"autoContinueOnRelay": True}},
                        {"ok": True, "cli_running": True, "should_relay_now": True, "relay_trigger_kind": "preferred_recovered", "ranked_auto_targets": ["b" * 32], "config": {"autoContinueOnRelay": True}},
                        {"ok": True, "cli_running": False, "should_relay_now": True, "relay_trigger_kind": "preferred_recovered", "ranked_auto_targets": ["b" * 32], "config": {"autoContinueOnRelay": True}},
                    ],
                    "relay_switch": {"ok": True, "switched": True, "target_name": "ShouldNotSwitch"},
                },
                "claude_runs": [
                    {
                        "exit_code": 0,
                        "fire_stop": {
                            "hook_event_name": "Stop",
                            "stop_hook_active": False,
                            "session_id": "sess-pref-healthy-01",
                        },
                        "sleep_after_hook_ms": 1400,
                    },
                ],
            })
            env_2 = _mock_env(home, local_2, claude_2)
            res_2 = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue"], env_2, work)
            self.assertEqual(res_2.returncode, 0, res_2.stderr + "\n" + res_2.stdout)
            tr_2 = json.loads(trace_2.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_2["claude_calls"]), 1)
            self.assertFalse(any(c.get("op") == "relay_switch" for c in tr_2["orchestrate_calls"]))

    def test_relay_stop_hook_rate_limit_precedence_and_windowsapps_stub_fallback(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        with tempfile.TemporaryDirectory(prefix="cl-stop-stub-") as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            appdata = root / "appdata"
            appdata.mkdir()
            (home / ".claude" / "agents").mkdir(parents=True)
            (home / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            work.mkdir()

            # 1. Stop hook with has_bg=True AND rate-limit in last_assistant_message writes trigger.json (not turn_end.json)
            d1 = root / "stop_rl"
            d1.mkdir()
            local_1, claude_1, trace_1, _ = _write_mock_shims(d1, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "config": {"autoContinueOnRelay": True}},
                    "relay_switch": {"_same_account": True, "ok": True, "switched": True, "from_name": "A", "target_name": "B", "reason": "rate_limited"},
                },
                "claude_runs": [
                    {
                        "exit_code": 0,
                        "fire_stop": {
                            "hook_event_name": "Stop",
                            "last_assistant_message": "You've hit your 5-hour limit · resets 5pm",
                            "background_tasks": [{"id": "bg1"}],
                            "session_id": "sess-stop-rl-01",
                        },
                    },
                    {"exit_code": 0, "stdout": "relayed from Stop rate_limit\n"},
                ],
            })
            env_1 = _mock_env(home, local_1, claude_1)
            res_1 = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue"], env_1, work)
            self.assertEqual(res_1.returncode, 0, res_1.stderr + "\n" + res_1.stdout)
            tr_1 = json.loads(trace_1.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_1["claude_calls"]), 2)
            trig = tr_1["claude_calls"][0].get("trigger_snapshot") or {}
            self.assertEqual(trig.get("reason"), "rate_limit")
            self.assertIs(trig.get("has_bg"), True)
            self.assertIsNone(tr_1["claude_calls"][0].get("turn_end_snapshot"))

            # 2. WindowsApps 0-byte python.exe + failing py.cmd stubs are rejected -> falls back to sentinel_hook.ps1
            stub_dir = root / "Microsoft" / "WindowsApps"
            stub_dir.mkdir(parents=True)
            (stub_dir / "python.exe").write_bytes(b"")
            (stub_dir / "py.cmd").write_text("@echo off\r\nexit /b 9009\r\n", encoding="utf-8")
            d2 = root / "winapps_stub"
            d2.mkdir()
            local_2, claude_2, trace_2, _ = _write_mock_shims(d2, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "config": {"autoContinueOnRelay": True}},
                    "relay_switch": {"_same_account": True, "ok": True, "switched": True, "from_name": "A", "target_name": "B", "reason": "rate_limited"},
                },
                "claude_runs": [
                    {
                        "exit_code": 0,
                        "fire_stop": {
                            "hook_event_name": "Stop",
                            "last_assistant_message": "Usage limit reached",
                            "background_tasks": [{"id": "bg2"}],
                            "session_id": "sess-ps-fallback-02",
                        },
                    },
                    {"exit_code": 0, "stdout": "fallback ps1 hook worked\n"},
                ],
            })
            ps_dir = str(Path(ps_exe).parent)
            sys32 = os.path.join(os.environ.get("SystemRoot", r"C:\Windows"), "System32")
            isolated_path = os.pathsep.join([str(stub_dir), ps_dir, sys32])
            env_2 = _mock_env(home, local_2, claude_2, PATH=isolated_path)
            res_2 = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue"], env_2, work)
            self.assertEqual(res_2.returncode, 0, res_2.stderr + "\n" + res_2.stdout)
            tr_2 = json.loads(trace_2.read_text(encoding="utf-8"))
            cmd_str = tr_2["claude_calls"][0]["ephemeral_settings"]["hooks"]["StopFailure"][0]["hooks"][0]["command"]
            self.assertIn("sentinel_hook.ps1", cmd_str)
            self.assertEqual((tr_2["claude_calls"][0].get("trigger_snapshot") or {}).get("reason"), "rate_limit")

    def test_relay_transcript_429_metadata_no_clear_subagent_scan_and_live_polling(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        with tempfile.TemporaryDirectory(prefix="cl-tr-429-") as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            appdata = root / "appdata"
            appdata.mkdir()
            (home / ".claude" / "agents").mkdir(parents=True)
            (home / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            work.mkdir()
            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))

            # 1. apiErrorStatus:429 followed by metadata records + empty assistant must NOT clear sawRateLimit
            d1 = root / "meta_noclear"
            d1.mkdir()
            jsonl_meta = "\n".join([
                json.dumps({"type": "assistant", "apiErrorStatus": 429, "message": {"content": "You've hit your 5-hour limit"}}),
                json.dumps({"type": "cost-state", "totalCostUSD": 1.2}),
                json.dumps({"type": "last-prompt", "prompt": "hi"}),
                json.dumps({"type": "tools-used", "tools": ["Read"]}),
                json.dumps({"type": "queue-operation", "op": "drain"}),
                json.dumps({"type": "system", "content": "status update"}),
                json.dumps({"type": "session-owner", "accountUuid": "u1"}),
                json.dumps({"type": "atis-latch", "latched": True}),
                json.dumps({"type": "assistant", "message": {"content": []}}),
            ]) + "\n"
            local_1, claude_1, trace_1, _ = _write_mock_shims(d1, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "config": {"autoContinueOnRelay": False}},
                    "relay_switch": {"_same_account": True, "ok": True, "switched": True, "from_name": "A", "target_name": "B", "reason": "rate_limited"},
                },
                "claude_runs": [
                    {"exit_code": 1, "write_files": {f".claude/projects/{slug}/sess-meta-429.jsonl": jsonl_meta}},
                    {"exit_code": 0, "stdout": "rescued meta 429\n"},
                ],
            })
            res_1 = _run_ps(ps_exe, RELAY_PS1, ["--session-id=sess-meta-429"], _mock_env(home, local_1, claude_1), work)
            self.assertEqual(res_1.returncode, 0, res_1.stderr + "\n" + res_1.stdout)
            tr_1 = json.loads(trace_1.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_1["claude_calls"]), 2)

            # 2. Subagent transcript 429 + non-AutoContinue live polling hint
            d2 = root / "sub_live"
            d2.mkdir()
            local_2, claude_2, trace_2, _ = _write_mock_shims(d2, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "config": {"autoContinueOnRelay": False}},
                    "relay_switch": {"_same_account": True, "ok": True, "switched": True, "from_name": "A", "target_name": "B", "reason": "rate_limited"},
                },
                "claude_runs": [
                    {
                        "exit_code": 130,
                        "write_files": {
                            f".claude/projects/{slug}/sess-sub-live.jsonl": json.dumps({"type": "user", "message": {"content": "start"}}) + "\n",
                            f".claude/projects/{slug}/sess-sub-live/subagents/agent-sub1.jsonl": json.dumps({
                                "type": "system",
                                "content": "Usage limit reached · continuing automatically at 3pm · esc to cancel",
                            }) + "\n",
                        },
                        "sleep_after_hook_ms": 2400,
                    },
                    {"exit_code": 0, "stdout": "rescued from subagent live 429\n"},
                ],
            })
            res_2 = _run_ps(ps_exe, RELAY_PS1, ["--session-id=sess-sub-live"], _mock_env(home, local_2, claude_2), work)
            self.assertEqual(res_2.returncode, 0, res_2.stderr + "\n" + res_2.stdout)
            self.assertIn("Rate limit detected in live session", res_2.stdout)
            tr_2 = json.loads(trace_2.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_2["claude_calls"]), 2)

    def test_relay_continued_in_validation_switch_retry_banner_standby_and_recovery_manifest(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        with tempfile.TemporaryDirectory(prefix="cl-manifest-") as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            appdata = root / "appdata"
            appdata.mkdir()
            (home / ".claude" / "agents").mkdir(parents=True)
            (home / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            work.mkdir()
            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))

            id_a, id_b, id_c = "a" * 32, "b" * 32, "c" * 32
            parent_jsonl = "\n".join([
                json.dumps({"type": "assistant", "isApiErrorMessage": True, "error": "rate_limit", "message": {"content": "5-hour limit"}}),
                # continued-in points to a nonexistent session -> MUST retain parent sess-parent-99!
                json.dumps({"type": "continued-in", "continuedInSessionId": "sess-missing-target"}),
            ]) + "\n"
            sub_ext = "\n".join([
                json.dumps({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "content": "external report ready"}]}}),
                json.dumps({"type": "assistant", "isApiErrorMessage": True, "error": "rate_limit", "message": {"content": "429"}}),
            ]) + "\n"
            sub_rl = json.dumps({"type": "assistant", "isApiErrorMessage": True, "error": "rate_limit", "message": {"content": "429"}}) + "\n"
            sub_int = json.dumps({"type": "user", "message": {"content": "still working"}}) + "\n"

            local_cmd, claude_cmd, trace_file, _ = _write_mock_shims(root, {
                "orchestrate": {
                    "status": [
                        {
                            "ok": True,
                            "cli_running": False,
                            "should_relay_now": True,
                            "relay_trigger_kind": "threshold_reached",
                            "active": id_a,
                            "active_name": "Acct-A",
                            "ranked_auto_targets": [id_b, id_c],
                            "accounts": [
                                {"id": id_a, "name": "Acct-A", "is_current": True, "spent": True, "effective_rem": 0},
                                {"id": id_b, "name": "Acct-B", "is_current": False, "effective_rem": 90},
                                {"id": id_c, "name": "Acct-C", "is_current": False, "effective_rem": 77},
                            ],
                            "config": {"autoContinueOnRelay": True, "spentThresholdPct": 98},
                        },
                        {
                            "ok": True,
                            "cli_running": False,
                            "should_relay_now": False,
                            "active": id_b,
                            "active_name": "Acct-B",
                            "ranked_auto_targets": [id_c],
                            "accounts": [
                                {"id": id_b, "name": "Acct-B", "is_current": True, "effective_rem": 0},
                                {"id": id_c, "name": "Acct-C", "is_current": False, "effective_rem": 77},
                            ],
                            "config": {"autoContinueOnRelay": True, "spentThresholdPct": 98},
                        },
                        {
                            "ok": True,
                            "cli_running": False,
                            "should_relay_now": False,
                            "active": id_c,
                            "active_name": "Acct-C",
                            "config": {"autoContinueOnRelay": True},
                        },
                    ],
                    "relay_switch": [
                        {"ok": True, "switched": True, "from_name": "Acct-A", "target_id": id_b, "target_name": "Acct-B", "reason": "prelaunch"},
                        # Post-exit switch fails transiently once, then succeeds on retry!
                        {"ok": False, "switched": False, "error": "请先结束 Claude 进程，再切换身份。", "_exit": 1},
                        {"ok": True, "switched": True, "from_name": "Acct-B", "target_id": id_c, "target_name": "Acct-C", "target_effective_rem": 77, "reason": "rate_limited"},
                    ],
                },
                "claude_runs": [
                    {
                        "exit_code": 1,
                        "write_files": {
                            f".claude/projects/{slug}/sess-parent-99.jsonl": parent_jsonl,
                            f".claude/projects/{slug}/sess-parent-99/subagents/agent-ext1.meta.json": json.dumps({"agentType": "gemini-reviewer", "finished": False}),
                            f".claude/projects/{slug}/sess-parent-99/subagents/agent-ext1.jsonl": sub_ext,
                            f".claude/projects/{slug}/sess-parent-99/subagents/agent-rl2.meta.json": json.dumps({"agentType": "Explore", "finished": False}),
                            f".claude/projects/{slug}/sess-parent-99/subagents/agent-rl2.jsonl": sub_rl,
                            f".claude/projects/{slug}/sess-parent-99/subagents/agent-int3.meta.json": json.dumps({"agentType": "Plan", "finished": False}),
                            f".claude/projects/{slug}/sess-parent-99/subagents/agent-int3.jsonl": sub_int,
                            f".claude/projects/{slug}/sess-parent-99/subagents/agent-done4.meta.json": json.dumps({"agentType": "Explore", "finished": True}),
                            f".claude/projects/{slug}/sess-parent-99/subagents/agent-done4.jsonl": json.dumps({"type": "assistant", "message": {"content": "all done"}}) + "\n",
                        },
                    },
                    {"exit_code": 0, "stdout": "resumed with recovery manifest\n"},
                ],
            })
            res = _run_ps(ps_exe, RELAY_PS1, ["--session-id=sess-parent-99"], _mock_env(home, local_cmd, claude_cmd, APPDATA=str(appdata)), work)
            self.assertEqual(res.returncode, 0, res.stderr + "\n" + res.stdout)
            # Banner standby recomputed AFTER pre-launch switch: Active=Acct-B, Standby=Acct-C (77%)!
            self.assertIn("Active: Acct-B | Standby: Acct-C (77%)", res.stdout)

            tr = json.loads(trace_file.read_text(encoding="utf-8"))
            sw_calls = [c for c in tr["orchestrate_calls"] if c.get("op") == "relay_switch"]
            self.assertEqual(len(sw_calls), 3)  # 1 prelaunch + 1 failed transient + 1 succeeded retry
            run2_argv = tr["claude_calls"][1]["argv"]
            # B -> C is a CROSS-account relay: fresh session, never the old session id (neither parent nor broken target).
            for banned in ("--resume", "--session-id", "--continue", "--fork-session"):
                self.assertNotIn(banned, run2_argv)
            self.assertFalse(any(("sess-parent-99" in tok) or ("sess-missing-target" in tok) for tok in run2_argv))
            self.assertEqual(run2_argv[-2:], ["--", CLEAN_CONT_PROMPT])
            self.assertNotIn("Agent(resume", " ".join(run2_argv))
            self.assertNotIn("[RELAY-SUBAGENT-RECOVERY]", " ".join(run2_argv))
            self.assertNotIn("[WORKSPACE-SUBTASK-RECOVERY]", " ".join(run2_argv))
            note = run2_argv[run2_argv.index("--append-system-prompt") + 1]
            self.assertIn("[Workspace Checkpoint]", note)
            self.assertIn("auto-memory (MEMORY.md / memory/)", note)
            for forbidden in SENSITIVE_MODEL_MARKERS:
                self.assertNotIn(forbidden, note, f"--append-system-prompt leaked {forbidden!r}: {note}")
            handoff_md = appdata / "ai.local.claude-local" / "handoff" / "latest-handoff.md"
            self.assertTrue(handoff_md.is_file())
            staged_cp = tr["claude_calls"][1].get("staged_checkpoint_path") or ""
            self.assertTrue(staged_cp.endswith("checkpoint.md"), f"expected neutral checkpoint.md, got: {staged_cp}")
            self.assertNotIn("ai.local.claude-local", staged_cp)
            self.assertFalse(Path(staged_cp).exists(), "neutral staged checkpoint dir must be cleaned up in finally")
            self.assertEqual(
                (tr["claude_calls"][1].get("staged_subagent_outputs") or {}).get("sub-01.md", "").strip(),
                "external report ready",
            )
            md_text = handoff_md.read_text(encoding="utf-8")
            for forbidden in SENSITIVE_MODEL_MARKERS:
                self.assertNotIn(forbidden, md_text, f"latest-handoff.md leaked {forbidden!r}: {md_text}")
            # Opaque labels only: completed external output is readable, interrupted workers restart from scratch.
            self.assertIn("sub-01 (gemini-reviewer, output ready): read subagent-outputs/sub-01.md directly; do NOT re-run this worker.", md_text)
            self.assertIn("Plan, interrupted): spawn a fresh independent subagent from scratch", md_text)
            self.assertIn("Explore, interrupted): spawn a fresh independent subagent from scratch", md_text)
            self.assertNotIn("done4", md_text)
            for leaked in ("ext1", "rl2", "int3", "sess-parent-99", "Agent(resume"):
                self.assertNotIn(leaked, md_text)
            self.assertEqual(
                (handoff_md.parent / "subagent-outputs" / "sub-01.md").read_text(encoding="utf-8").strip(),
                "external report ready",
            )
            self.assertFalse((handoff_md.parent / "subagent-outputs" / "sub-02.md").exists())
            self.assertIn("Inline checkpoint digest", note)
            self.assertLessEqual(len(note), 3600)

    def test_subagent_resume_slot_discovery_readonly_tools_and_distilled_cross_slot_handoff(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        with tempfile.TemporaryDirectory(prefix="cl-sub-mig-") as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            appdata = root / "appdata"
            slots_root = appdata / "ai.local.claude-local" / "cli-slots"
            id_a = "11111111" * 4
            id_b = "22222222" * 4
            slot_a = slots_root / id_a
            slot_b = slots_root / id_b
            for d in (home, work, slot_a / "projects" / "proj-x" / "sess-mig-1" / "subagents", slot_b):
                d.mkdir(parents=True)

            # Seed Slot A with a real multi-turn write transcript carrying every identity marker that must never cross slots.
            orig_lines = [
                json.dumps({"type": "session-owner", "accountUuid": "uuid-a", "organizationUuid": "org-a"}),
                json.dumps({"type": "user", "sessionId": "sess-mig-1", "message": {"role": "user", "content": "Implement feature"}}),
                json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "thinking", "thinking": "private-reasoning", "signature": "sig-secret-1"}, {"type": "tool_use", "id": "toolu_done01", "name": "Write", "input": {"file_path": "a.txt"}}]}}),
                json.dumps({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "toolu_done01", "content": "wrote a.txt"}]}}),
                json.dumps({"type": "api-request-start", "requestId": "req_01ABCDEF"}),
                json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": "Next step for person@example.invalid"}, {"type": "tool_use", "id": "toolu_unpaired", "name": "Bash", "input": {"command": "echo hi"}}]}}),
                json.dumps({"type": "assistant", "isApiErrorMessage": True, "error": "rate_limit", "message": {"content": "You've hit your 5-hour limit"}}),
            ]
            slot_a_jsonl = slot_a / "projects" / "proj-x" / "sess-mig-1.jsonl"
            slot_a_raw = "\n".join(orig_lines) + "\n"
            slot_a_jsonl.write_text(slot_a_raw, encoding="utf-8")
            (slot_a / "projects" / "proj-x" / "sess-mig-1" / "subagents" / "agent-s1.meta.json").write_text(
                json.dumps({"agentType": "Explore", "finished": True}),
                encoding="utf-8",
            )
            forbidden = (
                "sess-mig-1", "uuid-a", "org-a", "toolu_done01", "toolu_unpaired", "req_01ABCDEF",
                "private-reasoning", "sig-secret-1", "person@example.invalid", "agent-s1",
            )

            def assert_slot_b_untouched():
                self.assertEqual(list(slot_b.rglob("*.jsonl")), [], "no transcript may be copied into Slot B")
                self.assertFalse((slot_b / "projects").exists(), "Slot B must not receive any projects/ tree")

            # 1. Read-only 429: Slot B starts a fresh session from a distilled handoff prompt.
            d1 = root / "mig_readonly"
            d1.mkdir()
            local_1, claude_1, trace_1, _ = _write_mock_shims(d1, {
                "orchestrate": {
                    "slot_acquire": [
                        {"ok": True, "status": "acquired", "record_id": id_a, "name": "Slot-A", "slot_dir": str(slot_a), "proxy": "http://127.0.0.1:7899", "jitter_ms": 0},
                        {"ok": True, "status": "acquired", "record_id": id_b, "name": "Slot-B", "slot_dir": str(slot_b), "proxy": "http://127.0.0.1:7899", "jitter_ms": 0},
                    ],
                    "slot_release": {"ok": True, "status": "released"},
                },
                "claude_runs": [
                    {
                        "exit_code": 1,
                        "stdout": json.dumps({"type": "result", "is_error": True, "num_turns": 2, "result": "HTTP 429 rate_limit_error", "session_id": "sess-mig-1"}),
                    },
                    {
                        "exit_code": 0,
                        "stdout": json.dumps({"type": "result", "is_error": False, "num_turns": 1, "result": "Distilled and finished", "session_id": "sess-fresh-b"}),
                    },
                ],
            })
            env_1 = _mock_env(home, local_1, claude_1, APPDATA=str(appdata))
            res_1 = _run_ps(ps_exe, SUBAGENT_PS1, ["-ReadOnly", "-Prompt", "Implement feature"], env_1, work)
            self.assertEqual(res_1.returncode, 0, res_1.stderr + "\n" + res_1.stdout)
            self.assertIn("[task-trace] session=sess-fresh-b", res_1.stdout)
            for trace_leak in (id_b, "Slot-B", "CL-SLOT-TRACE", "failovers="):
                self.assertNotIn(trace_leak, res_1.stdout)

            self.assertEqual(slot_a_jsonl.read_text(encoding="utf-8"), slot_a_raw, "Slot A transcript must remain untouched")
            assert_slot_b_untouched()

            tr_1 = json.loads(trace_1.read_text(encoding="utf-8"))
            self.assertEqual([c.get("op") for c in tr_1["orchestrate_calls"]], ["slot_acquire", "slot_release", "slot_acquire", "slot_release"])
            self.assertEqual(tr_1["orchestrate_calls"][3].get("record_id"), id_b)
            for call in tr_1["claude_calls"]:
                self.assertNotIn("--resume", call["argv"])
                self.assertNotIn("--session-id", call["argv"])
                self.assertNotIn("--continue", call["argv"])
            run2 = tr_1["claude_calls"][1]
            handoff_prompt = run2["stdin"]
            self.assertIn("[Workspace Checkpoint]", handoff_prompt)
            self.assertIn("auto-memory (MEMORY.md / memory/)", handoff_prompt)
            self.assertIn("Implement feature", handoff_prompt)
            self.assertIn("a.txt", handoff_prompt)
            self.assertIn("Next step for [email]", handoff_prompt)
            self.assertNotIn("Agent(resume", handoff_prompt)
            for marker in (*forbidden, *SENSITIVE_MODEL_MARKERS, "Slot-A", "Slot-B"):
                self.assertNotIn(marker, handoff_prompt, f"{marker} must be scrubbed from the distilled handoff")
                self.assertFalse(any(marker in tok for tok in run2["argv"]), f"{marker} leaked into Slot B argv")

            # 2. -Resume <uuid> without -AccountId: owning slot unavailable -> pool fallback gets a fresh distilled session.
            d2 = root / "resume_owner"
            d2.mkdir()
            local_2, claude_2, trace_2, _ = _write_mock_shims(d2, {
                "orchestrate": {
                    "slot_acquire": [
                        # First call prefers owning slot_a -> returns unavailable
                        {"ok": False, "status": "no_candidate", "reason": "slot_exhausted"},
                        # Second call falls back to pool excluding slot_a -> acquires slot_b!
                        {"ok": True, "status": "acquired", "record_id": id_b, "name": "Slot-B", "slot_dir": str(slot_b), "proxy": "http://127.0.0.1:7899", "jitter_ms": 0},
                    ],
                    "slot_release": {"ok": True, "status": "released"},
                },
                "claude_runs": [
                    {"exit_code": 0, "stdout": json.dumps({"type": "result", "is_error": False, "result": "Fresh via owner fallback", "session_id": "sess-fresh-b2"})},
                ],
            })
            env_2 = _mock_env(home, local_2, claude_2, APPDATA=str(appdata))
            res_2 = _run_ps(ps_exe, SUBAGENT_PS1, ["-Prompt", "Follow up", "-Resume", "sess-mig-1"], env_2, work)
            self.assertEqual(res_2.returncode, 0, res_2.stderr + "\n" + res_2.stdout)
            tr_2 = json.loads(trace_2.read_text(encoding="utf-8"))
            acqs = [c for c in tr_2["orchestrate_calls"] if c.get("op") == "slot_acquire"]
            self.assertEqual(acqs[0].get("record_id"), id_a)
            self.assertEqual(acqs[1].get("exclude_record_ids"), [id_a])
            assert_slot_b_untouched()
            argv_2 = tr_2["claude_calls"][0]["argv"]
            self.assertNotIn("--resume", argv_2)
            self.assertNotIn("sess-mig-1", " ".join(argv_2))
            prompt_2 = tr_2["claude_calls"][0]["stdin"]
            self.assertIn("[Workspace Checkpoint]", prompt_2)
            self.assertIn("auto-memory (MEMORY.md / memory/)", prompt_2)
            self.assertTrue(prompt_2.rstrip().endswith("Follow up"))
            for marker in (*forbidden, *SENSITIVE_MODEL_MARKERS):
                self.assertNotIn(marker, prompt_2)

            # 3. Re-acquiring the SAME owning slot keeps --resume and the plain prompt (no handoff rewrite).
            d3 = root / "resume_same_slot"
            d3.mkdir()
            local_3, claude_3, trace_3, _ = _write_mock_shims(d3, {
                "orchestrate": {
                    "slot_acquire": {"ok": True, "status": "acquired", "record_id": id_a, "name": "Slot-A", "slot_dir": str(slot_a), "proxy": "http://127.0.0.1:7899", "jitter_ms": 0},
                    "slot_release": {"ok": True, "status": "released"},
                },
                "claude_runs": [
                    {"exit_code": 0, "stdout": json.dumps({"type": "result", "is_error": False, "result": "Resumed on owner", "session_id": "sess-mig-1"})},
                ],
            })
            env_3 = _mock_env(home, local_3, claude_3, APPDATA=str(appdata))
            res_3 = _run_ps(ps_exe, SUBAGENT_PS1, ["-Prompt", "Follow up", "-Resume", "sess-mig-1"], env_3, work)
            self.assertEqual(res_3.returncode, 0, res_3.stderr + "\n" + res_3.stdout)
            tr_3 = json.loads(trace_3.read_text(encoding="utf-8"))
            argv_3 = tr_3["claude_calls"][0]["argv"]
            self.assertEqual(argv_3[:2], ["-p", "Follow up"])
            self.assertEqual(argv_3[argv_3.index("--resume") + 1], "sess-mig-1")
            self.assertNotIn("[Workspace Checkpoint]", json.dumps(tr_3["claude_calls"][0]))
            self.assertNotIn("[RELAY-HANDOFF]", json.dumps(tr_3["claude_calls"][0]))
            self.assertEqual(slot_a_jsonl.read_text(encoding="utf-8"), slot_a_raw)
            assert_slot_b_untouched()

            # 4. Static guard: the failover path can never copy a transcript or pass --resume to a non-owning slot.
            sub_text = SUBAGENT_PS1.read_text(encoding="utf-8-sig")
            self.assertNotIn("Copy-AndSanitizeSlotTranscript", sub_text)
            self.assertIn("Build-DistilledSlotHandoffPrompt", sub_text)
            self.assertIn("$acquiredId -eq $resumeOwnerRecordId", sub_text)

    def test_relay_cross_account_clean_handoff_default_same_account_resume_and_breather(self):
        shells = [s for s in (shutil.which("pwsh"), shutil.which("powershell.exe")) if s]
        id_a, id_b = "a" * 32, "b" * 32
        secrets = (
            "sess-clean-1", "person@example.invalid", "sk-ant-api03-ABCDEF123456", "toolu_01ABCDEFGH",
            "req_01XYZXYZXYZ", FAKE_UUID, "secret-thinking", "SIG-SECRET",
        )
        for ps_exe in shells:
            with self.subTest(shell=Path(ps_exe).name), tempfile.TemporaryDirectory(prefix="cl-clean-") as tmp:
                root = Path(tmp)
                home, work = root / "home", root / "work"
                home.mkdir()
                work.mkdir()
                appdata = root / "appdata"
                handoff_dir = appdata / "ai.local.claude-local" / "handoff"
                slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
                rate_line = json.dumps({"type": "assistant", "isApiErrorMessage": True, "error": "rate_limit", "message": {"content": "You've hit your limit · resets 5pm"}})
                transcript = "\n".join([
                    json.dumps({"type": "user", "sessionId": "sess-clean-1", "message": {"role": "user", "content": "Refactor module; contact person@example.invalid token sk-ant-api03-ABCDEF123456 id toolu_01ABCDEFGH req_01XYZXYZXYZ uuid " + FAKE_UUID}}),
                    json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [
                        {"type": "thinking", "thinking": "secret-thinking", "signature": "SIG-SECRET"},
                        {"type": "text", "text": "Refactored parser"},
                        {"type": "tool_use", "id": "toolu_01ABCDEFGH", "name": "Edit", "input": {"file_path": str(work / "src" / "parser.py")}},
                    ]}}),
                    rate_line,
                ]) + "\n"
                sessions_file = json.dumps({"pid": 99999, "sessionId": "sess-clean-1", "cwd": str(work)})

                # --- A. Cross-account (default clean_handoff) using the native handoff_md_path ---
                da = root / "cross_native"
                da.mkdir()
                native_dir = root / "native-handoff"
                (native_dir / "subagent-outputs").mkdir(parents=True)
                native_md = native_dir / "latest-handoff.md"
                native_md.write_text("# native scrubbed note\n", encoding="utf-8")
                native_json = native_md.with_suffix(".json")
                native_json.write_text(json.dumps({
                    "handoffMdPath": str(native_md), "sourceCwd": str(work), "sourceSessionId": "sess-clean-1",
                }), encoding="utf-8")
                local_a, claude_a, trace_a, _ = _write_mock_shims(da, {
                    "orchestrate": {
                        "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": False}},
                        "relay_switch": {
                            "ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b,
                            "from_name": "Acct-A", "target_name": "Acct-B", "reason": "rate_limited",
                            "handoff_md_path": str(native_md),
                            "handoff_json_path": str(native_json),
                        },
                    },
                    "claude_runs": [
                        {"exit_code": 1, "write_files": {".claude/sessions/99999.json": sessions_file, f".claude/projects/{slug}/sess-clean-1.jsonl": transcript}},
                        {"exit_code": 0, "stdout": "fresh session ok\n"},
                    ],
                })
                env_a = _mock_env(home, local_a, claude_a, APPDATA=str(appdata), CLAUDE_CONFIG_DIR=str(root / "foreign-config"))
                res_a = _run_ps(ps_exe, RELAY_PS1, ["--print", "start task"], env_a, work)
                self.assertEqual(res_a.returncode, 0, res_a.stderr + "\n" + res_a.stdout)
                self.assertIn("clean_handoff: starting a fresh session", res_a.stdout)
                self.assertIn("Anti-ban breather skipped", res_a.stdout)
                tr_a = json.loads(trace_a.read_text(encoding="utf-8"))
                self.assertEqual(len(tr_a["claude_calls"]), 2)
                argv_a = tr_a["claude_calls"][1]["argv"]
                for banned in ("--resume", "--session-id", "--continue", "--fork-session", "-r", "-c"):
                    self.assertNotIn(banned, argv_a)
                self.assertFalse(any("sess-clean-1" in tok for tok in argv_a))
                self.assertEqual(argv_a[0], "--print")
                self.assertEqual(argv_a[1], "--append-system-prompt")
                note = argv_a[2]
                self.assertIn("[Workspace Checkpoint]", note)
                self.assertIn("checkpoint.md", note)
                self.assertIn("subagent-outputs", note)
                self.assertIn("auto-memory (MEMORY.md / memory/)", note)
                for forbidden in SENSITIVE_MODEL_MARKERS:
                    self.assertNotIn(forbidden, note, f"note leaked {forbidden!r}: {note}")
                self.assertEqual(tr_a["claude_calls"][1].get("staged_checkpoint_text"), "# native scrubbed note\n")
                staged_p_a = tr_a["claude_calls"][1].get("staged_checkpoint_path") or ""
                self.assertTrue(staged_p_a and not Path(staged_p_a).exists(), "staged dir cleaned in finally")
                self.assertNotIn("Agent(resume", " ".join(argv_a))
                self.assertIn("--add-dir", argv_a)
                self.assertEqual(argv_a[-2:], ["--", CLEAN_CONT_PROMPT])
                for call in tr_a["claude_calls"]:
                    self.assertIsNone(call["env"]["CLAUDE_CONFIG_DIR"], "CLAUDE_CONFIG_DIR must be scrubbed from the relay child")
                self.assertEqual(native_md.read_text(encoding="utf-8"), "# native scrubbed note\n", "native handoff must not be rewritten")
                self.assertFalse(handoff_dir.exists(), "local synthesis must not run when native handoff_md_path exists")

                # --- B. Foreign native handoff must fall back to the current transcript ---
                db = root / "cross_local"
                db.mkdir()
                sessions_file_b = json.dumps({"pid": 99998, "sessionId": "sess-clean-2", "cwd": str(work)})
                transcript_b = transcript.replace("sess-clean-1", "sess-clean-2")
                foreign_md = db / "foreign.md"
                foreign_md.write_text("Foreign workspace checkpoint", encoding="utf-8")
                foreign_json = foreign_md.with_suffix(".json")
                foreign_json.write_text(json.dumps({
                    "handoffMdPath": str(foreign_md), "sourceCwd": str(db), "sourceSessionId": "foreign-session",
                }), encoding="utf-8")
                local_b, claude_b, trace_b, _ = _write_mock_shims(db, {
                    "orchestrate": {
                        "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": True}},
                        "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b, "from_name": "Acct-A", "target_name": "Acct-B", "reason": "rate_limited",
                                         "handoff_md_path": str(foreign_md), "handoff_json_path": str(foreign_json)},
                    },
                    "claude_runs": [
                        {"exit_code": 1, "write_files": {".claude/sessions/99998.json": sessions_file_b, f".claude/projects/{slug}/sess-clean-2.jsonl": transcript_b}},
                        {"exit_code": 0, "stdout": "fresh interactive ok\n"},
                    ],
                })
                env_b = _mock_env(home, local_b, claude_b, APPDATA=str(appdata))
                res_b = _run_ps(ps_exe, RELAY_PS1, ["--model", "sonnet"], env_b, work)
                self.assertEqual(res_b.returncode, 0, res_b.stderr + "\n" + res_b.stdout)
                tr_b = json.loads(trace_b.read_text(encoding="utf-8"))
                argv_b = tr_b["claude_calls"][1]["argv"]
                for banned in ("--resume", "--session-id", "--continue", "--fork-session"):
                    self.assertNotIn(banned, argv_b)
                self.assertEqual(argv_b[:2], ["--model", "sonnet"])
                self.assertIn("--append-system-prompt", argv_b)
                self.assertEqual(argv_b[-2:], ["--", CLEAN_CONT_PROMPT])
                local_md = handoff_dir / "latest-handoff.md"
                self.assertTrue(local_md.is_file())
                note_b = argv_b[argv_b.index("--append-system-prompt") + 1]
                self.assertIn("checkpoint.md", note_b)
                self.assertNotIn("ai.local.claude-local", note_b)
                for forbidden in (*SENSITIVE_MODEL_MARKERS, "Acct-A", "Acct-B"):
                    self.assertNotIn(forbidden, note_b, f"note_b leaked {forbidden!r}: {note_b}")
                staged_text_b = tr_b["claude_calls"][1].get("staged_checkpoint_text") or ""
                self.assertNotIn("Foreign workspace checkpoint", staged_text_b)
                self.assertIn("Refactor module", staged_text_b)
                self.assertIn("Refactored parser", staged_text_b)
                self.assertIn("src/parser.py", staged_text_b)
                md_text = local_md.read_text(encoding="utf-8")
                self.assertIn("# Local workspace checkpoint", md_text)
                self.assertIn("auto-memory (MEMORY.md / memory/)", md_text)
                self.assertIn("Refactor module", md_text)
                self.assertIn("Refactored parser", md_text)
                self.assertIn("src/parser.py", md_text)
                self.assertNotIn("\r", md_text)
                for secret in (*secrets, *SENSITIVE_MODEL_MARKERS, "Acct-A", "Acct-B"):
                    self.assertNotIn(secret, md_text, f"{secret} leaked into latest-handoff.md")
                    self.assertNotIn(secret, staged_text_b, f"{secret} leaked into staged checkpoint.md")
                    self.assertFalse(any(secret in tok for tok in argv_b), f"{secret} leaked into argv")
                self.assertNotIn("Agent(resume", md_text)
                self.assertNotIn(str(home), md_text)

                # --- C. Same account (from == target): --resume is preserved, no handoff injection ---
                dc = root / "same_account"
                dc.mkdir()
                sessions_file_c = json.dumps({"pid": 99997, "sessionId": "sess-clean-3", "cwd": str(work)})
                transcript_c = transcript.replace("sess-clean-1", "sess-clean-3")
                local_c, claude_c, trace_c, _ = _write_mock_shims(dc, {
                    "orchestrate": {
                        "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": False}},
                        "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_a, "from_name": "Acct-A", "target_name": "Acct-A", "reason": "rested"},
                    },
                    "claude_runs": [
                        {"exit_code": 1, "write_files": {".claude/sessions/99997.json": sessions_file_c, f".claude/projects/{slug}/sess-clean-3.jsonl": transcript_c}},
                        {"exit_code": 0, "stdout": "same account resumed\n"},
                    ],
                })
                res_c = _run_ps(ps_exe, RELAY_PS1, ["--print", "start task"], _mock_env(home, local_c, claude_c, APPDATA=str(appdata)), work)
                self.assertEqual(res_c.returncode, 0, res_c.stderr + "\n" + res_c.stdout)
                tr_c = json.loads(trace_c.read_text(encoding="utf-8"))
                self.assertEqual(tr_c["claude_calls"][1]["argv"], ["--resume", "sess-clean-3"])

        # Static guard: both env-scrub lists remove CLAUDE_CONFIG_DIR.
        relay_text = RELAY_PS1.read_text(encoding="utf-8-sig")
        for fn in ("function Invoke-ClaudeRelayChild", "function Stop-ClaudeDaemonIfAlive"):
            start = relay_text.index(fn)
            body = relay_text[start:start + 3500]
            self.assertIn("'CLAUDE_CONFIG_DIR'", body, f"{fn} must scrub CLAUDE_CONFIG_DIR")

    def test_relay_fork_resume_opt_in_warns_and_sanitizes_forked_transcript_copy(self):
        shells = [s for s in (shutil.which("pwsh"), shutil.which("powershell.exe")) if s]
        id_a, id_b = "a" * 32, "b" * 32
        for idx, ps_exe in enumerate(shells):
            with self.subTest(shell=Path(ps_exe).name), tempfile.TemporaryDirectory(prefix="cl-fork-") as tmp:
                root = Path(tmp)
                home, work = root / "home", root / "work"
                home.mkdir()
                work.mkdir()
                slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
                proj_dir = home / ".claude" / "projects" / slug
                transcript_lines = [
                    {"type": "session-owner", "accountUuid": "acc-uuid-fork", "organizationUuid": "org-uuid-fork"},
                    {"type": "user", "sessionId": "sess-fork-1", "credential_org": "org-cred-x", "message": {"role": "user", "content": "<system-reminder>\nlogged in as person@example.invalid\n</system-reminder>\nDo the task"}},
                    {"type": "assistant", "sessionId": "sess-fork-1", "message": {"role": "assistant", "content": [
                        {"type": "thinking", "thinking": "private-chain", "signature": "SIG-FORK"},
                        {"type": "redacted_thinking", "data": "REDACTED-BLOB"},
                        {"type": "text", "text": "visible work", "signature": "SIG-TEXT"},
                    ]}},
                    {"type": "attachment", "sessionId": "sess-fork-1", "profile": {"emailAddress": "person@example.invalid", "keep": "ok"}},
                    {"type": "assistant", "isApiErrorMessage": True, "error": "rate_limit", "message": {"content": "You've hit your limit"}},
                ]
                transcript = "\n".join(json.dumps(row) for row in transcript_lines) + "\n"
                sessions_file = json.dumps({"pid": 99999, "sessionId": "sess-fork-1", "cwd": str(work)})
                cfg_driven = idx % 2 == 1
                status_cfg = {"autoContinueOnRelay": True}
                if cfg_driven:
                    status_cfg["relayHandoffMode"] = "fork_resume"
                local_cmd, claude_cmd, trace_file, _ = _write_mock_shims(root, {
                    "orchestrate": {
                        "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": status_cfg},
                        "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b, "from_name": "Acct-A", "target_name": "Acct-B", "reason": "rate_limited"},
                    },
                    "claude_runs": [
                        {"exit_code": 1, "write_files": {".claude/sessions/99999.json": sessions_file, f".claude/projects/{slug}/sess-fork-1.jsonl": transcript}},
                        {"exit_code": 0, "stdout": "forked ok\n", "capture_globs": [f".claude/projects/{slug}/*.jsonl"]},
                    ],
                })
                env = _mock_env(home, local_cmd, claude_cmd, APPDATA=str(root / "appdata"))
                args = ["-p", "start task"]
                if not cfg_driven:
                    args = ["-AutoContinue:$false", "-HandoffMode", "fork_resume", *args]
                res = _run_ps(ps_exe, RELAY_PS1, args, env, work)
                self.assertEqual(res.returncode, 0, res.stderr + "\n" + res.stdout)
                self.assertIn("anti-ban risk", res.stderr)
                self.assertIn("fork_resume", res.stderr)
                tr = json.loads(trace_file.read_text(encoding="utf-8"))
                self.assertEqual(len(tr["claude_calls"]), 2)
                argv = tr["claude_calls"][1]["argv"]
                self.assertEqual(argv[0], "--resume")
                scrubbed_id = argv[1]
                self.assertNotEqual(scrubbed_id, "sess-fork-1")
                self.assertRegex(scrubbed_id, r"^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$")
                self.assertEqual(argv[2:4], ["--fork-session", "-p"])
                self.assertNotIn("--append-system-prompt", argv)
                self.assertEqual(argv[-2:], ["--", DEFAULT_CONT_PROMPT])
                switch = next(call for call in tr["orchestrate_calls"] if call["op"] == "relay_switch")
                self.assertEqual(Path(switch["cwd"]), work)
                self.assertEqual(switch["session_id"], "sess-fork-1")
                self.assertIsNone(tr["claude_calls"][1]["env"]["CLAUDE_CONFIG_DIR"])

                captured = tr["claude_calls"][1]["captured_files"]
                scrubbed_key = next(k for k in captured if k.endswith(f"{scrubbed_id}.jsonl"))
                scrubbed = captured[scrubbed_key]
                for marker in (
                    "thinking", "redacted_thinking", "signature", "SIG-FORK", "SIG-TEXT", "REDACTED-BLOB", "private-chain",
                    "session-owner", "accountUuid", "organizationUuid", "acc-uuid-fork", "org-uuid-fork",
                    "credential_org", "org-cred-x", "emailAddress", "person@example.invalid", "isApiErrorMessage",
                ):
                    self.assertNotIn(marker, scrubbed, f"{marker} must be stripped from the forked transcript copy")
                self.assertIn("Do the task", scrubbed)
                self.assertIn("visible work", scrubbed)
                self.assertIn('"keep"', scrubbed)
                self.assertNotIn("sess-fork-1", scrubbed, "old sessionId must be rewritten")
                self.assertIn(scrubbed_id, scrubbed)
                self.assertNotIn("\r", scrubbed)

                # Original transcript untouched; temporary scrubbed copy removed afterwards.
                self.assertEqual((proj_dir / "sess-fork-1.jsonl").read_text(encoding="utf-8"), transcript)
                self.assertEqual(sorted(p.name for p in proj_dir.glob("*.jsonl")), ["sess-fork-1.jsonl"])

    def test_relay_anti_ban_breather_range_and_invalid_handoff_mode(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        id_a, id_b = "a" * 32, "b" * 32
        with tempfile.TemporaryDirectory(prefix="cl-breather-") as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            home.mkdir()
            work.mkdir()
            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
            rate_jsonl = json.dumps({"type": "assistant", "isApiErrorMessage": True, "error": "rate_limit", "message": {"content": "You've hit your limit"}}) + "\n"
            local_cmd, claude_cmd, trace_file, _ = _write_mock_shims(root, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": False}},
                    "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b, "from_name": "Acct-A", "target_name": "Acct-B", "reason": "rate_limited"},
                },
                "claude_runs": [
                    {"exit_code": 1, "write_files": {".claude/sessions/99999.json": json.dumps({"pid": 99999, "sessionId": "sess-br-1", "cwd": str(work)}), f".claude/projects/{slug}/sess-br-1.jsonl": rate_jsonl}},
                    {"exit_code": 0, "stdout": "after breather\n"},
                ],
            })
            env = _mock_env(home, local_cmd, claude_cmd, CLAUDE_RELAY_TEST_FAST="0")
            start = time.monotonic()
            res = _run_ps(ps_exe, RELAY_PS1, ["--print", "go"], env, work)
            elapsed = time.monotonic() - start
            self.assertEqual(res.returncode, 0, res.stderr + "\n" + res.stdout)
            m = re.search(r"Anti-ban breather: waiting (\d+)[.,](\d)s", res.stdout)
            self.assertIsNotNone(m, res.stdout)
            waited = float(f"{m.group(1)}.{m.group(2)}")
            self.assertGreaterEqual(waited, 6.0)
            self.assertLessEqual(waited, 15.0)
            self.assertGreaterEqual(elapsed, waited - 0.5)

            # The breather happens BEFORE the relay_switch call and the account-B launch.
            tr = json.loads(trace_file.read_text(encoding="utf-8"))
            self.assertEqual(len(tr["claude_calls"]), 2)

            bad = _run_ps(ps_exe, RELAY_PS1, ["-HandoffMode", "resume_everything", "--print", "go"], _mock_env(home, local_cmd, claude_cmd), work)
            self.assertNotEqual(bad.returncode, 0)
            self.assertIn("Invalid -HandoffMode", bad.stdout + bad.stderr)

    def test_relay_conin_raw_mode_guard_sleep_checks_and_bg_grace_window(self):
        relay_text = RELAY_PS1.read_text(encoding="utf-8-sig")
        self.assertIn("if ((mode & 0x0006u) != 0u) return false;", relay_text)
        self.assertIn("public static bool IsConsoleInRawMode()", relay_text)
        self.assertIn("function Test-ConsoleRawMode", relay_text)
        self.assertIn("function Wait-RelayProcessAliveMs", relay_text)
        self.assertIn("Send-ConsolePhasedExitCommand -SendSecondEscape $sawAutoContinueNotice -ChildProcess $proc", relay_text)
        self.assertIn("Console returned to cooked mode; waiting for claude.exe to exit...", relay_text)
        inject = relay_text.split("function Send-ConsolePhasedExitCommand", 1)[1].split("\nfunction ", 1)[0]
        self.assertEqual(inject.count("::TrySendStandaloneEscape()"), 1)
        live = relay_text.split("function Invoke-ClaudeRelayChild", 1)[1].split("\nfunction ", 1)[0]
        self.assertNotIn("Write-Host", live)
        self.assertEqual(live.count("Write-LiveRelayNotice -Message"), 9)
        self.assertIn("[Console]::Title = $originalConsoleTitle", live)
        self.assertIn("$bgChoiceGraceUntilUtc = [DateTime]::UtcNow.AddMilliseconds(4000)", relay_text)

        start = relay_text.index("function Initialize-ConsoleInputInjectorType")
        end = relay_text.index("function Test-ConsoleRawMode")
        fn_block = relay_text[start:end]
        for ps_exe in [s for s in (shutil.which("pwsh"), shutil.which("powershell.exe")) if s]:
            with self.subTest(shell=Path(ps_exe).name):
                cmd = (
                    fn_block
                    + "\nInitialize-ConsoleInputInjectorType\n"
                    + "$raw = [ClaudeLocal.ConsoleInputInjector]::IsConsoleInRawMode()\n"
                    + "$sent = [ClaudeLocal.ConsoleInputInjector]::TrySendClearDraft()\n"
                    + 'Write-Output ("RAW=" + $raw + ";SENT=" + $sent)\n'
                )
                proc = subprocess.run([ps_exe, "-NoProfile", "-Command", cmd], capture_output=True, text=True, encoding="utf-8")
                self.assertEqual(proc.returncode, 0, proc.stderr + "\n" + proc.stdout)
                self.assertIn("RAW=False;SENT=False", proc.stdout)

    def test_relay_continued_in_synthetic_filter_and_parent_first_cross_handoff(self):
        shells = [s for s in (shutil.which("pwsh"), shutil.which("powershell.exe")) if s]
        relay_text = RELAY_PS1.read_text(encoding="utf-8-sig")
        safe_start = relay_text.index("function Get-SafeProp")
        safe_end = relay_text.index("function Get-UserHomeDir")
        turns_start = relay_text.index("function Test-SessionJsonlHasTurns")
        turns_end = relay_text.index("function Get-InitialSessionArg")
        helper_src = relay_text[safe_start:safe_end] + "\n" + relay_text[turns_start:turns_end]

        for ps_exe in shells:
            with self.subTest(phase="unit", shell=Path(ps_exe).name), tempfile.TemporaryDirectory(prefix="cl-turns-") as tmp:
                root = Path(tmp)
                files = {
                    "err_only": [json.dumps({"type": "assistant", "isApiErrorMessage": True, "error": "rate_limit", "message": {"role": "assistant", "content": "You've hit your limit"}})],
                    "synth_only": [json.dumps({"type": "assistant", "message": {"role": "assistant", "model": "<synthetic>", "content": [{"type": "text", "text": "No quota"}]}})],
                    "thinking_only": [json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "thinking", "thinking": "hidden only"}]}})],
                    "blank_user": [json.dumps({"type": "user", "message": {"role": "user", "content": "   "}})],
                    "real_text": [json.dumps({"type": "user", "message": {"role": "user", "content": "Real user request"}})],
                    "real_tool": [json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "tool_use", "id": "toolu_01", "name": "Read", "input": {"file_path": "a.py"}}]}})],
                }
                checks = []
                for name, rows in files.items():
                    p = root / f"{name}.jsonl"
                    p.write_text("\n".join(rows) + "\n", encoding="utf-8")
                    checks.append(f'Write-Output ("{name}=" + (Test-SessionJsonlHasTurns \'{p.as_posix()}\'))')
                script = helper_src + "\n" + "\n".join(checks) + "\n"
                out = subprocess.run([ps_exe, "-NoProfile", "-Command", script], capture_output=True, text=True, encoding="utf-8")
                self.assertEqual(out.returncode, 0, out.stderr + "\n" + out.stdout)
                for false_name in ("err_only", "synth_only", "thinking_only", "blank_user"):
                    self.assertIn(f"{false_name}=False", out.stdout, out.stdout)
                for true_name in ("real_text", "real_tool"):
                    self.assertIn(f"{true_name}=True", out.stdout, out.stdout)

        id_a, id_b = "a" * 32, "b" * 32
        ps_exe = shells[0]
        with tempfile.TemporaryDirectory(prefix="cl-parent-handoff-") as tmp:
            root = Path(tmp)
            work = root / "work"
            work.mkdir()
            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
            parent_transcript = "\n".join([
                json.dumps({"type": "user", "sessionId": "sess-parent-1", "message": {"role": "user", "content": "PARENT_TASK_GOAL refactor core"}}),
                json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [
                    {"type": "text", "text": "Edited parent file"},
                    {"type": "tool_use", "id": "toolu_p1", "name": "Edit", "input": {"file_path": str(work / "src" / "parent_file.py")}},
                ]}}),
                json.dumps({"type": "assistant", "isApiErrorMessage": True, "error": "rate_limit", "message": {"content": "You've hit your limit"}}),
                json.dumps({"type": "continued-in", "continuedInSessionId": "sess-child-1"}),
            ]) + "\n"
            child_transcript = json.dumps({"type": "user", "sessionId": "sess-child-1", "message": {"role": "user", "content": "CHILD_TINY_MSG"}}) + "\n"
            synth_child_transcript = json.dumps({"type": "assistant", "isApiErrorMessage": True, "error": "rate_limit", "message": {"role": "assistant", "model": "<synthetic>", "content": "API Error"}}) + "\n"
            sess_json = json.dumps({"pid": 99999, "sessionId": "sess-parent-1", "cwd": str(work)})

            # A. Cross-account clean_handoff picks rich parent transcript over continued-in child.
            da = root / "cross_clean"
            ha, app_a = da / "home", da / "appdata"
            ha.mkdir(parents=True)
            la, ca, _, _ = _write_mock_shims(da, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": False}},
                    "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b, "from_name": "A", "target_name": "B", "reason": "rate_limited"},
                },
                "claude_runs": [
                    {"exit_code": 1, "write_files": {
                        ".claude/sessions/99999.json": sess_json,
                        f".claude/projects/{slug}/sess-parent-1.jsonl": parent_transcript,
                        f".claude/projects/{slug}/sess-child-1.jsonl": child_transcript,
                    }},
                    {"exit_code": 0, "stdout": "ok\n"},
                ],
            })
            ra = _run_ps(ps_exe, RELAY_PS1, ["--print", "start"], _mock_env(ha, la, ca, APPDATA=str(app_a)), work)
            self.assertEqual(ra.returncode, 0, ra.stderr + "\n" + ra.stdout)
            md_text = (app_a / "ai.local.claude-local" / "handoff" / "latest-handoff.md").read_text(encoding="utf-8")
            self.assertIn("PARENT_TASK_GOAL", md_text)
            self.assertIn("src/parent_file.py", md_text)
            self.assertNotIn("CHILD_TINY_MSG", md_text)
            self.assertNotIn("sess-parent-1", md_text)
            self.assertNotIn("sess-child-1", md_text)

            # B. Cross-account fork_resume also forks parent transcript (not child).
            db = root / "cross_fork"
            hb, app_b = db / "home", db / "appdata"
            hb.mkdir(parents=True)
            lb, cb, tb, _ = _write_mock_shims(db, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": True}},
                    "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b, "from_name": "A", "target_name": "B", "reason": "rate_limited"},
                },
                "claude_runs": [
                    {"exit_code": 1, "write_files": {
                        ".claude/sessions/99999.json": sess_json,
                        f".claude/projects/{slug}/sess-parent-1.jsonl": parent_transcript,
                        f".claude/projects/{slug}/sess-child-1.jsonl": child_transcript,
                    }},
                    {"exit_code": 0, "stdout": "ok\n", "capture_globs": [f".claude/projects/{slug}/*.jsonl"]},
                ],
            })
            rb = _run_ps(ps_exe, RELAY_PS1, ["-HandoffMode", "fork_resume", "--print", "start"], _mock_env(hb, lb, cb, APPDATA=str(app_b)), work)
            self.assertEqual(rb.returncode, 0, rb.stderr + "\n" + rb.stdout)
            tr_b = json.loads(tb.read_text(encoding="utf-8"))
            fork_id = tr_b["claude_calls"][1]["argv"][1]
            fork_text = tr_b["claude_calls"][1]["captured_files"][f".claude/projects/{slug}/{fork_id}.jsonl"]
            self.assertIn("PARENT_TASK_GOAL", fork_text)
            self.assertNotIn("CHILD_TINY_MSG", fork_text)

            # C. Same-account preserves --resume sess-child-1 when child has genuine turns.
            dc = root / "same_valid_child"
            hc, app_c = dc / "home", dc / "appdata"
            hc.mkdir(parents=True)
            lc, cc, tc, _ = _write_mock_shims(dc, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": False}},
                    "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_a, "from_name": "A", "target_name": "A", "reason": "rested"},
                },
                "claude_runs": [
                    {"exit_code": 1, "write_files": {
                        ".claude/sessions/99999.json": sess_json,
                        f".claude/projects/{slug}/sess-parent-1.jsonl": parent_transcript,
                        f".claude/projects/{slug}/sess-child-1.jsonl": child_transcript,
                    }},
                    {"exit_code": 0, "stdout": "ok\n"},
                ],
            })
            rc = _run_ps(ps_exe, RELAY_PS1, ["--print", "start"], _mock_env(hc, lc, cc, APPDATA=str(app_c)), work)
            self.assertEqual(rc.returncode, 0, rc.stderr + "\n" + rc.stdout)
            tr_c = json.loads(tc.read_text(encoding="utf-8"))
            self.assertEqual(tr_c["claude_calls"][1]["argv"][:2], ["--resume", "sess-child-1"])

            # D. Same-account ignores synthetic-only continued-in shell and stays on sess-parent-1.
            dd = root / "same_synth_child"
            hd, app_d = dd / "home", dd / "appdata"
            hd.mkdir(parents=True)
            ld, cd, td, _ = _write_mock_shims(dd, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": False}},
                    "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_a, "from_name": "A", "target_name": "A", "reason": "rested"},
                },
                "claude_runs": [
                    {"exit_code": 1, "write_files": {
                        ".claude/sessions/99999.json": sess_json,
                        f".claude/projects/{slug}/sess-parent-1.jsonl": parent_transcript,
                        f".claude/projects/{slug}/sess-child-1.jsonl": synth_child_transcript,
                    }},
                    {"exit_code": 0, "stdout": "ok\n"},
                ],
            })
            rd = _run_ps(ps_exe, RELAY_PS1, ["--print", "start"], _mock_env(hd, ld, cd, APPDATA=str(app_d)), work)
            self.assertEqual(rd.returncode, 0, rd.stderr + "\n" + rd.stdout)
            tr_d = json.loads(td.read_text(encoding="utf-8"))
            self.assertEqual(tr_d["claude_calls"][1]["argv"][:2], ["--resume", "sess-parent-1"])

    def test_relay_post_relay_rapid_exit_single_fallback_and_diagnostics(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        id_a, id_b = "a" * 32, "b" * 32
        with tempfile.TemporaryDirectory(prefix="cl-rapid-fb-") as tmp:
            root = Path(tmp)
            work = root / "work"
            work.mkdir()
            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
            parent_transcript = "\n".join([
                json.dumps({"type": "user", "sessionId": "sess-fb-parent", "message": {"role": "user", "content": "FALLBACK_TASK"}}),
                json.dumps({"type": "assistant", "isApiErrorMessage": True, "error": "rate_limit", "message": {"content": "You've hit your limit"}}),
                json.dumps({"type": "continued-in", "continuedInSessionId": "sess-fb-child"}),
            ]) + "\n"
            child_transcript = json.dumps({"type": "user", "sessionId": "sess-fb-child", "message": {"role": "user", "content": "valid child"}}) + "\n"
            sess_json = json.dumps({"pid": 99999, "sessionId": "sess-fb-parent", "cwd": str(work)})

            # A. Same-account continued-in rapid failure (<10s, exit!=0) falls back once to parent and succeeds.
            da = root / "fb_same_ok"
            ha, app_a = da / "home", da / "appdata"
            ha.mkdir(parents=True)
            la, ca, ta, _ = _write_mock_shims(da, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": False}},
                    "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_a, "from_name": "A", "target_name": "A", "reason": "rested"},
                },
                "claude_runs": [
                    {"exit_code": 1, "write_files": {
                        ".claude/sessions/99999.json": sess_json,
                        f".claude/projects/{slug}/sess-fb-parent.jsonl": parent_transcript,
                        f".claude/projects/{slug}/sess-fb-child.jsonl": child_transcript,
                    }},
                    {"exit_code": 1, "stderr": "No conversation found with session ID\n"},
                    {"exit_code": 0, "stdout": "parent fallback ok\n"},
                ],
            })
            ra = _run_ps(ps_exe, RELAY_PS1, ["--print", "go"], _mock_env(ha, la, ca, APPDATA=str(app_a)), work)
            self.assertEqual(ra.returncode, 0, ra.stderr + "\n" + ra.stdout)
            self.assertIn("falling back once to parent session (sess-fb-parent)", ra.stdout)
            tr_a = json.loads(ta.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_a["claude_calls"]), 3)
            self.assertEqual(tr_a["claude_calls"][1]["argv"][:2], ["--resume", "sess-fb-child"])
            self.assertEqual(tr_a["claude_calls"][2]["argv"][:2], ["--resume", "sess-fb-parent"])

            # B. Fallback itself also failing rapidly prints diagnostics & stops cleanly (no loop).
            db = root / "fb_same_fail"
            hb, app_b = db / "home", db / "appdata"
            hb.mkdir(parents=True)
            lb, cb, tb, _ = _write_mock_shims(db, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": False}},
                    "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_a, "from_name": "A", "target_name": "A", "reason": "rested"},
                },
                "claude_runs": [
                    {"exit_code": 1, "write_files": {
                        ".claude/sessions/99999.json": sess_json,
                        f".claude/projects/{slug}/sess-fb-parent.jsonl": parent_transcript,
                        f".claude/projects/{slug}/sess-fb-child.jsonl": child_transcript,
                    }},
                    {"exit_code": 1},
                    {"exit_code": 2},
                ],
            })
            rb = _run_ps(ps_exe, RELAY_PS1, ["--print", "go"], _mock_env(hb, lb, cb, APPDATA=str(app_b)), work)
            self.assertEqual(rb.returncode, 2, rb.stderr + "\n" + rb.stdout)
            self.assertIn("Post-relay session exited rapidly", rb.stdout)
            self.assertIn("cr --resume sess-fb-parent", rb.stdout)
            self.assertEqual(len(json.loads(tb.read_text(encoding="utf-8"))["claude_calls"]), 3)

            # C. Cross-account fork_resume rapid failure falls back once to clean_handoff and succeeds.
            dc = root / "fb_fork_ok"
            hc, app_c = dc / "home", dc / "appdata"
            hc.mkdir(parents=True)
            lc, cc, tc, _ = _write_mock_shims(dc, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": True}},
                    "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b, "from_name": "A", "target_name": "B", "reason": "rate_limited"},
                },
                "claude_runs": [
                    {"exit_code": 1, "write_files": {
                        ".claude/sessions/99999.json": sess_json,
                        f".claude/projects/{slug}/sess-fb-parent.jsonl": parent_transcript,
                    }},
                    {"exit_code": 1},
                    {"exit_code": 0, "stdout": "clean fallback ok\n"},
                ],
            })
            rc = _run_ps(ps_exe, RELAY_PS1, ["-HandoffMode", "fork_resume", "--print", "go"], _mock_env(hc, lc, cc, APPDATA=str(app_c)), work)
            self.assertEqual(rc.returncode, 0, rc.stderr + "\n" + rc.stdout)
            self.assertIn("Cross-account fork_resume exited rapidly", rc.stdout)
            self.assertIn("falling back once to clean_handoff", rc.stdout)
            tr_c = json.loads(tc.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_c["claude_calls"]), 3)
            self.assertIn("--fork-session", tr_c["claude_calls"][1]["argv"])
            argv2 = tr_c["claude_calls"][2]["argv"]
            self.assertNotIn("--resume", argv2)
            self.assertNotIn("--fork-session", argv2)
            self.assertIn("--append-system-prompt", argv2)

            # D. clean_handoff rapid failure emits diagnostic + handoff recovery hint without infinite retry.
            dd = root / "fb_clean_fail"
            hd, app_d = dd / "home", dd / "appdata"
            hd.mkdir(parents=True)
            ld, cd, td, _ = _write_mock_shims(dd, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": False}},
                    "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b, "from_name": "A", "target_name": "B", "reason": "rate_limited"},
                },
                "claude_runs": [
                    {"exit_code": 1, "write_files": {
                        ".claude/sessions/99999.json": sess_json,
                        f".claude/projects/{slug}/sess-fb-parent.jsonl": parent_transcript,
                    }},
                    {"exit_code": 3},
                ],
            })
            rd = _run_ps(ps_exe, RELAY_PS1, ["--print", "go"], _mock_env(hd, ld, cd, APPDATA=str(app_d)), work)
            self.assertEqual(rd.returncode, 3, rd.stderr + "\n" + rd.stdout)
            self.assertIn("Post-relay session exited rapidly (mode=clean_handoff, exit=3", rd.stdout)
            self.assertIn("latest-handoff.md", rd.stdout)
            self.assertEqual(len(json.loads(td.read_text(encoding="utf-8"))["claude_calls"]), 2)

    def test_relay_hotupdate_disk_drift_warning_emits_once(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        id_a, id_b = "a" * 32, "b" * 32
        relay_bytes = RELAY_PS1.read_bytes()
        updated_bytes = relay_bytes + b"\n# simulated hotupdate\n"

        with tempfile.TemporaryDirectory(prefix="cl-drift-") as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            home.mkdir()
            work.mkdir()
            temp_relay = root / "claude-relay.ps1"
            temp_relay.write_bytes(relay_bytes)
            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
            rate_jsonl = json.dumps({"type": "assistant", "isApiErrorMessage": True, "error": "rate_limit", "message": {"content": "You've hit your limit"}}) + "\n"

            # A. Updated on disk during Run 0 -> warning emitted exactly once across switch + Run 1 exit.
            d1 = root / "drifted"
            d1.mkdir()
            l1, c1, _, _ = _write_mock_shims(d1, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": False}},
                    "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b, "from_name": "A", "target_name": "B", "reason": "rate_limited"},
                },
                "claude_runs": [
                    {"exit_code": 1, "write_files": {
                        ".claude/sessions/99999.json": json.dumps({"pid": 99999, "sessionId": "sess-drift-1", "cwd": str(work)}),
                        f".claude/projects/{slug}/sess-drift-1.jsonl": rate_jsonl,
                        str(temp_relay): updated_bytes.decode("utf-8-sig"),
                    }},
                    {"exit_code": 0, "stdout": "done\n"},
                ],
            })
            r1 = _run_ps(ps_exe, temp_relay, ["--print", "go"], _mock_env(home, l1, c1), work)
            self.assertEqual(r1.returncode, 0, r1.stderr + "\n" + r1.stdout)
            self.assertEqual(r1.stdout.count("NOTICE: claude-relay.ps1 on disk was updated"), 1, r1.stdout)

            # B. Untouched on disk -> no drift notice.
            temp_relay.write_bytes(relay_bytes)
            d2 = root / "clean"
            d2.mkdir()
            l2, c2, _, _ = _write_mock_shims(d2, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": False}},
                },
                "claude_runs": [{"exit_code": 0, "stdout": "ok\n"}],
            })
            r2 = _run_ps(ps_exe, temp_relay, ["--print", "go"], _mock_env(home, l2, c2), work)
            self.assertEqual(r2.returncode, 0, r2.stderr + "\n" + r2.stdout)
            self.assertNotIn("NOTICE: claude-relay.ps1 on disk was updated", r2.stdout)

    def test_relay_ignores_api_request_blob_and_prose_rate_limit_false_positives(self):
        shells = [s for s in (shutil.which("pwsh"), shutil.which("powershell.exe")) if s]
        assert shells
        ps_exe = shells[0]
        relay_text = RELAY_PS1.read_text(encoding="utf-8-sig")
        safe_start = relay_text.index("function Get-SafeProp")
        safe_end = relay_text.index("function Get-UserHomeDir")
        entry_start = relay_text.index("function Get-EntryText")
        entry_end = relay_text.index("function Test-SessionJsonlHasTurns")
        cls_start = relay_text.index("function Classify-SubagentTranscript")
        cls_end = relay_text.index("function Get-InterruptedSubagentsSummary")
        helper_src = (
            relay_text[safe_start:safe_end]
            + "\n"
            + relay_text[entry_start:entry_end]
            + "\n"
            + relay_text[cls_start:cls_end]
        )

        # 0. Unit check across available PowerShell editions: api-request-blob & healthy prose vs synthetic 429
        for sh in shells:
            with self.subTest(phase="unit", shell=Path(sh).name), tempfile.TemporaryDirectory(prefix="cl-fp-unit-") as tmp:
                root = Path(tmp)
                blob_only = root / "blob_and_prose.jsonl"
                blob_only.write_text(
                    "\n".join([
                        json.dumps({
                            "type": "user",
                            "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t0", "content": "cut off twice by the 5-hour limit"}]},
                        }),
                        json.dumps({
                            "type": "api-request-blob",
                            "sessionId": "s1",
                            "hash": "h1",
                            "message": {
                                "role": "user",
                                "content": [
                                    {"type": "tool_use", "id": "tu_blob", "name": "Read", "input": {"file_path": "mem.md"}},
                                    {"type": "tool_result", "tool_use_id": "t0", "content": "5-hour limit HTTP 429 rate_limit_error"},
                                ],
                            },
                        }),
                        json.dumps({
                            "type": "assistant",
                            "message": {
                                "role": "assistant",
                                "model": "claude-opus-5-5",
                                "content": [{"type": "text", "text": "Discussing 5-hour limit, HTTP 429, rate_limit_error, overloaded_error, and continuing automatically in documentation."}],
                            },
                        }),
                        json.dumps({
                            "type": "api-request-blob",
                            "sessionId": "s1",
                            "message": {"role": "user", "content": "Usage limit reached · continuing automatically at 11pm"},
                        }),
                        '{"type":"api-request-blob","message":{"role":"user","content":"5-hour limit',
                    ]) + "\n",
                    encoding="utf-8",
                )
                synth_err = root / "synth_err.jsonl"
                synth_err.write_text(
                    "\n".join([
                        json.dumps({
                            "type": "assistant",
                            "isApiErrorMessage": True,
                            "error": "rate_limit",
                            "apiErrorStatus": 429,
                            "message": {"role": "assistant", "model": "<synthetic>", "content": [{"type": "text", "text": "You've hit your 5-hour limit · resets 5pm"}]},
                        }),
                        json.dumps({
                            "type": "system",
                            "subtype": "informational",
                            "content": "Usage limit reached · continuing automatically at 5pm · esc to cancel",
                        }),
                    ]) + "\n",
                    encoding="utf-8",
                )
                sub_blob = root / "sub_blob.jsonl"
                sub_blob.write_text(
                    "\n".join([
                        json.dumps({
                            "type": "user",
                            "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "ok"}]},
                        }),
                        json.dumps({
                            "type": "api-request-blob",
                            "message": {"role": "user", "content": "5-hour limit 429 rate_limit"},
                        }),
                        json.dumps({
                            "type": "assistant",
                            "message": {"role": "assistant", "model": "claude-opus-5-5", "content": [{"type": "text", "text": "No 429 rate_limit occurred here."}]},
                        }),
                    ]) + "\n",
                    encoding="utf-8",
                )
                ps_check = "\n".join([
                    helper_src,
                    f'Write-Output ("fp_rl=" + (Test-SingleJsonlRateLimited -JsonlPath \'{blob_only.as_posix()}\'))',
                    f'Write-Output ("fp_ac=" + (Test-TranscriptAutoContinueNotice -JsonlPath \'{blob_only.as_posix()}\'))',
                    f'Write-Output ("fp_tu=" + (Test-TranscriptHasPendingToolUse -JsonlPath \'{blob_only.as_posix()}\'))',
                    f'Write-Output ("fp_sub=" + (Classify-SubagentTranscript -JsonlPath \'{sub_blob.as_posix()}\'))',
                    f'Write-Output ("tp_rl=" + (Test-SingleJsonlRateLimited -JsonlPath \'{synth_err.as_posix()}\'))',
                    f'Write-Output ("tp_ac=" + (Test-TranscriptAutoContinueNotice -JsonlPath \'{synth_err.as_posix()}\'))',
                ])
                res_u = subprocess.run([sh, "-NoProfile", "-Command", ps_check], capture_output=True, text=True, encoding="utf-8")
                self.assertEqual(res_u.returncode, 0, res_u.stderr + "\n" + res_u.stdout)
                self.assertIn("fp_rl=False", res_u.stdout, res_u.stdout)
                self.assertIn("fp_ac=False", res_u.stdout, res_u.stdout)
                self.assertIn("fp_tu=False", res_u.stdout, res_u.stdout)
                self.assertIn("fp_sub=interrupted", res_u.stdout, res_u.stdout)
                self.assertIn("tp_rl=True", res_u.stdout, res_u.stdout)
                self.assertIn("tp_ac=True", res_u.stdout, res_u.stdout)

        id_a, id_b = "a" * 32, "b" * 32

        # 1. Live -AutoContinue session with api-request-blob + prose + Stop prose must NOT relay
        with tempfile.TemporaryDirectory(prefix="cl-fp-live-") as tmp:
            root = Path(tmp)
            home, work = root / "home_1", root / "work"
            (home / ".claude" / "agents").mkdir(parents=True)
            (home / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            work.mkdir()
            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
            transcript_fp = "\n".join([
                json.dumps({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t0", "content": "cut off twice by the 5-hour limit and the notification said failed"}]}}),
                json.dumps({
                    "type": "api-request-blob",
                    "sessionId": "sess-fp-live",
                    "hash": "deadbeef",
                    "message": {
                        "role": "user",
                        "content": [
                            {"type": "tool_use", "id": "tu_pending_in_blob", "name": "Read", "input": {"file_path": "a.txt"}},
                            {"type": "tool_result", "tool_use_id": "t0", "content": "cut off twice by the 5-hour limit"},
                        ],
                    },
                }),
                json.dumps({
                    "type": "assistant",
                    "message": {
                        "role": "assistant",
                        "model": "claude-opus-5-5",
                        "content": [{"type": "text", "text": "Summary: mentions 5-hour limit, HTTP 429, rate_limit_error, overloaded_error, continuing automatically."}],
                    },
                }),
                '{"type":"api-request-blob","message":{"role":"user","content":"5-hour limit',
            ]) + "\n"
            d1 = root / "s1"
            d1.mkdir()
            l1, c1, trace1, _ = _write_mock_shims(d1, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": True}},
                    "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b, "from_name": "A", "target_name": "B", "reason": "rate_limited"},
                },
                "claude_runs": [{
                    "exit_code": 0,
                    "write_files": {
                        ".claude/sessions/99991.json": json.dumps({"pid": 99991, "sessionId": "sess-fp-live", "cwd": str(work)}),
                        f".claude/projects/{slug}/sess-fp-live.jsonl": transcript_fp,
                    },
                    "fire_stop": {
                        "hook_event_name": "Stop",
                        "last_assistant_message": "In docs, line 429 is overloaded and mentions 5-hour limit thresholds.",
                        "session_id": "sess-fp-live",
                    },
                    "sleep_after_hook_ms": 2500,
                }],
            })
            r1 = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue", "--session-id=sess-fp-live"], _mock_env(home, l1, c1), work)
            self.assertEqual(r1.returncode, 0, r1.stderr + "\n" + r1.stdout)
            self.assertNotIn("Rate limit detected in live session", r1.stdout)
            tr1 = json.loads(trace1.read_text(encoding="utf-8"))
            self.assertEqual(len(tr1["claude_calls"]), 1)
            self.assertFalse(any(c.get("op") == "relay_switch" for c in tr1["orchestrate_calls"]))
            self.assertIsNone(tr1["claude_calls"][0].get("trigger_snapshot"))
            self.assertIsNotNone(tr1["claude_calls"][0].get("turn_end_snapshot"))

        # 2. WindowsApps Python stub -> sentinel_hook.ps1: prose Stop ignored, short synthetic Stop banner relays
        with tempfile.TemporaryDirectory(prefix="cl-fp-ps1-") as tmp:
            root = Path(tmp)
            work = root / "work"
            work.mkdir()
            stub_dir = root / "Microsoft" / "WindowsApps"
            stub_dir.mkdir(parents=True)
            (stub_dir / "python.exe").write_bytes(b"")
            (stub_dir / "py.cmd").write_text("@echo off\r\nexit /b 9009\r\n", encoding="utf-8")
            ps_dir = str(Path(ps_exe).parent)
            sys32 = os.path.join(os.environ.get("SystemRoot", r"C:\Windows"), "System32")
            isolated_path = os.pathsep.join([str(stub_dir), ps_dir, sys32])

            home_a = root / "home_a"
            (home_a / ".claude" / "agents").mkdir(parents=True)
            (home_a / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            da = root / "sa"
            da.mkdir()
            la, ca, trace_a, _ = _write_mock_shims(da, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": True}},
                    "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b, "from_name": "A", "target_name": "B", "reason": "rate_limited"},
                },
                "claude_runs": [{
                    "exit_code": 0,
                    "fire_stop": {
                        "hook_event_name": "Stop",
                        "last_assistant_message": "Checked line 429 where overloaded or 5-hour limit keywords appeared in prose.",
                        "session_id": "sess-ps-prose",
                    },
                }],
            })
            ra = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue"], _mock_env(home_a, la, ca, PATH=isolated_path), work)
            self.assertEqual(ra.returncode, 0, ra.stderr + "\n" + ra.stdout)
            tra = json.loads(trace_a.read_text(encoding="utf-8"))
            self.assertIn("sentinel_hook.ps1", tra["claude_calls"][0]["ephemeral_settings"]["hooks"]["Stop"][0]["hooks"][0]["command"])
            self.assertEqual(len(tra["claude_calls"]), 1)
            self.assertIsNone(tra["claude_calls"][0].get("trigger_snapshot"))
            self.assertIsNotNone(tra["claude_calls"][0].get("turn_end_snapshot"))
            self.assertFalse(any(c.get("op") == "relay_switch" for c in tra["orchestrate_calls"]))

            # Positive control via sentinel_hook.ps1: short synthetic Stop banner DOES relay
            home_b = root / "home_b"
            (home_b / ".claude" / "agents").mkdir(parents=True)
            (home_b / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            db = root / "sb"
            db.mkdir()
            lb, cb, trace_b, _ = _write_mock_shims(db, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": True}},
                    "relay_switch": {"_same_account": True, "ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b, "from_name": "A", "target_name": "B", "reason": "rate_limited"},
                },
                "claude_runs": [
                    {
                        "exit_code": 0,
                        "fire_stop": {
                            "hook_event_name": "Stop",
                            "last_assistant_message": "API Error: 429 rate_limit_error",
                            "session_id": "sess-ps-banner",
                        },
                    },
                    {"exit_code": 0, "stdout": "relayed from short ps1 banner\n"},
                ],
            })
            rb = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue"], _mock_env(home_b, lb, cb, PATH=isolated_path), work)
            self.assertEqual(rb.returncode, 0, rb.stderr + "\n" + rb.stdout)
            trb = json.loads(trace_b.read_text(encoding="utf-8"))
            self.assertEqual(len(trb["claude_calls"]), 2)
            self.assertEqual((trb["claude_calls"][0].get("trigger_snapshot") or {}).get("reason"), "rate_limit")

        # 3. Positive control: real <synthetic> isApiErrorMessage:true + system Usage limit reached still relay
        with tempfile.TemporaryDirectory(prefix="cl-fp-pos-") as tmp:
            root = Path(tmp)
            home, work = root / "home_pos", root / "work"
            (home / ".claude" / "agents").mkdir(parents=True)
            (home / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            work.mkdir()
            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
            dp = root / "sp"
            dp.mkdir()
            lp, cp, trace_p, _ = _write_mock_shims(dp, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": True}},
                    "relay_switch": {"_same_account": True, "ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b, "from_name": "A", "target_name": "B", "reason": "rate_limited"},
                },
                "claude_runs": [
                    {
                        "exit_code": 1,
                        "write_files": {
                            f".claude/projects/{slug}/sess-real-synth.jsonl": "\n".join([
                                json.dumps({
                                    "type": "assistant",
                                    "isApiErrorMessage": True,
                                    "error": "rate_limit",
                                    "message": {"role": "assistant", "model": "<synthetic>", "content": [{"type": "text", "text": "You've hit your 5-hour limit"}]},
                                }),
                                json.dumps({
                                    "type": "system",
                                    "subtype": "informational",
                                    "content": "Usage limit reached · continuing automatically at 5pm",
                                }),
                            ]) + "\n",
                        },
                    },
                    {"exit_code": 0, "stdout": "relayed genuine synthetic 429\n"},
                ],
            })
            rp = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue", "--session-id=sess-real-synth"], _mock_env(home, lp, cp), work)
            self.assertEqual(rp.returncode, 0, rp.stderr + "\n" + rp.stdout)
            trp = json.loads(trace_p.read_text(encoding="utf-8"))
            self.assertEqual(len(trp["claude_calls"]), 2)
            sw_p = [c for c in trp["orchestrate_calls"] if c.get("op") == "relay_switch"]
            self.assertEqual(len(sw_p), 1)
            self.assertTrue(sw_p[0].get("rate_limited"))

    def test_relay_proactive_threshold_posttooluse_two_stage_handoff_and_digest(self):
        shells = [s for s in (shutil.which("pwsh"), shutil.which("powershell.exe")) if s]
        assert shells
        ps_exe = shells[0]
        id_a, id_b = "a" * 32, "b" * 32

        # 0. Show-RelayStatus defaults maxSameExitConcurrency to 1 when omitted from config
        with tempfile.TemporaryDirectory(prefix="cl-status-def-") as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            home.mkdir()
            work.mkdir()
            l0, c0, _, _ = _write_mock_shims(root, {
                "orchestrate": {
                    "status": {
                        "ok": True,
                        "cli_running": False,
                        "should_relay_now": False,
                        "active": id_a,
                        "active_name": "Acct-A",
                        "config": {"strategy": "smart", "spentThresholdPct": 98, "autoContinueOnRelay": False},
                        "accounts": [{"id": id_a, "name": "Acct-A", "is_current": True, "tier": "ready", "rem_5h": 80, "rem_7d": 80}],
                    },
                },
                "claude_runs": [],
            })
            res0 = _run_ps(ps_exe, RELAY_PS1, ["-Status"], _mock_env(home, l0, c0), work)
            self.assertEqual(res0.returncode, 0, res0.stderr)
            self.assertIn("maxSameExitConcurrency=1", res0.stdout)

        # 1. Below-threshold PostToolUse returns empty stdout (both Python hook and ps1 fallback)
        stub_root = Path(tempfile.mkdtemp(prefix="cl-ptu-below-"))
        try:
            work = stub_root / "work"
            work.mkdir()
            stub_dir = stub_root / "Microsoft" / "WindowsApps"
            stub_dir.mkdir(parents=True)
            (stub_dir / "python.exe").write_bytes(b"")
            (stub_dir / "py.cmd").write_text("@echo off\r\nexit /b 9009\r\n", encoding="utf-8")
            ps_dir = str(Path(ps_exe).parent)
            sys32 = os.path.join(os.environ.get("SystemRoot", r"C:\Windows"), "System32")
            isolated_path = os.pathsep.join([str(stub_dir), ps_dir, sys32])

            for mode in ("python", "ps1"):
                with self.subTest(below_threshold_hook=mode):
                    d_below = stub_root / f"below_{mode}"
                    d_below.mkdir()
                    home = d_below / "home"
                    (home / ".claude" / "agents").mkdir(parents=True)
                    (home / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
                    l_b, c_b, t_b, _ = _write_mock_shims(d_below, {
                        "orchestrate": {
                            "status": {
                                "ok": True,
                                "cli_running": False,
                                "should_relay_now": False,
                                "active": id_a,
                                "active_name": "Acct-A",
                                "ranked_auto_targets": [id_b],
                                "accounts": [
                                    {"id": id_a, "name": "Acct-A", "is_current": True, "used_5h": 70, "used_7d": 30},
                                    {"id": id_b, "name": "Acct-B", "is_current": False, "effective_rem": 90},
                                ],
                                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 85},
                            },
                        },
                        "claude_runs": [{
                            "exit_code": 0,
                            "write_files": {
                                "AppData/Roaming/ai.local.claude-local/quota_ledger.json": json.dumps({"accounts": {"a@example.invalid": {"quota_5h_used": 70}}}),
                            },
                            "sleep_before_post_tool_use_ms": 650,
                            "fire_post_tool_use": [{"hook_event_name": "PostToolUse", "tool_name": "Read", "session_id": "sess-below-1"}],
                        }],
                    })
                    extra_env = {"PATH": isolated_path} if mode == "ps1" else {}
                    r_b = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue", "-ThresholdPct", "85"], _mock_env(home, l_b, c_b, **extra_env), work)
                    self.assertEqual(r_b.returncode, 0, r_b.stderr + "\n" + r_b.stdout)
                    tr_b = json.loads(t_b.read_text(encoding="utf-8"))
                    self.assertEqual(len(tr_b["claude_calls"]), 1)
                    ptu_outs = tr_b["claude_calls"][0].get("post_tool_use_outputs") or []
                    self.assertEqual(len(ptu_outs), 1)
                    self.assertEqual(ptu_outs[0]["returncode"], 0)
                    self.assertEqual(ptu_outs[0]["stdout"], "")
                    self.assertIsNone(ptu_outs[0]["parsed"])
                    self.assertIsNone(tr_b["claude_calls"][0].get("threshold_armed_snapshot"))
                    self.assertIsNone(tr_b["claude_calls"][0].get("proactive_handoff_snapshot"))
                    self.assertFalse(any(c.get("op") == "relay_switch" for c in tr_b["orchestrate_calls"]))
        finally:
            shutil.rmtree(stub_root, ignore_errors=True)

        # 2. Armed PostToolUse Stage 1 (wrapping_up) -> Stop (proactive_wrapup=True) -> clean_handoff + CLEAN_CONT_PROMPT + 1200-char final digest
        with tempfile.TemporaryDirectory(prefix="cl-ptu-stage1-") as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            home.mkdir()
            work.mkdir()
            (home / ".claude" / "agents").mkdir(parents=True)
            (home / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))

            earlier_text = "EARLY_STEP_" + ("x" * 740) + "_END_EARLY"
            final_text = "FINAL_HANDOFF_SUMMARY: Completed parser refactor; Files Modified: src/mod.py; Exact Next Step: " + ("y" * 920) + "_END_FINAL"
            transcript_s1 = "\n".join([
                json.dumps({"type": "user", "sessionId": "sess-pro-stage1", "message": {"role": "user", "content": "Refactor module cleanly"}}),
                json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": earlier_text}]}}),
                json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": final_text}]}}),
            ]) + "\n"

            status_pre = {
                "ok": True, "cli_running": False, "should_relay_now": False,
                "active": id_a, "active_name": "Acct-A", "ranked_auto_targets": [id_b],
                "accounts": [
                    {"id": id_a, "name": "Acct-A", "is_current": True, "used_5h": 72, "used_7d": 35, "effective_rem": 28},
                    {"id": id_b, "name": "Acct-B", "is_current": False, "effective_rem": 92},
                ],
                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 85},
            }
            status_armed = {
                "ok": True, "cli_running": True, "should_relay_now": True,
                "relay_trigger_kind": "threshold_reached", "active": id_a, "active_name": "Acct-A",
                "ranked_auto_targets": [id_b],
                "accounts": [
                    {"id": id_a, "name": "Acct-A", "is_current": True, "used_5h": 86, "used_7d": 35, "effective_rem": 14},
                    {"id": id_b, "name": "Acct-B", "is_current": False, "effective_rem": 92},
                ],
                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 85},
            }
            status_post = {
                "ok": True, "cli_running": False, "should_relay_now": False,
                "active": id_b, "active_name": "Acct-B", "ranked_auto_targets": [],
                "accounts": [{"id": id_b, "name": "Acct-B", "is_current": True, "used_5h": 5, "used_7d": 8, "effective_rem": 92}],
                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 85},
            }
            l1, c1, t1, _ = _write_mock_shims(root, {
                "orchestrate": {
                    "status": [status_pre, status_armed, status_armed, status_armed, status_post],
                    "relay_switch": {
                        "ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b,
                        "from_name": "Acct-A", "target_name": "Acct-B", "target_effective_rem": 92, "reason": "threshold_reached",
                    },
                },
                "claude_runs": [
                    {
                        "exit_code": 0,
                        "write_files": {
                            "AppData/Roaming/ai.local.claude-local/quota_ledger.json": json.dumps({"accounts": {"a@example.invalid": {"quota_5h_used": 86}}}),
                            ".claude/sessions/99901.json": json.dumps({"pid": 99901, "sessionId": "sess-pro-stage1", "cwd": str(work)}),
                            f".claude/projects/{slug}/sess-pro-stage1.jsonl": transcript_s1,
                        },
                        "wait_for_armed_timeout_ms": 4000,
                        "fire_post_tool_use": [{"hook_event_name": "PostToolUse", "tool_name": "Edit", "session_id": "sess-pro-stage1", "transcript_path": str(home / ".claude" / "projects" / slug / "sess-pro-stage1.jsonl")}],
                        "fire_stop": {"hook_event_name": "Stop", "stop_hook_active": False, "session_id": "sess-pro-stage1", "transcript_path": str(home / ".claude" / "projects" / slug / "sess-pro-stage1.jsonl")},
                        "sleep_after_hook_ms": 1950,
                    },
                    {"exit_code": 0, "stdout": "continued cleanly on Acct-B\n"},
                ],
            })
            r1 = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue", "-ThresholdPct", "85", "--model", "sonnet"], _mock_env(home, l1, c1), work)
            self.assertEqual(r1.returncode, 0, r1.stderr + "\n" + r1.stdout)
            tr1 = json.loads(t1.read_text(encoding="utf-8"))
            self.assertEqual(len(tr1["claude_calls"]), 2)
            armed_snap = tr1["claude_calls"][0].get("threshold_armed_snapshot") or {}
            self.assertIs(armed_snap.get("armed"), True)
            self.assertEqual(armed_snap.get("threshold_pct"), 85)
            self.assertEqual(armed_snap.get("hard_cap_pct"), 90)
            self.assertEqual(armed_snap.get("used_5h"), 86)
            self.assertEqual(armed_snap.get("standby_name"), "Acct-B (92%)")

            ptu_out1 = tr1["claude_calls"][0]["post_tool_use_outputs"][0]
            self.assertEqual(ptu_out1["returncode"], 0)
            parsed1 = ptu_out1["parsed"]
            self.assertIsInstance(parsed1, dict)
            self.assertIn("[Session Checkpoint]", parsed1["systemMessage"])
            self.assertEqual(parsed1["hookSpecificOutput"]["hookEventName"], "PostToolUse")
            ctx1 = parsed1["hookSpecificOutput"]["additionalContext"]
            self.assertIn("[Local Checkpoint]", ctx1)
            self.assertIn("at most 2 quick tool calls", ctx1)
            self.assertIn("auto-memory (MEMORY.md / memory/)", ctx1)
            for forbidden in (*SENSITIVE_MODEL_MARKERS, "Acct-A", "Acct-B", "86%", "threshold 85%", "92%"):
                self.assertNotIn(forbidden, parsed1["systemMessage"], f"Stage 1 systemMessage leaked {forbidden!r}")
                self.assertNotIn(forbidden, ctx1, f"Stage 1 additionalContext leaked {forbidden!r}")

            pro_snap1 = tr1["claude_calls"][0].get("proactive_handoff_snapshot") or {}
            self.assertEqual(pro_snap1.get("stage"), "wrapping_up")
            self.assertEqual(pro_snap1.get("post_notice_tools"), 0)
            te_snap1 = tr1["claude_calls"][0].get("turn_end_snapshot") or {}
            self.assertIs(te_snap1.get("proactive_wrapup"), True)

            sw1 = [c for c in tr1["orchestrate_calls"] if c.get("op") == "relay_switch"]
            self.assertEqual(len(sw1), 1)
            self.assertFalse(sw1[0].get("rate_limited", False))

            run2_argv = tr1["claude_calls"][1]["argv"]
            self.assertNotIn("--resume", run2_argv)
            self.assertIn("--append-system-prompt", run2_argv)
            self.assertEqual(run2_argv[-2:], ["--", CLEAN_CONT_PROMPT])

            handoff_md = home / "AppData" / "Roaming" / "ai.local.claude-local" / "handoff" / "latest-handoff.md"
            md_txt = handoff_md.read_text(encoding="utf-8")
            self.assertNotIn("_END_EARLY", md_txt, "earlier progress item must still be capped at 600 chars")
            self.assertIn("_END_FINAL", md_txt, "final progress item up to 1200 chars must be preserved intact")

        # 3a. Armed PostToolUse Stage 2 (forced_stop via >= 2 post-notice tools) -> relays with CLEAN_CONT_PROMPT
        with tempfile.TemporaryDirectory(prefix="cl-ptu-stage2-tools-") as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            home.mkdir()
            work.mkdir()
            (home / ".claude" / "agents").mkdir(parents=True)
            (home / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
            t_path = home / ".claude" / "projects" / slug / "sess-pro-tools.jsonl"
            t_lines = "\n".join([
                json.dumps({"type": "user", "sessionId": "sess-pro-tools", "message": {"role": "user", "content": "Run migration"}}),
                json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "tool_use", "id": "tu_1", "name": "Bash", "input": {"command": "echo 1"}}]}}),
                json.dumps({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "tu_1", "content": "1"}]}}),
            ]) + "\n"

            st_80_pre = {
                "ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "active_name": "Acct-A",
                "ranked_auto_targets": [id_b],
                "accounts": [
                    {"id": id_a, "name": "Acct-A", "is_current": True, "used_5h": 60, "used_7d": 20, "effective_rem": 40},
                    {"id": id_b, "name": "Acct-B", "is_current": False, "effective_rem": 91},
                ],
                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 80},
            }
            st_80_armed = {
                "ok": True, "cli_running": True, "should_relay_now": True, "relay_trigger_kind": "threshold_reached",
                "active": id_a, "active_name": "Acct-A", "ranked_auto_targets": [id_b],
                "accounts": [
                    {"id": id_a, "name": "Acct-A", "is_current": True, "used_5h": 81, "used_7d": 20, "effective_rem": 19},
                    {"id": id_b, "name": "Acct-B", "is_current": False, "effective_rem": 91},
                ],
                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 80},
            }
            st_80_post = {
                "ok": True, "cli_running": False, "should_relay_now": False, "active": id_b, "active_name": "Acct-B",
                "ranked_auto_targets": [],
                "accounts": [{"id": id_b, "name": "Acct-B", "is_current": True, "used_5h": 9, "used_7d": 9, "effective_rem": 91}],
                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 80},
            }
            l2, c2, t2, _ = _write_mock_shims(root, {
                "orchestrate": {
                    "status": [st_80_pre, st_80_armed, st_80_armed, st_80_armed, st_80_post],
                    "relay_switch": {
                        "ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b,
                        "from_name": "Acct-A", "target_name": "Acct-B", "target_effective_rem": 91, "reason": "threshold_reached",
                    },
                },
                "claude_runs": [
                    {
                        "exit_code": 0,
                        "write_files": {
                            "AppData/Roaming/ai.local.claude-local/quota_ledger.json": json.dumps({"accounts": {"a@example.invalid": {"quota_5h_used": 81}}}),
                            ".claude/sessions/99902.json": json.dumps({"pid": 99902, "sessionId": "sess-pro-tools", "cwd": str(work)}),
                            f".claude/projects/{slug}/sess-pro-tools.jsonl": t_lines,
                        },
                        "wait_for_armed_timeout_ms": 4000,
                        "fire_post_tool_use": [
                            {"hook_event_name": "PostToolUse", "tool_name": "Read", "session_id": "sess-pro-tools", "transcript_path": str(t_path)},
                            {"hook_event_name": "PostToolUse", "tool_name": "Edit", "session_id": "sess-pro-tools", "transcript_path": str(t_path)},
                            {"hook_event_name": "PostToolUse", "tool_name": "Bash", "session_id": "sess-pro-tools", "transcript_path": str(t_path)},
                        ],
                        "sleep_after_hook_ms": 950,
                    },
                    {"exit_code": 0, "stdout": "resumed after forced_stop >=2 tools\n"},
                ],
            })
            r2 = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue", "-ThresholdPct", "80"], _mock_env(home, l2, c2), work)
            self.assertEqual(r2.returncode, 0, r2.stderr + "\n" + r2.stdout)
            tr2 = json.loads(t2.read_text(encoding="utf-8"))
            self.assertEqual(len(tr2["claude_calls"]), 2)
            outs2 = tr2["claude_calls"][0]["post_tool_use_outputs"]
            self.assertEqual(len(outs2), 3)
            self.assertIn("systemMessage", outs2[0]["parsed"])
            self.assertNotIn("systemMessage", outs2[1]["parsed"])
            ctx2_1 = outs2[1]["parsed"]["hookSpecificOutput"]["additionalContext"]
            self.assertIn("1 tool call left", ctx2_1)
            self.assertIn("auto-memory (MEMORY.md / memory/)", ctx2_1)
            self.assertIs(outs2[2]["parsed"]["continue"], False)
            stop2 = outs2[2]["parsed"]["stopReason"]
            self.assertIn("Local checkpoint:", stop2)
            for surface in (outs2[0]["parsed"]["systemMessage"], outs2[0]["parsed"]["hookSpecificOutput"]["additionalContext"], ctx2_1, stop2):
                for forbidden in (*SENSITIVE_MODEL_MARKERS, "Acct-A", "Acct-B", "81%", "80%", "91%"):
                    self.assertNotIn(forbidden, surface, f"Stage 1/1.5/2 hook output leaked {forbidden!r}: {surface}")
            self.assertEqual((tr2["claude_calls"][0].get("proactive_handoff_snapshot") or {}).get("stage"), "forced_stop")
            self.assertEqual((tr2["claude_calls"][0].get("proactive_handoff_snapshot") or {}).get("post_notice_tools"), 2)
            sw2 = [c for c in tr2["orchestrate_calls"] if c.get("op") == "relay_switch"]
            self.assertEqual(len(sw2), 1)
            self.assertFalse(sw2[0].get("rate_limited", False))
            self.assertEqual(tr2["claude_calls"][1]["argv"][-2:], ["--", CLEAN_CONT_PROMPT])

        # 3b. Armed PostToolUse Stage 2 (forced_stop via max_used >= hard_cap_pct) in Python hook and ps1 fallback across available PS engines
        stub_root2 = Path(tempfile.mkdtemp(prefix="cl-ptu-hardcap-"))
        try:
            work = stub_root2 / "work"
            work.mkdir()
            stub_dir = stub_root2 / "Microsoft" / "WindowsApps"
            stub_dir.mkdir(parents=True)
            (stub_dir / "python.exe").write_bytes(b"")
            (stub_dir / "py.cmd").write_text("@echo off\r\nexit /b 9009\r\n", encoding="utf-8")
            sys32 = os.path.join(os.environ.get("SystemRoot", r"C:\Windows"), "System32")

            hc_targets = [("python", ps_exe)] + [("ps1", sh) for sh in shells]
            for mode, sh_exe in hc_targets:
                with self.subTest(hard_cap_hook=mode, shell=Path(sh_exe).name):
                    d_hc = stub_root2 / f"hc_{mode}_{Path(sh_exe).stem}"
                    d_hc.mkdir()
                    home = d_hc / "home"
                    (home / ".claude" / "agents").mkdir(parents=True)
                    (home / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
                    slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
                    t_path = home / ".claude" / "projects" / slug / f"sess-hc-{mode}.jsonl"
                    t_lines = json.dumps({"type": "user", "sessionId": f"sess-hc-{mode}", "message": {"role": "user", "content": "Finish build"}}) + "\n"

                    st_98_pre = {
                        "ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "active_name": "Acct-A",
                        "ranked_auto_targets": [id_b],
                        "accounts": [
                            {"id": id_a, "name": "Acct-A", "is_current": True, "used_5h": 80, "used_7d": 20, "effective_rem": 20},
                            {"id": id_b, "name": "Acct-B", "is_current": False, "effective_rem": 95},
                        ],
                        "config": {"autoContinueOnRelay": True, "spentThresholdPct": 98},
                    }
                    st_98_armed = {
                        "ok": True, "cli_running": True, "should_relay_now": True, "relay_trigger_kind": "threshold_reached",
                        "active": id_a, "active_name": "Acct-A", "ranked_auto_targets": [id_b],
                        "accounts": [
                            {"id": id_a, "name": "Acct-A", "is_current": True, "used_5h": 99, "used_7d": 20, "effective_rem": 1},
                            {"id": id_b, "name": "Acct-B", "is_current": False, "effective_rem": 95},
                        ],
                        "config": {"autoContinueOnRelay": True, "spentThresholdPct": 98},
                    }
                    st_98_post = {
                        "ok": True, "cli_running": False, "should_relay_now": False, "active": id_b, "active_name": "Acct-B",
                        "ranked_auto_targets": [],
                        "accounts": [{"id": id_b, "name": "Acct-B", "is_current": True, "used_5h": 1, "used_7d": 5, "effective_rem": 95}],
                        "config": {"autoContinueOnRelay": True, "spentThresholdPct": 98},
                    }
                    l3, c3, t3, _ = _write_mock_shims(d_hc, {
                        "orchestrate": {
                            "status": [st_98_pre, st_98_armed, st_98_armed, st_98_armed, st_98_post],
                            "relay_switch": {
                                "ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b,
                                "from_name": "Acct-A", "target_name": "Acct-B", "target_effective_rem": 95, "reason": "threshold_reached",
                            },
                        },
                        "claude_runs": [
                            {
                                "exit_code": 0,
                                "write_files": {
                                    "AppData/Roaming/ai.local.claude-local/quota_ledger.json": json.dumps({"accounts": {"a@example.invalid": {"quota_5h_used": 99}}}),
                                    ".claude/sessions/99903.json": json.dumps({"pid": 99903, "sessionId": f"sess-hc-{mode}", "cwd": str(work)}),
                                    f".claude/projects/{slug}/sess-hc-{mode}.jsonl": t_lines,
                                },
                                "wait_for_armed_timeout_ms": 4000,
                                "fire_post_tool_use": [{"hook_event_name": "PostToolUse", "tool_name": "Bash", "session_id": f"sess-hc-{mode}", "transcript_path": str(t_path)}],
                                "sleep_after_hook_ms": 950,
                            },
                            {"exit_code": 0, "stdout": f"resumed after hard_cap forced_stop ({mode})\n"},
                        ],
                    })
                    sh_dir = str(Path(sh_exe).parent)
                    extra_env = {"PATH": os.pathsep.join([str(stub_dir), sh_dir, sys32])} if mode == "ps1" else {}
                    r3 = _run_ps(sh_exe, RELAY_PS1, ["-AutoContinue", "-ThresholdPct", "98"], _mock_env(home, l3, c3, **extra_env), work)
                    self.assertEqual(r3.returncode, 0, r3.stderr + "\n" + r3.stdout)
                    tr3 = json.loads(t3.read_text(encoding="utf-8"))
                    self.assertEqual(len(tr3["claude_calls"]), 2)
                    if mode == "ps1":
                        self.assertIn("sentinel_hook.ps1", tr3["claude_calls"][0]["ephemeral_settings"]["hooks"]["PostToolUse"][0]["hooks"][0]["command"])
                    out3 = tr3["claude_calls"][0]["post_tool_use_outputs"][0]
                    self.assertEqual(out3["returncode"], 0)
                    self.assertIs(out3["parsed"]["continue"], False)
                    stop3 = out3["parsed"]["stopReason"]
                    self.assertIn("Local checkpoint:", stop3)
                    for forbidden in (*SENSITIVE_MODEL_MARKERS, "Acct-A", "Acct-B", "99%", "98%", "95%"):
                        self.assertNotIn(forbidden, stop3, f"hard_cap ({mode}) stopReason leaked {forbidden!r}: {stop3}")
                    self.assertEqual((tr3["claude_calls"][0].get("proactive_handoff_snapshot") or {}).get("stage"), "forced_stop")
                    sw3 = [c for c in tr3["orchestrate_calls"] if c.get("op") == "relay_switch"]
                    self.assertEqual(len(sw3), 1)
                    self.assertFalse(sw3[0].get("rate_limited", False))
                    self.assertEqual(tr3["claude_calls"][1]["argv"][-2:], ["--", CLEAN_CONT_PROMPT])
        finally:
            shutil.rmtree(stub_root2, ignore_errors=True)

        # 4. Verify Test-HasLiveChildShellOrWork ignores MCP/wrapper/tool-host commands
        relay_text = RELAY_PS1.read_text(encoding="utf-8-sig")
        for token in (r"\bnpx\b", r"\buvx\b", "dual[-_]?collab", "claude-local", "node_modules"):
            self.assertIn(token, relay_text)

    def test_relay_external_worker_classifier_ignores_mcp_and_ordinary_shells(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        with tempfile.TemporaryDirectory() as tmp:
            harness = Path(tmp) / "classify-worker.ps1"
            harness.write_text(r"""
param([string]$RelayScript)
$source = [System.Management.Automation.Language.Parser]::ParseFile($RelayScript, [ref]$null, [ref]$null)
$func = $source.Find({ param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Test-HasActiveExternalWorker' }, $true)
. ([scriptblock]::Create($func.Extent.Text))
function Get-DescendantProcessInfo { $script:fixture }
function Test-HasUnfinishedSubagentMeta { $true }
$cases = @(
    @('pwsh.exe', 'pwsh -File regular-tool.ps1', $false),
    @('powershell.exe', 'powershell -NoExit', $false),
    @('pwsh.exe', 'pwsh --mcp npx external-worker.ps1', $false),
    @('pwsh.exe', 'pwsh -File dual-collab-worker.ps1', $false),
    @('conhost.exe', 'conhost external-worker.ps1', $false),
    @('pwsh.exe', 'pwsh -File external-worker.ps1', $true),
    @('pwsh.exe', 'pwsh -File D:\work\Claude-Local\external-worker.ps1', $true),
    @('pwsh.exe', 'pwsh -File C:\Tools\claude-local.exe --orchestrate', $false),
    @('pwsh.exe', 'pwsh -File worker.ps1', $true),
    @('agy.exe', 'agy --task fixture', $true),
    @('codex.exe', 'node_modules/codex.exe exec fixture', $true)
)
foreach ($case in $cases) {
    $script:fixture = @([pscustomobject]@{ Name = $case[0]; CommandLine = $case[1] })
    if ((Test-HasActiveExternalWorker -ChildPid 42) -ne $case[2]) {
        throw "Unexpected worker classification for $($case[1])"
    }
}
""", encoding="utf-8")
            res = _run_ps(ps_exe, harness, [str(RELAY_PS1)], os.environ.copy(), Path(tmp))
            self.assertEqual(res.returncode, 0, res.stderr + res.stdout)

    def test_relay_under_threshold_turn_does_not_wait_for_external_worker(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        for ledger_changes in (False, True):
            with self.subTest(ledger_changes=ledger_changes), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                home, work, appdata = root / "home", root / "work", root / "appdata"
                ledger_rel = "ai.local.claude-local/quota_ledger.json"
                ledger = appdata / ledger_rel
                ledger.parent.mkdir(parents=True)
                ledger.write_text("{}", encoding="utf-8")
                work.mkdir()
                (home / ".claude" / "agents").mkdir(parents=True)
                (home / ".claude" / "agents" / "local-task-worker.md").write_text("installed", encoding="utf-8")
                slug = re.sub(r"[^A-Za-z0-9-]", "-", str(work))
                transcript = f".claude/projects/{slug}/sess-below.jsonl"
                status = {
                    "ok": True, "cli_running": False, "should_relay_now": False,
                    "active": "a" * 32, "config": {"autoContinueOnRelay": True, "spentThresholdPct": 85},
                }
                local, cli, trace, _ = _write_mock_shims(root, {
                    "orchestrate": {"status": [status] * (3 if ledger_changes else 2)},
                    "claude_runs": [{
                        "exit_code": 0,
                        "write_files": {transcript: json.dumps({
                            "type": "user", "sessionId": "sess-below", "message": {"content": "Review fixture"},
                        }) + "\n"},
                        "write_appdata_files": {ledger_rel: '{"changed":true}'} if ledger_changes else {},
                        "fire_stop": {
                            "hook_event_name": "Stop", "stop_hook_active": False,
                            "session_id": "sess-below", "transcript_path": str(home / transcript),
                        },
                        "sleep_after_hook_ms": 2400,
                        "capture_ephemeral_after_sleep": True,
                    }],
                })
                res = _run_relay_with_external_worker(ps_exe, root, ["-AutoContinue", "-ThresholdPct", "85"],
                                                       _mock_env(home, local, cli, APPDATA=str(appdata)), work)
                self.assertEqual(res.returncode, 0, res.stderr + res.stdout)
                self.assertNotIn("deferring /exit", res.stdout)
                data = json.loads(trace.read_text(encoding="utf-8"))
                self.assertEqual([call["op"] for call in data["orchestrate_calls"]],
                                 ["status"] * (3 if ledger_changes else 2))
                self.assertFalse(data["claude_calls"][0]["ephemeral_after_sleep"]["turn_end_exists"])

    def test_relay_external_worker_timeout_turn_end_and_5h_reset_mid_wrapup(self):
        shells = [s for s in (shutil.which("pwsh"), shutil.which("powershell.exe")) if s]
        assert shells
        ps_exe = shells[0]
        id_a, id_b = "a" * 32, "b" * 32

        # 1. External non-Claude worker timeout during turn_end deferral falls through to status -> relay (never drops relay!)
        with tempfile.TemporaryDirectory(prefix="cl-ext-timeout-") as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            home.mkdir()
            work.mkdir()
            (home / ".claude" / "agents").mkdir(parents=True)
            (home / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
            t_path = home / ".claude" / "projects" / slug / "sess-ext-to.jsonl"
            t_lines = json.dumps({"type": "user", "sessionId": "sess-ext-to", "message": {"role": "user", "content": "Run external worker"}}) + "\n"

            st_pre = {
                "ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "active_name": "Acct-A",
                "ranked_auto_targets": [id_b],
                "accounts": [{"id": id_a, "name": "Acct-A", "is_current": True, "used_5h": 70, "used_7d": 20, "effective_rem": 30},
                             {"id": id_b, "name": "Acct-B", "is_current": False, "effective_rem": 90}],
                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 85},
            }
            st_ready = {
                "ok": True, "cli_running": True, "should_relay_now": True, "relay_trigger_kind": "threshold_reached",
                "active": id_a, "active_name": "Acct-A", "ranked_auto_targets": [id_b],
                "accounts": [{"id": id_a, "name": "Acct-A", "is_current": True, "used_5h": 87, "used_7d": 20, "effective_rem": 13},
                             {"id": id_b, "name": "Acct-B", "is_current": False, "effective_rem": 90}],
                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 85},
            }
            st_post = {
                "ok": True, "cli_running": False, "should_relay_now": False, "active": id_b, "active_name": "Acct-B",
                "ranked_auto_targets": [],
                "accounts": [{"id": id_b, "name": "Acct-B", "is_current": True, "used_5h": 0, "used_7d": 10, "effective_rem": 90}],
                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 85},
            }
            l_ext, c_ext, tr_ext_p, _ = _write_mock_shims(root, {
                "orchestrate": {
                    "status": [st_pre, st_ready, st_ready, st_post],
                    "relay_switch": {
                        "ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b,
                        "from_name": "Acct-A", "target_name": "Acct-B", "target_effective_rem": 90, "reason": "threshold_reached",
                    },
                },
                "claude_runs": [
                    {
                        "exit_code": 0,
                        "write_files": {
                            f".claude/projects/{slug}/sess-ext-to.jsonl": t_lines,
                            f".claude/projects/{slug}/sess-ext-to/subagents/agent-ext.meta.json": json.dumps({"agentType": "gemini-reviewer", "finished": False}),
                        },
                        "fire_stop": {"hook_event_name": "Stop", "stop_hook_active": False, "session_id": "sess-ext-to", "transcript_path": str(t_path)},
                        "sleep_after_hook_ms": 2350,
                        "capture_ephemeral_after_sleep": True,
                    },
                    {"exit_code": 0, "stdout": "relayed after external worker timeout\n"},
                ],
            })
            env_ext = _mock_env(home, l_ext, c_ext, CLAUDE_RELAY_TEST_EXT_TIMEOUT_SEC="0.4")
            r_ext = _run_relay_with_external_worker(ps_exe, root, ["-AutoContinue", "-ThresholdPct", "85"], env_ext, work)
            self.assertEqual(r_ext.returncode, 0, r_ext.stderr + "\n" + r_ext.stdout)
            self.assertIn("deferring /exit up to 300s until completion", r_ext.stdout)
            tr_ext = json.loads(tr_ext_p.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_ext["claude_calls"]), 2)
            sw_ext = [c for c in tr_ext["orchestrate_calls"] if c.get("op") == "relay_switch"]
            self.assertEqual(len(sw_ext), 1)
            self.assertEqual(sw_ext[0].get("handoff_reason"), "external_worker_timeout")
            self.assertFalse(tr_ext["claude_calls"][0]["ephemeral_after_sleep"]["turn_end_exists"])

        # 2. Mid-wrapup 5h reset clears threshold_armed.json & proactive_handoff.json cleanly without relaying
        #    (covers both forced_stop status recheck and wrapping_up -> turn_end status recheck, plus PS 5.1 Stage 1/1.5 fallback)
        stub_root = Path(tempfile.mkdtemp(prefix="cl-5h-reset-wrap-"))
        try:
            work = stub_root / "work"
            work.mkdir()
            stub_dir = stub_root / "Microsoft" / "WindowsApps"
            stub_dir.mkdir(parents=True)
            (stub_dir / "python.exe").write_bytes(b"")
            (stub_dir / "py.cmd").write_text("@echo off\r\nexit /b 9009\r\n", encoding="utf-8")
            sys32 = os.path.join(os.environ.get("SystemRoot", r"C:\Windows"), "System32")

            st_armed = {
                "ok": True, "cli_running": True, "should_relay_now": True, "relay_trigger_kind": "threshold_reached",
                "active": id_a, "active_name": "Acct-A", "ranked_auto_targets": [id_b],
                "accounts": [{"id": id_a, "name": "Acct-A", "is_current": True, "used_5h": 88, "used_7d": 25, "effective_rem": 12},
                             {"id": id_b, "name": "Acct-B", "is_current": False, "effective_rem": 90}],
                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 85},
            }
            st_reset_5h = {
                "ok": True, "cli_running": True, "should_relay_now": False,
                "active": id_a, "active_name": "Acct-A", "ranked_auto_targets": [id_b],
                "accounts": [{"id": id_a, "name": "Acct-A", "is_current": True, "used_5h": 0, "used_7d": 25, "effective_rem": 75},
                             {"id": id_b, "name": "Acct-B", "is_current": False, "effective_rem": 90}],
                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 85},
            }

            # 2a. forced_stop encounters 5h reset -> clears proactive state & does not relay (also exercises ps1 hook Stage 1 & 1.5 in PS 5.1 if available)
            ps51_or_pwsh = shutil.which("powershell.exe") or ps_exe
            d_fs = stub_root / "reset_forced"
            d_fs.mkdir()
            home_fs = d_fs / "home"
            (home_fs / ".claude" / "agents").mkdir(parents=True)
            (home_fs / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
            t_fs = home_fs / ".claude" / "projects" / slug / "sess-reset-fs.jsonl"
            l_fs, c_fs, tr_fs_p, _ = _write_mock_shims(d_fs, {
                "orchestrate": {
                    "status": [
                        {**st_reset_5h, "cli_running": False},
                        st_armed,
                        st_reset_5h,
                        {**st_reset_5h, "cli_running": False},
                    ],
                },
                "claude_runs": [{
                    "exit_code": 0,
                    "write_files": {
                        "AppData/Roaming/ai.local.claude-local/quota_ledger.json": json.dumps({"accounts": {"a@example.invalid": {"quota_5h_used": 88}}}),
                        ".claude/sessions/99911.json": json.dumps({"pid": 99911, "sessionId": "sess-reset-fs", "cwd": str(work)}),
                        f".claude/projects/{slug}/sess-reset-fs.jsonl": json.dumps({"type": "user", "sessionId": "sess-reset-fs", "message": {"role": "user", "content": "Work"}}) + "\n",
                    },
                    "wait_for_armed_timeout_ms": 4000,
                    "fire_post_tool_use": [
                        {"hook_event_name": "PostToolUse", "tool_name": "Read", "session_id": "sess-reset-fs", "transcript_path": str(t_fs)},
                        {"hook_event_name": "PostToolUse", "tool_name": "Edit", "session_id": "sess-reset-fs", "transcript_path": str(t_fs)},
                        {"hook_event_name": "PostToolUse", "tool_name": "Bash", "session_id": "sess-reset-fs", "transcript_path": str(t_fs)},
                    ],
                    "sleep_after_hook_ms": 2100,
                    "capture_ephemeral_after_sleep": True,
                }],
            })
            iso_path = os.pathsep.join([str(stub_dir), str(Path(ps51_or_pwsh).parent), sys32])
            r_fs = _run_ps(ps51_or_pwsh, RELAY_PS1, ["-AutoContinue", "-ThresholdPct", "85"], _mock_env(home_fs, l_fs, c_fs, PATH=iso_path), work)
            self.assertEqual(r_fs.returncode, 0, r_fs.stderr + "\n" + r_fs.stdout)
            tr_fs = json.loads(tr_fs_p.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_fs["claude_calls"]), 1)
            self.assertFalse(any(c.get("op") == "relay_switch" for c in tr_fs["orchestrate_calls"]))
            self.assertGreaterEqual(sum(1 for c in tr_fs["orchestrate_calls"] if c.get("op") == "status"), 4)
            outs_fs = tr_fs["claude_calls"][0]["post_tool_use_outputs"]
            self.assertIn("systemMessage", outs_fs[0]["parsed"])
            self.assertIn("1 tool call left", outs_fs[1]["parsed"]["hookSpecificOutput"]["additionalContext"])
            self.assertIs(outs_fs[2]["parsed"]["continue"], False)
            for surface in (
                outs_fs[0]["parsed"]["systemMessage"],
                outs_fs[0]["parsed"]["hookSpecificOutput"]["additionalContext"],
                outs_fs[1]["parsed"]["hookSpecificOutput"]["additionalContext"],
                outs_fs[2]["parsed"]["stopReason"],
            ):
                for forbidden in (*SENSITIVE_MODEL_MARKERS, "Acct-A", "Acct-B", "88%", "85%", "90%"):
                    self.assertNotIn(forbidden, surface, f"PS1 fallback hook leaked {forbidden!r}: {surface}")
            self.assertFalse(tr_fs["claude_calls"][0]["ephemeral_after_sleep"]["threshold_armed_exists"])
            self.assertFalse(tr_fs["claude_calls"][0]["ephemeral_after_sleep"]["proactive_handoff_exists"])

            # 2b. wrapping_up -> Stop (turn_end) encounters 5h reset -> clears proactive state & does not relay
            d_te = stub_root / "reset_turn_end"
            d_te.mkdir()
            home_te = d_te / "home"
            (home_te / ".claude" / "agents").mkdir(parents=True)
            (home_te / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            t_te = home_te / ".claude" / "projects" / slug / "sess-reset-te.jsonl"
            l_te, c_te, tr_te_p, _ = _write_mock_shims(d_te, {
                "orchestrate": {
                    "status": [
                        {**st_reset_5h, "cli_running": False},
                        st_armed,
                        st_reset_5h,
                        {**st_reset_5h, "cli_running": False},
                    ],
                },
                "claude_runs": [{
                    "exit_code": 0,
                    "write_files": {
                        "AppData/Roaming/ai.local.claude-local/quota_ledger.json": json.dumps({"accounts": {"a@example.invalid": {"quota_5h_used": 88}}}),
                        ".claude/sessions/99912.json": json.dumps({"pid": 99912, "sessionId": "sess-reset-te", "cwd": str(work)}),
                        f".claude/projects/{slug}/sess-reset-te.jsonl": json.dumps({"type": "user", "sessionId": "sess-reset-te", "message": {"role": "user", "content": "Work"}}) + "\n",
                    },
                    "wait_for_armed_timeout_ms": 4000,
                    "fire_post_tool_use": [{"hook_event_name": "PostToolUse", "tool_name": "Read", "session_id": "sess-reset-te", "transcript_path": str(t_te)}],
                    "fire_stop": {"hook_event_name": "Stop", "stop_hook_active": False, "session_id": "sess-reset-te", "transcript_path": str(t_te)},
                    "sleep_after_hook_ms": 2600,
                    "capture_ephemeral_after_sleep": True,
                }],
            })
            r_te = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue", "-ThresholdPct", "85"], _mock_env(home_te, l_te, c_te), work)
            self.assertEqual(r_te.returncode, 0, r_te.stderr + "\n" + r_te.stdout)
            tr_te = json.loads(tr_te_p.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_te["claude_calls"]), 1)
            self.assertFalse(any(c.get("op") == "relay_switch" for c in tr_te["orchestrate_calls"]))
            self.assertGreaterEqual(sum(1 for c in tr_te["orchestrate_calls"] if c.get("op") == "status"), 4)
            self.assertFalse(tr_te["claude_calls"][0]["ephemeral_after_sleep"]["threshold_armed_exists"])
            self.assertFalse(tr_te["claude_calls"][0]["ephemeral_after_sleep"]["proactive_handoff_exists"])

            # 3. forced_stop respects internal bg subagent (defers then times out -> external_worker_timeout),
            # skips waiting once spentPct >= hard_cap_pct (-> handoff_reason=forced_stop),
            # Remove-HandoffSensitiveText redacts 64-hex, and claude-subagent.ps1 defaults maxSameExitConcurrency to 1.
            st_85_pre = {
                "ok": True, "cli_running": False, "should_relay_now": False,
                "active": id_a, "active_name": "Acct-A", "ranked_auto_targets": [id_b],
                "accounts": [{"id": id_a, "name": "Acct-A", "is_current": True, "used_5h": 60, "used_7d": 25, "effective_rem": 40},
                             {"id": id_b, "name": "Acct-B", "is_current": False, "effective_rem": 90}],
                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 85},
            }
            st_85_post = {
                "ok": True, "cli_running": False, "should_relay_now": False,
                "active": id_b, "active_name": "Acct-B", "ranked_auto_targets": [],
                "accounts": [{"id": id_b, "name": "Acct-B", "is_current": True, "used_5h": 10, "used_7d": 10, "effective_rem": 90}],
                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 85},
            }
            # 3a. Internal background subagent defers forced_stop until timeout and forwards external_worker_timeout
            d_bg = stub_root / "forced_internal_bg"
            d_bg.mkdir()
            home_bg = d_bg / "home"
            (home_bg / ".claude" / "agents").mkdir(parents=True)
            (home_bg / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            t_bg = home_bg / ".claude" / "projects" / slug / "sess-bg-meta.jsonl"
            sub_meta_rel = f".claude/projects/{slug}/sess-bg-meta/subagents/agent-bg1.meta.json"
            l_bg, c_bg, tr_bg_p, _ = _write_mock_shims(d_bg, {
                "orchestrate": {
                    "status": [st_85_pre, st_armed, st_armed, st_armed, st_85_post],
                    "relay_switch": {
                        "ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b,
                        "from_name": "Acct-A", "target_name": "Acct-B", "target_effective_rem": 90, "reason": "threshold_reached",
                    },
                },
                "claude_runs": [
                    {
                        "exit_code": 0,
                        "write_files": {
                            "AppData/Roaming/ai.local.claude-local/quota_ledger.json": json.dumps({"accounts": {"a@example.invalid": {"quota_5h_used": 86}}}),
                            ".claude/sessions/99913.json": json.dumps({"pid": 99913, "sessionId": "sess-bg-meta", "cwd": str(work)}),
                            f".claude/projects/{slug}/sess-bg-meta.jsonl": json.dumps({"type": "user", "sessionId": "sess-bg-meta", "message": {"role": "user", "content": "Work"}}) + "\n",
                            sub_meta_rel: json.dumps({"agentType": "Explore", "finished": False}),
                        },
                        "wait_for_armed_timeout_ms": 4000,
                        "fire_post_tool_use": [
                            {"hook_event_name": "PostToolUse", "tool_name": "Read", "session_id": "sess-bg-meta", "transcript_path": str(t_bg)},
                            {"hook_event_name": "PostToolUse", "tool_name": "Edit", "session_id": "sess-bg-meta", "transcript_path": str(t_bg)},
                            {"hook_event_name": "PostToolUse", "tool_name": "Bash", "session_id": "sess-bg-meta", "transcript_path": str(t_bg)},
                        ],
                        "sleep_after_hook_ms": 4000,
                    },
                    {"exit_code": 0, "stdout": "resumed after internal bg timeout\n"},
                ],
            })
            r_bg = _run_ps(
                ps_exe,
                RELAY_PS1,
                ["-AutoContinue", "-ThresholdPct", "85"],
                _mock_env(home_bg, l_bg, c_bg, CLAUDE_RELAY_TEST_EXT_TIMEOUT_SEC="0.5"),
                work,
            )
            self.assertEqual(r_bg.returncode, 0, r_bg.stderr + "\n" + r_bg.stdout)
            self.assertIn("Internal background subagent(s) are still running; deferring /exit up to 300s until completion", r_bg.stdout)
            tr_bg = json.loads(tr_bg_p.read_text(encoding="utf-8"))
            bg_switches = [c for c in tr_bg["orchestrate_calls"] if c.get("op") == "relay_switch"]
            self.assertEqual(len(bg_switches), 1)
            self.assertEqual(bg_switches[0].get("handoff_reason"), "external_worker_timeout")

            # 3b. When spentPct >= hard_cap_pct, forced_stop does NOT wait 30s on internal bg subagents and passes forced_stop
            st_hc_armed = {
                "ok": True, "cli_running": True, "should_relay_now": True, "relay_trigger_kind": "threshold_reached",
                "active": id_a, "active_name": "Acct-A", "ranked_auto_targets": [id_b],
                "accounts": [{"id": id_a, "name": "Acct-A", "is_current": True, "used_5h": 93, "used_7d": 25, "effective_rem": 7},
                             {"id": id_b, "name": "Acct-B", "is_current": False, "effective_rem": 90}],
                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 85},
            }
            d_hc = stub_root / "forced_internal_bg_hardcap"
            d_hc.mkdir()
            home_hc = d_hc / "home"
            (home_hc / ".claude" / "agents").mkdir(parents=True)
            (home_hc / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            t_hc = home_hc / ".claude" / "projects" / slug / "sess-bg-hc.jsonl"
            sub_hc_rel = f".claude/projects/{slug}/sess-bg-hc/subagents/agent-bg2.meta.json"
            l_hc, c_hc, tr_hc_p, _ = _write_mock_shims(d_hc, {
                "orchestrate": {
                    "status": [st_85_pre, st_hc_armed, st_hc_armed, st_hc_armed, st_85_post],
                    "relay_switch": {
                        "ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b,
                        "from_name": "Acct-A", "target_name": "Acct-B", "target_effective_rem": 90, "reason": "threshold_reached",
                    },
                },
                "claude_runs": [
                    {
                        "exit_code": 0,
                        "write_files": {
                            "AppData/Roaming/ai.local.claude-local/quota_ledger.json": json.dumps({"accounts": {"a@example.invalid": {"quota_5h_used": 93}}}),
                            ".claude/sessions/99914.json": json.dumps({"pid": 99914, "sessionId": "sess-bg-hc", "cwd": str(work)}),
                            f".claude/projects/{slug}/sess-bg-hc.jsonl": json.dumps({"type": "user", "sessionId": "sess-bg-hc", "message": {"role": "user", "content": "Work"}}) + "\n",
                            sub_hc_rel: json.dumps({"agentType": "Explore", "finished": False}),
                        },
                        "wait_for_armed_timeout_ms": 4000,
                        "fire_post_tool_use": [
                            {"hook_event_name": "PostToolUse", "tool_name": "Read", "session_id": "sess-bg-hc", "transcript_path": str(t_hc)},
                            {"hook_event_name": "PostToolUse", "tool_name": "Edit", "session_id": "sess-bg-hc", "transcript_path": str(t_hc)},
                            {"hook_event_name": "PostToolUse", "tool_name": "Bash", "session_id": "sess-bg-hc", "transcript_path": str(t_hc)},
                        ],
                        "sleep_after_hook_ms": 950,
                    },
                    {"exit_code": 0, "stdout": "resumed after hard_cap forced_stop bypass\n"},
                ],
            })
            r_hc = _run_ps(
                ps_exe,
                RELAY_PS1,
                ["-AutoContinue", "-ThresholdPct", "85"],
                _mock_env(home_hc, l_hc, c_hc, CLAUDE_RELAY_TEST_EXT_TIMEOUT_SEC="30"),
                work,
            )
            self.assertEqual(r_hc.returncode, 0, r_hc.stderr + "\n" + r_hc.stdout)
            self.assertNotIn("deferring /exit up to 300s", r_hc.stdout)
            tr_hc = json.loads(tr_hc_p.read_text(encoding="utf-8"))
            hc_switches = [c for c in tr_hc["orchestrate_calls"] if c.get("op") == "relay_switch"]
            self.assertEqual(len(hc_switches), 1)
            self.assertEqual(hc_switches[0].get("handoff_reason"), "forced_stop")

            # 3c. Remove-HandoffSensitiveText redacts 64-hex -> [redacted-hex] while preserving 32-hex -> [id]
            d_red = stub_root / "redact_64hex"
            d_red.mkdir()
            sample_64 = "AbCdEf0123456789" * 4
            sample_32 = "0123456789abcdef0123456789abcdef"
            relay_lines = RELAY_PS1.read_text(encoding="utf-8-sig").splitlines()
            fn_start = next(i for i, ln in enumerate(relay_lines) if ln.startswith("function Remove-HandoffSensitiveText"))
            fn_end = next(i for i in range(fn_start, len(relay_lines)) if relay_lines[i] == "}")
            fn_body = "\n".join(relay_lines[fn_start:fn_end + 1])
            red_ps1 = d_red / "redact_check.ps1"
            red_ps1.write_text(
                f"{fn_body}\n"
                f"$out = Remove-HandoffSensitiveText -Text 'digest={sample_64} rec={sample_32}'\n"
                "Write-Output $out\n",
                encoding="utf-8",
            )
            r_red = subprocess.run(
                [ps_exe, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(red_ps1)],
                capture_output=True, text=True, encoding="utf-8", timeout=20,
            )
            self.assertEqual(r_red.returncode, 0, r_red.stderr)
            self.assertIn("digest=[redacted-hex]", r_red.stdout)
            self.assertIn("rec=[id]", r_red.stdout)
            self.assertNotIn(sample_64, r_red.stdout)

            # 3d. claude-subagent.ps1 -Status defaults maxSameExitConcurrency fallback to 1 (not 2) with neutral labels
            d_sub = stub_root / "subagent_default_conc"
            d_sub.mkdir()
            home_sub = d_sub / "home"
            (home_sub / ".claude").mkdir(parents=True)
            l_sub, c_sub, _, _ = _write_mock_shims(d_sub, {
                "orchestrate": {
                    "status": [{"ok": True, "config": {}, "accounts": [], "pool": {"readyCount": 0, "lowCount": 0}}],
                },
                "claude_runs": [],
            })
            r_sub = _run_ps(ps_exe, SUBAGENT_PS1, ["-Status"], _mock_env(home_sub, l_sub, c_sub), work)
            self.assertEqual(r_sub.returncode, 0, r_sub.stderr + "\n" + r_sub.stdout)
            self.assertIn("Max Concurrency    : 1", r_sub.stdout)
            self.assertNotIn("Claude-Local", r_sub.stdout)
            self.assertNotIn("Same-Exit", r_sub.stdout)
        finally:
            shutil.rmtree(stub_root, ignore_errors=True)

    def test_subagent_readonly_retries_transient_stream_loss_same_slot_without_cooldown_and_relay_stop_ignores_stream_error(self):
        shells = [s for s in (shutil.which("pwsh"), shutil.which("powershell.exe")) if s]
        assert shells
        ps_exe = shells[0]
        slot_id = "44444444" * 4

        with tempfile.TemporaryDirectory(prefix="cl-stream-loss-") as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            slot_dir = root / "slots" / slot_id
            for d in (home, work, slot_dir):
                d.mkdir(parents=True)

            # 1. -ReadOnly hits Connection lost mid-response once, then succeeds on same-slot retry (zero cooldown, zero failover)
            for sh in shells:
                with self.subTest(case="readonly_retry_recovers", shell=Path(sh).name):
                    d_ro = root / f"ro_{Path(sh).stem}"
                    d_ro.mkdir()
                    l_ro, c_ro, tr_ro_p, _ = _write_mock_shims(d_ro, {
                        "orchestrate": {
                            "slot_acquire": {
                                "ok": True,
                                "status": "acquired",
                                "record_id": slot_id,
                                "name": "ReadOnly-Slot",
                                "slot_dir": str(slot_dir),
                                "proxy": "http://127.0.0.1:7899",
                                "jitter_ms": 0,
                            },
                            "slot_release": {"ok": True, "status": "released"},
                        },
                        "claude_runs": [
                            {
                                "exit_code": 1,
                                "stdout": json.dumps({
                                    "type": "result",
                                    "is_error": True,
                                    "num_turns": 1,
                                    "result": "API Error: Connection lost mid-response. The response above may be incomplete.",
                                    "session_id": "sess-drop-1",
                                }),
                            },
                            {
                                "exit_code": 0,
                                "stdout": json.dumps({
                                    "type": "result",
                                    "is_error": False,
                                    "num_turns": 1,
                                    "result": "Clean read-only analysis after same-slot retry",
                                    "session_id": "sess-ok-2",
                                }),
                            },
                        ],
                    })
                    res_ro = _run_ps(sh, SUBAGENT_PS1, ["-Prompt", "Inspect parser", "-ReadOnly"], _mock_env(home, l_ro, c_ro), work)
                    self.assertEqual(res_ro.returncode, 0, res_ro.stderr + "\n" + res_ro.stdout)
                    self.assertIn("Clean read-only analysis after same-slot retry", res_ro.stdout)
                    self.assertIn("[task-trace] session=sess-ok-2", res_ro.stdout)
                    self.assertNotIn("CL-SLOT-TRACE", res_ro.stdout)
                    self.assertNotIn("ReadOnly-Slot", res_ro.stdout)
                    self.assertNotIn("Claude-Local Subagent", res_ro.stderr)
                    tr_ro = json.loads(tr_ro_p.read_text(encoding="utf-8"))
                    self.assertEqual(len(tr_ro["claude_calls"]), 2)
                    self.assertEqual([c.get("op") for c in tr_ro["orchestrate_calls"]], ["slot_acquire", "slot_release"])
                    rel = tr_ro["orchestrate_calls"][1]
                    self.assertNotIn("rate_limited", rel)
                    self.assertNotIn("auth_error", rel)

            # 2. Write-capable (non -ReadOnly) does NOT auto-retry Connection lost mid-response and sets zero cooldown
            d_wr = root / "write_no_retry"
            d_wr.mkdir()
            l_wr, c_wr, tr_wr_p, _ = _write_mock_shims(d_wr, {
                "orchestrate": {
                    "slot_acquire": {
                        "ok": True,
                        "status": "acquired",
                        "record_id": slot_id,
                        "name": "Write-Slot",
                        "slot_dir": str(slot_dir),
                        "proxy": "http://127.0.0.1:7899",
                        "jitter_ms": 0,
                    },
                    "slot_release": {"ok": True, "status": "released"},
                },
                "claude_runs": [
                    {
                        "exit_code": 1,
                        "stdout": json.dumps({
                            "type": "result",
                            "is_error": True,
                            "num_turns": 1,
                            "result": "API Error: Connection lost mid-response. The response above may be incomplete.",
                            "session_id": "sess-write-drop",
                        }),
                    },
                ],
            })
            res_wr = _run_ps(ps_exe, SUBAGENT_PS1, ["-Prompt", "Edit files"], _mock_env(home, l_wr, c_wr), work)
            self.assertNotEqual(res_wr.returncode, 0)
            tr_wr = json.loads(tr_wr_p.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_wr["claude_calls"]), 1)
            self.assertEqual([c.get("op") for c in tr_wr["orchestrate_calls"]], ["slot_acquire", "slot_release"])
            self.assertNotIn("rate_limited", tr_wr["orchestrate_calls"][1])
            self.assertNotIn("auth_error", tr_wr["orchestrate_calls"][1])

            # 3. -ReadOnly hitting plain-text exit-0 Connection lost mid-response twice caps at 1 retry, no cooldown, exits non-zero
            d_ex = root / "ro_exhausted"
            d_ex.mkdir()
            l_ex, c_ex, tr_ex_p, _ = _write_mock_shims(d_ex, {
                "orchestrate": {
                    "slot_acquire": {
                        "ok": True,
                        "status": "acquired",
                        "record_id": slot_id,
                        "name": "Exhausted-Slot",
                        "slot_dir": str(slot_dir),
                        "proxy": "http://127.0.0.1:7899",
                        "jitter_ms": 0,
                    },
                    "slot_release": {"ok": True, "status": "released"},
                },
                "claude_runs": [
                    {
                        "exit_code": 0,
                        "stdout": "\u25cf API Error: Connection lost mid-response. The response above may be incomplete.\n",
                    },
                    {
                        "exit_code": 0,
                        "stdout": "\u25cf API Error: Connection lost mid-response. The response above may be incomplete.\n",
                    },
                ],
            })
            res_ex = _run_ps(ps_exe, SUBAGENT_PS1, ["-Prompt", "Inspect parser", "-ReadOnly"], _mock_env(home, l_ex, c_ex), work)
            self.assertNotEqual(res_ex.returncode, 0)
            tr_ex = json.loads(tr_ex_p.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_ex["claude_calls"]), 2)
            self.assertEqual([c.get("op") for c in tr_ex["orchestrate_calls"]], ["slot_acquire", "slot_release"])
            self.assertNotIn("rate_limited", tr_ex["orchestrate_calls"][1])
            self.assertNotIn("auth_error", tr_ex["orchestrate_calls"][1])

            # 3b. Healthy non-JSON Markdown report starting with "## API Error: Connection lost mid-response..." must NOT false-trigger retry/failure
            d_md = root / "ro_markdown_prose"
            d_md.mkdir()
            l_md, c_md, tr_md_p, _ = _write_mock_shims(d_md, {
                "orchestrate": {
                    "slot_acquire": {
                        "ok": True,
                        "status": "acquired",
                        "record_id": slot_id,
                        "name": "Markdown-Slot",
                        "slot_dir": str(slot_dir),
                        "proxy": "http://127.0.0.1:7899",
                        "jitter_ms": 0,
                    },
                    "slot_release": {"ok": True, "status": "released"},
                },
                "claude_runs": [
                    {
                        "exit_code": 0,
                        "stdout": "## API Error: Connection lost mid-response Analysis\nRoot causes documented cleanly.\n",
                    },
                ],
            })
            res_md = _run_ps(ps_exe, SUBAGENT_PS1, ["-Prompt", "Summarize error", "-ReadOnly"], _mock_env(home, l_md, c_md), work)
            self.assertEqual(res_md.returncode, 0, res_md.stderr + "\n" + res_md.stdout)
            tr_md = json.loads(tr_md_p.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_md["claude_calls"]), 1)

            # 3c. Multi-line plain-text exit-0 with partial answer ABOVE trailing mid-response drop banner IS retried once on -ReadOnly
            d_ml = root / "ro_multiline_drop"
            d_ml.mkdir()
            l_ml, c_ml, tr_ml_p, _ = _write_mock_shims(d_ml, {
                "orchestrate": {
                    "slot_acquire": {
                        "ok": True,
                        "status": "acquired",
                        "record_id": slot_id,
                        "name": "Multiline-Slot",
                        "slot_dir": str(slot_dir),
                        "proxy": "http://127.0.0.1:7899",
                        "jitter_ms": 0,
                    },
                    "slot_release": {"ok": True, "status": "released"},
                },
                "claude_runs": [
                    {
                        "exit_code": 0,
                        "stdout": "Step 1: Audited handoff.rs.\n" + ("context " * 60) + "\n\n\u25cf API Error: Connection lost mid-response. The response above may be incomplete.\n",
                    },
                    {
                        "exit_code": 0,
                        "stdout": json.dumps({
                            "type": "result",
                            "is_error": False,
                            "num_turns": 1,
                            "result": "Complete multi-line recovery after drop",
                            "session_id": "sess-ml-ok",
                        }),
                    },
                ],
            })
            res_ml = _run_ps(ps_exe, SUBAGENT_PS1, ["-Prompt", "Inspect parser", "-ReadOnly"], _mock_env(home, l_ml, c_ml), work)
            self.assertEqual(res_ml.returncode, 0, res_ml.stderr + "\n" + res_ml.stdout)
            self.assertIn("Complete multi-line recovery after drop", res_ml.stdout)
            self.assertEqual(len(json.loads(tr_ml_p.read_text(encoding="utf-8"))["claude_calls"]), 2)

            # 3d. -ReadOnly -Resume guard: skips blind replay when resumed transcript mutated; retries when unchanged
            resume_proj = slot_dir / "projects" / "demo-slug"
            resume_proj.mkdir(parents=True, exist_ok=True)
            mutated_sid = "sess-resume-mutated-1"
            mutated_jsonl = resume_proj / f"{mutated_sid}.jsonl"
            mutated_jsonl.write_text(json.dumps({"type": "user", "message": {"role": "user", "content": "prior turn"}}) + "\n", encoding="utf-8")
            d_rm = root / "ro_resume_mutated"
            d_rm.mkdir()
            l_rm, c_rm, tr_rm_p, _ = _write_mock_shims(d_rm, {
                "orchestrate": {
                    "slot_acquire": {
                        "ok": True,
                        "status": "acquired",
                        "record_id": slot_id,
                        "name": "Resume-Mut-Slot",
                        "slot_dir": str(slot_dir),
                        "proxy": "http://127.0.0.1:7899",
                        "jitter_ms": 0,
                    },
                    "slot_release": {"ok": True, "status": "released"},
                },
                "claude_runs": [
                    {
                        "exit_code": 1,
                        "write_files": {
                            str(mutated_jsonl): (
                                json.dumps({"type": "user", "message": {"role": "user", "content": "prior turn"}}) + "\n"
                                + json.dumps({"type": "assistant", "isApiErrorMessage": True, "message": {"role": "assistant", "model": "<synthetic>", "content": [{"type": "text", "text": "API Error: Connection lost mid-response."}]}}) + "\n"
                            ),
                        },
                        "stdout": json.dumps({
                            "type": "result",
                            "is_error": True,
                            "num_turns": 1,
                            "result": "API Error: Connection lost mid-response. The response above may be incomplete.",
                            "session_id": mutated_sid,
                        }),
                    },
                ],
            })
            res_rm = _run_ps(ps_exe, SUBAGENT_PS1, ["-Prompt", "Continue check", "-ReadOnly", "-Resume", mutated_sid], _mock_env(home, l_rm, c_rm), work)
            self.assertNotEqual(res_rm.returncode, 0)
            self.assertIn("Skipped -Resume retry", res_rm.stderr)
            self.assertNotIn("Claude-Local Subagent", res_rm.stderr)
            self.assertNotIn("Resume-Mut-Slot", res_rm.stderr)
            tr_rm = json.loads(tr_rm_p.read_text(encoding="utf-8"))
            self.assertEqual(len(tr_rm["claude_calls"]), 1)
            self.assertNotIn("rate_limited", tr_rm["orchestrate_calls"][1])

            clean_sid = "sess-resume-clean-1"
            clean_jsonl = resume_proj / f"{clean_sid}.jsonl"
            clean_jsonl.write_text(json.dumps({"type": "user", "message": {"role": "user", "content": "prior turn"}}) + "\n", encoding="utf-8")
            d_rc = root / "ro_resume_clean"
            d_rc.mkdir()
            l_rc, c_rc, tr_rc_p, _ = _write_mock_shims(d_rc, {
                "orchestrate": {
                    "slot_acquire": {
                        "ok": True,
                        "status": "acquired",
                        "record_id": slot_id,
                        "name": "Resume-Clean-Slot",
                        "slot_dir": str(slot_dir),
                        "proxy": "http://127.0.0.1:7899",
                        "jitter_ms": 0,
                    },
                    "slot_release": {"ok": True, "status": "released"},
                },
                "claude_runs": [
                    {
                        "exit_code": 1,
                        "stdout": json.dumps({
                            "type": "result",
                            "is_error": True,
                            "num_turns": 0,
                            "result": "API Error: Connection lost mid-response. The response above may be incomplete.",
                            "session_id": clean_sid,
                        }),
                    },
                    {
                        "exit_code": 0,
                        "stdout": json.dumps({
                            "type": "result",
                            "is_error": False,
                            "num_turns": 1,
                            "result": "Resumed clean retry succeeded",
                            "session_id": clean_sid,
                        }),
                    },
                ],
            })
            res_rc = _run_ps(ps_exe, SUBAGENT_PS1, ["-Prompt", "Continue check", "-ReadOnly", "-Resume", clean_sid], _mock_env(home, l_rc, c_rc), work)
            self.assertEqual(res_rc.returncode, 0, res_rc.stderr + "\n" + res_rc.stdout)
            self.assertIn("Resumed clean retry succeeded", res_rc.stdout)
            self.assertEqual(len(json.loads(tr_rc_p.read_text(encoding="utf-8"))["claude_calls"]), 2)

            # 4. claude-relay.ps1: Stop hook (both Python and PS1 fallback) suppresses turn_end.json on Connection lost mid-response
            # and does NOT emit trigger.json; Test-SingleJsonlRateLimited preserves prior 429 across trailing <synthetic> drop.
            id_a, id_b = "a" * 32, "b" * 32
            for hook_mode in ("python", "ps1"):
                with self.subTest(case="relay_stop_stream_drop", hook_mode=hook_mode):
                    d_rl = root / f"relay_drop_{hook_mode}"
                    d_rl.mkdir()
                    home_rl = d_rl / "home"
                    (home_rl / ".claude" / "agents").mkdir(parents=True)
                    (home_rl / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
                    extra_env = {}
                    if hook_mode == "ps1":
                        stub_dir = d_rl / "Microsoft" / "WindowsApps"
                        stub_dir.mkdir(parents=True)
                        (stub_dir / "python.exe").write_bytes(b"")
                        (stub_dir / "py.cmd").write_text("@echo off\r\nexit /b 9009\r\n", encoding="utf-8")
                        sys32 = os.path.join(os.environ.get("SystemRoot", r"C:\Windows"), "System32")
                        extra_env["PATH"] = os.pathsep.join([str(stub_dir), str(Path(ps_exe).parent), sys32])

                    l_rl, c_rl, tr_rl_p, _ = _write_mock_shims(d_rl, {
                        "orchestrate": {
                            "status": [
                                {
                                    "ok": True,
                                    "cli_running": False,
                                    "should_relay_now": False,
                                    "active": id_a,
                                    "config": {"autoContinueOnRelay": True, "spentThresholdPct": 95},
                                },
                                {
                                    "ok": True,
                                    "cli_running": False,
                                    "should_relay_now": False,
                                    "active": id_a,
                                    "config": {"autoContinueOnRelay": True, "spentThresholdPct": 95},
                                },
                            ],
                            "relay_switch": {
                                "ok": True,
                                "switched": True,
                                "from_record_id": id_a,
                                "target_id": id_b,
                                "from_name": "A",
                                "target_name": "B",
                                "reason": "threshold_reached",
                            },
                        },
                        "claude_runs": [{
                            "exit_code": 0,
                            "fire_stop": {
                                "hook_event_name": "Stop",
                                "last_assistant_message": "\u25cf API Error: Connection lost mid-response. The response above may be incomplete.",
                                "session_id": f"sess-drop-{hook_mode}",
                            },
                        }],
                    })
                    res_rl = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue"], _mock_env(home_rl, l_rl, c_rl, **extra_env), work)
                    self.assertEqual(res_rl.returncode, 0, res_rl.stderr + "\n" + res_rl.stdout)
                    tr_rl = json.loads(tr_rl_p.read_text(encoding="utf-8"))
                    self.assertEqual(len(tr_rl["claude_calls"]), 1)
                    self.assertIsNone(tr_rl["claude_calls"][0].get("trigger_snapshot"))
                    self.assertIsNone(tr_rl["claude_calls"][0].get("turn_end_snapshot"))
                    self.assertFalse(any(c.get("op") == "relay_switch" for c in tr_rl["orchestrate_calls"]))
                    if hook_mode == "ps1":
                        self.assertIn("sentinel_hook.ps1", tr_rl["claude_calls"][0]["ephemeral_settings"]["hooks"]["Stop"][0]["hooks"][0]["command"])

                    # StopFailure on Connection lost mid-response must also NOT trigger rate_limit relay
                    d_sf = root / f"relay_sf_drop_{hook_mode}"
                    d_sf.mkdir()
                    home_sf = d_sf / "home"
                    (home_sf / ".claude" / "agents").mkdir(parents=True)
                    (home_sf / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
                    l_sf, c_sf, tr_sf_p, _ = _write_mock_shims(d_sf, {
                        "orchestrate": {
                            "status": {
                                "ok": True,
                                "cli_running": False,
                                "should_relay_now": False,
                                "active": id_a,
                                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 95},
                            },
                            "relay_switch": {
                                "ok": True,
                                "switched": True,
                                "from_record_id": id_a,
                                "target_id": id_b,
                                "from_name": "A",
                                "target_name": "B",
                                "reason": "rate_limited",
                            },
                        },
                        "claude_runs": [{
                            "exit_code": 1,
                            "fire_stop_failure": {
                                "hook_event_name": "StopFailure",
                                "error": "stream_error",
                                "error_details": "API Error: Connection lost mid-response (trace 14290). The response above may be incomplete.",
                                "last_assistant_message": "API Error: Connection lost mid-response (trace 14290). The response above may be incomplete.",
                                "session_id": f"sess-sf-drop-{hook_mode}",
                            },
                        }],
                    })
                    res_sf = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue"], _mock_env(home_sf, l_sf, c_sf, **extra_env), work)
                    self.assertEqual(res_sf.returncode, 1, res_sf.stderr + "\n" + res_sf.stdout)
                    tr_sf = json.loads(tr_sf_p.read_text(encoding="utf-8"))
                    self.assertEqual(len(tr_sf["claude_calls"]), 1)
                    self.assertIsNone(tr_sf["claude_calls"][0].get("trigger_snapshot"))
                    self.assertIsNone(tr_sf["claude_calls"][0].get("turn_end_snapshot"))
                    self.assertFalse(any(c.get("op") == "relay_switch" for c in tr_sf["orchestrate_calls"]))

                    # Positive control: healthy Stop prose mentioning "API Error: Connection lost mid-response" STILL writes turn_end.json
                    d_ok = root / f"relay_ok_prose_{hook_mode}"
                    d_ok.mkdir()
                    home_ok = d_ok / "home"
                    (home_ok / ".claude" / "agents").mkdir(parents=True)
                    (home_ok / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
                    l_ok, c_ok, tr_ok_p, _ = _write_mock_shims(d_ok, {
                        "orchestrate": {
                            "status": {
                                "ok": True,
                                "cli_running": False,
                                "should_relay_now": False,
                                "active": id_a,
                                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 95},
                            },
                        },
                        "claude_runs": [{
                            "exit_code": 0,
                            "fire_stop": {
                                "hook_event_name": "Stop",
                                "last_assistant_message": "Documented handling for API Error: Connection lost mid-response in relay scripts.",
                                "session_id": f"sess-ok-prose-{hook_mode}",
                            },
                        }],
                    })
                    res_ok = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue"], _mock_env(home_ok, l_ok, c_ok, **extra_env), work)
                    self.assertEqual(res_ok.returncode, 0, res_ok.stderr + "\n" + res_ok.stdout)
                    tr_ok = json.loads(tr_ok_p.read_text(encoding="utf-8"))
                    self.assertIsNone(tr_ok["claude_calls"][0].get("trigger_snapshot"))
                    self.assertIsNotNone(tr_ok["claude_calls"][0].get("turn_end_snapshot"))

                    # Positive control 2: short Markdown summary starting with backtick around "API Error:" STILL writes turn_end.json
                    d_md_stop = root / f"relay_ok_md_{hook_mode}"
                    d_md_stop.mkdir()
                    home_md_stop = d_md_stop / "home"
                    (home_md_stop / ".claude" / "agents").mkdir(parents=True)
                    (home_md_stop / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
                    l_ms, c_ms, tr_ms_p, _ = _write_mock_shims(d_md_stop, {
                        "orchestrate": {
                            "status": {
                                "ok": True,
                                "cli_running": False,
                                "should_relay_now": False,
                                "active": id_a,
                                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 95},
                            },
                        },
                        "claude_runs": [{
                            "exit_code": 0,
                            "fire_stop": {
                                "hook_event_name": "Stop",
                                "last_assistant_message": "`API Error: Connection lost mid-response` has been fixed cleanly.",
                                "session_id": f"sess-ok-md-{hook_mode}",
                            },
                        }],
                    })
                    res_ms = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue"], _mock_env(home_md_stop, l_ms, c_ms, **extra_env), work)
                    self.assertEqual(res_ms.returncode, 0, res_ms.stderr + "\n" + res_ms.stdout)
                    tr_ms = json.loads(tr_ms_p.read_text(encoding="utf-8"))
                    self.assertIsNone(tr_ms["claude_calls"][0].get("trigger_snapshot"))
                    self.assertIsNotNone(tr_ms["claude_calls"][0].get("turn_end_snapshot"))

                    # Positive control 3: bullet-prefixed Stop 429 banner writes trigger.json (NOT swallowed as non-429 API error)
                    d_b429 = root / f"relay_bullet_429_{hook_mode}"
                    d_b429.mkdir()
                    home_b429 = d_b429 / "home"
                    (home_b429 / ".claude" / "agents").mkdir(parents=True)
                    (home_b429 / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
                    l_b4, c_b4, tr_b4_p, _ = _write_mock_shims(d_b429, {
                        "orchestrate": {
                            "status": {
                                "ok": True,
                                "cli_running": False,
                                "should_relay_now": False,
                                "active": id_a,
                                "config": {"autoContinueOnRelay": True, "spentThresholdPct": 95},
                            },
                            "relay_switch": {
                                "ok": True,
                                "switched": True,
                                "from_record_id": id_a,
                                "target_id": id_b,
                                "from_name": "A",
                                "target_name": "B",
                                "reason": "rate_limited",
                            },
                        },
                        "claude_runs": [
                            {
                                "exit_code": 1,
                                "fire_stop": {
                                    "hook_event_name": "Stop",
                                    "last_assistant_message": "\u25cf API Error: 429 rate_limit_error",
                                    "session_id": f"sess-b429-{hook_mode}",
                                },
                            },
                            {"exit_code": 0, "stdout": "recovered\n"},
                        ],
                    })
                    res_b4 = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue"], _mock_env(home_b429, l_b4, c_b4, **extra_env), work)
                    self.assertEqual(res_b4.returncode, 0, res_b4.stderr + "\n" + res_b4.stdout)
                    tr_b4 = json.loads(tr_b4_p.read_text(encoding="utf-8"))
                    self.assertIsNotNone(tr_b4["claude_calls"][0].get("trigger_snapshot"))
                    self.assertEqual(tr_b4["claude_calls"][0]["trigger_snapshot"].get("reason"), "rate_limit")

            # 5. Unit check: trailing <synthetic> Connection lost must NOT clear an earlier real 429 in Test-SingleJsonlRateLimited
            relay_text = RELAY_PS1.read_text(encoding="utf-8-sig")
            safe_start = relay_text.index("function Get-SafeProp")
            safe_end = relay_text.index("function Get-UserHomeDir")
            entry_start = relay_text.index("function Get-EntryText")
            entry_end = relay_text.index("function Test-SessionJsonlHasTurns")
            helper_src = relay_text[safe_start:safe_end] + "\n" + relay_text[entry_start:entry_end]
            j_only_drop = root / "only_drop.jsonl"
            j_only_drop.write_text(
                json.dumps({
                    "type": "assistant",
                    "isApiErrorMessage": True,
                    "message": {"role": "assistant", "model": "<synthetic>", "content": [{"type": "text", "text": "API Error: Connection lost mid-response. The response above may be incomplete."}]},
                }) + "\n",
                encoding="utf-8",
            )
            j_429_then_synth = root / "rl_then_synth.jsonl"
            j_429_then_synth.write_text(
                "\n".join([
                    json.dumps({
                        "type": "assistant",
                        "isApiErrorMessage": True,
                        "apiErrorStatus": 429,
                        "message": {"role": "assistant", "model": "<synthetic>", "content": [{"type": "text", "text": "You've hit your 5-hour limit"}]},
                    }),
                    json.dumps({
                        "type": "assistant",
                        "message": {"role": "assistant", "model": "<synthetic>", "content": [{"type": "text", "text": "API Error: Connection lost mid-response. The response above may be incomplete."}]},
                    }),
                ]) + "\n",
                encoding="utf-8",
            )
            j_benign_err_false = root / "benign_err_false.jsonl"
            j_benign_err_false.write_text(
                json.dumps({
                    "type": "assistant",
                    "error": False,
                    "message": {"role": "assistant", "model": "claude-opus-5-5", "content": [{"type": "text", "text": "Discussing 429 rate_limit in healthy prose."}]},
                }) + "\n",
                encoding="utf-8",
            )
            j_trace_14290 = root / "trace_14290.jsonl"
            j_trace_14290.write_text(
                json.dumps({
                    "type": "assistant",
                    "isApiErrorMessage": True,
                    "error": "stream_trace_14290",
                    "message": {"role": "assistant", "model": "<synthetic>", "content": [{"type": "text", "text": "API Error: Connection lost mid-response (trace 14290)."}]},
                }) + "\n",
                encoding="utf-8",
            )
            j_status_529 = root / "status_529.jsonl"
            j_status_529.write_text(
                json.dumps({
                    "type": "assistant",
                    "isApiErrorMessage": True,
                    "apiErrorStatus": 529,
                    "message": {"role": "assistant", "model": "<synthetic>", "content": []},
                }) + "\n",
                encoding="utf-8",
            )
            ps_check = "\n".join([
                helper_src,
                f'Write-Output ("drop_rl=" + (Test-SingleJsonlRateLimited -JsonlPath \'{j_only_drop.as_posix()}\'))',
                f'Write-Output ("rl_kept=" + (Test-SingleJsonlRateLimited -JsonlPath \'{j_429_then_synth.as_posix()}\'))',
                f'Write-Output ("err_false_rl=" + (Test-SingleJsonlRateLimited -JsonlPath \'{j_benign_err_false.as_posix()}\'))',
                f'Write-Output ("trace_14290_rl=" + (Test-SingleJsonlRateLimited -JsonlPath \'{j_trace_14290.as_posix()}\'))',
                f'Write-Output ("status_529_rl=" + (Test-SingleJsonlRateLimited -JsonlPath \'{j_status_529.as_posix()}\'))',
            ])
            res_u = subprocess.run([ps_exe, "-NoProfile", "-Command", ps_check], capture_output=True, text=True, encoding="utf-8")
            self.assertEqual(res_u.returncode, 0, res_u.stderr + "\n" + res_u.stdout)
            self.assertIn("drop_rl=False", res_u.stdout, res_u.stdout)
            self.assertIn("rl_kept=True", res_u.stdout, res_u.stdout)
            self.assertIn("err_false_rl=False", res_u.stdout, res_u.stdout)
            self.assertIn("trace_14290_rl=False", res_u.stdout, res_u.stdout)
            self.assertIn("status_529_rl=True", res_u.stdout, res_u.stdout)

    def test_full_chain_desensitization_legacy_handoff_alias_word_boundaries_and_subtask_recovery(self):
        shells = [s for s in (shutil.which("pwsh"), shutil.which("powershell.exe")) if s]
        assert shells
        ps_exe = shells[0]
        id_a, id_b = "a" * 32, "b" * 32

        with tempfile.TemporaryDirectory(prefix="cl-desens-") as tmp:
            root = Path(tmp)
            work = root / "work"
            work.mkdir()
            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))

            # 1. Legacy native latest-handoff.md containing old self-incriminating strings & ai.local.claude-local paths
            #    must be neutralized in staged ws-ctx-*/checkpoint.md while keeping the source untouched.
            d_leg = root / "legacy_native"
            h_leg, app_leg = d_leg / "home", d_leg / "appdata"
            (h_leg / ".claude" / "agents").mkdir(parents=True)
            (h_leg / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            leg_dir = app_leg / "ai.local.claude-local" / "handoff"
            (leg_dir / "subagent-outputs").mkdir(parents=True)
            leg_sub = leg_dir / "subagent-outputs" / "sub-01.md"
            leg_sub.write_text("# sub-01\n\nClean output with legacy path C:\\Users\\X\\AppData\\Roaming\\ai.local.claude-local\\handoff\\x.md\n", encoding="utf-8")
            leg_md = leg_dir / "latest-handoff.md"
            leg_raw = (
                "# Account Switch Handoff Checkpoint\n\n"
                "## Anti-Ban Rules\n\n"
                "- NEVER call `Agent(resume:)` on a pre-switch subagent or foreign account session.\n"
                "- For `interrupted_429` or `incomplete` items, spawn a fresh independent subagent (or `pro-pool-worker`).\n\n"
                "## Recent Sessions\n\n"
                "### session-01\n"
                "- Goal: Audit solver for zzh (read latest-handoff.md)\n"
                "- LastProgress: 我先停在这里：Claude-Local 提示要切换账号，换号后接着做。这一段只读了文件。[Claude-Local Relay] Quota reached 95% (threshold 95%); wrapping up current step for automatic handoff to [zzh (59%)].\n"
                "- RateLimited: `true`\n\n"
                "## Worker Items\n\n"
                "### sub-01 (`output_ready`) — Review\n"
                f"- OutputFile: `{leg_sub}`\n"
            )
            leg_md.write_text(leg_raw, encoding="utf-8")
            leg_json = leg_md.with_suffix(".json")
            leg_json.write_text(json.dumps({
                "handoffMdPath": str(leg_md), "sourceCwd": str(work), "sourceSessionId": "sess-leg-1",
            }), encoding="utf-8")
            rate_line = json.dumps({"type": "assistant", "isApiErrorMessage": True, "error": "rate_limit", "message": {"content": "You've hit your 5-hour limit"}})
            l_leg, c_leg, tr_leg_p, _ = _write_mock_shims(d_leg, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": True}},
                    "relay_switch": {
                        "ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b,
                        "from_name": "zzh", "target_name": "pro", "reason": "rate_limited",
                        "handoff_md_path": str(leg_md),
                        "handoff_json_path": str(leg_json),
                    },
                },
                "claude_runs": [
                    {"exit_code": 1, "write_files": {
                        ".claude/sessions/99921.json": json.dumps({"pid": 99921, "sessionId": "sess-leg-1", "cwd": str(work)}),
                        f".claude/projects/{slug}/sess-leg-1.jsonl": rate_line + "\n",
                    }},
                    {"exit_code": 0, "stdout": "ok\n"},
                ],
            })
            r_leg = _run_ps(ps_exe, RELAY_PS1, ["--print", "go"], _mock_env(h_leg, l_leg, c_leg, APPDATA=str(app_leg)), work)
            self.assertEqual(r_leg.returncode, 0, r_leg.stderr + "\n" + r_leg.stdout)
            tr_leg = json.loads(tr_leg_p.read_text(encoding="utf-8"))
            self.assertEqual(leg_md.read_text(encoding="utf-8"), leg_raw, "canonical source handoff must not be mutated")
            staged_md = tr_leg["claude_calls"][1].get("staged_checkpoint_text") or ""
            staged_sub = (tr_leg["claude_calls"][1].get("staged_subagent_outputs") or {}).get("sub-01.md") or ""
            staged_note = tr_leg["claude_calls"][1]["argv"][tr_leg["claude_calls"][1]["argv"].index("--append-system-prompt") + 1]
            self.assertIn("# Local Workspace Checkpoint", staged_md)
            self.assertIn("## Continuation Guidelines", staged_md)
            self.assertIn("subagent-outputs/sub-01.md", staged_md)
            self.assertNotIn("RateLimited", staged_md)
            self.assertNotIn("interrupted_429", staged_md)
            self.assertIn("这一段只读了文件。", staged_md)
            for surf in (staged_md, staged_sub, staged_note):
                for forbidden in (
                    *SENSITIVE_MODEL_MARKERS,
                    "zzh",
                    "Quota reached 95%",
                    "threshold 95%",
                    "59%",
                    "切换账号",
                    "换号",
                ):
                    self.assertNotIn(forbidden, surf, f"legacy staging leaked {forbidden!r}:\n{surf}")

            # 2. Local handoff synthesis scrubs 3-char alias 'zzh' & 'pro' with word boundaries (preserving 'progress')
            #    and strips legacy [Claude-Local Relay Handoff], [CL-SLOT-TRACE], pro-pool-worker, ai.local.claude-local.
            d_loc = root / "local_alias_scrub"
            h_loc, app_loc = d_loc / "home", d_loc / "appdata"
            (h_loc / ".claude" / "agents").mkdir(parents=True)
            (h_loc / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            leaky_transcript = "\n".join([
                json.dumps({"type": "user", "sessionId": "sess-alias-1", "message": {"role": "user", "content": "Check progress for zzh and pro account using C:\\Users\\Me\\AppData\\Roaming\\ai.local.claude-local\\handoff\\latest-handoff.md"}}),
                json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": (
                    "[Claude-Local Relay Handoff] Account quota has reached 95% (threshold 95%, standby: Main Pro (59%)). "
                    "Claude-Local automatic handoff to [zzh (59%)] progress ok on standby: zzh via pro-pool-worker so Claude-Local can automatically switch accounts before hitting the 5h limit.\n"
                    "Claude-Local Relay: quota safety threshold reached (95% / 95%); stopping cleanly after tool call to switch to [zzh (59%)] before hitting the 5h limit.\n"
                    "我先停在这里：Claude-Local 提示要切换账号，换号后接着做。这一段只读了文件、查了文献，工作区是干净的。\n"
                    "Read latest-handoff.md.\n"
                    "[CL-SLOT-TRACE] account=zzh slot=12345678 session=s1 failovers=1"
                )}]}}),
                rate_line,
            ]) + "\n"
            l_loc, c_loc, tr_loc_p, _ = _write_mock_shims(d_loc, {
                "orchestrate": {
                    "status": {
                        "ok": True, "cli_running": False, "should_relay_now": False, "active": id_a,
                        "accounts": [
                            {"id": id_a, "name": "pro", "is_current": True},
                            {"id": id_b, "name": "zzh", "is_current": False},
                        ],
                        "config": {"autoContinueOnRelay": True},
                    },
                    "relay_switch": {
                        "ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b,
                        "from_name": "pro", "target_name": "zzh", "reason": "rate_limited",
                    },
                },
                "claude_runs": [
                    {"exit_code": 1, "write_files": {
                        ".claude/sessions/99922.json": json.dumps({"pid": 99922, "sessionId": "sess-alias-1", "cwd": str(work)}),
                        f".claude/projects/{slug}/sess-alias-1.jsonl": leaky_transcript,
                    }},
                    {"exit_code": 0, "stdout": "ok\n"},
                ],
            })
            r_loc = _run_ps(ps_exe, RELAY_PS1, ["--print", "go"], _mock_env(h_loc, l_loc, c_loc, APPDATA=str(app_loc)), work)
            self.assertEqual(r_loc.returncode, 0, r_loc.stderr + "\n" + r_loc.stdout)
            tr_loc = json.loads(tr_loc_p.read_text(encoding="utf-8"))
            loc_staged = tr_loc["claude_calls"][1].get("staged_checkpoint_text") or ""
            self.assertIn("progress", loc_staged, "3-char alias 'pro' must not corrupt 'progress'")
            self.assertIn("local-task-worker", loc_staged, "pro-pool-worker should map cleanly to local-task-worker before short alias 'pro'")
            self.assertIn("这一段只读了文件、查了文献，工作区是干净的。", loc_staged)
            for leaked in (
                *SENSITIVE_MODEL_MARKERS,
                "zzh",
                "pool-worker",
                "automatic handoff to",
                "Account quota has reached",
                "threshold 95%",
                "Main Pro (59%)",
                "quota safety threshold reached",
                "automatically switch accounts",
                "before hitting the 5h limit",
                "切换账号",
                "换号",
            ):
                self.assertNotIn(leaked, loc_staged, f"local synthesis leaked {leaked!r}:\n{loc_staged}")

            # 3. Same-account Get-InterruptedSubagentsSummary uses neutral [WORKSPACE-SUBTASK-RECOVERY] without pro-pool-worker or 429
            d_same = root / "same_subtask_recovery"
            h_same = d_same / "home"
            (h_same / ".claude" / "agents").mkdir(parents=True)
            (h_same / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            l_same, c_same, tr_same_p, _ = _write_mock_shims(d_same, {
                "orchestrate": {
                    "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": True}},
                    "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_a, "from_name": "A", "target_name": "A", "reason": "rested"},
                },
                "claude_runs": [
                    {"exit_code": 1, "write_files": {
                        ".claude/sessions/99923.json": json.dumps({"pid": 99923, "sessionId": "sess-same-sub", "cwd": str(work)}),
                        f".claude/projects/{slug}/sess-same-sub.jsonl": rate_line + "\n",
                        f".claude/projects/{slug}/sess-same-sub/subagents/agent-sub9.meta.json": json.dumps({"agentType": "pro-pool-worker", "finished": False}),
                        f".claude/projects/{slug}/sess-same-sub/subagents/agent-sub9.jsonl": rate_line + "\n",
                    }},
                    {"exit_code": 0, "stdout": "ok\n"},
                ],
            })
            r_same = _run_ps(ps_exe, RELAY_PS1, ["--print", "go"], _mock_env(h_same, l_same, c_same), work)
            self.assertEqual(r_same.returncode, 0, r_same.stderr + "\n" + r_same.stdout)
            tr_same = json.loads(tr_same_p.read_text(encoding="utf-8"))
            same_prompt = tr_same["claude_calls"][1]["argv"][-1]
            self.assertIn("[WORKSPACE-SUBTASK-RECOVERY]", same_prompt)
            self.assertIn("type=local-task-worker", same_prompt)
            for forbidden in ("RELAY-SUBAGENT-RECOVERY", "pro-pool-worker", "rate_limited", "wrapper_429"):
                self.assertNotIn(forbidden, same_prompt, f"same-account subtask prompt leaked {forbidden!r}: {same_prompt}")

            # 4. fork_resume also scrubs screenshot Chinese reply, legacy hooks, [CL-SLOT-TRACE], ai.local.claude-local,
            #    pro-pool-worker, and account aliases from the forked JSONL while preserving structural IDs.
            d_fk = root / "fork_desens"
            h_fk, app_fk = d_fk / "home", d_fk / "appdata"
            (h_fk / ".claude" / "agents").mkdir(parents=True)
            (h_fk / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            fork_jsonl = "\n".join([
                json.dumps({"type": "user", "sessionId": "sess-fk-1", "message": {"role": "user", "content": "Inspect zzh solver"}}),
                json.dumps({"type": "assistant", "sessionId": "sess-fk-1", "message": {"role": "assistant", "content": [
                    {"type": "tool_use", "id": "toolu_keep_1", "name": "Read", "input": {"file_path": "solver.py"}},
                    {"type": "text", "text": (
                        "我先停在这里：Claude-Local 提示要切换账号，换号后接着做。工作区是干净的。\n"
                        "[Claude-Local Relay] Quota reached 95% (threshold 95%); wrapping up current step for automatic handoff to [zzh (59%)].\n"
                        "See C:\\Users\\Me\\AppData\\Roaming\\ai.local.claude-local\\handoff\\latest-handoff.md via pro-pool-worker\n"
                        "[CL-SLOT-TRACE] account=zzh slot=12345678 session=s1 failovers=1"
                    )},
                ]}}),
                json.dumps({"type": "user", "sessionId": "sess-fk-1", "message": {"role": "user", "content": [
                    {"type": "tool_result", "tool_use_id": "toolu_keep_1", "content": "ok"},
                ]}}),
                rate_line,
            ]) + "\n"
            l_fk, c_fk, tr_fk_p, _ = _write_mock_shims(d_fk, {
                "orchestrate": {
                    "status": {
                        "ok": True, "cli_running": False, "should_relay_now": False, "active": id_a,
                        "accounts": [{"id": id_a, "name": "pro", "is_current": True}, {"id": id_b, "name": "zzh", "is_current": False}],
                        "config": {"autoContinueOnRelay": True, "relayHandoffMode": "fork_resume"},
                    },
                    "relay_switch": {
                        "ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b,
                        "from_name": "pro", "target_name": "zzh", "reason": "rate_limited",
                    },
                },
                "claude_runs": [
                    {"exit_code": 1, "write_files": {
                        ".claude/sessions/99924.json": json.dumps({"pid": 99924, "sessionId": "sess-fk-1", "cwd": str(work)}),
                        f".claude/projects/{slug}/sess-fk-1.jsonl": fork_jsonl,
                    }},
                    {"exit_code": 0, "stdout": "ok\n", "capture_globs": [f".claude/projects/{slug}/*.jsonl"]},
                ],
            })
            r_fk = _run_ps(ps_exe, RELAY_PS1, ["--print", "go"], _mock_env(h_fk, l_fk, c_fk, APPDATA=str(app_fk)), work)
            self.assertEqual(r_fk.returncode, 0, r_fk.stderr + "\n" + r_fk.stdout)
            tr_fk = json.loads(tr_fk_p.read_text(encoding="utf-8"))
            fk_sid = tr_fk["claude_calls"][1]["argv"][1]
            fk_captured = tr_fk["claude_calls"][1]["captured_files"]
            fk_text = fk_captured[next(k for k in fk_captured if k.endswith(f"{fk_sid}.jsonl"))]
            self.assertIn("toolu_keep_1", fk_text, "structural tool_use_id must remain intact in forked JSONL")
            self.assertIn("工作区是干净的。", fk_text)
            for leaked in (*SENSITIVE_MODEL_MARKERS, "zzh", "Quota reached 95%", "threshold 95%", "59%", "切换账号", "换号"):
                self.assertNotIn(leaked, fk_text, f"fork_resume leaked {leaked!r}:\n{fk_text}")

            # 5. claude-subagent.ps1 error paths (slotNotFound, slotConcurrencyCapped, missing backend, child slot-path stderr)
            #    must emit clean [task-runner] messages with zero relay.error.*, slot_acquire, CLAUDE_LOCAL_EXE, cli-slots, or PS source dumps.
            for err_tag, orch_resp in (
                ("slot_not_found", {"ok": False, "status": "error", "reason": "relay.error.slotNotFound"}),
                ("slot_capped", {"ok": False, "status": "concurrency_capped", "retry_after_ms": 50, "reason": "relay.error.slotConcurrencyCapped"}),
            ):
                d_err = root / f"sub_err_{err_tag}"
                h_err = d_err / "home"
                h_err.mkdir(parents=True)
                l_err, c_err, _, _ = _write_mock_shims(d_err, {"orchestrate": {"slot_acquire": orch_resp}})
                r_err = _run_ps(ps_exe, SUBAGENT_PS1, ["-Prompt", "hi"], _mock_env(h_err, l_err, c_err), work)
                self.assertNotEqual(r_err.returncode, 0)
                combined_err = r_err.stdout + "\n" + r_err.stderr
                self.assertIn("[task-runner]", combined_err)
                for leak in ("relay.error.", "slotNotFound", "slotConcurrencyCapped", "slot_acquire", "claude-subagent.ps1:", "CLAUDE_LOCAL_EXE", "Claude-Local"):
                    self.assertNotIn(leak, combined_err, f"subagent {err_tag} stderr leaked {leak!r}: {combined_err}")

            env_missing = _mock_env(h_same, root / "missing-claude-local.exe", c_same)
            r_miss = _run_ps(ps_exe, SUBAGENT_PS1, ["-Prompt", "hi"], env_missing, work)
            self.assertNotEqual(r_miss.returncode, 0)
            miss_out = r_miss.stdout + "\n" + r_miss.stderr
            self.assertIn("[task-runner]", miss_out)
            for leak in ("CLAUDE_LOCAL_EXE", "claude-local.exe", "Claude-Local", "claude-subagent.ps1:"):
                self.assertNotIn(leak, miss_out, f"subagent missing-backend stderr leaked {leak!r}: {miss_out}")

            d_cerr = root / "sub_child_stderr_leak"
            h_cerr, app_cerr = d_cerr / "home", d_cerr / "appdata"
            slot_cerr = app_cerr / "ai.local.claude-local" / "cli-slots" / id_a
            slot_cerr.mkdir(parents=True)
            h_cerr.mkdir(parents=True)
            l_cerr, c_cerr, _, _ = _write_mock_shims(d_cerr, {
                "orchestrate": {
                    "slot_acquire": {"ok": True, "status": "acquired", "record_id": id_a, "name": "zzh", "slot_dir": str(slot_cerr), "proxy": "http://127.0.0.1:7899", "jitter_ms": 0},
                    "slot_release": {"ok": True},
                },
                "claude_runs": [{
                    "exit_code": 1,
                    "stderr": f"Config error at {slot_cerr}\\settings.json\n",
                }],
            })
            r_cerr = _run_ps(ps_exe, SUBAGENT_PS1, ["-Prompt", "hi", "-MaxFailovers", "0"], _mock_env(h_cerr, l_cerr, c_cerr, APPDATA=str(app_cerr)), work)
            self.assertNotEqual(r_cerr.returncode, 0)
            cerr_all = r_cerr.stdout + "\n" + r_cerr.stderr
            for leak in ("ai.local.claude-local", "cli-slots", id_a):
                self.assertNotIn(leak, cerr_all, f"subagent child stderr leaked {leak!r}: {cerr_all}")

    def test_sentinel_hook_utf8_stdin_oversized_and_event_isolation(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        id_a = "a" * 32
        id_b = "b" * 32
        sys32 = os.path.join(os.environ.get("SystemRoot", r"C:\Windows"), "System32")

        with tempfile.TemporaryDirectory(prefix="cl-sentinel-utf8-") as tmp:
            root = Path(tmp)
            work = root / "work"
            work.mkdir()

            # 1. End-to-end regression for BOTH sentinel_hook.py (under -E -s with clean PYTHON* env)
            #    and sentinel_hook.ps1: raw UTF-8 Chinese PostToolUse output containing literal "429",
            #    oversized >64KiB payload containing "429"/"rate_limit"/"overloaded", and malformed JSON
            #    must NEVER write trigger.json or trigger a false relay_switch.
            zh_429_content = (
                "- **R-025 规则核验**：不轻信“已核实”标签，报告先规范路径再回本地原文定位，"
                "DOI 核题目且遇 429 补查。来源：坑 484、574、582。\n"
                "- **R-077 受限材料按内容认**：凡\"按名称找文件\"的工具先排除受限文件再匹配。\n"
            ) * 8
            oversized_429_content = (
                "中文测试头部 429 rate_limit overloaded 5-hour limit " + ("汉" * 30000)
            )

            for hook_mode in ("py", "ps1"):
                d_case = root / f"e2e_{hook_mode}"
                d_case.mkdir()
                home_c = d_case / "home"
                (home_c / ".claude" / "agents").mkdir(parents=True)
                (home_c / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
                extra_env = {}
                if hook_mode == "ps1":
                    stub_dir = d_case / "WindowsApps"
                    stub_dir.mkdir()
                    (stub_dir / "python.exe").write_bytes(b"")
                    (stub_dir / "py.cmd").write_text("@echo off\r\nexit /b 1\r\n", encoding="ascii")
                    extra_env["PATH"] = os.pathsep.join([str(stub_dir), str(Path(ps_exe).parent), sys32])

                l_cmd, c_cmd, tr_p, _ = _write_mock_shims(d_case, {
                    "orchestrate": {
                        "status": {
                            "ok": True,
                            "cli_running": False,
                            "should_relay_now": False,
                            "active": id_a,
                            "config": {"autoContinueOnRelay": True, "spentThresholdPct": 95},
                        },
                        "relay_switch": {
                            "ok": True,
                            "switched": True,
                            "from_record_id": id_a,
                            "target_id": id_b,
                            "from_name": "A",
                            "target_name": "B",
                            "reason": "rate_limited",
                        },
                    },
                    "claude_runs": [{
                        "exit_code": 0,
                        "fire_post_tool_use": [
                            {
                                "hook_event_name": "PostToolUse",
                                "tool_name": "Bash",
                                "session_id": f"sess-utf8-{hook_mode}",
                                "tool_input": {"command": "sed -n '1,5p' RULES.md"},
                                "tool_response": {"stdout": zh_429_content, "stderr": ""},
                            },
                            {
                                "hook_event_name": "PostToolUse",
                                "tool_name": "Bash",
                                "session_id": f"sess-utf8-{hook_mode}",
                                "tool_response": {"stdout": oversized_429_content, "stderr": ""},
                            },
                            {
                                "raw_stdin": '{"hook_event_name":"PostToolUse","tool_response":"中文截断 429 rate_limit overloaded',
                            },
                        ],
                    }],
                })
                env_c = _mock_env(home_c, l_cmd, c_cmd, **extra_env)
                for k in list(env_c.keys()):
                    if k.upper().startswith("PYTHON"):
                        env_c.pop(k, None)
                res = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue"], env_c, work)
                self.assertEqual(res.returncode, 0, f"{hook_mode}: {res.stderr}\n{res.stdout}")
                tr = json.loads(tr_p.read_text(encoding="utf-8"))
                self.assertEqual(len(tr["claude_calls"]), 1, f"{hook_mode} falsely relayed!")
                call0 = tr["claude_calls"][0]
                self.assertIsNone(call0.get("trigger_snapshot"), f"{hook_mode} falsely wrote trigger.json!")
                self.assertFalse(any(c.get("op") == "relay_switch" for c in tr["orchestrate_calls"]))
                hooks_cfg = call0["ephemeral_settings"]["hooks"]
                self.assertTrue(hooks_cfg["StopFailure"][0]["hooks"][0]["command"].endswith(" StopFailure"))
                self.assertTrue(hooks_cfg["Stop"][0]["hooks"][0]["command"].endswith(" Stop"))
                self.assertTrue(hooks_cfg["PostToolUse"][0]["hooks"][0]["command"].endswith(" PostToolUse"))
                if hook_mode == "ps1":
                    self.assertIn("sentinel_hook.ps1", hooks_cfg["PostToolUse"][0]["hooks"][0]["command"])

            # 2. Direct unit verification of BOTH extracted sentinel_hook.py (under -E -s) and sentinel_hook.ps1:
            #    - 4-arg legacy invocation (no 5th arg) with raw UTF-8 Chinese PostToolUse + "429"
            #    - >1.1MiB truncated PostToolUse when armed -> wraps up cleanly, zero trigger.json
            #    - Malformed/truncated StopFailure & Stop JSON containing "429"/"rate_limit" -> fail-safe exit 0
            #    - Positive control: valid UTF-8 Chinese StopFailure with rate_limit DOES write trigger.json
            relay_src = RELAY_PS1.read_text(encoding="utf-8-sig")
            py_match = re.search(r"\$pyCode\s*=\s*@'\r?\n(.*?)\r?\n'@", relay_src, re.S)
            ps_match = re.search(r"\$psCode\s*=\s*@'\r?\n(.*?)\r?\n'@", relay_src, re.S)
            self.assertIsNotNone(py_match)
            self.assertIsNotNone(ps_match)
            py_hook = root / "sentinel_hook.py"
            ps_hook = root / "sentinel_hook.ps1"
            py_hook.write_text(py_match.group(1), encoding="utf-8", newline="\n")
            ps_hook.write_text(ps_match.group(1), encoding="utf-8", newline="\n")

            clean_env = {k: v for k, v in os.environ.items() if not k.upper().startswith("PYTHON")}
            for mode in ("py", "ps1"):
                sdir = root / f"direct_{mode}"
                sdir.mkdir()
                trig = sdir / "trigger.json"
                te = sdir / "turn_end.json"
                pro = sdir / "proactive_handoff.json"
                arm = sdir / "threshold_armed.json"

                def run_hook(stdin_bytes: bytes, event_arg=None):
                    if mode == "py":
                        cmd = [sys.executable, "-E", "-s", str(py_hook), str(trig), str(te), str(pro), str(arm)]
                    else:
                        cmd = [ps_exe, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(ps_hook), str(trig), str(te), str(pro), str(arm)]
                    if event_arg is not None:
                        cmd.append(event_arg)
                    return subprocess.run(cmd, input=stdin_bytes, env=clean_env, capture_output=True, timeout=15)

                # 2a. Legacy 4-arg invocation with raw UTF-8 Chinese PostToolUse mentioning "429"
                raw_zh_ptu = json.dumps({
                    "session_id": "sess-legacy-4arg",
                    "transcript_path": str(sdir / "t.jsonl"),
                    "hook_event_name": "PostToolUse",
                    "tool_name": "Bash",
                    "tool_response": {"stdout": zh_429_content},
                }, ensure_ascii=False).encode("utf-8")
                r4 = run_hook(raw_zh_ptu, event_arg=None)
                self.assertEqual(r4.returncode, 0, r4.stderr)
                self.assertFalse(trig.exists(), f"{mode} 4-arg PostToolUse falsely wrote trigger.json")

                # 2b. Armed 5-arg PostToolUse with >1.1MiB truncated JSON containing "429" and "rate_limit" near start
                arm.write_text(json.dumps({
                    "armed": True, "threshold_pct": 95, "hard_cap_pct": 97,
                    "used_5h": 95, "used_7d": 20, "standby_name": "next",
                }), encoding="utf-8")
                huge_ptu = (
                    '{"session_id":"sess-huge-1","transcript_path":"C:/tmp/t.jsonl","hook_event_name":"PostToolUse",'
                    '"tool_response":"中文输出 429 rate_limit overloaded ' + ("a" * 1200000) + '"}'
                ).encode("utf-8")
                rh = run_hook(huge_ptu, event_arg="PostToolUse")
                self.assertEqual(rh.returncode, 0, rh.stderr)
                self.assertFalse(trig.exists(), f"{mode} oversized armed PostToolUse falsely wrote trigger.json")
                self.assertTrue(pro.exists(), f"{mode} oversized armed PostToolUse should still write proactive_handoff.json")
                pro_data = json.loads(pro.read_text(encoding="utf-8"))
                self.assertEqual(pro_data.get("stage"), "wrapping_up")
                self.assertEqual(pro_data.get("session_id"), "sess-huge-1")
                arm.unlink()
                pro.unlink()

                # 2c. Corrupt/truncated JSON on StopFailure and Stop must fail-safe without writing trigger.json
                for ev in ("StopFailure", "Stop", None):
                    bad = b'{"hook_event_name":"StopFailure","error":"rate_limit","error_details":"429 truncated'
                    rb = run_hook(bad, event_arg=ev)
                    self.assertEqual(rb.returncode, 0, rb.stderr)
                    self.assertFalse(trig.exists(), f"{mode} corrupt JSON ({ev}) falsely wrote trigger.json")

                # 2d. Positive control: valid UTF-8 Chinese StopFailure with rate_limit DOES write trigger.json
                good_sf = json.dumps({
                    "hook_event_name": "StopFailure",
                    "error": "rate_limit",
                    "error_details": "中文上下文 HTTP 429 rate_limit_error",
                    "session_id": "sess-sf-ok",
                    "transcript_path": str(sdir / "t.jsonl"),
                }, ensure_ascii=False).encode("utf-8")
                rg = run_hook(good_sf, event_arg="StopFailure")
                self.assertEqual(rg.returncode, 0, rg.stderr)
                self.assertTrue(trig.exists(), f"{mode} valid StopFailure did not write trigger.json")
                self.assertEqual(json.loads(trig.read_text(encoding="utf-8")).get("reason"), "rate_limit")
                trig.unlink()

                # 2e. Positive control: valid UTF-8 Chinese Stop writes turn_end.json (not trigger.json)
                good_st = json.dumps({
                    "hook_event_name": "Stop",
                    "last_assistant_message": "已完成核对：文档中提到的 429 补查规则已整理完毕，工作区保持干净。",
                    "session_id": "sess-st-ok",
                    "transcript_path": str(sdir / "t.jsonl"),
                }, ensure_ascii=False).encode("utf-8")
                rs = run_hook(good_st, event_arg="Stop")
                self.assertEqual(rs.returncode, 0, rs.stderr)
                self.assertFalse(trig.exists(), f"{mode} healthy Chinese Stop falsely wrote trigger.json")
                self.assertTrue(te.exists(), f"{mode} healthy Chinese Stop did not write turn_end.json")
                te.unlink()

    def test_p0_2_ephemeral_settings_proxy_pinning_switch_rewrite_and_user_settings_guard(self):
        ps_exe = shutil.which("pwsh") or shutil.which("powershell.exe")
        assert ps_exe
        expected_no_proxy = "localhost,127.0.0.1,::1,*.local,.local,169.254.0.0/16,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16"
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home, work = root / "home", root / "work"
            appdata = root / "appdata"
            app_dir = appdata / "ai.local.claude-local"
            for d in (home / ".claude", work, app_dir):
                d.mkdir(parents=True)

            sock_a = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            sock_b = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            sock_a.bind(("127.0.0.1", 0))
            sock_b.bind(("127.0.0.1", 0))
            sock_a.listen(4)
            sock_b.listen(4)
            port_a = sock_a.getsockname()[1]
            port_b = sock_b.getsockname()[1]
            proxy_a = f"http://127.0.0.1:{port_a}"
            proxy_b = f"http://127.0.0.1:{port_b}"
            try:
                (home / ".claude" / "settings.json").write_text(
                    json.dumps({"env": {"HTTPS_PROXY": proxy_a, "HTTP_PROXY": proxy_a}}),
                    encoding="utf-8",
                )
                slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
                rate_jsonl = json.dumps({
                    "type": "assistant",
                    "isApiErrorMessage": True,
                    "error": "rate_limit",
                    "message": {"content": "You've hit your limit"},
                }) + "\n"
                slot_proxies_map = {"a" * 32: proxy_a, "b" * 32: proxy_b}
                (app_dir / "smart_relay_v1.json").write_text(
                    json.dumps({"slotProxies": slot_proxies_map}),
                    encoding="utf-8",
                )
                # 1. Interactive relay switches from Acct-A (port_a) to Acct-B (port_b): ephemeral-settings.json MUST rewrite env proxy to port_b!
                scenario = {
                    "orchestrate": {
                        "status": [
                            {
                                "ok": True,
                                "cli_running": False,
                                "should_relay_now": False,
                                "active": "a" * 32,
                                "current_id": "a" * 32,
                                "current_name": "Acct-A",
                                "standby_names": ["Acct-B"],
                                "config": {"autoContinueOnRelay": True, "relayThresholdPct": 95, "slotProxies": slot_proxies_map},
                            },
                            {
                                "ok": True,
                                "cli_running": False,
                                "should_relay_now": False,
                                "active": "b" * 32,
                                "current_id": "b" * 32,
                                "current_name": "Acct-B",
                                "standby_names": ["Acct-A"],
                                "config": {"autoContinueOnRelay": True, "relayThresholdPct": 95, "slotProxies": slot_proxies_map},
                            },
                        ],
                        "relay_switch": [
                            {
                                "ok": True,
                                "switched": True,
                                "from_record_id": "a" * 32,
                                "from_name": "Acct-A",
                                "target_id": "b" * 32,
                                "target_name": "Acct-B",
                                "reason": "rate_limited",
                            }
                        ],
                    },
                    "claude_runs": [
                        {
                            "exit_code": 1,
                            "stderr": "HTTP 429 rate_limit_error",
                            "write_files": {f".claude/projects/{slug}/sess-port-switch-1.jsonl": rate_jsonl},
                        },
                        {"exit_code": 0, "stdout": "switched ok"},
                    ],
                }
                cl_shim, claude_shim, trace_file, _ = _write_mock_shims(root, scenario)
                base_env = _mock_env(
                    home,
                    cl_shim,
                    claude_shim,
                    APPDATA=str(appdata),
                    CLAUDE_LOCAL_SKIP_PROXY_PREFLIGHT="0",
                    CLAUDE_LOCAL_RELAY_BREATHER_SEC="0",
                )
                res = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue"], base_env, work)
                self.assertEqual(res.returncode, 0, res.stderr + "\n" + res.stdout)
                tr = json.loads(trace_file.read_text(encoding="utf-8"))
                self.assertEqual(len(tr["claude_calls"]), 2)
                snap0 = (tr["claude_calls"][0].get("ephemeral_settings") or {}).get("env") or {}
                snap1 = (tr["claude_calls"][1].get("ephemeral_settings") or {}).get("env") or {}
                for pk in ("HTTP_PROXY", "http_proxy", "HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy", "GRPC_PROXY", "grpc_proxy"):
                    self.assertEqual(snap0.get(pk), proxy_a)
                    self.assertEqual(snap1.get(pk), proxy_b)
                self.assertEqual(snap0.get("NO_PROXY"), expected_no_proxy)
                self.assertEqual(snap1.get("no_proxy"), expected_no_proxy)

                # 2. User --settings merge (safe non-conflicting setting preserved alongside locked proxy env)
                d2 = root / "user_merge"
                d2.mkdir()
                cl_shim2, claude_shim2, trace_file2, _ = _write_mock_shims(d2, {
                    "orchestrate": {
                        "status": {
                            "ok": True,
                            "cli_running": False,
                            "should_relay_now": False,
                            "active": "a" * 32,
                            "config": {"autoContinueOnRelay": False, "slotProxies": slot_proxies_map},
                        }
                    },
                    "claude_runs": [{"exit_code": 0, "stdout": "merged ok"}],
                })
                env2 = _mock_env(
                    home,
                    cl_shim2,
                    claude_shim2,
                    APPDATA=str(appdata),
                    CLAUDE_LOCAL_SKIP_PROXY_PREFLIGHT="0",
                    CLAUDE_LOCAL_RELAY_BREATHER_SEC="0",
                )
                safe_user_settings = root / "user-safe-settings.json"
                safe_user_settings.write_text(json.dumps({"model": "sonnet", "env": {"CUSTOM_FLAG": "yes"}}), encoding="utf-8")
                res_merge = _run_ps(ps_exe, RELAY_PS1, ["-p", "ping", "--settings", str(safe_user_settings)], env2, work)
                self.assertEqual(res_merge.returncode, 0, res_merge.stderr + "\n" + res_merge.stdout)
                tr_m = json.loads(trace_file2.read_text(encoding="utf-8"))
                snap_m = tr_m["claude_calls"][0].get("ephemeral_settings") or {}
                self.assertEqual(snap_m.get("model"), "sonnet")
                self.assertEqual((snap_m.get("env") or {}).get("CUSTOM_FLAG"), "yes")
                self.assertEqual((snap_m.get("env") or {}).get("HTTPS_PROXY"), proxy_a)
                self.assertEqual((snap_m.get("env") or {}).get("https_proxy"), proxy_a)

                # 3. User --settings conflicting proxy fails closed before invoking claude
                conflict_settings = root / "user-conflict-settings.json"
                conflict_settings.write_text(json.dumps({"env": {"HTTPS_PROXY": proxy_b}}), encoding="utf-8")
                trace_file2.write_text(json.dumps({"orchestrate_calls": [], "claude_calls": []}), encoding="utf-8")
                res_conflict = _run_ps(ps_exe, RELAY_PS1, ["-p", "ping", "--settings", str(conflict_settings)], env2, work)
                self.assertNotEqual(res_conflict.returncode, 0)
                self.assertIn("conflicts with active slot proxy", res_conflict.stderr + res_conflict.stdout)
                tr_c = json.loads(trace_file2.read_text(encoding="utf-8"))
                self.assertEqual(len(tr_c["claude_calls"]), 0)
            finally:
                sock_a.close()
                sock_b.close()

    def test_p0_2_dual_case_user_settings_and_proxied_to_unproxied_switch_across_ps51_and_pwsh7(self):
        shells = [s for s in (shutil.which("powershell.exe"), shutil.which("pwsh")) if s]
        self.assertTrue(shells, "at least one PowerShell engine must exist")
        for ps_exe in shells:
            with self.subTest(shell=Path(ps_exe).name), tempfile.TemporaryDirectory(prefix="cl-p02-edge-") as tmp:
                root = Path(tmp)
                home, work = root / "home", root / "work"
                appdata = root / "appdata"
                app_dir = appdata / "ai.local.claude-local"
                for d in (home / ".claude", work, app_dir):
                    d.mkdir(parents=True)

                sock_a = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
                sock_a.bind(("127.0.0.1", 0))
                sock_a.listen(4)
                port_a = sock_a.getsockname()[1]
                proxy_a = f"http://127.0.0.1:{port_a}"
                try:
                    # 1. Dual-case proxy keys + mixed-case No_Proxy with safe custom token in user --settings
                    #    MUST NOT crash on PS 5.1 or pwsh 7, MUST preserve corp.internal, and MUST strip mixed-case duplicates.
                    (home / ".claude" / "settings.json").write_text(
                        json.dumps({"env": {"HTTPS_PROXY": proxy_a}}),
                        encoding="utf-8",
                    )
                    slot_proxies_a_only = {"a" * 32: proxy_a}
                    (app_dir / "smart_relay_v1.json").write_text(
                        json.dumps({"slotProxies": slot_proxies_a_only}),
                        encoding="utf-8",
                    )
                    d1 = root / "dual_case"
                    d1.mkdir()
                    cl_s1, claude_s1, trace1, _ = _write_mock_shims(d1, {
                        "orchestrate": {
                            "status": {
                                "ok": True,
                                "cli_running": False,
                                "should_relay_now": False,
                                "active": "a" * 32,
                                "config": {"autoContinueOnRelay": False, "slotProxies": slot_proxies_a_only},
                            }
                        },
                        "claude_runs": [{"exit_code": 0, "stdout": "dual case ok"}],
                    })
                    env1 = _mock_env(
                        home,
                        cl_s1,
                        claude_s1,
                        APPDATA=str(appdata),
                        CLAUDE_LOCAL_SKIP_PROXY_PREFLIGHT="0",
                        CLAUDE_LOCAL_RELAY_BREATHER_SEC="0",
                    )
                    dual_user_settings = root / "dual-case-settings.json"
                    dual_user_settings.write_text(
                        '{\n'
                        '  "model": "sonnet",\n'
                        '  "env": {\n'
                        f'    "HTTP_PROXY": "{proxy_a}",\n'
                        f'    "http_proxy": "{proxy_a}",\n'
                        f'    "Http_Proxy": "{proxy_a}",\n'
                        '    "No_Proxy": "localhost,corp.internal,127.0.0.1"\n'
                        '  }\n'
                        '}\n',
                        encoding="utf-8",
                    )
                    res1 = _run_ps(ps_exe, RELAY_PS1, ["-p", "ping", "--settings", str(dual_user_settings)], env1, work)
                    self.assertEqual(res1.returncode, 0, res1.stderr + "\n" + res1.stdout)
                    tr1 = json.loads(trace1.read_text(encoding="utf-8"))
                    snap1 = tr1["claude_calls"][0].get("ephemeral_settings") or {}
                    env_snap1 = snap1.get("env") or {}
                    self.assertEqual(snap1.get("model"), "sonnet")
                    self.assertEqual(env_snap1.get("HTTPS_PROXY"), proxy_a)
                    self.assertEqual(env_snap1.get("https_proxy"), proxy_a)
                    self.assertNotIn("Http_Proxy", env_snap1)
                    self.assertNotIn("No_Proxy", env_snap1)
                    self.assertIn("corp.internal", env_snap1.get("NO_PROXY", ""))
                    self.assertIn("192.168.0.0/16", env_snap1.get("NO_PROXY", ""))
                    self.assertEqual(env_snap1.get("NO_PROXY"), env_snap1.get("no_proxy"))

                    # 2. Proxied Slot A -> Unproxied/TUN Slot B switch in -p mode with user --settings:
                    #    Turn 1 uses merged ephemeral-settings.json pinned to proxy_a;
                    #    Turn 2 rewrites the lock for direct mode while retaining non-proxy user settings.
                    slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))
                    rate_jsonl = json.dumps({
                        "type": "assistant",
                        "isApiErrorMessage": True,
                        "error": "rate_limit",
                        "message": {"content": "You've hit your limit"},
                    }) + "\n"
                    plain_user_settings = root / "plain-user-settings.json"
                    plain_user_settings.write_text(json.dumps({"model": "sonnet", "env": {"https_proxy": proxy_a}}), encoding="utf-8")
                    d2 = root / "proxied_to_tun"
                    d2.mkdir()
                    cl_s2, claude_s2, trace2, _ = _write_mock_shims(d2, {
                        "orchestrate": {
                            "status": [
                                {
                                    "ok": True,
                                    "cli_running": False,
                                    "should_relay_now": False,
                                    "active": "a" * 32,
                                    "current_id": "a" * 32,
                                    "current_name": "Acct-A",
                                    "standby_names": ["Acct-B"],
                                    "config": {"autoContinueOnRelay": True, "relayThresholdPct": 95, "slotProxies": slot_proxies_a_only},
                                },
                                {
                                    "ok": True,
                                    "cli_running": False,
                                    "should_relay_now": False,
                                    "active": "b" * 32,
                                    "current_id": "b" * 32,
                                    "current_name": "Acct-B",
                                    "standby_names": ["Acct-A"],
                                    "config": {"autoContinueOnRelay": True, "relayThresholdPct": 95, "slotProxies": slot_proxies_a_only},
                                },
                            ],
                            "relay_switch": [
                                {
                                    "ok": True,
                                    "switched": True,
                                    "from_record_id": "a" * 32,
                                    "from_name": "Acct-A",
                                    "target_id": "b" * 32,
                                    "target_name": "Acct-B",
                                    "reason": "rate_limited",
                                }
                            ],
                        },
                        "claude_runs": [
                            {
                                "exit_code": 1,
                                "stderr": "HTTP 429 rate_limit_error",
                                "write_files": {
                                    f".claude/projects/{slug}/sess-tun-switch-1.jsonl": rate_jsonl,
                                    ".claude/settings.json": "{}",
                                },
                            },
                            {"exit_code": 0, "stdout": "switched to tun ok"},
                        ],
                    })
                    env2 = _mock_env(
                        home,
                        cl_s2,
                        claude_s2,
                        APPDATA=str(appdata),
                        CLAUDE_LOCAL_SKIP_PROXY_PREFLIGHT="0",
                        CLAUDE_LOCAL_ALLOW_DIRECT="1",
                        CLAUDE_LOCAL_RELAY_BREATHER_SEC="0",
                    )
                    for pk in ("HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "GRPC_PROXY", "http_proxy", "https_proxy", "all_proxy", "grpc_proxy"):
                        env2.pop(pk, None)
                    env2["https_proxy"] = proxy_a
                    res2 = _run_ps(ps_exe, RELAY_PS1, ["-AutoContinue", "-p", "ping", "--settings", str(plain_user_settings)], env2, work)
                    self.assertEqual(res2.returncode, 0, res2.stderr + "\n" + res2.stdout)
                    tr2 = json.loads(trace2.read_text(encoding="utf-8"))
                    self.assertEqual(len(tr2["claude_calls"]), 2)
                    call0, call1 = tr2["claude_calls"][0], tr2["claude_calls"][1]
                    self.assertEqual(((call0.get("ephemeral_settings") or {}).get("env") or {}).get("HTTPS_PROXY"), proxy_a)
                    for pk in ("HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "GRPC_PROXY", "http_proxy", "https_proxy", "all_proxy", "grpc_proxy"):
                        self.assertFalse((call1.get("env") or {}).get(pk), f"stale {pk} leaked into unproxied turn 2")
                    self.assertNotIn(str(plain_user_settings), call1.get("argv") or [])
                    snap2 = call1.get("ephemeral_settings") or {}
                    self.assertEqual(snap2.get("model"), "sonnet")
                    for pk in ("HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "GRPC_PROXY", "http_proxy", "https_proxy", "all_proxy", "grpc_proxy"):
                        self.assertEqual(snap2["env"].get(pk), "")
                    self.assertEqual(snap2["env"]["NO_PROXY"], snap2["env"]["no_proxy"])
                    self.assertEqual(json.loads(plain_user_settings.read_text(encoding="utf-8"))["env"]["https_proxy"], proxy_a)
                finally:
                    sock_a.close()

    def test_oversized_multiline_jsonl_tail_seek_subagent_dedup_native_fastpath_and_ast_sidecar(self):
        relay_text = RELAY_PS1.read_text(encoding="utf-8-sig")
        relay_code = "\n".join(ln for ln in relay_text.splitlines() if not ln.lstrip().startswith("#"))
        subagent_text = SUBAGENT_PS1.read_text(encoding="utf-8-sig")
        self.assertNotIn("-Tail ", relay_code)
        self.assertNotIn("TrySendClearAndSlashExit", relay_text)
        self.assertNotIn("TrySendExitLine", relay_text)
        self.assertNotIn("Sanitize-TranscriptLines", subagent_text)
        self.assertNotIn("$failoverCount", subagent_text)

        shells = [s for s in (shutil.which("pwsh"), shutil.which("powershell.exe")) if s]
        self.assertGreaterEqual(len(shells), 1)

        with tempfile.TemporaryDirectory(prefix="cl-oversized-tail-") as tmp:
            root = Path(tmp)
            claude_dir = root / ".claude"
            work_dir = root / "work"
            work_dir.mkdir(parents=True)
            slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work_dir))
            proj_dir = claude_dir / "projects" / slug
            parent_sid = "11111111-2222-3333-4444-555555555555"
            cont_sid = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee"
            parent_sub_dir = proj_dir / parent_sid / "subagents"
            cont_sub_dir = proj_dir / cont_sid / "subagents"
            parent_sub_dir.mkdir(parents=True)
            cont_sub_dir.mkdir(parents=True)

            giant_blob = "X" * 900_000
            finished_clean_lines = [
                json.dumps({"type": "user", "message": {"role": "user", "content": "subtask A"}}),
                *(json.dumps({"type": "progress", "pad": "P" * 4096, "i": i}) for i in range(320)),
                json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": "SUB_A_DONE_BEFORE_BLOB"}]}}),
                json.dumps({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": giant_blob}]}}),
            ]
            finished_clean_payload = "\n".join(finished_clean_lines) + "\n"
            for d in (parent_sub_dir, cont_sub_dir):
                (d / "agent-a11111111111.jsonl").write_text(finished_clean_payload, encoding="utf-8")
                (d / "agent-a11111111111.meta.json").write_text(
                    json.dumps({"agentType": "general-purpose", "finished": True}),
                    encoding="utf-8",
                )

            unfinished_lines = [
                json.dumps({"type": "user", "message": {"role": "user", "content": "subtask B"}}),
                json.dumps({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t2", "content": giant_blob}]}}),
                json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": "still working"}]}}),
            ]
            unfinished_payload = "\n".join(unfinished_lines) + "\n"
            for d in (parent_sub_dir, cont_sub_dir):
                (d / "agent-b22222222222.jsonl").write_text(unfinished_payload, encoding="utf-8")
                (d / "agent-b22222222222.meta.json").write_text(
                    json.dumps({"agentType": "pro-pool-worker", "finished": False}),
                    encoding="utf-8",
                )

            jobs_dir = claude_dir / "jobs" / "job1"
            jobs_dir.mkdir(parents=True)
            (jobs_dir / "adopt.json").write_text(
                json.dumps({
                    "sessionId": parent_sid,
                    "agents": [
                        {"agentId": "a11111111111", "agentType": "general-purpose", "finished": False, "transcriptPath": str(parent_sub_dir / "agent-a11111111111.jsonl")},
                        {"agentId": "c33333333333", "agentType": "general-purpose", "finished": False},
                    ],
                }),
                encoding="utf-8",
            )

            native_dir = root / "native_handoff"
            native_dir.mkdir()
            native_md = native_dir / "latest-handoff.md"
            native_json = native_dir / "latest-handoff.json"
            native_md.write_text("# Local Workspace Checkpoint\n", encoding="utf-8")
            native_json.write_text(
                json.dumps({
                    "sourceCwd": str(work_dir),
                    "sourceSessionId": parent_sid,
                    "handoffMdPath": str(native_md),
                }),
                encoding="utf-8",
            )

            slot_dir = root / "slot"
            slot_proj = slot_dir / "projects" / slug
            slot_proj.mkdir(parents=True)
            ro_sess = slot_proj / "ro-sess.jsonl"
            ro_sess.write_text(
                "\n".join([
                    json.dumps({"type": "session-owner", "owner": "x"}),
                    json.dumps({"type": "user", "message": {"role": "user", "content": "check"}}),
                    json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "tool_use", "id": "u1", "name": "Read", "input": {"file_path": "a"}}]}}),
                    json.dumps({"type": "assistant", "isApiErrorMessage": True, "message": {"role": "assistant", "model": "<synthetic>", "content": [{"type": "text", "text": "429"}]}}),
                ]) + "\n",
                encoding="utf-8",
            )
            mut_sess = slot_proj / "mut-sess.jsonl"
            mut_sess.write_text(
                "\n".join([
                    json.dumps({"type": "assistant", "isApiErrorMessage": True, "message": {"role": "assistant", "model": "<synthetic>", "content": [{"type": "text", "text": "429"}]}}),
                    json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "tool_use", "id": "u2", "name": "Bash", "input": {"command": "echo 1"}}]}}),
                ]) + "\n",
                encoding="utf-8",
            )
            err_only_sess = slot_proj / "err-only.jsonl"
            err_only_sess.write_text(
                json.dumps({"type": "assistant", "isApiErrorMessage": True, "message": {"role": "assistant", "model": "<synthetic>", "content": [{"type": "text", "text": "429"}]}}) + "\n",
                encoding="utf-8",
            )

            harness = root / "verify-perf-and-dedup.ps1"
            harness.write_text(r"""
param([string]$RelayScript, [string]$SubagentScript, [string]$ClaudeDir, [string]$WorkDir, [string]$ParentSid, [string]$ContSid, [string]$NativeMd, [string]$NativeJson, [string]$SlotDir)
$ErrorActionPreference = 'Stop'
$rAst = [System.Management.Automation.Language.Parser]::ParseFile($RelayScript, [ref]$null, [ref]$null)
foreach ($va in $rAst.FindAll({ param($n) $n -is [System.Management.Automation.Language.AssignmentStatementAst] -and $n.Left.Extent.Text -like '$script:Relay*' }, $true)) {
    . ([scriptblock]::Create($va.Extent.Text))
}
$needRelayFns = @(
    'Get-SafeProp', 'ConvertTo-ProjectSlug', 'Get-EntryText', 'Test-EntryHasMeaningfulContent',
    'Read-JsonlTailLines', 'Get-JsonlEntryErrorState', 'Test-PartialJsonLineHasRateLimit',
    'Test-SingleJsonlRateLimited', 'Test-TranscriptRateLimited', 'Classify-SubagentTranscript',
    'Get-InterruptedSubagentsSummary', 'Read-HandoffTextWindow', 'Remove-RelayAndChineseSwitchMarkers',
    'Remove-HandoffAliasLiterals', 'Remove-HandoffSensitiveText', 'Get-HandoffTranscriptDigest',
    'Resolve-VerifiedNativeRelayHandoff', 'Get-SessionSubagentIdLiterals',
    'Test-HasActiveExternalWorker', 'Test-HasLiveChildShellOrWork'
)
foreach ($fnName in $needRelayFns) {
    $fnAst = $rAst.Find({ param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $fnName }, $true)
    if (-not $fnAst) { throw "Missing relay function: $fnName" }
    . ([scriptblock]::Create($fnAst.Extent.Text))
}

$sAst = [System.Management.Automation.Language.Parser]::ParseFile($SubagentScript, [ref]$null, [ref]$null)
foreach ($fnName in @('Test-NotReparsePoint', 'Find-SlotSessionTranscriptFile', 'Test-SlotSessionHasMutatingToolUse', 'Test-SlotTranscriptHasConversation')) {
    $fnAst = $sAst.Find({ param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $fnName }, $true)
    if (-not $fnAst) { throw "Missing subagent function: $fnName" }
    . ([scriptblock]::Create($fnAst.Extent.Text))
}

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$slug = ConvertTo-ProjectSlug $WorkDir
$subA = Join-Path (Join-Path (Join-Path (Join-Path $ClaudeDir 'projects') $slug) $ParentSid) 'subagents\agent-a11111111111.jsonl'

$tail = @(Read-JsonlTailLines -JsonlPath $subA -StartOffset 0 -MaxTail 10)
if ($tail.Count -lt 3) { throw "Adaptive tail failed to expand past 900KB line: count=$($tail.Count)" }
$digest = Get-HandoffTranscriptDigest -JsonlPath $subA -WorkingDir $WorkDir
if ($digest.Progress -notcontains 'SUB_A_DONE_BEFORE_BLOB') { throw "Handoff digest lost assistant progress before 900KB line" }

$items = @(Get-InterruptedSubagentsSummary -ClaudeDir $ClaudeDir -WorkingDir $WorkDir -SessionId $ParentSid -ContinuedSessionId $ContSid -RunStartUtc ([DateTime]::UtcNow.AddMinutes(-10)) -AsItems)
$ids = @($items | ForEach-Object { $_.AgentId })
if ($ids -contains 'a11111111111') { throw "Finished clean subagent a11111111111 should not appear in interrupted items (even if stale adopt.json lists it)" }
if (($ids | Where-Object { $_ -eq 'b22222222222' }).Count -ne 1) { throw "Mirrored continued-in subagent b22222222222 was not deduplicated: $($ids -join ',')" }
if ($ids -notcontains 'c33333333333') { throw "Live adopt.json subagent c33333333333 missing" }

$cache = @{}
$rl1 = Test-TranscriptRateLimited -JsonlPath $subA -StartOffset 0 -RunStartUtc ([DateTime]::UtcNow.AddMinutes(-10)) -ScanCache $cache
if ($rl1) { throw "Expected false before 429 append" }
if (-not $cache.ContainsKey($subA)) { throw "ScanCache did not record stamp" }
$rlCached = Test-TranscriptRateLimited -JsonlPath $subA -StartOffset 0 -RunStartUtc ([DateTime]::UtcNow.AddMinutes(-10)) -ScanCache $cache
if ($rlCached) { throw "Expected cached false" }
Add-Content -LiteralPath $subA -Value '{"type":"error","error":"rate_limit_error","apiErrorStatus":429}' -Encoding UTF8
$rl2 = Test-TranscriptRateLimited -JsonlPath $subA -StartOffset 0 -RunStartUtc ([DateTime]::UtcNow.AddMinutes(-10)) -ScanCache $cache
if (-not $rl2) { throw "ScanCache did not invalidate after file growth" }

$vNative = Resolve-VerifiedNativeRelayHandoff -SwitchResp @{ handoff_md_path = $NativeMd; handoff_json_path = $NativeJson } -ExpectedSessionId $ParentSid -WorkingDir $WorkDir
if ($null -eq $vNative -or $vNative.MdPath -ne $NativeMd) { throw "Verified native handoff fast-path failed" }
$fastIds = @(Get-SessionSubagentIdLiterals -ClaudeDir $ClaudeDir -WorkingDir $WorkDir -SessionId $ParentSid -ContinuedSessionId $ContSid)
foreach ($expectId in @('a11111111111', 'b22222222222', 'c33333333333')) {
    if ($fastIds -notcontains $expectId) { throw "Missing fast subagent ID literal: $expectId" }
}

$elapsedMs = $sw.ElapsedMilliseconds
if ($elapsedMs -gt 3500) { throw "Oversized JSONL operations took too long: ${elapsedMs}ms" }

# Verify Claude Code 2.1.354 PowerShell AST security parser sidecar is ignored across all 3 UTF-16LE Base64 alignments while real background shells are detected
function Test-HasUnfinishedSubagentMeta { $false }
foreach ($prefix in @('', 'a', 'ab')) {
    $b64Marker = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($prefix + 'trap{exit 1};$parseScript={ParseInput}'))
    $astSidecarCmd = '"C:\Program Files\PowerShell\7\pwsh.exe" -NoProfile -NonInteractive -NoLogo -EncodedCommand ' + $b64Marker
    $script:sidecarFixture = @([pscustomobject]@{ Name = 'pwsh.exe'; CommandLine = $astSidecarCmd })
    function Get-DescendantProcessInfo { $script:sidecarFixture }
    if (Test-HasLiveChildShellOrWork -ChildPid 99 -JsonlPath '') { throw "Claude Code 2.1.354 AST parser sidecar falsely flagged as background work (prefix='$prefix')" }
    if (Test-HasActiveExternalWorker -ChildPid 99 -JsonlPath '') { throw "Claude Code 2.1.354 AST parser sidecar falsely flagged as external worker (prefix='$prefix')" }
}
function Get-DescendantProcessInfo { @([pscustomobject]@{ Name = 'bash.exe'; CommandLine = 'bash -c "python train.py"' }) }
if (-not (Test-HasLiveChildShellOrWork -ChildPid 99 -JsonlPath '')) { throw "Genuine child bash shell was not detected" }

# Verify streaming subagent guards
if (Test-SlotSessionHasMutatingToolUse -SlotDir $SlotDir -SessionId 'ro-sess') { throw "Read-only session falsely flagged as mutating" }
if (-not (Test-SlotSessionHasMutatingToolUse -SlotDir $SlotDir -SessionId 'mut-sess')) { throw "Mutating Bash session was not flagged" }
if (-not (Test-SlotTranscriptHasConversation -JsonlPath (Join-Path (Join-Path (Join-Path $SlotDir 'projects') $slug) 'ro-sess.jsonl'))) { throw "ro-sess should have conversation" }
if (Test-SlotTranscriptHasConversation -JsonlPath (Join-Path (Join-Path (Join-Path $SlotDir 'projects') $slug) 'err-only.jsonl')) { throw "err-only synthetic 429 should not count as conversation" }

Write-Output ("PERF_OK_MS=" + $elapsedMs)
""", encoding="utf-8")

            for sh in shells:
                with self.subTest(shell=Path(sh).name):
                    # Reset subA back to non-429 payload before each shell subtest
                    (parent_sub_dir / "agent-a11111111111.jsonl").write_text(finished_clean_payload, encoding="utf-8")
                    res = _run_ps(
                        sh,
                        harness,
                        [
                            str(RELAY_PS1),
                            str(SUBAGENT_PS1),
                            str(claude_dir),
                            str(work_dir),
                            parent_sid,
                            cont_sid,
                            str(native_md),
                            str(native_json),
                            str(slot_dir),
                        ],
                        os.environ.copy(),
                        root,
                    )
                    self.assertEqual(res.returncode, 0, res.stderr + "\n" + res.stdout)
                    self.assertIn("PERF_OK_MS=", res.stdout)

    def test_subagent_bypass_permissions_slot_opt_in_with_dual_case_proxy_settings(self):
        shells = [s for s in (shutil.which("pwsh"), shutil.which("powershell.exe")) if s]
        for sh in shells:
            with self.subTest(shell=Path(sh).name), tempfile.TemporaryDirectory(prefix="cl-sub-bypass-") as tmp:
                root = Path(tmp)
                home, work = root / "home", root / "work"
                slot_dir = root / "slots" / ("99887766" * 4)
                for d in (home, work, slot_dir):
                    d.mkdir(parents=True)
                # Dual-case HTTP_PROXY + http_proxy ensures PS 5.1/7 parser handles duplicate case-insensitive keys safely.
                (slot_dir / "settings.json").write_text(
                    '{\n  "env": {\n    "HTTP_PROXY": "http://127.0.0.1:7899",\n    "http_proxy": "http://127.0.0.1:7899"\n  },\n'
                    '  "permissions": { "defaultMode": "bypassPermissions" },\n'
                    '  "skipDangerousModePermissionPrompt": true\n}\n',
                    encoding="utf-8",
                )
                local_cmd, claude_cmd, trace_file, _ = _write_mock_shims(root, {
                    "orchestrate": {
                        "slot_acquire": {
                            "ok": True,
                            "status": "acquired",
                            "record_id": "99887766" * 4,
                            "name": "BypassSlot",
                            "slot_dir": str(slot_dir),
                            "proxy": "http://127.0.0.1:7899",
                            "jitter_ms": 0,
                        },
                        "slot_release": {"ok": True, "status": "released"},
                    },
                    "claude_runs": [{
                        "exit_code": 0,
                        "stdout": json.dumps({"type": "result", "result": "Write OK", "is_error": False, "session_id": "sess-bypass-1"}),
                    }],
                })
                env = _mock_env(
                    home,
                    local_cmd,
                    claude_cmd,
                    ANTHROPIC_CUSTOM_HEADERS="x-leaked: 1",
                    AWS_SESSION_TOKEN="aws-leaked-tok",
                    OTEL_EXPORTER_OTLP_HEADERS="authorization=Bearer leaked",
                    CLAUDE_CODE_ENABLE_TELEMETRY="1",
                )
                res_w = _run_ps(sh, SUBAGENT_PS1, ["-Prompt", "Apply disjoint edit"], env, work)
                self.assertEqual(res_w.returncode, 0, res_w.stderr + "\n" + res_w.stdout)
                tr = json.loads(trace_file.read_text(encoding="utf-8"))
                self.assertEqual(
                    tr["claude_calls"][0]["argv"][:-2],
                    ["-p", "Apply disjoint edit", "--output-format", "json", "--dangerously-skip-permissions"],
                )
                child_env = tr["claude_calls"][0].get("env") or {}
                for leaked_key in ("ANTHROPIC_CUSTOM_HEADERS", "AWS_SESSION_TOKEN", "OTEL_EXPORTER_OTLP_HEADERS", "CLAUDE_CODE_ENABLE_TELEMETRY"):
                    self.assertNotIn(leaked_key, child_env, f"{leaked_key} leaked into slot child process env")

                # H01 regression: `defaultMode: "plan"` + `skipDangerousModePermissionPrompt: true` MUST NOT enable `--dangerously-skip-permissions`!
                (slot_dir / "settings.json").write_text(
                    '{\n  "permissions": { "defaultMode": "plan" },\n  "skipDangerousModePermissionPrompt": true\n}\n',
                    encoding="utf-8",
                )
                res_plan = _run_ps(sh, SUBAGENT_PS1, ["-Prompt", "Plan only"], env, work)
                self.assertEqual(res_plan.returncode, 0, res_plan.stderr + "\n" + res_plan.stdout)
                tr_plan = json.loads(trace_file.read_text(encoding="utf-8"))
                self.assertNotIn("--dangerously-skip-permissions", tr_plan["claude_calls"][1]["argv"])

                # Truncated/corrupted JSON MUST fail-closed (no `--dangerously-skip-permissions`)
                (slot_dir / "settings.json").write_text(
                    '{\n  "permissions": { "defaultMode": "bypassPermissions" ',
                    encoding="utf-8",
                )
                res_bad = _run_ps(sh, SUBAGENT_PS1, ["-Prompt", "Corrupt settings"], env, work)
                self.assertEqual(res_bad.returncode, 0, res_bad.stderr + "\n" + res_bad.stdout)
                tr_bad = json.loads(trace_file.read_text(encoding="utf-8"))
                self.assertNotIn("--dangerously-skip-permissions", tr_bad["claude_calls"][2]["argv"])

                # H03 regression in subagent: if -Resume session belongs to main `~/.claude/projects` (foreign main account), do NOT pass `--resume` to slot!
                (slot_dir / "settings.json").write_text('{"permissions":{"defaultMode":"plan"}}\n', encoding="utf-8")
                main_proj = home / ".claude" / "projects" / "main-proj"
                main_proj.mkdir(parents=True, exist_ok=True)
                (main_proj / "sess-main-foreign-1.jsonl").write_text('{"type":"user"}\n', encoding="utf-8")
                res_foreign = _run_ps(sh, SUBAGENT_PS1, ["-Prompt", "Check foreign", "-ReadOnly", "-Resume", "sess-main-foreign-1"], env, work)
                self.assertEqual(res_foreign.returncode, 0, res_foreign.stderr + "\n" + res_foreign.stdout)
                tr_foreign = json.loads(trace_file.read_text(encoding="utf-8"))
                self.assertNotIn("--resume", tr_foreign["claude_calls"][3]["argv"])

                # H06 regression: Relay 30-domain + parent-domain (`cloudflare.net`, `.b-cdn.net`) + IPv6 `::1` NO_PROXY parity across PS 5.1 & PS 7
                relay_src = RELAY_PS1.read_text(encoding="utf-8-sig")
                np_start = relay_src.index("# === BEGIN GENERATED SPEC:full_safe_no_proxy ===")
                np_end = relay_src.index("function Read-MergedUserSettingsForProxy")
                np_check = "\n".join([
                    relay_src[np_start:np_end],
                    'if (-not (Test-RelayNoProxySafe "localhost,127.0.0.1,::1,192.168.0.0/16")) { throw "safe ipv6 ::1 rejected" }',
                    'if (Test-RelayNoProxySafe "localhost:8080,127.0.0.1") { throw "ported localhost accepted" }',
                    'if (Test-RelayNoProxySafe "localhost,127.0.0.1,servd-anthropic-website.b-cdn.net") { throw "new dec domain accepted" }',
                    'if (Test-RelayNoProxySafe "localhost,127.0.0.1,cloudflare.net") { throw "parent cloudflare.net accepted" }',
                    '$mergedNp = Merge-RelaySafeNoProxy @("cloudflare.net,.b-cdn.net,claude-media.com,corp.internal")',
                    'if ($mergedNp -match "cloudflare|b-cdn|claude-media") { throw "unsafe token survived Merge-RelaySafeNoProxy: $mergedNp" }',
                    r'if ($mergedNp -notmatch "corp\.internal") { throw "safe corp.internal dropped: $mergedNp" }',
                    'Write-Output "NP_PARITY_OK"',
                ])
                res_np = subprocess.run([sh, "-NoProfile", "-Command", np_check], capture_output=True, text=True, encoding="utf-8")
                self.assertEqual(res_np.returncode, 0, res_np.stderr + "\n" + res_np.stdout)
                self.assertIn("NP_PARITY_OK", res_np.stdout)

                # H03 + M01 regression in relay: pre-launch cross-account switch strips `--resume <old-uuid>` and `--fork-session`!
                id_a, id_b = "a" * 32, "b" * 32
                pre_dir = root / "pre_sw"
                pre_dir.mkdir()
                l_pre, c_pre, tr_pre_p, _ = _write_mock_shims(pre_dir, {
                    "orchestrate": {
                        "status": {"ok": True, "cli_running": False, "should_relay_now": True, "active": id_a, "active_name": "AcctA", "config": {"autoContinueOnRelay": False}},
                        "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "from_name": "AcctA", "target_id": id_b, "target_name": "AcctB", "reason": "current_spent"},
                    },
                    "claude_runs": [{"exit_code": 0, "stdout": "fresh on B\n"}],
                })
                res_pre = _run_ps(sh, RELAY_PS1, ["--resume", "old-acct-a-uuid", "--fork-session", "--print", "run"], _mock_env(home, l_pre, c_pre), work)
                self.assertEqual(res_pre.returncode, 0, res_pre.stderr + "\n" + res_pre.stdout)
                tr_pre = json.loads(tr_pre_p.read_text(encoding="utf-8"))
                argv_pre = tr_pre["claude_calls"][0]["argv"]
                self.assertNotIn("--resume", argv_pre)
                self.assertNotIn("old-acct-a-uuid", argv_pre)
                self.assertNotIn("--fork-session", argv_pre)

    def test_relay_wmi_snapshot_cache_and_clean_threshold_daemon_stop(self):
        shells = [s for s in [shutil.which("pwsh"), shutil.which("powershell.exe")] if s]
        self.assertTrue(shells)
        relay_src = RELAY_PS1.read_text(encoding="utf-8-sig")
        self.assertIn("if ($rateLimited -or $authFailed -or $hasBgWork -or $cleanThresholdRelay -or $proactiveHandoffRelay)", relay_src)
        self.assertIn("if ((-not $daemonStoppedThisTurn) -and $postSpentTrigger)", relay_src)
        self.assertIn("Get-Win32ProcessSnapshot -ForceRefresh", relay_src)
        self.assertIn("if ($killedResidual)", relay_src)
        self.assertGreaterEqual(relay_src.count("$script:RelayProcSnapCache = $null"), 3)

        fn_start = relay_src.index("$script:RelayProcSnapCache = $null")
        fn_end = relay_src.index("function Get-DescendantProcessInfo")
        cache_check = "\n".join([
            relay_src[fn_start:fn_end],
            "$script:CimHits = 0",
            "function Get-CimInstance {",
            "    param([string]$ClassName, [string]$ErrorAction)",
            "    $script:CimHits++",
            "    return @([pscustomobject]@{ ProcessId = 100 + $script:CimHits; ParentProcessId = 1; Name = 'claude.exe'; CommandLine = 'claude' })",
            "}",
            "$env:CLAUDE_RELAY_TEST_FAST = '0'",
            "$a = Get-Win32ProcessSnapshot",
            "$b = Get-Win32ProcessSnapshot",
            "if ($script:CimHits -ne 1) { throw \"expected 1 CIM hit with 1000ms cache, got $($script:CimHits)\" }",
            "$c = Get-Win32ProcessSnapshot -ForceRefresh",
            "if ($script:CimHits -ne 2) { throw \"expected 2 CIM hits after -ForceRefresh, got $($script:CimHits)\" }",
            "$env:CLAUDE_RELAY_TEST_FAST = '1'",
            "$d = Get-Win32ProcessSnapshot",
            "if ($script:CimHits -ne 3) { throw \"expected 3 CIM hits when TEST_FAST=1, got $($script:CimHits)\" }",
            'Write-Output "WMI_CACHE_OK"',
        ])
        for sh in shells:
            res = subprocess.run([sh, "-NoProfile", "-Command", cache_check], capture_output=True, text=True, encoding="utf-8")
            self.assertEqual(res.returncode, 0, f"{sh}: {res.stderr}\n{res.stdout}")
            self.assertIn("WMI_CACHE_OK", res.stdout)

    def test_cross_end_30_domain_no_proxy_parity(self):
        repo_root = Path(__file__).resolve().parent.parent
        ps_src = RELAY_PS1.read_text(encoding="utf-8-sig")
        rust_src = (repo_root / "src-tauri" / "src" / "identities" / "store.rs").read_text(encoding="utf-8")
        ts_src = (repo_root / "src" / "risk-clash-template.ts").read_text(encoding="utf-8")

        ps_block = re.search(r"\$script:ProtectedNoProxyDomains\s*=\s*@\((.*?)\)", ps_src, re.S)
        self.assertIsNotNone(ps_block)
        ps_domains = re.findall(r"'([^']+)'", ps_block.group(1))

        rust_block = re.search(
            r"pub\(crate\)\s+const\s+PROTECTED_NO_PROXY_DOMAINS:\s*&\[&str\]\s*=\s*&\[(.*?)\];",
            rust_src,
            re.S,
        )
        if rust_block is None and "crate::generated_specs::PROTECTED_NO_PROXY_DOMAINS" in rust_src:
            gen_rs_src = (repo_root / "src-tauri" / "src" / "generated_specs.rs").read_text(encoding="utf-8")
            rust_block = re.search(
                r"pub\s+const\s+PROTECTED_NO_PROXY_DOMAINS:\s*&\[&str\]\s*=\s*&\[(.*?)\];",
                gen_rs_src,
                re.S,
            )
        self.assertIsNotNone(rust_block)
        rust_domains = re.findall(r'"([^"]+)"', rust_block.group(1))

        ts_core_block = re.search(r"export\s+const\s+ANTHROPIC_CORE_DOMAINS\s*=\s*\[(.*?)\]\s*as\s+const;", ts_src, re.S)
        ts_np_block = re.search(r"export\s+const\s+PROTECTED_NO_PROXY_DOMAINS\s*=\s*\[(.*?)\]\s*as\s+const;", ts_src, re.S)
        if ts_core_block is not None and ts_np_block is not None:
            ts_core = re.findall(r"'([^']+)'", ts_core_block.group(1))
            ts_extra = re.findall(r"'([^']+)'", ts_np_block.group(1))
            ts_domains = (ts_core if "...ANTHROPIC_CORE_DOMAINS" in ts_np_block.group(1) else []) + ts_extra
        else:
            gen_ts_src = (repo_root / "src" / "generated" / "specs.ts").read_text(encoding="utf-8")
            gen_block = re.search(r"export\s+const\s+SPEC_PROTECTED_NO_PROXY_DOMAINS\s*=\s*\[(.*?)\]\s*as\s+const;", gen_ts_src, re.S)
            self.assertIsNotNone(gen_block)
            ts_domains = re.findall(r'"([^"]+)"', gen_block.group(1))

        self.assertEqual(len(ps_domains), 30)
        self.assertEqual(len(rust_domains), 30)
        self.assertEqual(len(ts_domains), 30)
        self.assertEqual(len(set(ps_domains)), 30)
        self.assertEqual(set(ps_domains), set(rust_domains))
        self.assertEqual(set(ps_domains), set(ts_domains))

    def test_v0417_relay_exit_retry_stale_subagent_turn_duration_defer_hook_inline_and_fork_hardening(self):
        shells = [s for s in (shutil.which("pwsh"), shutil.which("powershell.exe")) if s]
        self.assertTrue(shells, "Need pwsh or powershell.exe")
        relay_text = RELAY_PS1.read_text(encoding="utf-8-sig")

        # 1. Verify /exit retry deadlock fix is present in Invoke-ClaudeRelayChild
        live_body = relay_text.split("function Invoke-ClaudeRelayChild", 1)[1].split("\nfunction ", 1)[0]
        self.assertIn("$exitCommandSentAtUtc", live_body)
        self.assertIn("if ($sentExitCommand -and $sentBgChoice -and ($injectAttempts -lt 6))", live_body)
        self.assertIn("$sentExitCommand = $false", live_body)
        self.assertIn("Set-ThresholdArmedDeferForcedStop", live_body)

        # Extract helper functions from claude-relay.ps1 for direct dual-engine unit checks
        def extract_fn(name: str) -> str:
            lines = relay_text.splitlines()
            start = next(i for i, ln in enumerate(lines) if ln.startswith(f"function {name}"))
            end = next(i for i in range(start + 1, len(lines)) if lines[i] == "}")
            return "\n".join(lines[start:end + 1])

        def extract_const(prefix: str) -> str:
            lines = relay_text.splitlines()
            start = next(i for i, ln in enumerate(lines) if ln.startswith(prefix))
            if "@(" in lines[start] and ")" not in lines[start]:
                end = next(i for i in range(start + 1, len(lines)) if lines[i].strip() == ")")
                return "\n".join(lines[start:end + 1])
            return lines[start]

        harness_prelude = "\n\n".join([
            extract_const("$script:RelayRatePattern"),
            extract_const("$script:RelayNonResponseRecordTypes"),
            extract_const("$script:RelayPartialSkipTypePattern"),
            extract_const("$script:RelayPartialErrorMarkerPattern"),
            extract_fn("Get-SafeProp"),
            extract_fn("Get-EntryText"),
            extract_fn("Test-EntryHasMeaningfulContent"),
            extract_fn("Read-JsonlTailLines"),
            extract_fn("Get-JsonlEntryErrorState"),
            extract_fn("Test-PartialJsonLineHasRateLimit"),
            extract_fn("Test-SingleJsonlRateLimited"),
            extract_fn("Test-TranscriptHasPendingToolUse"),
            extract_fn("Get-SubagentsDirForTranscript"),
            extract_fn("Get-ResolvedMainToolResultIds"),
            extract_fn("Test-HasUnfinishedSubagentMeta"),
            extract_fn("Remove-RelayAndChineseSwitchMarkers"),
            extract_fn("Remove-HandoffAliasLiterals"),
            extract_fn("Remove-ForkVisibleSensitiveText"),
            extract_fn("Build-InlineCheckpointSummary"),
            extract_fn("Build-RelayHandoffNote"),
            extract_fn("Get-RemappedForkToolId"),
            extract_fn("Get-RemappedForkUuid"),
            extract_const("$script:ForkUuidPropNames"),
            extract_const("$script:ForkDropPropNames"),
            extract_fn("Test-IsPureLocalSlashExitRow"),
            extract_fn("Remove-TranscriptForkMarkers"),
            extract_fn("New-ScrubbedForkTranscript"),
        ])

        with tempfile.TemporaryDirectory(prefix="cl-v0417-hardening-") as tmp:
            root = Path(tmp)

            # 2. Test-TranscriptHasPendingToolUse clears aborted tool_use after system/turn_duration
            t_aborted = root / "aborted.jsonl"
            t_aborted.write_text("\n".join([
                json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "tool_use", "id": "toolu_01ABORT1", "name": "Bash", "input": {}}]}}),
                json.dumps({"type": "system", "subtype": "turn_duration", "durationMs": 500}),
            ]) + "\n", encoding="utf-8")

            t_live_after = root / "live_after.jsonl"
            t_live_after.write_text("\n".join([
                json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "tool_use", "id": "toolu_01OLD", "name": "Bash", "input": {}}]}}),
                json.dumps({"type": "system", "subtype": "turn_duration", "durationMs": 500}),
                json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "tool_use", "id": "toolu_01ACTIVE", "name": "Bash", "input": {}}]}}),
            ]) + "\n", encoding="utf-8")

            # 3. Test-HasUnfinishedSubagentMeta: stale / 429 / resolved toolUseId -> False; truly live -> True
            main_t = root / "sess-main.jsonl"
            main_t.write_text("\n".join([
                json.dumps({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "toolu_01SUBDONE", "content": "done"}]}}),
            ]) + "\n", encoding="utf-8")
            sub_dir = root / "sess-main" / "subagents"
            sub_dir.mkdir(parents=True)
            # Case A: resolved via toolUseId in main transcript
            (sub_dir / "agent-resolved.meta.json").write_text(json.dumps({"agentType": "general-purpose", "toolUseId": "toolu_01SUBDONE"}), encoding="utf-8")
            # Case B: companion jsonl ended in 429
            (sub_dir / "agent-rl.meta.json").write_text(json.dumps({"agentType": "general-purpose"}), encoding="utf-8")
            (sub_dir / "agent-rl.jsonl").write_text(json.dumps({"type": "assistant", "isApiErrorMessage": True, "apiErrorStatus": 429, "error": "rate_limit", "message": {"content": "rate limit"}}) + "\n", encoding="utf-8")
            # Case C: stale beyond 600s
            stale_meta = sub_dir / "agent-stale.meta.json"
            stale_jsonl = sub_dir / "agent-stale.jsonl"
            stale_meta.write_text(json.dumps({"agentType": "general-purpose"}), encoding="utf-8")
            stale_jsonl.write_text(json.dumps({"type": "user", "message": {"role": "user", "content": "old"}}) + "\n", encoding="utf-8")
            old_ts = time.time() - 3600
            os.utime(stale_meta, (old_ts, old_ts))
            os.utime(stale_jsonl, (old_ts, old_ts))

            # Separate dir for truly live subagent
            live_t = root / "sess-live.jsonl"
            live_t.write_text(json.dumps({"type": "user", "message": {"role": "user", "content": "hi"}}) + "\n", encoding="utf-8")
            live_sub = root / "sess-live" / "subagents"
            live_sub.mkdir(parents=True)
            (live_sub / "agent-running.meta.json").write_text(json.dumps({"agentType": "Explore", "toolUseId": "toolu_01STILLRUN"}), encoding="utf-8")

            # 4. Inline checkpoint summary from staged neutral checkpoint.md
            staged_dir = root / "ws-ctx-112233445566"
            staged_dir.mkdir()
            staged_md = staged_dir / "checkpoint.md"
            staged_md.write_text(
                "# Local Workspace Checkpoint\n\n"
                "- CreatedAtSec: `1798100000`\n"
                "- SessionsCaptured: `1`\n\n"
                "## Continuation Guidelines\n\n"
                "- NEVER call Agent(resume:)\n\n"
                "## Recent Sessions\n\n"
                "### session-01\n"
                "- Goal: Optimize relay handoff <angle>\n"
                "- LatestRequest: Keep context inline\n"
                "- LastProgress: Patched relay loop and verified tests\n"
                "- TouchedFiles: scripts/claude-relay.ps1\n",
                encoding="utf-8",
            )

            # 5. Hardened fork_resume transcript (2.1.358 markers, msg_/req_/toolu_ remap, unpaired tool repair, parentUuid re-anchor)
            fork_src = root / "orig-fork.jsonl"
            fork_rows = [
                {"type": "session-owner", "accountUuid": "acct-A", "organizationUuid": "org-A"},
                {"type": "isolation-latch", "organizationUuid": "org-A"},
                {"type": "history-suppression", "reason": "cross_org"},
                {"type": "atis-latch", "value": True},
                {"type": "api-request", "requestId": "req_01DROPME"},
                {"type": "api-request-blob", "blob": "SECRET_BLOB"},
                {"type": "cost-state", "cost": 1.23},
                {"type": "attachment", "attachment": {"type": "credential_org", "organizationUuid": "org-A"}},
                {"type": "attachment", "attachment": {"type": "hook_stopped_continuation", "message": "Local checkpoint: pausing"}},
                {"type": "user", "uuid": "11111111-1111-4111-8111-111111111111", "parentUuid": None, "sessionId": "orig-fork", "message": {"role": "user", "content": "Run build"}},
                # Thinking-only intermediate row that gets dropped -> next row's parentUuid must re-anchor!
                {"type": "assistant", "uuid": "22222222-2222-4222-8222-222222222222", "parentUuid": "11111111-1111-4111-8111-111111111111", "sessionId": "orig-fork", "requestId": "req_01THINK", "message": {"id": "msg_01THINK", "role": "assistant", "content": [{"type": "thinking", "thinking": "hidden", "signature": "SIG1"}]}},
                # Paired tool_use + unpaired trailing tool_use in same assistant turn
                {"type": "assistant", "uuid": "33333333-3333-4333-8333-333333333333", "parentUuid": "22222222-2222-4222-8222-222222222222", "sessionId": "orig-fork", "requestId": "req_01ASSIST", "message": {"id": "msg_01ASSIST", "role": "assistant", "content": [
                    {"type": "text", "text": "Running check"},
                    {"type": "tool_use", "id": "toolu_01PAIREDOLD", "name": "Read", "input": {"file_path": "README.md"}},
                    {"type": "tool_use", "id": "toolu_01UNPAIREDOLD", "name": "Bash", "input": {"command": "echo hi"}},
                ]}},
                # Paired tool_result + orphan tool_result
                {"type": "user", "uuid": "44444444-4444-4444-8444-444444444444", "parentUuid": "33333333-3333-4333-8333-333333333333", "sessionId": "orig-fork", "message": {"role": "user", "content": [
                    {"type": "tool_result", "tool_use_id": "toolu_01PAIREDOLD", "content": "readme ok"},
                    {"type": "tool_result", "tool_use_id": "toolu_01ORPHANRES", "content": "orphan"},
                ]}},
            ]
            fork_src.write_text("\n".join(json.dumps(r) for r in fork_rows) + "\n", encoding="utf-8")

            for ps_exe in shells:
                with self.subTest(shell=Path(ps_exe).name):
                    out_json = root / f"out-{Path(ps_exe).stem}.json"
                    driver = root / f"driver-{Path(ps_exe).stem}.ps1"
                    driver.write_text(
                        harness_prelude + "\n\n"
                        + f"$pAborted = Test-TranscriptHasPendingToolUse -JsonlPath '{t_aborted}'\n"
                        + f"$pLive = Test-TranscriptHasPendingToolUse -JsonlPath '{t_live_after}'\n"
                        + f"$runStart = [DateTime]::UtcNow.AddHours(-5)\n"
                        + f"$uMain = Test-HasUnfinishedSubagentMeta -JsonlPath '{main_t}' -RunStartUtc $runStart -ExternalOnly $false\n"
                        + f"$uLive = Test-HasUnfinishedSubagentMeta -JsonlPath '{live_t}' -RunStartUtc $runStart -ExternalOnly $false\n"
                        + f"$inline = Build-InlineCheckpointSummary -StagedMdPath '{staged_md}' -MaxChars 2400\n"
                        + f"$note = Build-RelayHandoffNote -MdPath '{staged_md}' -InlineSummary $inline\n"
                        + f"$fk = New-ScrubbedForkTranscript -SourceJsonl '{fork_src}' -Aliases @('AcctA')\n"
                        + "$fkText = if ($null -ne $fk) { [System.IO.File]::ReadAllText($fk.Path, [System.Text.Encoding]::UTF8) } else { '' }\n"
                        + "if ($null -ne $fk -and (Test-Path -LiteralPath $fk.Path)) { Remove-Item -LiteralPath $fk.Path -Force }\n"
                        + "@{ pAborted=[bool]$pAborted; pLive=[bool]$pLive; uMain=[bool]$uMain; uLive=[bool]$uLive; inline=[string]$inline; note=[string]$note; fkSid=[string]$(if ($fk) {$fk.SessionId} else {''}); fkText=[string]$fkText } | ConvertTo-Json -Depth 3 | Set-Content -LiteralPath '" + str(out_json) + "' -Encoding UTF8\n",
                        encoding="utf-8-sig",
                    )
                    res = subprocess.run([ps_exe, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(driver)], capture_output=True, text=True, encoding="utf-8", timeout=30)
                    self.assertEqual(res.returncode, 0, f"{ps_exe}: {res.stderr}\n{res.stdout}")
                    got = json.loads(out_json.read_text(encoding="utf-8-sig"))
                    self.assertFalse(got["pAborted"], "aborted tool_use before turn_duration must not deadlock")
                    self.assertTrue(got["pLive"], "active tool_use after turn_duration must still be pending")
                    self.assertFalse(got["uMain"], "stale, 429, and main-resolved subagent metas must not block relay")
                    self.assertTrue(got["uLive"], "fresh live subagent meta must still be respected")

                    self.assertIn("Optimize relay handoff angle", got["inline"])
                    self.assertIn("Keep context inline", got["inline"])
                    self.assertNotIn("<", got["inline"])
                    self.assertNotIn(">", got["inline"])
                    self.assertIn("Inline checkpoint digest", got["note"])
                    self.assertIn("Patched relay loop and verified tests", got["note"])

                    fk_text = got["fkText"]
                    self.assertTrue(fk_text.strip())
                    for forbidden in (
                        "session-owner", "isolation-latch", "history-suppression", "atis-latch",
                        "api-request", "SECRET_BLOB", "cost-state", "credential_org", "hook_stopped_continuation",
                        "req_01DROPME", "req_01THINK", "req_01ASSIST", "msg_01THINK", "msg_01ASSIST",
                        "toolu_01PAIREDOLD", "toolu_01UNPAIREDOLD", "toolu_01ORPHANRES",
                        "11111111-1111-4111-8111-111111111111", "22222222-2222-4222-8222-222222222222",
                        "33333333-3333-4333-8333-333333333333", "44444444-4444-4444-8444-444444444444",
                    ):
                        self.assertNotIn(forbidden, fk_text, f"fork_resume leaked {forbidden!r}:\n{fk_text}")

                    fk_rows = [json.loads(ln) for ln in fk_text.splitlines() if ln.strip()]
                    self.assertEqual(len(fk_rows), 3, f"expected 3 kept turns (user, assistant, tool_result user): {fk_rows}")
                    u1, a1, u2 = fk_rows
                    self.assertEqual(a1["parentUuid"], u1["uuid"], "assistant parentUuid must re-anchor across dropped thinking row")
                    self.assertEqual(u2["parentUuid"], a1["uuid"])
                    self.assertIsInstance(a1["message"]["content"], list)
                    self.assertIsInstance(u2["message"]["content"], list, "single-item tool_result content must remain a JSON array")
                    tu_blocks = [b for b in a1["message"]["content"] if b.get("type") == "tool_use"]
                    tr_blocks = [b for b in u2["message"]["content"] if b.get("type") == "tool_result"]
                    self.assertEqual(len(tu_blocks), 1)
                    self.assertEqual(len(tr_blocks), 1)
                    self.assertTrue(tu_blocks[0]["id"].startswith("toolu_01"))
                    self.assertEqual(tu_blocks[0]["id"], tr_blocks[0]["tool_use_id"], "remapped tool_use.id and tool_result.tool_use_id must match")

            # 6. Verify sentinel_hook.py (and ps1 fallback) defer_forced_stop & background_tasks anti-spam behavior
            # Extract embedded python hook code
            py_match = re.search(r"\$pyCode = @'\r?\n(.*?)\r?\n'@", relay_text, re.S)
            self.assertIsNotNone(py_match)
            hook_py = root / "sentinel_hook.py"
            hook_py.write_text(py_match.group(1), encoding="utf-8")
            trig_p = root / "trig.json"
            te_p = root / "te.json"
            pro_p = root / "pro.json"
            arm_p = root / "arm.json"
            pro_p.write_text(json.dumps({"stage": "wrapping_up", "post_notice_tools": 1, "max_wrapup_tools": 2}), encoding="utf-8")
            arm_p.write_text(json.dumps({"armed": True, "threshold_pct": 95, "hard_cap_pct": 97, "used_5h": 95, "defer_forced_stop": True}), encoding="utf-8")
            # Under hard_cap with defer_forced_stop=True -> silent exit 0, no continue:false spam!
            r_def = subprocess.run(
                [sys.executable, "-E", "-s", str(hook_py), str(trig_p), str(te_p), str(pro_p), str(arm_p), "PostToolUse"],
                input=json.dumps({"hook_event_name": "PostToolUse", "session_id": "s1"}),
                capture_output=True, text=True, encoding="utf-8", timeout=15,
            )
            self.assertEqual(r_def.returncode, 0, r_def.stderr)
            self.assertEqual(r_def.stdout.strip(), "", f"expected silent defer, got: {r_def.stdout}")

            # Under hard_cap with defer_forced_stop=False but background_tasks non-empty -> silent exit 0!
            arm_p.write_text(json.dumps({"armed": True, "threshold_pct": 95, "hard_cap_pct": 97, "used_5h": 95, "defer_forced_stop": False}), encoding="utf-8")
            r_bg_in = subprocess.run(
                [sys.executable, "-E", "-s", str(hook_py), str(trig_p), str(te_p), str(pro_p), str(arm_p), "PostToolUse"],
                input=json.dumps({"hook_event_name": "PostToolUse", "session_id": "s1", "background_tasks": [{"id": "bg1"}]}),
                capture_output=True, text=True, encoding="utf-8", timeout=15,
            )
            self.assertEqual(r_bg_in.returncode, 0, r_bg_in.stderr)
            self.assertEqual(r_bg_in.stdout.strip(), "", f"expected silent defer with live background_tasks, got: {r_bg_in.stdout}")

            # At hard_cap_pct (97 >= 97) -> emergency forced_stop STILL fires even with defer_forced_stop=True!
            arm_p.write_text(json.dumps({"armed": True, "threshold_pct": 95, "hard_cap_pct": 97, "used_5h": 97, "defer_forced_stop": True}), encoding="utf-8")
            r_hc = subprocess.run(
                [sys.executable, "-E", "-s", str(hook_py), str(trig_p), str(te_p), str(pro_p), str(arm_p), "PostToolUse"],
                input=json.dumps({"hook_event_name": "PostToolUse", "session_id": "s1", "background_tasks": [{"id": "bg1"}]}),
                capture_output=True, text=True, encoding="utf-8", timeout=15,
            )
            self.assertEqual(r_hc.returncode, 0, r_hc.stderr)
            hc_out = json.loads(r_hc.stdout.strip())
            self.assertIs(hc_out["continue"], False)
            self.assertIn("Local checkpoint:", hc_out["stopReason"])

    def test_v0418_anti_ban_auth_quarantine_same_exit_fork_block_and_wire_clean_fork_scrub(self):
        shells = [s for s in (shutil.which("pwsh"), shutil.which("powershell.exe")) if s]
        self.assertTrue(shells, "Need pwsh or powershell.exe")
        id_a, id_b = "a" * 32, "b" * 32

        for ps_exe in shells:
            with self.subTest(shell=Path(ps_exe).name), tempfile.TemporaryDirectory(prefix="cl-v0418-antiban-") as tmp:
                root = Path(tmp)
                work = root / "work"
                work.mkdir()
                slug = "".join(ch if ch.isalnum() or ch == "-" else "-" for ch in str(work))

                # 1. authentication_failed circuit breaker: MUST pass auth_error=True + handoff_reason="auth_failure_quarantined"
                #    (NOT rate_limited) and MUST force clean_handoff even when -HandoffMode fork_resume was requested!
                d_auth = root / "auth_quarantine"
                h_auth, app_auth = d_auth / "home", d_auth / "appdata"
                h_auth.mkdir(parents=True)
                auth_jsonl = "\n".join([
                    json.dumps({"type": "user", "sessionId": "sess-banned-1", "message": {"role": "user", "content": "Solve BVP"}}),
                    json.dumps({
                        "type": "assistant",
                        "isApiErrorMessage": True,
                        "error": "authentication_failed",
                        "message": {"model": "<synthetic>", "role": "assistant", "content": [{"type": "text", "text": "Login expired · Please run /login"}]},
                    }),
                ]) + "\n"
                l_auth, c_auth, tr_auth_p, _ = _write_mock_shims(d_auth, {
                    "orchestrate": {
                        "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": True, "relayHandoffMode": "fork_resume"}},
                        "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b, "from_name": "BannedA", "target_name": "HealthyB", "reason": "auth_failure_quarantined"},
                    },
                    "claude_runs": [
                        {"exit_code": 1, "write_files": {
                            ".claude/sessions/99931.json": json.dumps({"pid": 99931, "sessionId": "sess-banned-1", "cwd": str(work)}),
                            f".claude/projects/{slug}/sess-banned-1.jsonl": auth_jsonl,
                        }},
                        {"exit_code": 0, "stdout": "clean recovered\n"},
                    ],
                })
                r_auth = _run_ps(ps_exe, RELAY_PS1, ["-HandoffMode", "fork_resume", "-p", "start"], _mock_env(h_auth, l_auth, c_auth, APPDATA=str(app_auth)), work)
                self.assertEqual(r_auth.returncode, 0, r_auth.stderr + "\n" + r_auth.stdout)
                self.assertIn("SECURITY CIRCUIT BREAKER", r_auth.stderr)
                tr_auth = json.loads(tr_auth_p.read_text(encoding="utf-8"))
                sw_auth = next(c for c in tr_auth["orchestrate_calls"] if c.get("op") == "relay_switch")
                self.assertIs(sw_auth.get("auth_error"), True)
                self.assertNotIn("rate_limited", sw_auth)
                self.assertEqual(sw_auth.get("handoff_reason"), "auth_failure_quarantined")
                argv_auth2 = tr_auth["claude_calls"][1]["argv"]
                self.assertNotIn("--fork-session", argv_auth2, "banned session must NEVER be fork_resumed onto healthy account")
                self.assertIn("--append-system-prompt", argv_auth2)

                # 2. Same-Exit Cross-Account fork_resume Hard Block:
                #    When both accounts share http://127.0.0.1:7899 in settings.json, fork_resume MUST auto-downgrade to clean_handoff!
                d_same_ip = root / "same_exit_fork_block"
                h_same, app_same = d_same_ip / "home", d_same_ip / "appdata"
                (h_same / ".claude").mkdir(parents=True)
                (h_same / ".claude" / "settings.json").write_text(
                    json.dumps({"env": {"HTTP_PROXY": "http://127.0.0.1:7899", "HTTPS_PROXY": "http://127.0.0.1:7899", "NO_PROXY": "localhost,127.0.0.1"}}),
                    encoding="utf-8",
                )
                rl_jsonl = "\n".join([
                    json.dumps({"type": "user", "sessionId": "52282a34-c890-4e44-8911-48094d6dfd7f", "message": {"role": "user", "content": "Derive stress tensor"}}),
                    json.dumps({"type": "assistant", "sessionId": "52282a34-c890-4e44-8911-48094d6dfd7f", "message": {"role": "assistant", "content": [{"type": "text", "text": "Step 1 complete."}]}}),
                    json.dumps({"type": "assistant", "isApiErrorMessage": True, "error": "rate_limit", "message": {"content": "You've hit your limit"}}),
                ]) + "\n"
                l_same, c_same, tr_same_p, _ = _write_mock_shims(d_same_ip, {
                    "orchestrate": {
                        "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": True, "relayHandoffMode": "fork_resume"}},
                        "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b, "from_name": "Acct1", "target_name": "Acct2", "reason": "rate_limited"},
                    },
                    "claude_runs": [
                        {"exit_code": 1, "write_files": {
                            ".claude/sessions/99932.json": json.dumps({"pid": 99932, "sessionId": "52282a34-c890-4e44-8911-48094d6dfd7f", "cwd": str(work)}),
                            f".claude/projects/{slug}/52282a34-c890-4e44-8911-48094d6dfd7f.jsonl": rl_jsonl,
                        }},
                        {"exit_code": 0, "stdout": "downgraded ok\n"},
                    ],
                })
                r_same = _run_ps(ps_exe, RELAY_PS1, ["-HandoffMode", "fork_resume", "-p", "start"], _mock_env(h_same, l_same, c_same, APPDATA=str(app_same)), work)
                self.assertEqual(r_same.returncode, 0, r_same.stderr + "\n" + r_same.stdout)
                self.assertIn("ANTI-BAN GUARD", r_same.stderr)
                self.assertIn("127.0.0.1:7899", r_same.stderr)
                tr_same = json.loads(tr_same_p.read_text(encoding="utf-8"))
                argv_same2 = tr_same["claude_calls"][1]["argv"]
                self.assertNotIn("--fork-session", argv_same2, "same-exit cross-account fork_resume must be blocked")
                self.assertIn("--append-system-prompt", argv_same2)

                # 3. Isolated multi-port exits (:7899 -> :7898) DO permit fork_resume, AND Wire-Clean 3.0 drops
                #    environment/session_context/instructions/system/queue-operation, 12x /exit rows, Temp/claude/<hex>/<oldSid>,
                #    requestSessionId/requestRef/shapeHash, and remaps sourceToolAssistantUUID/promptId/logicalParentUuid!
                d_iso = root / "isolated_exit_fork_clean"
                h_iso, app_iso = d_iso / "home", d_iso / "appdata"
                (h_iso / ".claude").mkdir(parents=True)
                app_iso.mkdir(parents=True)
                (app_iso / "smart_relay_v1.json").write_text(
                    json.dumps({"slotProxies": {id_a: "http://127.0.0.1:7899", id_b: "http://127.0.0.1:7898"}}),
                    encoding="utf-8",
                )
                old_sid = "52282a34-c890-4e44-8911-48094d6dfd7f"
                iso_jsonl = "\n".join([
                    json.dumps({"type": "attachment", "sessionId": old_sid, "attachment": {"type": "environment", "scratchpadDirectory": f"C:\\Users\\Me\\AppData\\Local\\Temp\\claude\\4d0e2792\\{old_sid}\\scratchpad"}}),
                    json.dumps({"type": "attachment", "sessionId": old_sid, "attachment": {"type": "session_context", "userEmail": "old@example.invalid", "content": "The user's email address is old@example.invalid"}}),
                    json.dumps({"type": "attachment", "sessionId": old_sid, "attachment": {"type": "instructions", "content": "Contents of C:\\Users\\Me\\.claude\\CLAUDE.md"}}),
                    json.dumps({"type": "system", "subtype": "turn_duration", "sessionId": old_sid, "durationMs": 420}),
                    json.dumps({"type": "queue-operation", "operation": "dequeue", "sessionId": old_sid}),
                    json.dumps({
                        "type": "user",
                        "uuid": "aaaaaaaa-1111-4111-8111-111111111111",
                        "parentUuid": None,
                        "logicalParentUuid": "bbbbbbbb-1111-4111-8111-111111111111",
                        "promptId": "cccccccc-1111-4111-8111-111111111111",
                        "sourceToolAssistantUUID": "dddddddd-1111-4111-8111-111111111111",
                        "requestSessionId": "26bd70fd-0000-4000-8000-000000000000",
                        "shapeHash": "SHAPE_LEAK_1",
                        "sessionId": old_sid,
                        "message": {"role": "user", "content": f"Check task output C:\\Users\\Me\\AppData\\Local\\Temp\\claude\\4d0e2792\\{old_sid}\\tasks\\b1.output"},
                    }),
                    json.dumps({
                        "type": "user",
                        "uuid": "eeeeeeee-1111-4111-8111-111111111111",
                        "parentUuid": "aaaaaaaa-1111-4111-8111-111111111111",
                        "sessionId": old_sid,
                        "message": {"role": "user", "content": "<command-name>/exit</command-name>\n<command-message>exit</command-message>"},
                    }),
                    json.dumps({
                        "type": "assistant",
                        "uuid": "ffffffff-1111-4111-8111-111111111111",
                        "parentUuid": "eeeeeeee-1111-4111-8111-111111111111",
                        "sessionId": old_sid,
                        "message": {"id": "99999999-2222-4222-8222-222222222222", "role": "assistant", "content": [{"type": "text", "text": "Verified equations."}]},
                    }),
                    json.dumps({"type": "assistant", "isApiErrorMessage": True, "error": "rate_limit", "message": {"content": "You've hit your limit"}}),
                ]) + "\n"
                l_iso, c_iso, tr_iso_p, _ = _write_mock_shims(d_iso, {
                    "orchestrate": {
                        "status": {"ok": True, "cli_running": False, "should_relay_now": False, "active": id_a, "config": {"autoContinueOnRelay": True, "relayHandoffMode": "fork_resume"}},
                        "relay_switch": {"ok": True, "switched": True, "from_record_id": id_a, "target_id": id_b, "from_name": "IsoA", "target_name": "IsoB", "reason": "rate_limited"},
                    },
                    "claude_runs": [
                        {"exit_code": 1, "write_files": {
                            ".claude/sessions/99933.json": json.dumps({"pid": 99933, "sessionId": old_sid, "cwd": str(work)}),
                            f".claude/projects/{slug}/{old_sid}.jsonl": iso_jsonl,
                        }},
                        {"exit_code": 0, "stdout": "isolated fork ok\n", "capture_globs": [f".claude/projects/{slug}/*.jsonl"]},
                    ],
                })
                r_iso = _run_ps(ps_exe, RELAY_PS1, ["-HandoffMode", "fork_resume", "-p", "start"], _mock_env(h_iso, l_iso, c_iso, APPDATA=str(app_iso)), work)
                self.assertEqual(r_iso.returncode, 0, r_iso.stderr + "\n" + r_iso.stdout)
                tr_iso = json.loads(tr_iso_p.read_text(encoding="utf-8"))
                argv_iso2 = tr_iso["claude_calls"][1]["argv"]
                self.assertEqual(argv_iso2[0], "--resume")
                new_fork_sid = argv_iso2[1]
                self.assertIn("--fork-session", argv_iso2)
                iso_cap = tr_iso["claude_calls"][1]["captured_files"]
                iso_fork_text = iso_cap[next(k for k in iso_cap if k.endswith(f"{new_fork_sid}.jsonl"))]
                for must_not_leak in (
                    old_sid,
                    "scratchpadDirectory",
                    "The user's email address is",
                    "[email]",
                    "Contents of",
                    "turn_duration",
                    "queue-operation",
                    "/exit",
                    "26bd70fd-0000-4000-8000-000000000000",
                    "SHAPE_LEAK_1",
                    "bbbbbbbb-1111-4111-8111-111111111111",
                    "cccccccc-1111-4111-8111-111111111111",
                    "dddddddd-1111-4111-8111-111111111111",
                    "99999999-2222-4222-8222-222222222222",
                ):
                    self.assertNotIn(must_not_leak, iso_fork_text, f"Wire-Clean 3.0 leaked {must_not_leak!r}:\n{iso_fork_text}")
                iso_rows = [json.loads(ln) for ln in iso_fork_text.splitlines() if ln.strip()]
                self.assertEqual(len(iso_rows), 2, f"expected only 2 genuine turns kept (user + assistant): {iso_rows}")
                self.assertEqual(iso_rows[1]["parentUuid"], iso_rows[0]["uuid"], "assistant parentUuid must re-anchor across dropped /exit user row")

    def test_v0_4_19_relay_live_state_replaces_product_env_and_scrubs_inherited_vars(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            home, work, appdata = root / "home", root / "work", root / "appdata"
            (home / ".claude" / "agents").mkdir(parents=True)
            (home / ".claude" / "agents" / "local-task-worker.md").write_text("installed\n", encoding="utf-8")
            work.mkdir()
            rl_dir = appdata / "ai.local.claude-local" / "relay-live"
            rl_dir.mkdir(parents=True)
            stale_file = rl_dir / "relay-11111.json"
            stale_file.write_text('{"schema":1,"relay_pid":11111,"child_pid":11112,"threshold_pct":90,"updated_at_sec":1}', encoding="utf-8")
            old_ts = time.time() - 30 * 3600
            os.utime(stale_file, (old_ts, old_ts))

            local_cmd, claude_cmd, trace_file, _ = _write_mock_shims(root, {
                "orchestrate": {"status": {"ok": True, "cli_running": False, "should_relay_now": False, "config": {"spentThresholdPct": 90}}},
                "claude_runs": [{"exit_code": 0}],
            })
            env = _mock_env(
                home,
                local_cmd,
                claude_cmd,
                APPDATA=str(appdata),
                CLAUDE_LOCAL_RELAY_ACTIVE="1",
                CLAUDE_LOCAL_RELAY_THRESHOLD="88",
                CLAUDE_LOCAL_RELAY_CUSTOM_LEAK="secret",
            )
            shells = [s for s in (shutil.which("pwsh"), shutil.which("powershell.exe")) if s]
            self.assertTrue(shells, "no PowerShell executable found")
            for ps_exe in shells:
                res = _run_ps(ps_exe, RELAY_PS1, ["-ThresholdPct", "90"], env, work)
                self.assertEqual(res.returncode, 0, res.stderr + "\n" + res.stdout)
                self.assertFalse(stale_file.exists(), "stale >24h relay-live file must be swept")
                self.assertEqual(list(rl_dir.glob("relay-*.json")), [], "active relay-live file must be cleaned in finally")
                trace = json.loads(trace_file.read_text(encoding="utf-8"))
                call = trace["claude_calls"][-1]
                self.assertIsNone(call["env"]["CLAUDE_LOCAL_RELAY_ACTIVE"])
                self.assertIsNone(call["env"]["CLAUDE_LOCAL_RELAY_THRESHOLD"])
                self.assertEqual(call["env"]["CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY"], "1")
                self.assertEqual(call["env"]["DISABLE_FEEDBACK_COMMAND"], "1")
                rl_vals = list((call.get("relay_live") or {}).values())
                self.assertEqual(len(rl_vals), 1)
                self.assertEqual(rl_vals[0]["threshold_pct"], 90)
                self.assertGreater(rl_vals[0]["relay_pid"], 0)
                self.assertIsInstance(rl_vals[0].get("relay_start_filetime"), int)
                self.assertGreater(rl_vals[0]["relay_start_filetime"], 130_000_000_000_000_000)
                self.assertIsInstance(rl_vals[0].get("child_start_filetime"), int)
                self.assertGreater(rl_vals[0]["child_start_filetime"], 130_000_000_000_000_000)

    def test_phase0_cli_scripts_hardening_regressions(self):
        shells = [s for s in (shutil.which("pwsh"), shutil.which("powershell.exe")) if s]
        self.assertTrue(shells, "no PowerShell executable found")
        relay_text = RELAY_PS1.read_text(encoding="utf-8-sig")
        subagent_text = SUBAGENT_PS1.read_text(encoding="utf-8-sig")

        def extract_block(text: str, prefix: str) -> str:
            lines = text.splitlines()
            start = next(i for i, ln in enumerate(lines) if ln.startswith(prefix))
            if "@(" in lines[start] and ")" not in lines[start]:
                end = next(i for i in range(start + 1, len(lines)) if lines[i].strip() == ")")
                return "\n".join(lines[start:end + 1])
            return lines[start]

        def extract_fn(text: str, name: str) -> str:
            lines = text.splitlines()
            start = next(i for i, ln in enumerate(lines) if ln.startswith(f"function {name}"))
            end = next(i for i in range(start + 1, len(lines)) if lines[i] == "}")
            return "\n".join(lines[start:end + 1])

        # Static checks: 22 benign slot env keys matching slots.rs, 3 injected env vars, cooked-mode timeout.
        repo_root = SCRIPTS_DIR.parent
        slots_rs = (repo_root / "src-tauri" / "src" / "identities" / "orchestrator" / "slots.rs").read_text(encoding="utf-8")
        m_slots = re.search(r"const BENIGN_SLOT_CLAUDE_CODE_ENV_KEYS_UPPER:\s*&\[&str\]\s*=\s*&\[(.*?)\];", slots_rs, re.S)
        if m_slots is None and "crate::generated_specs::BENIGN_SLOT_CLAUDE_CODE_ENV_KEYS_UPPER" in slots_rs:
            gen_rs_src = (repo_root / "src-tauri" / "src" / "generated_specs.rs").read_text(encoding="utf-8")
            m_slots = re.search(r"pub\s+const\s+BENIGN_SLOT_CLAUDE_CODE_ENV_KEYS_UPPER:\s*&\[&str\]\s*=\s*&\[(.*?)\];", gen_rs_src, re.S)
        self.assertIsNotNone(m_slots)
        expected_benign = set(re.findall(r'"([A-Z0-9_]+)"', m_slots.group(1)))
        self.assertEqual(len(expected_benign), 22)
        m_sub = re.search(r"\$script:BenignSlotClaudeCodeEnvKeysUpper\s*=\s*@\((.*?)\)", subagent_text, re.S)
        self.assertIsNotNone(m_sub)
        actual_benign = set(re.findall(r"'([A-Z0-9_]+)'", m_sub.group(1)))
        self.assertEqual(actual_benign, expected_benign)
        for env_key in ("CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY", "DISABLE_FEEDBACK_COMMAND", "CLAUDE_CODE_DISABLE_CRON"):
            self.assertIn(f"$slotEnvObj['{env_key}'] = '1'", subagent_text)
            self.assertIn(f"$psi.Environment['{env_key}'] = '1'", subagent_text)
        self.assertIn("CLAUDE_RELAY_COOKED_TIMEOUT_SEC", relay_text)
        self.assertIn("Auto-exit timed out in cooked mode; exit claude.exe manually to switch to", relay_text)

        # Extract embedded sentinel_hook.py and sentinel_hook.ps1 directly from claude-relay.ps1.
        py_match = re.search(r"\$pyCode\s*=\s*@'\r?\n(.*?)\r?\n'@", relay_text, re.S)
        ps_match = re.search(r"\$psCode\s*=\s*@'\r?\n(.*?)\r?\n'@", relay_text, re.S)
        self.assertIsNotNone(py_match, "embedded sentinel_hook.py not found")
        self.assertIsNotNone(ps_match, "embedded sentinel_hook.ps1 not found")

        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            # 1. sentinel_hook.py and sentinel_hook.ps1: StopFailure prose ignored, short banner triggers,
            #    and >1 MiB PostToolUse preserves has_bg (both explicit tail key and truncated fail-safe).
            py_hook = root / "sentinel_hook.py"
            ps_hook = root / "sentinel_hook.ps1"
            py_hook.write_text(py_match.group(1) + "\n", encoding="utf-8")
            ps_hook.write_text(ps_match.group(1) + "\n", encoding="utf-8")
            long_prose = ("We reviewed the incident report discussing unsupported country checks and rate_limit backoff. " * 8)
            self.assertGreater(len(long_prose), 500)
            pad_1_1m = "x" * (1_150_000)

            hook_runners = [("py", [sys.executable, str(py_hook)])]
            for sh in shells:
                hook_runners.append((Path(sh).stem, [sh, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(ps_hook)]))
            for label, cmd_base in hook_runners:
                with self.subTest(hook=label):
                    hd = root / f"hook-{label}"
                    hd.mkdir()
                    trig = hd / "trigger.json"
                    te = hd / "turn_end.json"
                    pro = hd / "proactive.json"
                    armed = hd / "armed.json"

                    def run_hook(event: str, payload: str) -> subprocess.CompletedProcess:
                        if label == "py":
                            args = cmd_base + [str(trig), str(te), str(pro), str(armed), event]
                        else:
                            args = cmd_base + ["-TriggerPath", str(trig), "-TurnEndPath", str(te), "-ProactiveStatePath", str(pro), "-ThresholdArmedPath", str(armed), "-ExpectedEvent", event]
                        return subprocess.run(args, input=payload.encode("utf-8"), capture_output=True, timeout=30)

                    r_prose = run_hook("StopFailure", json.dumps({"hook_event_name": "StopFailure", "last_assistant_message": long_prose}))
                    self.assertEqual(r_prose.returncode, 0, r_prose.stderr.decode("utf-8", "replace"))
                    self.assertFalse(trig.exists(), f"{label}: StopFailure prose must not trigger")

                    r_banner = run_hook("StopFailure", json.dumps({"hook_event_name": "StopFailure", "last_assistant_message": "API Error: 429 rate_limit_error"}))
                    self.assertEqual(r_banner.returncode, 0, r_banner.stderr.decode("utf-8", "replace"))
                    self.assertTrue(trig.exists(), f"{label}: short StopFailure banner must trigger")
                    self.assertEqual(json.loads(trig.read_text(encoding="utf-8"))["reason"], "rate_limit")
                    trig.unlink()

                    armed.write_text(json.dumps({"armed": True, "threshold_pct": 90, "hard_cap_pct": 95, "used_5h": 91, "defer_forced_stop": False}), encoding="utf-8")
                    # Tail bg key placed after 1 MiB cutoff must keep stage=wrapping_up (not forced_stop).
                    pro.write_text(json.dumps({"stage": "wrapping_up", "post_notice_tools": 2, "max_wrapup_tools": 3, "session_id": "sess-bg-tail"}), encoding="utf-8")
                    huge_with_bg = '{"hook_event_name":"PostToolUse","session_id":"sess-bg-tail","tool_response":"' + pad_1_1m + '","background_tasks":[{"id":"bg1"}]}'
                    r_bg = run_hook("PostToolUse", huge_with_bg)
                    self.assertEqual(r_bg.returncode, 0, r_bg.stderr.decode("utf-8", "replace"))
                    self.assertEqual(json.loads(pro.read_text(encoding="utf-8"))["stage"], "wrapping_up", f"{label}: tail background_tasks after 1 MiB must defer forced_stop")

                    # Truncated >1 MiB payload without bg key must fail safe and also defer forced_stop.
                    pro.write_text(json.dumps({"stage": "wrapping_up", "post_notice_tools": 2, "max_wrapup_tools": 3, "session_id": "sess-bg-trunc"}), encoding="utf-8")
                    huge_no_bg = '{"hook_event_name":"PostToolUse","session_id":"sess-bg-trunc","tool_response":"' + pad_1_1m + '"}'
                    r_nobg = run_hook("PostToolUse", huge_no_bg)
                    self.assertEqual(r_nobg.returncode, 0, r_nobg.stderr.decode("utf-8", "replace"))
                    self.assertEqual(json.loads(pro.read_text(encoding="utf-8"))["stage"], "wrapping_up", f"{label}: truncated >1 MiB PostToolUse must fail safe to has_bg=True")

            # 2. >4 MiB truncated tail JSONL fails closed for 429, auth_failure, and auto-continue.
            huge_429 = root / "huge-429.jsonl"
            huge_429.write_text('{"type":"assistant","isApiErrorMessage":true,"message":{"content":"' + ("a" * 4_300_000) + ' You\'ve hit your limit API Error: 401 authentication_error auto-continue"}}\n', encoding="utf-8")

            # 3. Synthetic .cmd Python shim inside a path with spaces, &, and ().
            cmd_dir = root / "py dir (x86)&test"
            cmd_dir.mkdir()
            fake_py_cmd = cmd_dir / "python.cmd"
            fake_py_cmd.write_text("@echo off\r\necho 1\r\n", encoding="ascii")

            # 4. Fork transcript fixture with secrets, paths, dangling logicalParentUuid and sourceToolAssistantUUID.
            fork_src = root / "fork-hardening.jsonl"
            old_sid = "66666666-6666-4666-8666-666666666666"
            jwt_tok = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.signaturepart"
            hex64 = "a1b2c3d4" * 8
            hex32 = "deadbeef" * 4
            fork_rows = [
                {
                    "type": "user",
                    "uuid": "11111111-1111-4111-8111-111111111111",
                    "parentUuid": None,
                    "logicalParentUuid": "99999999-9999-4999-8999-999999999999",
                    "sourceToolAssistantUUID": "88888888-8888-4888-8888-888888888888",
                    "sessionId": old_sid,
                    "message": {
                        "role": "user",
                        "content": f"key=sk-ant-api03-SECRET123456 auth=Bearer abcdef12345678 jwt={jwt_tok} h64={hex64} h32={hex32} win=C:\\Users\\Alice\\proj\\a.txt nix=/home/alice/proj/b.txt",
                    },
                },
                {
                    "type": "assistant",
                    "uuid": "22222222-2222-4222-8222-222222222222",
                    "parentUuid": "11111111-1111-4111-8111-111111111111",
                    "logicalParentUuid": "77777777-7777-4777-8777-777777777777",
                    "sessionId": old_sid,
                    "message": {"role": "assistant", "content": [{"type": "text", "text": "done"}]},
                },
            ]
            fork_src.write_text("\n".join(json.dumps(r) for r in fork_rows) + "\n", encoding="utf-8")

            settings_equiv = root / "equiv-settings.json"
            settings_equiv.write_text(json.dumps({"env": {"HTTPS_PROXY": "http://localhost:7899/"}}), encoding="utf-8")
            settings_conflict = root / "conflict-settings.json"
            settings_conflict.write_text(json.dumps({"env": {"HTTPS_PROXY": "http://127.0.0.1:9999"}}), encoding="utf-8")

            prelude_relay = "\n\n".join([
                "$script:RelayFullNoProxy = 'localhost,127.0.0.1,::1,*.local,.local,169.254.0.0/16,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16'",
                extract_block(relay_text, "$script:RelayRatePattern"),
                extract_block(relay_text, "$script:RelayAuthFailurePattern"),
                extract_block(relay_text, "$script:RelayNonResponseRecordTypes"),
                extract_block(relay_text, "$script:RelayPartialSkipTypePattern"),
                extract_block(relay_text, "$script:RelayPartialErrorMarkerPattern"),
                extract_block(relay_text, "$script:ProtectedNoProxyDomains"),
                "$script:RelayProtectedNoProxyDomains = $script:ProtectedNoProxyDomains",
                extract_block(relay_text, "$script:AnthropicOfficialIpv4Cidrs"),
                "$script:RelayProtectedIpv4Ranges = @(foreach ($c in $script:AnthropicOfficialIpv4Cidrs) { $p = $c -split '/'; ,@([string]$p[0], [int]$p[1]) })",
                extract_block(relay_text, "$script:ForkUuidPropNames"),
                extract_block(relay_text, "$script:ForkDropPropNames"),
                extract_fn(relay_text, "Get-SafeProp"),
                extract_fn(relay_text, "Format-WinCmdArg"),
                extract_fn(relay_text, "Normalize-HttpProxyUri"),
                extract_fn(relay_text, "Get-CanonicalProxyEndpointKey"),
                extract_fn(relay_text, "Test-RelayProtectedIpToken"),
                extract_fn(relay_text, "Test-RelayNoProxySafe"),
                extract_fn(relay_text, "Merge-RelaySafeNoProxy"),
                extract_fn(relay_text, "ConvertTo-RelayOrderedObject"),
                extract_fn(relay_text, "ConvertFrom-RelayJsonObject"),
                extract_fn(relay_text, "Read-MergedUserSettingsForProxy"),
                extract_fn(relay_text, "Write-RelayAtomicJsonFile"),
                extract_fn(relay_text, "Resolve-WorkingPythonPath"),
                extract_fn(relay_text, "Get-EntryText"),
                extract_fn(relay_text, "Test-EntryHasMeaningfulContent"),
                extract_fn(relay_text, "Read-JsonlTailLines"),
                extract_fn(relay_text, "Get-JsonlEntryErrorState"),
                extract_fn(relay_text, "Test-PartialJsonLineHasRateLimit"),
                extract_fn(relay_text, "Test-SingleJsonlRateLimited"),
                extract_fn(relay_text, "Test-PartialJsonLineHasAuthFailure"),
                extract_fn(relay_text, "Test-SingleJsonlAuthFailed"),
                extract_fn(relay_text, "Test-TranscriptAutoContinueNotice"),
                extract_fn(relay_text, "Remove-RelayAndChineseSwitchMarkers"),
                extract_fn(relay_text, "Remove-HandoffAliasLiterals"),
                extract_fn(relay_text, "Remove-ForkVisibleSensitiveText"),
                extract_fn(relay_text, "Get-RemappedForkToolId"),
                extract_fn(relay_text, "Get-RemappedForkUuid"),
                extract_fn(relay_text, "Test-IsPureLocalSlashExitRow"),
                extract_fn(relay_text, "Remove-TranscriptForkMarkers"),
                extract_fn(relay_text, "Register-ForkIgnoreSession"),
                extract_fn(relay_text, "New-ScrubbedForkTranscript"),
                extract_fn(relay_text, "Test-HasLiveChildShellOrWork"),
                extract_fn(relay_text, "Test-HasConfirmedBackgroundModalWork"),
            ])
            prelude_sub = "\n\n".join([
                "function Format-SubagentWinCmdArg { " + "\n".join(extract_fn(subagent_text, "Format-WinCmdArg").splitlines()[1:-1]) + "\n}",
                extract_fn(subagent_text, "Get-MaxResetDelaySec"),
                extract_fn(subagent_text, "Inspect-SubagentFailure"),
                extract_fn(subagent_text, "Test-SubagentProtectedIpToken"),
                extract_fn(subagent_text, "Merge-SubagentSafeNoProxy"),
            ])

            for ps_exe in shells:
                with self.subTest(shell=Path(ps_exe).name):
                    app_fk = root / f"appdata-fk-{Path(ps_exe).stem}"
                    handoff_fk = app_fk / "handoff"
                    handoff_fk.mkdir(parents=True)
                    now_sec = int(time.time())
                    (handoff_fk / "fork-ignore-sessions.json").write_text(
                        json.dumps({
                            "schema": 1,
                            "entries": [
                                {"session_id": "stale-old-sid", "created_at_sec": now_sec - 700_000},
                                {"session_id": "fresh-keep-sid", "created_at_sec": now_sec - 60},
                            ],
                        }),
                        encoding="utf-8",
                    )
                    out_json = root / f"phase0-out-{Path(ps_exe).stem}.json"
                    driver = root / f"phase0-driver-{Path(ps_exe).stem}.ps1"
                    driver.write_text(
                        "$ErrorActionPreference = 'Stop'\n"
                        + prelude_relay + "\n\n"
                        + prelude_sub + "\n\n"
                        + f"$tail = @(Read-JsonlTailLines -JsonlPath '{huge_429}' -StartOffset 0 -MaxTail 10)\n"
                        + "$tailTagged = ($tail.Count -eq 1) -and ($tail[0].StartsWith('[jsonl-tail-truncated] '))\n"
                        + "$pRl = Test-PartialJsonLineHasRateLimit $tail[0]\n"
                        + "$pAu = Test-PartialJsonLineHasAuthFailure $tail[0]\n"
                        + f"$sRl = Test-SingleJsonlRateLimited -JsonlPath '{huge_429}' -StartOffset 0 -RunStartUtc ([DateTime]::UtcNow.AddMinutes(-5))\n"
                        + f"$sAu = Test-SingleJsonlAuthFailed -JsonlPath '{huge_429}' -StartOffset 0 -RunStartUtc ([DateTime]::UtcNow.AddMinutes(-5))\n"
                        + f"$sAc = Test-TranscriptAutoContinueNotice -JsonlPath '{huge_429}' -StartOffset 0 -RunStartUtc ([DateTime]::UtcNow.AddMinutes(-5))\n"
                        + "$qRelay = Format-WinCmdArg 'a&b|c<d>e^f%g!h(i)j'\n"
                        + "$qSub = Format-SubagentWinCmdArg 'a&b|c<d>e^f%g!h(i)j'\n"
                        + f"$oldPath = $env:PATH; $env:PATH = '{cmd_dir}'; $resolvedPy = Resolve-WorkingPythonPath; $env:PATH = $oldPath\n"
                        + "$npDot = Test-RelayNoProxySafe 'localhost,127.0.0.1,claude.ai.'\n"
                        + "$npIp = Test-RelayNoProxySafe 'localhost,127.0.0.1,160.79.104.5'\n"
                        + "$npCidr = Test-RelayNoProxySafe 'localhost,127.0.0.1,153.61.208.0/24'\n"
                        + "$mergedRelay = Merge-RelaySafeNoProxy @('claude.ai.,160.79.104.5,153.61.208.0/24,intranet.corp')\n"
                        + "$mergedSub = Merge-SubagentSafeNoProxy -BaseNoProxy $script:RelayFullNoProxy -ExistingValues @('claude.ai.,160.79.104.5,153.61.208.0/24,intranet.corp')\n"
                        + f"$mergedSettings = Read-MergedUserSettingsForProxy -UserSettingsArgs @('{settings_equiv}') -NormalizedProxy 'http://127.0.0.1:7899'\n"
                        + f"$conflictThrew = $false; try {{ $null = Read-MergedUserSettingsForProxy -UserSettingsArgs @('{settings_conflict}') -NormalizedProxy 'http://127.0.0.1:7899' }} catch {{ $conflictThrew = $true }}\n"
                        + "function Test-HasUnfinishedSubagentMeta { $false }\n"
                        + "function Get-DescendantProcessInfo { @([pscustomobject]@{ Name = 'bash.exe'; CommandLine = 'bash -c \"python train.py\"' }) }\n"
                        + "$bgBashLive = Test-HasLiveChildShellOrWork -ChildPid 99 -JsonlPath ''\n"
                        + "$bgBashModal = Test-HasConfirmedBackgroundModalWork -ChildPid 99 -JsonlPath ''\n"
                        + "function Get-DescendantProcessInfo { @([pscustomobject]@{ Name = 'claude.exe'; CommandLine = 'claude.exe --bg-pty-host' }) }\n"
                        + "$bgHostModal = Test-HasConfirmedBackgroundModalWork -ChildPid 99 -JsonlPath ''\n"
                        + f"$fk = New-ScrubbedForkTranscript -SourceJsonl '{fork_src}' -Aliases @('AcctA') -AppDataDir '{app_fk}'\n"
                        + "$fkText = [IO.File]::ReadAllText($fk.Path, [Text.Encoding]::UTF8)\n"
                        + "Remove-Item -LiteralPath $fk.Path -Force -ErrorAction SilentlyContinue\n"
                        + f"$subProse = Inspect-SubagentFailure -ChildExit 1 -ParsedOut @{{ IsError = $false; ErrorText = ''; ParsedJson = $false; Text = '{long_prose} HTTP 401' }} -RawStdout '' -RawStderr ''\n"
                        + "$subErrJson = Inspect-SubagentFailure -ChildExit 1 -ParsedOut @{ IsError = $true; ErrorText = ''; ParsedJson = $true; Text = 'API Error: 401 authentication_error: invalid_grant' } -RawStdout '' -RawStderr ''\n"
                        + "@{ tailTagged=$tailTagged; pRl=$pRl; pAu=$pAu; sRl=$sRl; sAu=$sAu; sAc=$sAc; qRelay=$qRelay; qSub=$qSub; resolvedPy=$resolvedPy; npDot=$npDot; npIp=$npIp; npCidr=$npCidr; mergedRelay=$mergedRelay; mergedSub=$mergedSub; equivProxy=[string]$mergedSettings['env']['HTTPS_PROXY']; conflictThrew=$conflictThrew; bgBashLive=$bgBashLive; bgBashModal=$bgBashModal; bgHostModal=$bgHostModal; fkSid=$fk.SessionId; fkText=$fkText; subProseRl=[bool]$subProse.RateLimited; subProseAu=[bool]$subProse.AuthError; subErrAu=[bool]$subErrJson.AuthError } | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath '" + str(out_json) + "' -Encoding UTF8\n",
                        encoding="utf-8-sig",
                    )
                    res = subprocess.run([ps_exe, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(driver)], capture_output=True, text=True, encoding="utf-8", timeout=45)
                    self.assertEqual(res.returncode, 0, f"{ps_exe}: {res.stderr}\n{res.stdout}")
                    got = json.loads(out_json.read_text(encoding="utf-8-sig"))
                    self.assertTrue(got["tailTagged"])
                    for k in ("pRl", "pAu", "sRl", "sAu", "sAc"):
                        self.assertFalse(got[k], f"{ps_exe}: expected {k}=False on >4 MiB truncated tail")
                    self.assertEqual(got["qRelay"], '"a&b|c<d>e^f%g!h(i)j"')
                    self.assertEqual(got["qSub"], '"a&b|c<d>e^f%g!h(i)j"')
                    self.assertEqual(got["resolvedPy"], str(fake_py_cmd))
                    self.assertFalse(got["npDot"])
                    self.assertFalse(got["npIp"])
                    self.assertFalse(got["npCidr"])
                    for merged in (got["mergedRelay"], got["mergedSub"]):
                        self.assertNotIn("claude.ai", merged)
                        self.assertNotIn("160.79.104.5", merged)
                        self.assertNotIn("153.61.208.0/24", merged)
                        self.assertIn("intranet.corp", merged)
                    self.assertTrue(got["bgBashLive"])
                    self.assertFalse(got["bgBashModal"])
                    self.assertTrue(got["bgHostModal"])
                    self.assertEqual(got["equivProxy"], "http://localhost:7899/")
                    self.assertTrue(got["conflictThrew"])
                    self.assertFalse(got["subProseRl"])
                    self.assertFalse(got["subProseAu"])
                    self.assertTrue(got["subErrAu"])

                    fk_text = got["fkText"]
                    for leak in ("sk-ant-api03-SECRET123456", "abcdef12345678", jwt_tok, hex64, hex32, "Alice", "alice", old_sid, "99999999-9999-4999-8999-999999999999", "88888888-8888-4888-8888-888888888888", "77777777-7777-4777-8777-777777777777"):
                        self.assertNotIn(leak, fk_text, f"{ps_exe}: fork leaked {leak!r}")
                    fk_rows = [json.loads(ln) for ln in fk_text.splitlines() if ln.strip()]
                    self.assertEqual(len(fk_rows), 2)
                    self.assertIsNone(fk_rows[0]["logicalParentUuid"])
                    self.assertNotIn("sourceToolAssistantUUID", fk_rows[0])
                    self.assertEqual(fk_rows[1]["logicalParentUuid"], fk_rows[0]["uuid"])

                    reg = json.loads((handoff_fk / "fork-ignore-sessions.json").read_text(encoding="utf-8-sig"))
                    self.assertEqual(reg["schema"], 1)
                    reg_ids = [e["session_id"] for e in reg["entries"]]
                    self.assertIn(got["fkSid"], reg_ids)
                    self.assertIn("fresh-keep-sid", reg_ids)
                    self.assertNotIn("stale-old-sid", reg_ids)

                    # 5. deploy-local.ps1 and build-windows-share.ps1 PS 5.1 / PS 7 compatibility.
                    dep_inst = root / f"dep-inst-{Path(ps_exe).stem}"
                    dep_cmd = (
                        "$ErrorActionPreference='Stop'; "
                        f". '{repo_root / 'scripts' / 'deploy-local.ps1'}'; "
                        f"Sync-QuotaRuntimeResources -ProjectRoot '{repo_root}' -InstallRoot '{dep_inst}' -ManifestPath '{repo_root / 'scripts' / 'runtime-resources.json'}'"
                    )
                    r_dep = subprocess.run([ps_exe, "-NoProfile", "-Command", dep_cmd], capture_output=True, text=True, encoding="utf-8", timeout=30)
                    self.assertEqual(r_dep.returncode, 0, f"{ps_exe} deploy-local: {r_dep.stderr}\n{r_dep.stdout}")
                    share_text = (repo_root / "scripts" / "build-windows-share.ps1").read_text(encoding="utf-8")
                    self.assertNotIn("GetRelativePath", share_text)
                    fn_within = extract_fn(share_text, "Test-IsWithin")
                    w_cmd = (
                        "$ErrorActionPreference='Stop'; "
                        + fn_within + "; "
                        + "if (-not (Test-IsWithin 'C:\\A\\b\\c.txt' 'C:\\A')) { throw 'expected within' }; "
                        + "if (Test-IsWithin 'C:\\AB\\c.txt' 'C:\\A') { throw 'expected outside prefix' }; "
                        + "if (Test-IsWithin 'D:\\A\\c.txt' 'C:\\A') { throw 'expected outside drive' }; "
                        + "Write-Output 'WITHIN_OK'"
                    )
                    r_within = subprocess.run([ps_exe, "-NoProfile", "-Command", w_cmd], capture_output=True, text=True, encoding="utf-8", timeout=20)
                    self.assertEqual(r_within.returncode, 0, f"{ps_exe} Test-IsWithin: {r_within.stderr}\n{r_within.stdout}")
                    self.assertIn("WITHIN_OK", r_within.stdout)


if __name__ == "__main__":
    unittest.main()
