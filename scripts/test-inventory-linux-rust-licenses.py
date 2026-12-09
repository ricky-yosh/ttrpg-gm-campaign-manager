#!/usr/bin/env python3
"""Tests for the conservative Cargo license inventory."""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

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

    def test_vendored_modified_package_own_notices_nested_and_packaged_provenance(self):
        with tempfile.TemporaryDirectory() as temp, patch.object(MODULE, "ROOT", Path(temp)):
            root = Path(temp)
            vendor_relative = Path("apps/campaign-native/vendor/accesskit_atspi_common")
            vendor = root / vendor_relative
            nested = vendor / "upstream" / "embedded"
            nested.mkdir(parents=True)
            (root / "LICENSE").write_bytes(b"first-party application license")
            (root / "NOTICE").write_bytes(b"first-party notice")
            (vendor / "LICENSE-APACHE").write_bytes(b"upstream license")
            (vendor / "LICENSE.chromium").write_bytes(b"upstream derived license")
            (vendor / "NOTICE").write_bytes(b"local modification provenance")
            (vendor / "COPYING-ESCAPE").symlink_to(root / "LICENSE")
            (nested / "COPYING").write_bytes(b"nested upstream notice")
            (nested / "NOTICE").symlink_to(root / "NOTICE")
            (vendor / "target").mkdir()
            (vendor / "target" / "NOTICE").write_bytes(b"generated, not a candidate")
            (vendor / "escape").symlink_to(root, target_is_directory=True)
            commit = "ab" * 20
            (vendor / ".cargo_vcs_info.json").write_text(json.dumps({
                "git": {"sha1": commit, "dirty": False}, "path_in_vcs": "adapters/atspi-common"}))
            package = {"name": "accesskit_atspi_common", "source": None,
                       "manifest_path": str(vendor / "Cargo.toml"), "license_file": None,
                       "repository": "https://github.com/AccessKit/accesskit"}
            self.assertEqual(MODULE.local_source(package), "vendored-modified:" + str(vendor_relative))
            self.assertEqual(dict(MODULE.notice_candidates(package)), {
                "LICENSE-APACHE": MODULE.hashlib.sha256(b"upstream license").hexdigest(),
                "LICENSE.chromium": MODULE.hashlib.sha256(b"upstream derived license").hexdigest(),
                "NOTICE": MODULE.hashlib.sha256(b"local modification provenance").hexdigest(),
            })
            self.assertEqual(MODULE.nested_notice_candidates(package), ([{
                "path": "upstream/embedded/COPYING",
                "sha256": MODULE.hashlib.sha256(b"nested upstream notice").hexdigest(),
            }], False))
            with patch.object(MODULE, "MAX_NESTED_ENTRIES", 1):
                self.assertEqual(MODULE.nested_notice_candidates(package), ([], True))
            self.assertEqual(MODULE.source_provenance(package), {
                "repository": package["repository"], "packagedVcsCommit": commit,
                "packagedVcsPath": "adapters/atspi-common", "packagedVcsDirty": False})
            # A pristine publisher marker is deliberately preserved; it does
            # not remove the explicit locally modified source classification.
            self.assertTrue(MODULE.local_source(package).startswith("vendored-modified:"))
            with self.assertRaises(ValueError):
                MODULE.local_source(dict(package, name="different-package"))
            with self.assertRaises(ValueError):
                MODULE.local_source(dict(package, manifest_path=str(vendor.parent / "unknown" / "Cargo.toml")))
            alias = root / "crates" / "accesskit_atspi_common"
            alias.mkdir(parents=True)
            for check in (MODULE.local_source, MODULE.is_vendored_modified, MODULE.notice_candidates):
                with self.assertRaises(ValueError):
                    check(dict(package, manifest_path=str(alias / "Cargo.toml")))

    def test_inventory_distinguishes_first_party_and_vendored_modified_sources(self):
        with tempfile.TemporaryDirectory() as temp, patch.object(MODULE, "ROOT", Path(temp)):
            root = Path(temp)
            (root / "LICENSE").write_bytes(b"application license")
            relative_vendor = Path("apps/campaign-native/vendor/accesskit_atspi_common")
            vendor = root / relative_vendor
            vendor.mkdir(parents=True)
            (vendor / "LICENSE").write_bytes(b"vendored license")
            (vendor / "NOTICE").write_bytes(b"local modification")
            def package(pid, name, directory):
                directory.mkdir(parents=True, exist_ok=True)
                return {"id": pid, "name": name, "version": "1.0.0", "source": None,
                        "manifest_path": str(directory / "Cargo.toml"), "license": "Apache-2.0",
                        "license_file": None, "repository": None}
            cli = package("cli", "campaign-cli", root / "crates/campaign-cli")
            native = package("native", "campaign-native", root / "apps/campaign-native")
            local_vendor = package("vendor", "accesskit_atspi_common", vendor)
            def metadata(packages, workspace, nodes):
                return {"packages": packages, "workspace_members": [workspace], "resolve": {"nodes": nodes}}
            first = metadata([cli], "cli", [{"id": "cli", "deps": []}])
            second = metadata([native, local_vendor], "native", [
                {"id": "native", "deps": [dep("vendor", None)]}, {"id": "vendor", "deps": []}])
            with patch.object(MODULE, "metadata", side_effect=[first, second]):
                rows = {row["name"]: row for row in MODULE.inventory("x86_64-unknown-linux-gnu")["packages"]}
            for name, directory in (("campaign-cli", "crates/campaign-cli"), ("campaign-native", "apps/campaign-native")):
                self.assertEqual(rows[name]["source"], "workspace:" + directory)
                self.assertEqual(rows[name]["noticeCandidates"], [{
                    "path": "LICENSE", "sha256": MODULE.hashlib.sha256(b"application license").hexdigest()}])
                self.assertEqual(rows[name]["nestedNoticeCandidates"], [])
            row = rows["accesskit_atspi_common"]
            self.assertEqual(row["source"], "vendored-modified:" + str(relative_vendor))
            self.assertEqual(row["reachableFrom"], ["campaign-native"])
            self.assertEqual({notice["path"] for notice in row["noticeCandidates"]}, {"LICENSE", "NOTICE"})
            self.assertEqual(row["noticeCandidates"][0]["sha256"], MODULE.hashlib.sha256(b"vendored license").hexdigest())


if __name__ == "__main__":
    unittest.main()
