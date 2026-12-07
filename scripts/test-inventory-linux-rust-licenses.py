#!/usr/bin/env python3
"""Tests for the conservative Cargo license inventory."""
import importlib.util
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


if __name__ == "__main__":
    unittest.main()
