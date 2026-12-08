#!/usr/bin/env python3
"""Portable unit tests; an actual macOS run is a separate platform gate."""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("macos_stage", Path(__file__).with_name("stage-macos-native.py"))
stage = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stage)


class StageTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.host = self.root / stage.HOST
        self.native = self.root / stage.NATIVE
        for binary in (self.host, self.native):
            binary.write_bytes(b"test-only placeholder")
            binary.chmod(0o755)

    def tearDown(self):
        self.temp.cleanup()

    def artifact(self, binary, **fields):
        return {
            "reason": "compiler-artifact",
            "target": {"name": binary.name, "kind": ["bin"]},
            "executable": str(binary),
            "features": [],
            "fresh": False,
            "profile": {"opt_level": "3", "debug_assertions": False, "test": False},
            **fields,
        }

    def log(self, *messages):
        path = self.root / "build.jsonl"
        path.write_text("".join(json.dumps(m) + "\n" for m in messages))
        return path

    def test_exact_release_binary_only(self):
        finished = {"reason": "build-finished", "success": True}
        path = self.log(self.artifact(self.host), finished)
        self.assertEqual(stage.release_artifact(path, stage.HOST), self.host.resolve())
        invalid = (
            (self.artifact(self.host), self.artifact(self.native), finished),
            (self.artifact(self.host, features=["development-fixture"]), finished),
            (self.artifact(self.host, fresh=True), finished),
            (self.artifact(self.host, profile={"opt_level": "0", "debug_assertions": True, "test": False}), finished),
            (self.artifact(self.host),),
            (self.artifact(self.host), {"reason": "build-finished", "success": False}),
            (self.artifact(self.host), finished, finished),
        )
        for messages in invalid:
            with self.subTest(messages=messages), self.assertRaises(ValueError):
                stage.release_artifact(self.log(*messages), stage.HOST)

    def test_stage_bundle_siblings_and_tamper_rejection(self):
        out = self.root / "manager"
        stage.stage_files(out, self.host, self.native, {"test": True})
        stage.verify_stage(out)
        private = out / stage.APP / "Contents" / "MacOS"
        self.assertEqual((private / stage.HOST).read_bytes(), self.host.read_bytes())
        self.assertEqual((private / stage.NATIVE).read_bytes(), self.native.read_bytes())
        (private / "campaign-debug").write_bytes(b"unexpected")
        with self.assertRaises(ValueError):
            stage.verify_stage(out)
        (private / "campaign-debug").unlink()
        (private / stage.NATIVE).write_bytes(b"tampered")
        with self.assertRaises(AssertionError):
            stage.verify_stage(out)

    def test_symlink_and_extra_directory_rejected(self):
        out = self.root / "manager"
        stage.stage_files(out, self.host, self.native, {"test": True})
        extra = out / "extra"
        extra.mkdir()
        with self.assertRaises(ValueError):
            stage.verify_stage(out)
        extra.rmdir()
        extra.symlink_to(self.root, target_is_directory=True)
        with self.assertRaises(ValueError):
            stage.verify_stage(out)


if __name__ == "__main__":
    unittest.main()
