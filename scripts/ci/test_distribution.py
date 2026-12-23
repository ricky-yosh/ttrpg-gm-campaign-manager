"""Offline workflow and archive regressions. Never execute fixture binaries."""
import io
import json
from pathlib import Path
import stat
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import distribution as dist
from plan import plan


COMMIT = "abc12345" * 5


class Policy(unittest.TestCase):
    def test_bundle_build_numbers(self):
        self.assertEqual(dist.bundle_version(10_000), "1.0.0")
        self.assertEqual(dist.bundle_version(40_010_201), "4001.2.1")
        self.assertEqual(dist.bundle_version(99_999_999), "9999.99.99")
        for number in (1, 100_000_000, 12_345.0, "12345"):
            with self.subTest(number=number), self.assertRaises(ValueError):
                dist.bundle_version(number)

    def test_profiles(self):
        focused = plan("pull_request", "refs/pull/1/merge", "full", "linux", "notarized", "1.0.0")
        self.assertEqual(focused, dict(runners=["ubuntu-24.04", "macos-26"], package=False,
                                       full=False, signing="ad-hoc", release=False, prerelease=False))
        main = plan("push", "refs/heads/main", "", "", "notarized", "1.0.0")
        self.assertTrue(main["full"] and main["package"])
        self.assertFalse(main["release"])
        for platform, runner in [("macos", "macos-26"), ("linux", "ubuntu-24.04"), ("macos-15", "macos-15")]:
            package = plan("workflow_dispatch", "refs/tags/v1.0.0", "package", platform, "notarized", "1.0.0")
            self.assertEqual(package["runners"], [runner])
            self.assertTrue(package["package"])
            self.assertFalse(package["release"] or package["full"])
            self.assertEqual(package["signing"], "ad-hoc")
        with self.assertRaisesRegex(ValueError, "Unknown platform"):
            plan("workflow_dispatch", "refs/heads/main", "full", "self-hosted", "", "1.0.0")

    def test_mac_deployment_target(self):
        dist.check_deployment_target("  platform MACOS\n   minos 15.0\n  sdk 26.5\n")
        for value in ("MACOS\n minos 15.1", "MACOS\n minos 26.0", "IOS\n minos 15.0", "MACOS"):
            with self.subTest(value=value), self.assertRaises(ValueError):
                dist.check_deployment_target(f" platform {value}\n")

    def test_release_tag(self):
        for v in ["1.2.3", "0.2.0-beta.1"]:
            release = plan("push", "refs/tags/v" + v, "", "", "notarized", v)
            self.assertTrue(release["release"] and release["full"] and release["package"])
            self.assertEqual(release["prerelease"], "-" in v)
            self.assertEqual(release["signing"], "notarized")
        with self.assertRaises(ValueError):
            plan("push", "refs/tags/v1.0.1", "", "", "notarized", "1.0.0")
        with self.assertRaises(ValueError):
            plan("push", "refs/tags/v1.0.0", "", "", "unknown", "1.0.0")

    def test_version(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(dist, "ROOT", Path(tmp)):
            for value in ["1.2", "v1.0.0", "1.02.3", "1.0.0-test.01", "0.1.0-", "../1.0.0"]:
                (Path(tmp) / "VERSION").write_text(value)
                with self.subTest(value=value), self.assertRaises(ValueError):
                    dist.version()
            (Path(tmp) / "VERSION").write_text("1.3.0-rc.1\n")
            self.assertEqual(dist.version(), "1.3.0-rc.1")


class Distribution(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.release = self.root / "release"
        self.release.mkdir()
        for item in [*dist.CLI, "campaign-debug"]:
            binary = self.release / item
            binary.write_bytes(b"synthetic " + item.encode())
            binary.chmod(0o755)
        info = dict(build=12_301, revision=COMMIT, compiler="probe",
                    files={key: dist.digest(self.release / key) for key in dist.CLI})
        dist.save(self.release / "manifest.json", info)
        self.download = self.root / "incoming"
        self.archive, self.checksum, self.manifest = dist.files(self.download, dist.LINUX, COMMIT)

    def pack(self):
        dist.package(self.root, self.download, dist.LINUX, COMMIT, "unsigned")

    def read(self, status="unverified"):
        return dist.read_package(self.download, dist.LINUX, COMMIT, "unsigned", status)

    def test_pack_only_release_executables_and_preserve_permissions(self):
        self.pack()
        self.read()
        with tarfile.open(self.archive) as tar:
            self.assertEqual(set(tar.getnames()), dist.payload(dist.LINUX, "unsigned"))
            for binary in dist.CLI:
                self.assertEqual(tar.getmember(f"{dist.HEADLESS}/{binary}").mode, 0o755)
        self.assertNotIn("campaign-debug", self.manifest.read_text())
        with self.assertRaises(ValueError):
            self.read("verified")

    def test_tamper_and_stale_manifest(self):
        self.pack()
        original = self.archive.read_bytes()
        self.archive.write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "checksum"):
            self.read()
        self.archive.write_bytes(original)
        data = json.loads(self.manifest.read_bytes())
        dist.save(self.manifest, dict(data, commit="f" * 40))
        with self.assertRaisesRegex(ValueError, "manifest"):
            self.read()

    def test_refuse_changed_binary_before_upload(self):
        (self.release / "campaign-owner").write_bytes(b"modified")
        with self.assertRaisesRegex(ValueError, "changed"):
            self.pack()

    def test_reject_foreign_files_and_links_before_extract(self):
        self.archive.parent.mkdir()
        for i, name in enumerate(("../escaped", f"{dist.HEADLESS}/campaign-debug", f"{dist.HEADLESS}/campaign")):
            with tarfile.open(self.archive, "w:gz") as archive:
                item = tarfile.TarInfo(name)
                if i == 2:
                    item.type, item.linkname = tarfile.SYMTYPE, "/tmp"
                archive.addfile(item, io.BytesIO(b""))
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, "unsafe"):
                dist.extract(self.archive, self.root / str(i), dist.LINUX, "unsigned")
        self.assertFalse((self.root / "escaped").exists())

    def test_reject_zip_link_before_ditto(self):
        archive = self.root / "app.zip"
        with zipfile.ZipFile(archive, "w") as z:
            item = zipfile.ZipInfo("Campaign GM.app/Contents/MacOS/campaign")
            item.external_attr = (stat.S_IFLNK | 0o777) << 16
            z.writestr(item, b"/bin/echo")
        with self.assertRaisesRegex(ValueError, "unsafe"):
            dist.extract(archive, self.root / "zip", dist.MAC, "ad-hoc")

    def test_reject_unsafe_permissions_before_extraction(self):
        self.archive.parent.mkdir()
        for mode in (0o644, 0o4755, 0o777):
            with tarfile.open(self.archive, "w:gz") as archive:
                item = tarfile.TarInfo(f"{dist.HEADLESS}/campaign")
                item.mode = mode
                archive.addfile(item, io.BytesIO(b""))
            with self.subTest(mode=mode), self.assertRaisesRegex(ValueError, "permissions"):
                dist.extract(self.archive, self.root / str(mode), dist.LINUX, "unsigned")

    def test_reject_debug_in_an_otherwise_matching_binary(self):
        (self.release / "campaign").write_bytes(b"synthetic debug.arm")
        info = json.loads((self.release / "manifest.json").read_text())
        info["files"]["campaign"] = dist.digest(self.release / "campaign")
        dist.save(self.release / "manifest.json", info)
        self.pack()
        _, _, data = self.read()
        binaries = dist.extract(self.archive, self.root / "installed", dist.LINUX, "unsigned")
        with self.assertRaisesRegex(ValueError, "Test-only"):
            dist.check_binaries(binaries, dist.LINUX, data)

    def test_only_publish_matching_full_run_downloads(self):
        assets = self.root / "assets"
        tag = "v" + dist.version()
        for target in [dist.MAC, dist.LINUX]:
            mac = target == dist.MAC
            folder = assets / ("verified-" + dist.name(target, COMMIT))
            folder.mkdir(parents=True)
            archive, checksum, manifest = dist.files(folder, target, COMMIT)
            archive.write_bytes(target.encode())
            digest = dist.digest(archive)
            checksum.write_text(f"{digest}  {archive.name}\n")
            results = dict(status="verified", run="42", suite="full", ownerCli="passed",
                           launcherArguments="passed" if mac else "not-applicable",
                           appKitStartup="unverified-no-metal" if mac else "not-applicable")
            data = dict(archive=archive.name, sha256=digest, version=dist.version(), commit=COMMIT, build=12_301,
                        target=target, signing="ad-hoc" if mac else "unsigned", verification=results)
            dist.save(manifest, data)
        dist.check_release(assets, tag, COMMIT, "ad-hoc", "42")
        dist.save(manifest, dict(data, build=12_302))
        with self.assertRaisesRegex(ValueError, "one CI build"):
            dist.check_release(assets, tag, COMMIT, "ad-hoc", "42")
        dist.save(manifest, data)
        for wrong_tag, mode, run in [(tag + "-rc", "ad-hoc", "42"), (tag, "notarized", "42"),
                                    (tag, "ad-hoc", "43")]:
            with self.subTest(tag=wrong_tag, mode=mode, run=run), self.assertRaises(ValueError):
                dist.check_release(assets, wrong_tag, COMMIT, mode, run)
        for key, value in [("suite", "focused"), ("status", "unverified"), ("ownerCli", "failed"),
                           ("appKitStartup", "passed")]:
            dist.save(manifest, dict(data, verification=dict(results, **{key: value})))
            with self.subTest(key=key), self.assertRaises(ValueError):
                dist.check_release(assets, tag, COMMIT, "ad-hoc", "42")
        dist.save(manifest, data)
        archive.write_bytes(b"unexpected change after verification")
        with self.assertRaisesRegex(ValueError, "checksum"):
            dist.check_release(assets, tag, COMMIT, "ad-hoc", "42")


if __name__ == "__main__":
    unittest.main()
