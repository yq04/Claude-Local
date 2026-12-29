#!/usr/bin/env python3
# [INPUT]: Repository-owned static resource mappings and isolated synthetic trees.
# [OUTPUT]: Manifest/config/deployment resource contract regression results.
# [POS]: Synthetic only; never runs deployment or reads user installation data.
# [PROTOCOL]: Update scripts/CLAUDE.md with changes to this test contract.
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "scripts/runtime-resources.json"


class RuntimeResourceTests(unittest.TestCase):
    def test_manifest_matches_both_tauri_resource_maps(self):
        manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
        expected = manifest["resources"]
        self.assertEqual(manifest["schema"], 1)
        self.assertEqual(manifest["planned_resources"], {})
        for name in ("tauri.conf.json", "tauri.windows.conf.json"):
            config = json.loads((ROOT / "src-tauri" / name).read_text(encoding="utf-8"))
            for source, destination in expected.items():
                self.assertEqual(config["bundle"]["resources"].get(source), destination, name)

    def test_manifest_paths_are_contained_and_synthetic_hashes_match(self):
        manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
        with tempfile.TemporaryDirectory() as temporary:
            source_root = Path(temporary) / "source"
            destination_root = Path(temporary) / "install"
            for index, (source_name, destination_name) in enumerate(manifest["resources"].items()):
                source_relative = source_name.removeprefix("../")
                source = source_root / source_relative
                destination = destination_root / destination_name
                source.parent.mkdir(parents=True, exist_ok=True)
                destination.parent.mkdir(parents=True, exist_ok=True)
                payload = f"synthetic-{index}".encode()
                source.write_bytes(payload)
                destination.write_bytes(source.read_bytes())
                self.assertEqual(hashlib.sha256(source.read_bytes()).digest(), hashlib.sha256(destination.read_bytes()).digest())
            self.assertEqual(sum(path.is_file() for path in destination_root.rglob("*")), len(manifest["resources"]))

    def test_versioned_quota_bridge_and_deploy_script_hygiene(self):
        manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
        resources = manifest["resources"]
        self.assertEqual(len(resources), 7)
        self.assertIn("../browser-runtime/quota-bridge/background.v3.js", resources)
        self.assertNotIn("../browser-runtime/quota-bridge/background.v2.js", resources)
        self.assertNotIn("../browser-runtime/quota-bridge/background.js", resources)

        bridge_dir = ROOT / "browser-runtime/quota-bridge"
        self.assertTrue((bridge_dir / "background.v3.js").is_file())
        self.assertFalse((bridge_dir / "background.v2.js").exists())
        self.assertFalse((bridge_dir / "background.js").exists())
        ext_manifest = json.loads((bridge_dir / "manifest.json").read_text(encoding="utf-8"))
        self.assertEqual(ext_manifest["version"], "3.0.0")
        self.assertEqual(ext_manifest["background"]["service_worker"], "background.v3.js")
        self.assertIn("https://claude.ai/login*", ext_manifest["content_scripts"][1]["matches"])
        self.assertTrue(ext_manifest["key"].startswith("MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEApqiYNxlJ"))

        deploy_raw = (ROOT / "scripts/deploy-local.ps1").read_bytes()
        self.assertNotIn(b"\r\n", deploy_raw, "deploy-local.ps1 must stay pure LF")
        deploy_text = deploy_raw.decode("utf-8")
        self.assertIn(".deploy-backups", deploy_text)
        self.assertNotIn("$destination + '.backup-'", deploy_text)
        self.assertIn("background.js", deploy_text)
        self.assertIn("background.v2.js", deploy_text)
        self.assertIn("*.backup-*", deploy_text)

    def test_deploy_local_resource_sync_cleanup_and_rollback_in_sandbox(self):
        pwsh = shutil.which("pwsh")
        if not pwsh:
            self.skipTest("pwsh not installed")
        deploy_script = ROOT / "scripts/deploy-local.ps1"
        with tempfile.TemporaryDirectory() as temporary:
            temp_root = Path(temporary)
            # Scenario 1: Upgrade from legacy install with retired background.js + stale *.backup-* files.
            install_ok = temp_root / "install-ok"
            bridge_ok = install_ok / "browser-runtime/quota-bridge"
            bridge_ok.mkdir(parents=True)
            (bridge_ok / "manifest.json").write_text('{"version":"2.0.0"}', encoding="utf-8")
            (bridge_ok / "content.js").write_text("/* legacy content */", encoding="utf-8")
            (bridge_ok / "background.js").write_text("/* legacy worker */", encoding="utf-8")
            (bridge_ok / "background.v2.js").write_text("/* legacy v2 worker */", encoding="utf-8")
            (bridge_ok / "manifest.json.backup-20260101-000000-000").write_text("stale1", encoding="utf-8")
            (bridge_ok / "content.js.backup-20260102-000000-000").write_text("stale2", encoding="utf-8")

            cmd = (
                "$ErrorActionPreference='Stop'; "
                ". $env:TEST_DEPLOY_SCRIPT; "
                "Sync-QuotaRuntimeResources -ProjectRoot $env:TEST_PROJECT_ROOT "
                "-InstallRoot $env:TEST_INSTALL_ROOT -ManifestPath $env:TEST_MANIFEST"
            )
            res = subprocess.run(
                [pwsh, "-NoProfile", "-Command", cmd],
                env=os.environ | {
                    "TEST_DEPLOY_SCRIPT": str(deploy_script),
                    "TEST_PROJECT_ROOT": str(ROOT),
                    "TEST_INSTALL_ROOT": str(install_ok),
                    "TEST_MANIFEST": str(MANIFEST),
                },
                capture_output=True,
                text=True,
            )
            self.assertEqual(res.returncode, 0, res.stderr or res.stdout)

            manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
            for source_name, target_name in manifest["resources"].items():
                src = ROOT / source_name.removeprefix("../")
                dst = install_ok / target_name
                self.assertTrue(dst.is_file(), f"missing deployed resource: {target_name}")
                self.assertEqual(
                    hashlib.sha256(src.read_bytes()).hexdigest(),
                    hashlib.sha256(dst.read_bytes()).hexdigest(),
                )
            bridge_files = sorted(p.name for p in bridge_ok.iterdir())
            self.assertEqual(bridge_files, ["background.v3.js", "content.js", "manifest.json"])
            backup_matches = list((install_ok / ".deploy-backups").glob("*/browser-runtime/quota-bridge/background.js"))
            self.assertEqual(len(backup_matches), 1)
            self.assertEqual(backup_matches[0].read_text(encoding="utf-8"), "/* legacy worker */")
            backup_v2_matches = list((install_ok / ".deploy-backups").glob("*/browser-runtime/quota-bridge/background.v2.js"))
            self.assertEqual(len(backup_v2_matches), 1)
            self.assertEqual(backup_v2_matches[0].read_text(encoding="utf-8"), "/* legacy v2 worker */")

            # Scenario 2: Mid-batch failure triggers automatic rollback without touching retired background.js / background.v2.js.
            fake_project = temp_root / "fake-project"
            (fake_project / "browser-runtime/quota-bridge").mkdir(parents=True)
            (fake_project / "browser-runtime/quota-bridge/manifest.json").write_text('{"version":"3.0.0"}', encoding="utf-8")
            (fake_project / "browser-runtime/quota-bridge/background.v3.js").write_text("/* new v3 */", encoding="utf-8")
            broken_manifest = temp_root / "broken-manifest.json"
            broken_manifest.write_text(json.dumps({
                "schema": 1,
                "resources": {
                    "../browser-runtime/quota-bridge/background.v3.js": "browser-runtime/quota-bridge/background.v3.js",
                    "../browser-runtime/quota-bridge/manifest.json": "browser-runtime/quota-bridge/manifest.json",
                    "../browser-runtime/quota-bridge/z-missing.js": "browser-runtime/quota-bridge/z-missing.js",
                },
            }), encoding="utf-8")

            install_fail = temp_root / "install-fail"
            bridge_fail = install_fail / "browser-runtime/quota-bridge"
            bridge_fail.mkdir(parents=True)
            (bridge_fail / "manifest.json").write_text('{"version":"2.0.0"}', encoding="utf-8")
            (bridge_fail / "background.js").write_text("/* legacy worker intact */", encoding="utf-8")
            (bridge_fail / "background.v2.js").write_text("/* legacy v2 worker intact */", encoding="utf-8")

            fail_res = subprocess.run(
                [pwsh, "-NoProfile", "-Command", cmd],
                env=os.environ | {
                    "TEST_DEPLOY_SCRIPT": str(deploy_script),
                    "TEST_PROJECT_ROOT": str(fake_project),
                    "TEST_INSTALL_ROOT": str(install_fail),
                    "TEST_MANIFEST": str(broken_manifest),
                },
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(fail_res.returncode, 0, "missing manifest file must fail and trigger rollback")
            self.assertEqual((bridge_fail / "manifest.json").read_text(encoding="utf-8"), '{"version":"2.0.0"}')
            self.assertFalse((bridge_fail / "background.v3.js").exists(), "newly copied file must be removed on rollback")
            self.assertEqual((bridge_fail / "background.js").read_text(encoding="utf-8"), "/* legacy worker intact */")
            self.assertEqual((bridge_fail / "background.v2.js").read_text(encoding="utf-8"), "/* legacy v2 worker intact */")
            self.assertEqual(list(bridge_fail.glob("*.backup-*")), [])


if __name__ == "__main__":
    unittest.main()
