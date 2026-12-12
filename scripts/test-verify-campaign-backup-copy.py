#!/usr/bin/env python3
"""Portable copy safety tests; real host compatibility is a separate journey."""
import importlib.util
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location(
    "copy_verifier", Path(__file__).with_name("verify-campaign-backup-copy.py"))
verify = importlib.util.module_from_spec(spec)
spec.loader.exec_module(verify)


class CopyVerificationTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.source = self.root / "backup.campaign"
        self.source.mkdir()
        (self.source / "campaign.sqlite").write_bytes(b"synthetic test data")
        self.scratch = self.root / "scratch"
        self.scratch.mkdir()
        # A real executable failure fixture, independent of the platform's
        # location (or existence) of the `false` utility. Both native CI
        # targets provide /bin/sh; no owner files are read or written.
        self.failing_host = self.root / "failing-host"
        self.failing_host.write_text("#!/bin/sh\nexit 1\n", encoding="utf-8")
        self.failing_host.chmod(0o700)

    def tearDown(self):
        self.temp.cleanup()

    def test_tree_digest_detects_contents_and_refuses_symlinks(self):
        before = verify.tree_hashes(self.source)
        (self.source / "campaign.sqlite").write_bytes(b"changed test data")
        self.assertNotEqual(verify.tree_hashes(self.source), before)
        (self.source / "link").symlink_to(self.source / "campaign.sqlite")
        with self.assertRaises(ValueError):
            verify.tree_hashes(self.source)

    def test_scratch_inside_backup_is_rejected(self):
        with self.assertRaises(ValueError):
            verify.verify_copy(self.failing_host, self.source, self.source)
        self.assertEqual(set(self.source.iterdir()), {self.source / "campaign.sqlite"})
        other = self.root / "other.campaign"
        other.mkdir()
        with self.assertRaises(ValueError):
            verify.verify_copy(self.failing_host, self.source, other)
        unknown_package = self.root / "other-directory"
        unknown_package.mkdir()
        (unknown_package / "campaign.sqlite").write_bytes(b"other")
        with self.assertRaises(ValueError):
            verify.verify_copy(self.failing_host, self.source, unknown_package)

    def test_host_failure_does_not_touch_backup(self):
        before = verify.tree_hashes(self.source)
        with self.assertRaisesRegex(RuntimeError, "open copied backup"):
            verify.verify_copy(self.failing_host, self.source, self.scratch)
        self.assertEqual(verify.tree_hashes(self.source), before)
        self.assertEqual(list(self.scratch.iterdir()), [])

    def test_canonical_digest_independent_of_object_key_order(self):
        self.assertEqual(verify.canonical_digest({"b": 2, "a": ["x"]}),
                         verify.canonical_digest({"a": ["x"], "b": 2}))
        self.assertNotEqual(verify.canonical_digest({"a": [1, 2]}),
                            verify.canonical_digest({"a": [2, 1]}))


if __name__ == "__main__":
    unittest.main()
