"""Pure runner tests; no campaign or desktop access."""
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("runner", Path(__file__).with_name("verify-native-regressions.py"))
runner = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = runner
spec.loader.exec_module(runner)


class RunnerTests(unittest.TestCase):
    def test_explicit_selection_deduplicates_in_manifest_order(self):
        self.assertEqual(runner.ordered_selection([], ["records", "shell-modes", "records"]),
                         ["shell-modes", "records"])
        self.assertEqual(runner.ordered_selection([], []), [])

    def test_evidence_rejects_package_and_alias_and_existing(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            package = root / "example.campaign"
            package.mkdir()
            alias = root / "alias"
            alias.symlink_to(package, target_is_directory=True)
            unlabelled = root / "database-containing-folder"
            unlabelled.mkdir()
            (unlabelled / "campaign.sqlite").write_bytes(b"test")
            for target in (package / "output", alias / "output", root / "alias",
                           unlabelled / "output"):
                with self.assertRaises((ValueError, FileExistsError)):
                    runner.new_evidence(target)
            evidence = runner.new_evidence(root / "new")
            with self.assertRaises(FileExistsError):
                runner.new_evidence(evidence)

    def test_environment_clears_inherited_desktop_and_fixture(self):
        env = runner.isolated_environment(Path("/host"), Path("/native"), {
            "DISPLAY": ":0", "WAYLAND_SOCKET": "3", "DBUS_STARTER_ADDRESS": "example",
            "CAMPAIGN_REAL_HOST": "/elsewhere", "CAMPAIGN_XVFB": "/xvfb",
            "PYTHONOPTIMIZE": "1", "PATH": "/bin",
        })
        for key in ("DISPLAY", "WAYLAND_SOCKET", "DBUS_STARTER_ADDRESS",
                    "CAMPAIGN_REAL_HOST", "PYTHONOPTIMIZE"):
            self.assertNotIn(key, env)
        self.assertEqual(env["CAMPAIGN_HOST"], "/host")
        self.assertEqual(env["CAMPAIGN_XVFB"], "/xvfb")

    def test_exact_sibling_cases_use_pinned_pair_and_reject_mixed_host(self):
        case = runner.CASES["npc-text-recovery"]
        evidence = Path("/tmp/evidence")
        env = {"CAMPAIGN_NATIVE_BIN": "/pair/campaign-native",
               "CAMPAIGN_HOST": "/pair/campaign"}
        self.assertEqual(runner.case_arguments(case, evidence, env),
                         ["/pair/campaign-native", "/tmp/evidence", "--npc-text-rehydrate"])
        env["CAMPAIGN_HOST"] = "/other/campaign"
        with self.assertRaises(ValueError):
            runner.case_arguments(case, evidence, env)
        self.assertEqual(runner.case_arguments(runner.CASES["records"], evidence, env),
                         ["/tmp/evidence"])

    def test_multiwindow_fixtures_have_bounded_extended_deadline(self):
        for key in ("lifecycle", "workspace"):
            self.assertTrue(runner.CASES[key].development_fixture)
            self.assertEqual(runner.CASES[key].timeout, 1800)
        self.assertEqual(runner.CASES["records"].timeout, 600)

    def test_explicit_registry_partitions_and_fixture_only_lifecycle(self):
        replay = set("records dossiers-inventory item-catalog story-editors rich-structure "
                     "note-images npc-reference capture-origin session-beats session-beats-recovery "
                     "beat-images beat-images-recovery relationships faction-membership compound-pin "
                     "compound-pin-recovery map-authoring image-jobs map-fog public-cards presenter-layers "
                     "scene-editor worker host-restart recovery native-document-ingress bundle-host-path campaign-file-picker".split())
        self.assertEqual({name for name, case in runner.CASES.items() if case.replay}, replay)
        self.assertEqual({name for name, case in runner.CASES.items() if case.development_fixture},
                         {"lifecycle", "workspace"})
        self.assertEqual(runner.CASES["lifecycle"].mode_marker, "[mode=development-fixture]")
        self.assertEqual(runner.CASES["workspace"].mode_marker, "[mode=development-fixture]")
        self.assertEqual(runner.CASES["image-jobs"].mode_marker, "[mode=debug-replay]")
        self.assertEqual(runner.CASES["map-display"].mode_marker, "[mode=release]")
        self.assertEqual(runner.CASES["search"].mode_marker, "[mode=release]")
        self.assertTrue(runner.CASES["search"].exact_sibling)
        self.assertEqual(runner.CASES["shell-save-shortcut"].args, ("--port-save-shortcut",))
        self.assertEqual(runner.CASES["projector-placement"].mode_marker, "[mode=release]")
        self.assertEqual(runner.CASES["campaign-file-picker"].timeout, 1800)

    def test_mode_rejects_mixed_missing_and_mislabeled_selection(self):
        runner.validate_binary_mode(["map-display"], "release")
        runner.validate_binary_mode(["image-jobs"], "debug-replay")
        runner.validate_binary_mode(["lifecycle", "workspace"], "development-fixture")
        for names, mode in (
            (["map-display", "image-jobs"], "release"),
            (["image-jobs"], "release"),
            (["image-jobs"], None),
            (["lifecycle"], "debug-replay"),
        ):
            with self.assertRaises(ValueError):
                runner.validate_binary_mode(names, mode)

    def test_clean_source_pin_rejects_dirty_head_and_runner_changes(self):
        with patch.object(runner, "git") as git, patch.object(runner, "digest") as digest:
            git.side_effect = lambda *args: "dirty" if args[0] == "status" else "HEAD"
            digest.return_value = "runner"
            with self.assertRaisesRegex(ValueError, "dirty"):
                runner.clean_source_identity()
            git.side_effect = lambda *args: "" if args[0] == "status" else "HEAD"
            identity = runner.clean_source_identity()
            self.assertEqual(identity, {"sourceCommit": "HEAD", "sourceDirty": False,
                                        "runnerSha256": "runner"})
            self.assertTrue(runner.source_unchanged(identity))
            git.side_effect = lambda *args: "" if args[0] == "status" else "other"
            self.assertFalse(runner.source_unchanged(identity))
            git.side_effect = lambda *args: "" if args[0] == "status" else "HEAD"
            digest.return_value = "different runner"
            self.assertFalse(runner.source_unchanged(identity))
            digest.return_value = "runner"
            git.side_effect = lambda *args: "dirty" if args[0] == "status" else "HEAD"
            self.assertFalse(runner.source_unchanged(identity))

    def test_main_checks_source_before_evidence_and_after_case(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            root = base / "source"
            verifier_dir = root / "apps/campaign-native/scripts"
            verifier_dir.mkdir(parents=True)
            script = verifier_dir / "verify-record-lifecycle.py"
            script.write_text("# synthetic verifier")
            host, native = base / "campaign", base / "campaign-native"
            for binary in (host, native):
                binary.write_text(binary.name)
                binary.chmod(0o700)
            out = base / "evidence"
            argv = ["runner", "--case", "records", "--native-profile", "debug-replay",
                    "--host", str(host), "--native", str(native),
                    "--expected-host-sha256", runner.digest(host),
                    "--expected-native-sha256", runner.digest(native),
                    "--evidence", str(out)]
            dirty = True
            def fake_git(*args):
                if args[0] == "rev-parse":
                    return "HEAD"
                if args[0] == "status":
                    return "dirty" if dirty else ""
                if args[0] == "ls-files":
                    return str(script.relative_to(root))
                raise AssertionError(args)
            def execute_case(*args):
                nonlocal dirty
                dirty = True
                return {"script": script.name, "elapsedSeconds": 1,
                        "exitCode": 0, "timedOut": False, "passed": True}
            with patch.object(runner, "ROOT", root), patch.object(runner, "VERIFIERS", verifier_dir), \
                 patch.object(runner, "git", side_effect=fake_git), patch.object(sys, "argv", argv), \
                 patch.object(runner, "run_case", side_effect=execute_case) as run_case:
                self.assertEqual(runner.main(), 2)
                self.assertFalse(out.exists())
                run_case.assert_not_called()
                dirty = False
                self.assertEqual(runner.main(), 2)
                run_case.assert_called_once()
            report = json.loads((out / "report.json").read_text())
            self.assertFalse(report["sourceDirty"])
            self.assertTrue(report["sourceChanged"])
            self.assertFalse(report["complete"])
            self.assertFalse(report["results"][0]["passed"])
            self.assertTrue(report["results"][0]["sourceChanged"])

    def test_failure_and_timeout_are_not_passes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "fail.py").write_text("raise SystemExit(3)\n")
            (root / "wait.py").write_text("import time; time.sleep(20)\n")
            with patch.object(runner, "VERIFIERS", root):
                fail = runner.run_case(runner.Case("fail.py"), root / "fail", {}, Path(sys.executable))
                timeout = runner.run_case(runner.Case("wait.py", timeout=1),
                                          root / "wait", {}, Path(sys.executable))
            self.assertEqual(fail["exitCode"], 3)
            self.assertFalse(fail["passed"])
            self.assertTrue(timeout["timedOut"])
            self.assertFalse(timeout["passed"])


if __name__ == "__main__":
    unittest.main()
