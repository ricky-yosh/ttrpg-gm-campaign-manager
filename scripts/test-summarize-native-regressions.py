"""Pure evidence-summary tests; no GUI, campaign package, or product binary runs."""
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location(
    "summary", Path(__file__).with_name("summarize-native-regressions.py"))
summary = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = summary
spec.loader.exec_module(summary)


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


class SummaryTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.base = Path(self.temp.name)
        self.root = self.base / "frozen"
        (self.root / "scripts").mkdir(parents=True)
        verifier_dir = self.root / "apps/campaign-native/scripts"
        verifier_dir.mkdir(parents=True)
        self.rows = [f"shell case-{index:03} verify.py" for index in range(99)]
        self.rows.extend(f"shell fixture-{index:03} verify.py [development-fixture]" for index in range(2))
        self._write_fake_runner()
        (verifier_dir / "verify.py").write_text("# frozen verifier\n", encoding="utf-8")
        subprocess.run(["git", "init", "-q", str(self.root)], check=True)
        subprocess.run(["git", "-C", str(self.root), "config", "user.email", "test@example.invalid"], check=True)
        subprocess.run(["git", "-C", str(self.root), "config", "user.name", "Test"], check=True)
        subprocess.run(["git", "-C", str(self.root), "add", "."], check=True)
        subprocess.run(["git", "-C", str(self.root), "commit", "-qm", "frozen fixtures"], check=True)

        self.host = self._binary("host")
        self.native = self._binary("native")
        self.fixture_native = self._binary("fixture-native")
        _, self.commit, self.verifiers, self.runner, self.cases = summary.source_identity(self.root)

    def _write_fake_runner(self):
        runner = self.root / "scripts/verify-native-regressions.py"
        runner.write_text(
            "#!/usr/bin/env python3\nimport sys\n"
            "if '--list' in sys.argv:\n"
            f" print({json.dumps(chr(10).join(self.rows))})\n", encoding="utf-8")

    def tearDown(self):
        self.temp.cleanup()

    def _binary(self, name: str) -> Path:
        path = self.base / name
        path.write_bytes(name.encode())
        path.chmod(0o700)
        return path

    def _report(self, name: str, selected: list[str], *, native: Path,
                complete: bool = True, results: list[dict] | None = None) -> Path:
        fixture_names = {case for case, _, fixture in self.cases if fixture}
        uses_fixture = any(case in fixture_names for case in selected)
        data = {
            "sourceCommit": self.commit,
            "sourceDirty": False,
            "hostSha256": digest(self.host),
            "nativeSha256": digest(native),
            "selected": selected,
            "results": results if results is not None else [
                {"case": case, "script": "verify.py", "exitCode": 0,
                 "timedOut": False, "passed": True}
                for case in selected],
            "complete": complete,
            "requiresDevelopmentFixture": uses_fixture,
            "verifierSha256": self.verifiers,
            "runnerSha256": digest(self.runner),
        }
        path = self.base / f"{name}.json"
        path.write_text(json.dumps(data), encoding="utf-8")
        return path

    def test_complete_99_plus_2_shards_are_separate_and_pass(self):
        normal = [name for name, _, fixture in self.cases if not fixture]
        fixture = [name for name, _, is_fixture in self.cases if is_fixture]
        reports = [
            self._report("normal", normal, native=self.native),
            self._report("fixture", fixture, native=self.fixture_native),
        ]
        result = summary.summarize(self.root, self.host, self.native, self.fixture_native, reports)
        self.assertEqual(result["expected"], {"total": 101, "nonFixture": 99, "developmentFixture": 2})
        self.assertTrue(result["complete"])
        self.assertTrue(result["passed"])
        self.assertTrue(result["allObservedPassed"])
        self.assertEqual(result["observedResults"], 101)
        self.assertEqual([row["reportSha256"] for row in result["reports"]], [digest(p) for p in reports])

    def test_partial_progress_is_not_a_complete_or_passed_suite(self):
        first = [name for name, _, fixture in self.cases if not fixture][:3]
        report = self._report("partial", first, native=self.native, complete=False)
        result = summary.summarize(self.root, self.host, self.native, self.fixture_native, [report])
        self.assertFalse(result["complete"])
        self.assertFalse(result["passed"])
        self.assertTrue(result["allObservedPassed"])
        self.assertEqual(result["observedResults"], 3)
        self.assertEqual(len(result["missingCases"]), 98)

    def test_duplicate_case_across_shards_is_rejected(self):
        case = self.cases[0][0]
        reports = [
            self._report("one", [case], native=self.native, complete=False),
            self._report("two", [case], native=self.native, complete=False),
        ]
        with self.assertRaisesRegex(ValueError, "Duplicate cases"):
            summary.summarize(self.root, self.host, self.native, self.fixture_native, reports)

    def test_fixture_case_must_match_fixture_binary_identity(self):
        fixture_case = next(name for name, _, fixture in self.cases if fixture)
        report = self._report("wrong-fixture", [fixture_case], native=self.native)
        with self.assertRaisesRegex(ValueError, "fixture binary"):
            summary.summarize(self.root, self.host, self.native, self.fixture_native, [report])

    def test_report_pass_must_match_exit_and_timeout(self):
        case = self.cases[0][0]
        row = {"case": case, "script": "verify.py", "exitCode": 1,
               "timedOut": False, "passed": True}
        report = self._report("inconsistent", [case], native=self.native, results=[row])
        with self.assertRaisesRegex(ValueError, "conflicts"):
            summary.summarize(self.root, self.host, self.native, self.fixture_native, [report])

    def test_dirty_source_and_wrong_report_revision_are_rejected(self):
        case = self.cases[0][0]
        report = self._report("stale", [case], native=self.native, complete=False)
        data = json.loads(report.read_text())
        data["sourceCommit"] = "0" * 40
        report.write_text(json.dumps(data))
        with self.assertRaisesRegex(ValueError, "source commit"):
            summary.summarize(self.root, self.host, self.native, self.fixture_native, [report])
        (self.root / "apps/campaign-native/scripts/verify.py").write_text("dirty\n")
        with self.assertRaisesRegex(ValueError, "dirty"):
            summary.source_identity(self.root)

    def test_report_hash_binds_the_parsed_snapshot_when_path_is_replaced(self):
        case = self.cases[0][0]
        path = self._report("snapshot", [case], native=self.native)
        original = path.read_bytes()
        value, report_hash = summary.safe_report(path)
        replacement = path.with_suffix(".tmp")
        replacement.write_text("{}")
        replacement.replace(path)
        self.assertEqual(value["selected"], [case])
        self.assertEqual(report_hash, hashlib.sha256(original).hexdigest())
        self.assertNotEqual(report_hash, digest(path))

    def test_tracked_verifier_hashes_must_match_exactly(self):
        case = self.cases[0][0]
        report = self._report("wrong-hash", [case], native=self.native, complete=False)
        data = json.loads(report.read_text())
        data["verifierSha256"]["apps/campaign-native/scripts/verify.py"] = "0" * 64
        report.write_text(json.dumps(data))
        with self.assertRaisesRegex(ValueError, "verifier hashes"):
            summary.summarize(self.root, self.host, self.native, self.fixture_native, [report])

    def test_result_script_and_report_fixture_flag_are_exact(self):
        case = self.cases[0][0]
        report = self._report("wrong-script", [case], native=self.native, complete=False)
        data = json.loads(report.read_text())
        data["results"][0]["script"] = "other.py"
        report.write_text(json.dumps(data))
        with self.assertRaisesRegex(ValueError, "script does not match"):
            summary.summarize(self.root, self.host, self.native, self.fixture_native, [report])
        data["results"][0]["script"] = "verify.py"
        data["requiresDevelopmentFixture"] = True
        report.write_text(json.dumps(data))
        with self.assertRaisesRegex(ValueError, "requiresDevelopmentFixture"):
            summary.summarize(self.root, self.host, self.native, self.fixture_native, [report])

    def test_selected_order_and_result_prefix_are_enforced(self):
        non_fixture = [name for name, _, fixture in self.cases if not fixture]
        first, second = non_fixture[:2]
        report = self._report("wrong-selected-order", [second, first], native=self.native, complete=False)
        with self.assertRaisesRegex(ValueError, "selected cases are not in frozen"):
            summary.summarize(self.root, self.host, self.native, self.fixture_native, [report])
        report = self._report("wrong-result-order", [first, second], native=self.native, complete=False,
                              results=[{"case": second, "script": "verify.py", "exitCode": 0,
                                        "timedOut": False, "passed": True}])
        with self.assertRaisesRegex(ValueError, "results are not a prefix"):
            summary.summarize(self.root, self.host, self.native, self.fixture_native, [report])

    def test_registry_case_counts_are_derived_not_hardcoded(self):
        self.rows = [f"shell expanded-{index:03} verify.py" for index in range(100)]
        self.rows.extend(f"shell fixture-expanded-{index:03} verify.py [development-fixture]" for index in range(3))
        self._write_fake_runner()
        subprocess.run(["git", "-C", str(self.root), "add", "."], check=True)
        subprocess.run(["git", "-C", str(self.root), "commit", "-qm", "expanded registry"], check=True)
        _, _, _, _, cases = summary.source_identity(self.root)
        counts = {"total": len(cases),
                  "nonFixture": sum(not fixture for _, _, fixture in cases),
                  "developmentFixture": sum(fixture for _, _, fixture in cases)}
        self.assertEqual(counts, {"total": 103, "nonFixture": 100, "developmentFixture": 3})

    def _explicit_cases(self, rows=None):
        self.rows = rows or [
            "shell regular verify.py [mode=release]",
            "atlas replay verify.py [mode=debug-replay]",
            "shell lifecycle verify.py [mode=development-fixture,replay]",
            "shell workspace verify.py [mode=development-fixture]",
        ]
        self._write_fake_runner()
        subprocess.run(["git", "-C", str(self.root), "add", "."], check=True)
        subprocess.run(["git", "-C", str(self.root), "commit", "-qm", "explicit registry"], check=True)
        _, self.commit, self.verifiers, self.runner, self.cases = summary.source_identity(self.root)
        self.replay_native = self._binary("debug-replay")

    def _explicit_report(self, name, selected, native):
        path = self._report(name, selected, native=native)
        data = json.loads(path.read_text())
        modes = {case: mode for case, _, mode in self.cases}
        profile = summary.explicit_profile(modes[selected[0]])
        data.update(binaryMode=profile,
                    requiresReplay=any(summary.explicit_replay(modes[case]) for case in selected),
                    requiresDevelopmentFixture=profile == "development-fixture")
        for row in data["results"]:
            mode = modes[row["case"]]
            row.update(binaryMode=summary.explicit_profile(mode),
                       requiresReplay=summary.explicit_replay(mode),
                       requiresDevelopmentFixture=summary.explicit_profile(mode) == "development-fixture")
        path.write_text(json.dumps(data))
        return path

    def _explicit_summary(self, reports, replay_native=None):
        return summary.summarize(self.root, self.host, self.native, self.fixture_native, reports,
                                 replay_native or self.replay_native)

    def test_explicit_all_modes_are_pinned_and_lifecycle_is_dual_capability(self):
        self._explicit_cases()
        reports = [
            self._explicit_report("release", ["regular"], self.native),
            self._explicit_report("replay", ["replay"], self.replay_native),
            self._explicit_report("fixture", ["lifecycle", "workspace"], self.fixture_native),
        ]
        result = self._explicit_summary(reports)
        self.assertEqual(result["schema"], "native-gui-shard-summary-v2")
        self.assertEqual(result["expected"], {"total": 4, "release": 1, "debugReplay": 1, "developmentFixture": 2})
        self.assertTrue(result["passed"])
        self.assertEqual([r["binaryMode"] for r in result["reports"]],
                         ["release", "debug-replay", "development-fixture"])
        self.assertEqual([r["requiresReplay"] for r in result["reports"]], [False, True, True])

    def test_explicit_report_rejects_missing_wrong_mode_wrong_binary_and_mixing(self):
        self._explicit_cases()
        wrong = self._explicit_report("wrong-binary", ["replay"], self.native)
        with self.assertRaisesRegex(ValueError, "pinned debug-replay binary"):
            self._explicit_summary([wrong])
        mixed = self._explicit_report("mixed", ["regular", "replay"], self.native)
        with self.assertRaisesRegex(ValueError, "separate reports"):
            self._explicit_summary([mixed])
        report = self._explicit_report("replay", ["replay"], self.replay_native)
        with self.assertRaisesRegex(ValueError, "requires --replay-native"):
            summary.summarize(self.root, self.host, self.native, self.fixture_native, [report])
        with self.assertRaisesRegex(ValueError, "must be distinct"):
            self._explicit_summary([report], replay_native=self.native)
        with self.assertRaisesRegex(ValueError, "must be distinct"):
            self._explicit_summary([report], replay_native=self.fixture_native)
        data = json.loads(report.read_text())
        del data["binaryMode"]
        report.write_text(json.dumps(data))
        with self.assertRaisesRegex(ValueError, "binaryMode"):
            self._explicit_summary([report])
        data["binaryMode"] = "release"
        report.write_text(json.dumps(data))
        with self.assertRaisesRegex(ValueError, "binaryMode"):
            self._explicit_summary([report])

    def test_explicit_source_changed_report_is_rejected_even_if_results_appear_valid(self):
        self._explicit_cases()
        report = self._explicit_report("changed", ["regular"], self.native)
        data = json.loads(report.read_text())
        data["sourceChanged"] = True
        report.write_text(json.dumps(data))
        with self.assertRaisesRegex(ValueError, "source changed"):
            self._explicit_summary([report])
        del data["sourceChanged"]
        data["results"][0]["sourceChanged"] = True
        report.write_text(json.dumps(data))
        with self.assertRaisesRegex(ValueError, "source changed"):
            self._explicit_summary([report])

    def test_explicit_result_dual_capability_and_marker_are_not_optional(self):
        self._explicit_cases()
        report = self._explicit_report("fixture", ["lifecycle", "workspace"], self.fixture_native)
        data = json.loads(report.read_text())
        data["results"][0]["requiresReplay"] = False
        report.write_text(json.dumps(data))
        with self.assertRaisesRegex(ValueError, "result mode/capabilities"):
            self._explicit_summary([report])
        with self.assertRaisesRegex(ValueError, "Unknown or missing explicit mode"):
            self._explicit_cases(["shell a verify.py [mode=release]", "shell b verify.py [development-fixture]"])
        with self.assertRaisesRegex(ValueError, "Unknown or missing explicit mode"):
            self._explicit_cases(["shell a verify.py [mode=unknown]"])

    def test_output_guard_accepts_new_safe_path_rejects_existing_and_symlink_alias(self):
        output = self.base / "safe-summary.json"
        written = summary.write_new_output(output, {"ok": True})
        self.assertEqual(json.loads(written.read_text()), {"ok": True})
        with self.assertRaises(FileExistsError):
            summary.write_new_output(output, {"replace": True})
        package = self.base / "private.campaign"
        package.mkdir()
        (package / "campaign.sqlite").write_bytes(b"synthetic marker")
        alias = self.base / "campaign-alias"
        alias.symlink_to(package, target_is_directory=True)
        with self.assertRaisesRegex(ValueError, "campaign package"):
            summary.write_new_output(alias / "summary.json", {"unsafe": True})

    def test_cli_emits_partial_progress_without_claiming_completion(self):
        selected = [name for name, _, fixture in self.cases if not fixture][:3]
        report = self._report("cli-partial", selected, native=self.native, complete=False)
        output = self.base / "cli-summary.json"
        argv = ["summarize-native-regressions.py", "--source", str(self.root),
                "--host", str(self.host), "--native", str(self.native),
                "--fixture-native", str(self.fixture_native), "--report", str(report),
                "--output", str(output)]
        with patch.object(sys, "argv", argv):
            self.assertEqual(summary.main(), 1)
        data = json.loads(output.read_text())
        self.assertFalse(data["complete"])
        self.assertFalse(data["passed"])
        self.assertTrue(data["allObservedPassed"])
        self.assertEqual(data["observedResults"], 3)
        self.assertEqual(data["reports"][0]["reportSha256"], digest(report))
        self.assertEqual(data["reports"][0]["failedCases"], [])


if __name__ == "__main__":
    unittest.main()
