# [INPUT]: Isolated temporary AppData/HOME/vault fixtures, scripts/claude_quota.py, and scripts/claude_quota_online.py.
# [OUTPUT]: Real 6-process concurrent writer stress test results (4 statusLine + 2 online metadata/state writers) and corrupt-file quarantine assertions.
# [POS]: Offline Phase 5 multiprocess lock-contention regression test; never touches live %APPDATA%, ~/.claude, or running claude.exe.
# [PROTOCOL]: Update scripts/CLAUDE.md when quota writer locking or quarantine contracts change.
"""Real multiprocess contention stress tests for Python quota ledger writers."""

import contextlib
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

SCRIPTS_DIR = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPTS_DIR))
import claude_quota as quota  # noqa: E402

WORKER_SCRIPT = r"""
import json, os, sys, time
from pathlib import Path

scripts_dir = sys.argv[1]
mode = sys.argv[2]
app_dir = Path(sys.argv[3])
home_dir = Path(sys.argv[4])
duration_sec = float(sys.argv[5])
slot_id = sys.argv[6]
worker_tag = sys.argv[7]
sys.path.insert(0, scripts_dir)

import io
import claude_quota as quota
import claude_quota_online as online

os.environ["USERPROFILE"] = str(home_dir)
os.environ["APPDATA"] = str(app_dir.parent)
deadline = time.monotonic() + duration_sec
errors = []
ops = 0

if mode == "statusline":
    slot_dir = app_dir / "cli-slots" / slot_id
    os.environ["CLAUDE_CONFIG_DIR"] = str(slot_dir)
    # Alternate older vs newer reset anchors to assert monotonic newer-anchor precedence.
    now_sec = int(time.time())
    resets_at = now_sec + (7200 if worker_tag != "stale" else 3600)
    while time.monotonic() < deadline:
        pct = 90 if worker_tag == "mismatch" else min(95, 10 + (ops % 70))
        if worker_tag == "stale":
            pct = 12
        payload = json.dumps({
            "model": {"display_name": "Opus 5.6"},
            "context_window": {"used_percentage": 20},
            "cost": {"total_cost_usd": 0.5},
            "rate_limits": {
                "five_hour": {"used_percentage": pct, "resets_at": resets_at},
                "seven_day": {"used_percentage": 25, "resets_at": now_sec + 86400},
            },
        }).encode("utf-8")
        try:
            old_stdin, old_argv, old_stdout = sys.stdin, sys.argv, sys.stdout
            sys.stdin = type("FakeStdin", (), {"isatty": lambda self: False, "buffer": io.BytesIO(payload)})()
            sys.stdout = io.StringIO()
            sys.argv = ["claude_quota.py", "--statusline", "--quiet"]
            try:
                quota.handle_statusline()
            finally:
                sys.stdin, sys.argv, sys.stdout = old_stdin, old_argv, old_stdout
            ops += 1
        except Exception as exc:
            errors.append(f"{type(exc).__name__}: {exc}")
        time.sleep(0.01)
elif mode == "online":
    meta_path = app_dir / "identity-vault" / "quota_web_metadata.json"
    state_path = app_dir / "identity-vault" / "quota_online_state.json"
    ident = slot_id  # reuse arg for 64-hex identity digest
    tier = "Ultra" if worker_tag == "w1" else "Team"
    while time.monotonic() < deadline:
        try:
            with quota.ledger_writer_lock(str(app_dir)):
                online._persist_plan_tier_metadata(app_dir, ident, tier)
                st = online._load_state(state_path, for_write=True)
                ent = dict(st["accounts"].get(ident) or {})
                ent["seq"] = int(ent.get("seq") or 0) + 1
                ent["last_tag"] = worker_tag
                st["accounts"][ident] = ent
                online._atomic_json(state_path, st)
            ops += 1
        except Exception as exc:
            errors.append(f"{type(exc).__name__}: {exc}")
        time.sleep(0.015)

print(json.dumps({"worker": worker_tag, "mode": mode, "ops": ops, "errors": errors}))
if errors:
    raise SystemExit(2)
"""


def _seed_vault_and_slots(root: Path):
    app_dir = root / "appdata" / "ai.local.claude-local"
    vault = app_dir / "identity-vault"
    home = root / "home"
    vault.mkdir(parents=True)
    home.mkdir(parents=True)

    accounts = {}
    for label, slot_id in [
        ("a", "1" * 32),
        ("b", "2" * 32),
        ("c", "3" * 32),
        ("d", "4" * 32),
    ]:
        acct = {
            "accountUuid": f"{label * 8}-1111-4111-8111-111111111111",
            "organizationUuid": f"{label * 8}-2222-4222-8222-222222222222",
            "emailAddress": f"{label}@example.invalid",
            "displayName": f"Synthetic-{label.upper()}",
        }
        qid = quota.quota_identity(acct)
        accounts[label] = (slot_id, acct, qid)
        slot_dir = app_dir / "cli-slots" / slot_id
        slot_dir.mkdir(parents=True)
        # Slot C intentionally gets a mismatched on-disk `.claude.json` (Scenario G test).
        disk_acct = acct if label != "c" else {
            "accountUuid": "eeeeeeee-1111-4111-8111-111111111111",
            "organizationUuid": "eeeeeeee-2222-4222-8222-222222222222",
            "emailAddress": "intruder@example.invalid",
            "displayName": "Intruder",
        }
        (slot_dir / ".claude.json").write_text(json.dumps({"oauthAccount": disk_acct}), encoding="utf-8")

    # Seed identities.sqlite matching user_version=3 schema expectations for Scenario G + summary sync.
    db_path = vault / "identities.sqlite"
    with contextlib.closing(sqlite3.connect(db_path)) as conn, conn:
        conn.execute("PRAGMA user_version=3")
        conn.execute("CREATE TABLE state(key TEXT PRIMARY KEY, value TEXT NOT NULL)")
        conn.execute("CREATE TABLE identity_summaries(id TEXT PRIMARY KEY, summary TEXT NOT NULL)")
        conn.execute("INSERT INTO state(key, value) VALUES('active', ?)", (accounts["a"][0],))
        for label, (slot_id, acct, qid) in accounts.items():
            conn.execute(
                "INSERT INTO identity_summaries(id, summary) VALUES(?, ?)",
                (
                    slot_id,
                    json.dumps({
                        "email": acct["emailAddress"],
                        "account_uuid": acct["accountUuid"],
                        "organization_uuid": acct["organizationUuid"],
                        "quota_identity": qid,
                    }),
                ),
            )
    return app_dir, home, accounts


class MultiprocessLedgerStressTests(unittest.TestCase):
    def test_six_concurrent_writers_preserve_integrity_monotonicity_and_scenario_g(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            app_dir, home, accounts = _seed_vault_and_slots(root)
            worker_file = root / "mp_worker.py"
            worker_file.write_text(WORKER_SCRIPT, encoding="utf-8")

            # Pre-seed account A with a newer real-schema server_anchor (used=88) and verify stale worker never regresses it.
            now_sec = int(time.time())
            newer_ms = (now_sec + 30) * 1000
            newer_reset_iso = quota.datetime.fromtimestamp(now_sec + 7200, tz=quota.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
            _, acct_a, qid_a = accounts["a"]
            _, _, qid_b = accounts["b"]
            _, _, qid_c = accounts["c"]
            _, _, qid_d = accounts["d"]
            (app_dir / "quota_ledger.json").write_text(
                json.dumps({
                    "version": 1,
                    "accounts": {
                        acct_a["emailAddress"]: {
                            "email": acct_a["emailAddress"],
                            "account_uuid": acct_a["accountUuid"],
                            "organization_uuid": acct_a["organizationUuid"],
                            "quota_identity": qid_a,
                            "quota_observed_at_ms": newer_ms,
                            "quota_5h_observed_at_ms": newer_ms,
                            "quota_5h_used": 88,
                            "quota_5h_reset_at": now_sec + 7200,
                            "quota_source": "server_anchor",
                            "quota_5h_source": "server_anchor",
                            "server_anchor": {
                                "fetchedAtMs": newer_ms,
                                "accountUuid": acct_a["accountUuid"],
                                "utilization": {
                                    "five_hour": {
                                        "utilization": 88.0,
                                        "resets_at": newer_reset_iso,
                                        "fetchedAtMs": newer_ms,
                                    },
                                },
                            },
                        },
                    },
                }),
                encoding="utf-8",
            )

            duration = "4.0"
            specs = [
                ("statusline", accounts["a"][0], "stale"),     # competes on A with older fetchedAtMs/reset
                ("statusline", accounts["b"][0], "normal_b"),  # writes B
                ("statusline", accounts["c"][0], "mismatch"),  # Scenario G mismatch on C (must be blocked!)
                ("statusline", accounts["d"][0], "normal_d"),  # writes D
                ("online", qid_b, "w1"),                       # writes web metadata + online state for B
                ("online", qid_d, "w2"),                       # writes web metadata + online state for D
            ]
            procs = [
                subprocess.Popen(
                    [sys.executable, str(worker_file), str(SCRIPTS_DIR), mode, str(app_dir), str(home), duration, sid, tag],
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                    text=True,
                )
                for mode, sid, tag in specs
            ]
            results = []
            for p in procs:
                out, err = p.communicate(timeout=45)
                self.assertEqual(p.returncode, 0, f"worker failed rc={p.returncode}\nstdout={out}\nstderr={err}")
                results.append(json.loads(out.strip().splitlines()[-1]))

            total_ops = sum(r["ops"] for r in results)
            for r in results:
                self.assertGreater(r["ops"], 0, f"worker made zero progress: {r}")
                self.assertEqual(r["errors"], [], f"worker hit errors: {r}")

            # 1. All JSON stores must parse cleanly with zero corruption.
            ledger = json.loads((app_dir / "quota_ledger.json").read_text(encoding="utf-8"))
            web_meta = json.loads((app_dir / "identity-vault" / "quota_web_metadata.json").read_text(encoding="utf-8"))
            on_state = json.loads((app_dir / "identity-vault" / "quota_online_state.json").read_text(encoding="utf-8"))

            # 2. Zero accounts wiped; B & D written; Scenario G blocked C (neither C nor intruder leaked).
            la = ledger["accounts"]
            self.assertIn("a@example.invalid", la)
            self.assertIn("b@example.invalid", la)
            self.assertIn("d@example.invalid", la)
            self.assertNotIn("c@example.invalid", la, "Scenario G mismatched slot C must never be persisted")
            self.assertNotIn("intruder@example.invalid", la, "Intruder identity must never poison ledger")

            # 3. Newer-anchor monotonicity: account A must keep its newer anchor (used=88, not regressed to 12).
            self.assertEqual(int(la["a@example.invalid"].get("quota_5h_used") or 0), 88, f"stale writer regressed anchor: {la['a@example.invalid']}")
            self.assertGreater(total_ops, 20)

            # 4. Online metadata & state retained both B and D cleanly.
            self.assertEqual(web_meta["accounts"][qid_b]["plan_tier"], "Ultra")
            self.assertEqual(web_meta["accounts"][qid_d]["plan_tier"], "Team")
            self.assertGreater(on_state["accounts"][qid_b]["seq"], 0)
            self.assertGreater(on_state["accounts"][qid_d]["seq"], 0)
            print(f"[mp-stress] 6 workers total_ops={total_ops} per_worker={[(r['worker'], r['ops']) for r in results]}")

    def test_corrupt_ledger_under_write_quarantines_and_never_wipes_silently(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            app_dir, _, accounts = _seed_vault_and_slots(root)
            ledger_path = app_dir / "quota_ledger.json"
            ledger_path.write_bytes(b"{corrupt-json-payload")

            _, _, qid_b = accounts["b"]
            ok = quota.save_ledger_and_sync_sqlite(
                str(app_dir),
                str(app_dir / "identity-vault"),
                [{"quota_identity": qid_b, "used_5h": 15, "rem_5h": 85}],
                quota.datetime.now(quota.timezone.utc),
            )
            self.assertFalse(ok, "corrupt ledger write must fail closed")
            quarantined = list(app_dir.glob("quota_ledger.json.corrupt.*"))
            self.assertEqual(len(quarantined), 1, f"expected 1 quarantined file, got {quarantined}")
            self.assertEqual(quarantined[0].read_bytes(), b"{corrupt-json-payload")
            self.assertFalse(ledger_path.exists(), "corrupt ledger must be quarantined out of place, not overwritten")


if __name__ == "__main__":
    unittest.main()
