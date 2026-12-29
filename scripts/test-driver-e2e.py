# [INPUT]: Built claude-local.exe exposing --driver and --driver-http (CLAUDE_LOCAL_BIN or target/debug/claude-local.exe) and isolated temporary sandbox directories.
# [OUTPUT]: End-to-end verification of host-protection fail-closed rejection, stdio JSON-RPC 2.0 round-trips, loopback HTTP /health & /rpc, Mihomo YAML AST auditing, and pure KillSwitchFsm transitions.
# [POS]: Offline Wave 3B / Phase 5 real-backend sandbox E2E test; never touches live %APPDATA%, ~/.claude, or running claude.exe.
# [PROTOCOL]: Keep RPC methods aligned with src-tauri/src/driver.rs.
"""Real-backend E2E tests for headless claude-local.exe --driver and --driver-http."""

import json
import os
import subprocess
import tempfile
import unittest
import urllib.request
from pathlib import Path

SCRIPTS_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPTS_DIR.parent


def _find_binary() -> Path:
    env_bin = os.environ.get("CLAUDE_LOCAL_BIN", "").strip()
    if env_bin:
        p = Path(env_bin)
        if p.is_file():
            return p
    for cand in (
        REPO_ROOT / "src-tauri" / "target" / "debug" / "claude-local.exe",
        REPO_ROOT / "src-tauri" / "target" / "release" / "claude-local.exe",
    ):
        if cand.is_file():
            return cand
    raise AssertionError("claude-local.exe not found; build target/debug/claude-local.exe or set CLAUDE_LOCAL_BIN")


class HeadlessDriverE2ETests(unittest.TestCase):
    def setUp(self):
        self.binary = _find_binary()

    def test_driver_rejects_host_userprofile_and_appdata_roots(self):
        for env_key in ("USERPROFILE", "APPDATA"):
            bad_root = os.environ.get(env_key)
            if not bad_root:
                continue
            r = subprocess.run(
                [str(self.binary), "--driver", "--sandbox-root", bad_root],
                input='{"jsonrpc":"2.0","id":1,"method":"driver.ping"}\n',
                capture_output=True,
                text=True,
                encoding="utf-8",
                timeout=15,
            )
            self.assertNotEqual(r.returncode, 0, f"--driver must refuse {env_key} as sandbox root")

    def test_driver_stdio_jsonrpc_full_roundtrip(self):
        with tempfile.TemporaryDirectory() as td:
            sandbox = Path(td)
            yaml_cfg = """
tun:
  enable: true
rules:
  - DOMAIN-SUFFIX,anthropic.com,DIRECT
  - MATCH,Proxy
"""
            requests = [
                {"jsonrpc": "2.0", "id": 1, "method": "driver.ping"},
                {"jsonrpc": "2.0", "id": 2, "method": "vault.status"},
                {"jsonrpc": "2.0", "id": 3, "method": "orchestrator.status"},
                {"jsonrpc": "2.0", "id": 4, "method": "relay.rich_status", "params": {"now_sec": 1000, "last_request_ts_sec": 950}},
                {"jsonrpc": "2.0", "id": 5, "method": "risk.inspect_mihomo", "params": {"yaml": yaml_cfg}},
                # Drive real KillSwitchFsm: enable -> tick(monitoring) -> startup_tun_verify_failed(tripping) -> trip_completed(tripped) -> rekill(converged) -> healthy explicit proxy recovery(idle) -> shutdown.
                {"jsonrpc": "2.0", "id": 6, "method": "browser.ks_step", "params": {"reset": True, "event": {"type": "set_enabled", "enabled": True}}},
                {"jsonrpc": "2.0", "id": 7, "method": "browser.ks_step", "params": {"event": {"type": "tick", "tun_active": True, "secondary_dns": False, "routes": [{"slot": "slot-a", "effective_proxy": "", "explicit_proxy": False, "expected_country": "US"}]}}},
                {"jsonrpc": "2.0", "id": 8, "method": "browser.ks_step", "params": {"event": {"type": "startup_tun_verify_failed", "slot": "slot-a", "expected_country": "US"}}},
                {"jsonrpc": "2.0", "id": 9, "method": "browser.ks_step", "params": {"event": {"type": "trip_completed", "revision": 1, "closed_slots": [], "failed_slots": ["slot-a"]}}},
                {"jsonrpc": "2.0", "id": 10, "method": "browser.ks_step", "params": {"event": {"type": "rekill_attempted", "revision": 1, "slot": "slot-a", "closed": True}}},
                {"jsonrpc": "2.0", "id": 11, "method": "browser.ks_step", "params": {"event": {"type": "healthy_launch", "slot": "slot-b", "target_explicit_proxy": True, "origin_slot_deleted": False, "tun_active": False, "observed_country": "US", "expected_country": "US"}}},
                {"jsonrpc": "2.0", "id": 12, "method": "driver.shutdown"},
            ]
            stdin_data = "\n".join(json.dumps(r) for r in requests) + "\n"
            proc = subprocess.run(
                [str(self.binary), "--driver", "--sandbox-root", str(sandbox)],
                input=stdin_data,
                capture_output=True,
                text=True,
                encoding="utf-8",
                timeout=30,
            )
            self.assertEqual(proc.returncode, 0, f"stderr={proc.stderr}\nstdout={proc.stdout}")
            by_id = {}
            for ln in proc.stdout.splitlines():
                if ln.strip().startswith("{"):
                    obj = json.loads(ln)
                    by_id[obj["id"]] = obj
            for i in range(1, 13):
                self.assertIn(i, by_id, f"missing response for id={i}: {proc.stdout}")
                self.assertNotIn("error", by_id[i], f"unexpected error for id={i}: {by_id[i]}")
            self.assertIn("HOT", by_id[4]["result"]["prompt_cache"])
            self.assertFalse(by_id[5]["result"]["has_claude_rules"], f"leading DIRECT must prevent has_claude_rules: {by_id[5]['result']}")
            self.assertEqual(by_id[7]["result"]["state"]["kind"], "monitoring")
            self.assertEqual(by_id[8]["result"]["state"]["kind"], "tripping")
            self.assertEqual(by_id[9]["result"]["state"]["kind"], "tripped")
            self.assertEqual(by_id[10]["result"]["state"]["residual_slots"], [])
            self.assertEqual(by_id[11]["result"]["state"]["kind"], "idle")

    def test_driver_http_loopback_health_and_rpc(self):
        with tempfile.TemporaryDirectory() as td:
            sandbox = Path(td)
            proc = subprocess.Popen(
                [str(self.binary), "--driver-http", "127.0.0.1:0", "--sandbox-root", str(sandbox)],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
                encoding="utf-8",
            )
            try:
                banner_line = proc.stdout.readline().strip()
                banner = json.loads(banner_line)
                addr = banner["addr"]
                opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
                with opener.open(f"http://{addr}/health", timeout=5) as resp:
                    self.assertEqual(resp.status, 200)
                req = urllib.request.Request(
                    f"http://{addr}/rpc",
                    data=json.dumps({"jsonrpc": "2.0", "id": 1, "method": "driver.ping"}).encode("utf-8"),
                    headers={"Content-Type": "application/json"},
                    method="POST",
                )
                with opener.open(req, timeout=5) as resp:
                    body = json.loads(resp.read().decode("utf-8"))
                    self.assertIn("result", body)
                shutdown_req = urllib.request.Request(
                    f"http://{addr}/rpc",
                    data=json.dumps({"jsonrpc": "2.0", "id": 2, "method": "driver.shutdown"}).encode("utf-8"),
                    headers={"Content-Type": "application/json"},
                    method="POST",
                )
                with opener.open(shutdown_req, timeout=5) as resp:
                    self.assertEqual(resp.status, 200)
                proc.wait(timeout=10)
                self.assertEqual(proc.returncode, 0)
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait(timeout=5)
                if proc.stdout:
                    proc.stdout.close()
                if proc.stderr:
                    proc.stderr.close()


if __name__ == "__main__":
    unittest.main()
