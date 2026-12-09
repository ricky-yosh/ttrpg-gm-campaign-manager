"""Pure runner tests; no campaign or desktop access."""
import importlib.util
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
