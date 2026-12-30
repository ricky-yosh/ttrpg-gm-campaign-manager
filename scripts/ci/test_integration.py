"""Protect the evidence boundary without starting an owner or a window."""
import json
import subprocess
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import integration


class Evidence(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        self.trace = self.folder / "events.jsonl"
        self.manifest = self.folder / "manifest.json"
        env = patch.dict(os.environ, TRIAL_LOG=tmp.name, TRIAL_SUITE="render")
        env.start()
        self.addCleanup(env.stop)
        self.events = []
        for label in ("west", "east", "fog", "cards"):
            path = self.folder / f"{label}.jsonl.gz"
            path.write_bytes(label.encode())
            self.events.append(dict(kind="render-complete",
                                    value=dict(fixture=label, captureSha256=integration.digest(path))))
        self.inputs = dict(suite="render", cases=["lanes", "fog", "cards"], complete=False, revision="a")
        (self.folder / "inputs.json").write_text(json.dumps(self.inputs))

    def test_replay_requires_matching_executable_contract(self):
        for suite, name in (("reveal", "reveal"), ("generated", "reveal"), ("puzzle", "puzzles")):
            with self.subTest(suite=suite):
                os.environ["TRIAL_SUITE"] = suite
                path = Path(__file__).resolve().parents[2] / "tests/native" / f"{name}.blood"
                blob = subprocess.check_output(["git", "hash-object", path], text=True).strip()
                self.inputs.update(suite=suite, specification=name, specificationBlob=blob,
                                   specificationSha256=integration.digest(path))
                for field in (None, "specification", "specificationBlob", "specificationSha256"):
                    data = self.inputs.copy()
                    if field:
                        data[field] = "stale"
                    (self.folder / "inputs.json").write_text(json.dumps(data))
                    self.write_report(**({field: "stale"} if field else {}))
                    if field:
                        with self.assertRaisesRegex(SystemExit, "Wrong replay contract"):
                            integration.verify()
                    else:
                        integration.verify()

    def write_report(self, **changes):
        self.trace.write_text("".join(json.dumps(event) + "\n" for event in self.events))
        report = dict(self.inputs, complete=True, passed=self.inputs["cases"],
                      traceSha256=integration.digest(self.trace))
        report.update(changes)
        self.manifest.write_text(json.dumps(report))

    def test_trace_and_inputs_match_completed_run(self):
        self.write_report()
        integration.verify()
        for changes in (dict(complete=False), dict(passed=["lanes"]), dict(revision="b"),
                        dict(suite="other"), dict(traceSha256="stale")):
            self.write_report(**changes)
            with self.subTest(changes=changes), self.assertRaises(SystemExit):
                integration.verify()

    def test_portrait_capture_required_only_when_selected(self):
        self.check_selected_capture("portraits")

    def test_offer_label_capture_required_only_when_selected(self):
        self.check_selected_capture("offer-label")

    def check_selected_capture(self, label):
        path = self.folder / f"{label}.jsonl.gz"
        path.write_bytes(label.encode())
        event = dict(kind="render-complete",
                     value=dict(fixture=label, captureSha256=integration.digest(path)))
        self.events.append(event)
        self.write_report()
        with self.assertRaisesRegex(SystemExit, "Unexpected"):
            integration.verify()

        self.inputs["cases"].append(label)
        (self.folder / "inputs.json").write_text(json.dumps(self.inputs))
        self.write_report()
        integration.verify()
        path.write_bytes(b"altered")
        with self.assertRaisesRegex(SystemExit, "inconsistent render"):
            integration.verify()
        self.events.pop()
        self.write_report()
        with self.assertRaisesRegex(SystemExit, "Missing render"):
            integration.verify()

    def test_missing_or_altered_capture(self):
        self.write_report()
        (self.folder / "cards.jsonl.gz").write_bytes(b"corrupt")
        with self.assertRaisesRegex(SystemExit, "inconsistent render"):
            integration.verify()
        self.events.pop()
        self.write_report()
        with self.assertRaisesRegex(SystemExit, "Missing render"):
            integration.verify()
