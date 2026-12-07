#!/usr/bin/env python3
"""Tests for the conservative Cargo license inventory."""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

SPEC = importlib.util.spec_from_file_location(
    "inventory", Path(__file__).with_name("inventory-linux-rust-licenses.py"))
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


def dep(pid, *kinds):
    return {"pkg": pid, "dep_kinds": [{"kind": kind} for kind in kinds]}


class InventoryTests(unittest.TestCase):
    def test_traverses_normal_and_build_excludes_dev_only(self):
        ids = ["app", "normal", "build", "dev", "shared", "unrelated"]
        data = {
            "packages": [{"id": pid, "name": pid} for pid in ids],
            "workspace_members": ["app", "unrelated"],
            "resolve": {"nodes": [
                {"id": "app", "deps": [dep("normal", None), dep("build", "build"),
                                         dep("dev", "dev"), dep("shared", "dev", None)]},
                {"id": "normal", "deps": [dep("shared", None)]},
                {"id": "build", "deps": [dep("shared", "build")]},
                {"id": "shared", "deps": [dep("app", None)]},
                {"id": "dev", "deps": []}, {"id": "unrelated", "deps": []},
            ]},
        }
        self.assertEqual({p["id"] for p in MODULE.reachable(data, "app")},
                         {"app", "normal", "build", "shared"})
        with self.assertRaises(ValueError):
            MODULE.reachable(data, "missing")

    def test_candidate_hashes_relative_paths_and_no_escape(self):
        with tempfile.TemporaryDirectory() as temp:
            base = Path(temp)
            crate = base / "crate"
            crate.mkdir()
            (crate / "LICENSE-MIT").write_bytes(b"license")
            (crate / "custom.txt").write_bytes(b"custom")
            (crate / "README.md").write_bytes(b"not a candidate")
            (base / "outside").write_bytes(b"not in crate")
            (crate / "COPYING-ESCAPE").symlink_to(base / "outside")
            package = {"manifest_path": str(crate / "Cargo.toml"),
                       "source": "registry+example", "license_file": "custom.txt"}
            result = dict(MODULE.notice_candidates(package))
            self.assertEqual(set(result), {"LICENSE-MIT", "custom.txt"})
            self.assertEqual(result["LICENSE-MIT"], MODULE.hashlib.sha256(b"license").hexdigest())

    def test_git_checkout_shared_license(self):
        with tempfile.TemporaryDirectory() as temp:
            base = Path(temp)
            (base / ".git").mkdir()
            (base / "LICENSE").write_bytes(b"upstream")
            package_dir = base / "crates" / "crate"
            package_dir.mkdir(parents=True)
            (package_dir / "NOTICE").write_bytes(b"crate notice")
            package = {"manifest_path": str(package_dir / "Cargo.toml"),
                       "source": "git+example", "license_file": None}
            self.assertEqual(set(dict(MODULE.notice_candidates(package))),
                             {"LICENSE", "crates/crate/NOTICE"})


    def test_publisher_vcs_metadata_bounded_and_no_private_url(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            commit = "ab" * 20
            vcs = path / ".cargo_vcs_info.json"
            vcs.write_text(json.dumps({"git": {"sha1": commit, "dirty": True}, "path_in_vcs": "crates/example"}))
            pkg = {"source": "registry+example", "manifest_path": str(path / "Cargo.toml"),
                   "repository": "https://github.com/example/example"}
            got = MODULE.source_provenance(pkg)
            self.assertEqual(got, {"repository": pkg["repository"], "packagedVcsCommit": commit,
                                   "packagedVcsPath": "crates/example", "packagedVcsDirty": True})
            pkg["repository"] = "https://token@example.test/path?secret=1"
            vcs.write_text(json.dumps({"git": {"sha1": "bad"}, "path_in_vcs": "../outside"}))
            got = MODULE.source_provenance(pkg)
            self.assertIsNone(got["repository"])
            self.assertIsNone(got["packagedVcsCommit"])
            self.assertIsNone(got["packagedVcsPath"])
            self.assertIsNone(got["packagedVcsDirty"])
            for malformed in ("C:/Users/private", "C:relative", "C:\\Users\\private", "/absolute"):
                vcs.write_text(json.dumps({"git": {"sha1": commit}, "path_in_vcs": malformed}))
                self.assertIsNone(MODULE.source_provenance(pkg)["packagedVcsPath"])
            pkg["repository"] = "https://example.test/\nprivate"
            self.assertIsNone(MODULE.source_provenance(pkg)["repository"])
            vcs.write_text("[" + " " * 65536)
            self.assertIsNone(MODULE.source_provenance(pkg)["packagedVcsCommit"])

    def test_nested_candidate_scan_stays_in_crate_and_reports_limits(self):
        with tempfile.TemporaryDirectory() as temp:
            base = Path(temp)
            root = base / "crate"
            (root / "vendor").mkdir(parents=True)
            (root / "vendor" / "COPYING").write_bytes(b"vendor notice")
            (root / "LICENSE").write_bytes(b"top-level excluded")
            (base / "NOTICE").write_bytes(b"outside")
            (root / "vendor" / "NOTICE").symlink_to(base / "NOTICE")
            (root / "other").symlink_to(base, target_is_directory=True)
            pkg = {"source": "registry+example", "manifest_path": str(root / "Cargo.toml")}
            got, truncated = MODULE.nested_notice_candidates(pkg)
            self.assertFalse(truncated)
            self.assertEqual(got, [{"path": "vendor/COPYING", "sha256": MODULE.hashlib.sha256(b"vendor notice").hexdigest()}])
            old_size = MODULE.MAX_NOTICE_FILE
            try:
                MODULE.MAX_NOTICE_FILE = 1
                self.assertEqual(MODULE.nested_notice_candidates(pkg), ([], True))
            finally:
                MODULE.MAX_NOTICE_FILE = old_size
            old = MODULE.MAX_NESTED_ENTRIES
            try:
                MODULE.MAX_NESTED_ENTRIES = 1
                self.assertEqual(MODULE.nested_notice_candidates(pkg), ([], True))
            finally:
                MODULE.MAX_NESTED_ENTRIES = old


if __name__ == "__main__":
    unittest.main()
