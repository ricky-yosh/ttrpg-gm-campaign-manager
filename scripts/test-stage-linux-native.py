#!/usr/bin/env python3
"""Pure staging and publication checks. No real build and no user packages."""
import importlib.util
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("stage_linux_native", Path(__file__).with_name("stage-linux-native.py"))
stage = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stage)


class StageTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory(prefix="stage-test-")
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        self.source = self.root / "build-output"
        self.source.mkdir()
        for name in ("campaign", "campaign-native", "campaign-debug", "secret.campaign"):
            path = self.source / name
            path.write_bytes(b"\x7fELFsynthetic " + name.encode())
            path.chmod(0o700)
        self.license = self.root / "LICENSE"
        self.license.write_text("Synthetic license fixture only\n")

    def prepare(self, output=None):
        output = output or self.root / "private"
        output.mkdir()
        for name in ("campaign", "campaign-native"):
            stage.copy_binary(self.source / name, output / name)
        stage.finalize_stage(output, self.license, {
            "profile": "debug-smoke", "buildSource": "synthetic-test", "sourceRevision": None
        })
        return output

    def test_allowlist_and_hashes(self):
        private = self.prepare()
        destination = stage.unused_destination(self.root / "distribution")
        stage.publish_no_replace(private, destination)
        self.assertEqual({entry.name for entry in destination.iterdir()}, set(stage.FILES))
        self.assertEqual((destination / "LICENSE").read_bytes(), self.license.read_bytes())
        manifest = json.loads((destination / "manifest.json").read_text())
        self.assertEqual(manifest["releaseStatus"], "local-staging-only")
        self.assertEqual(manifest["build"]["profile"], "debug-smoke")
        self.assertEqual([file["name"] for file in manifest["files"]], list(stage.PAYLOAD))
        for file in manifest["files"]:
            path = destination / file["name"]
            self.assertEqual(file["sha256"], stage.digest(path))
            self.assertEqual(file["bytes"], path.stat().st_size)
            self.assertEqual(file["mode"], f"{path.stat().st_mode & 0o777:04o}")
        for line in (destination / "SHA256SUMS").read_text().splitlines():
            checksum, name = line.split("  ")
            self.assertEqual(checksum, stage.digest(destination / name))
        self.assertFalse(private.exists())
        self.assertNotIn("campaign-debug", os.listdir(destination))

    def test_destination_rejects_existing_and_package_ancestors(self):
        existing = self.root / "existing"
        existing.mkdir()
        marker = existing / "untouched"
        marker.write_text("keep")
        with self.assertRaises(FileExistsError):
            stage.unused_destination(existing)
        self.assertEqual(marker.read_text(), "keep")
        broken = self.root / "broken"
        broken.symlink_to(self.root / "missing")
        with self.assertRaises(FileExistsError):
            stage.unused_destination(broken)
        package = self.root / "existing.campaign"
        package.mkdir()
        with self.assertRaises(ValueError):
            stage.unused_destination(package / "output")
        with self.assertRaises(ValueError):
            stage.unused_destination(self.root / "new.campaign")
        with self.assertRaises(FileNotFoundError):
            stage.unused_destination(self.root / "missing-parent" / "output")

    def test_atomic_competitor_not_replaced_including_empty_folder(self):
        private = self.prepare()
        destination = stage.unused_destination(self.root / "distribution")
        destination.mkdir()  # competing empty directory after preflight
        with self.assertRaises(FileExistsError):
            stage.publish_no_replace(private, destination)
        self.assertEqual(list(destination.iterdir()), [])
        self.assertEqual(set(child.name for child in private.iterdir()), set(stage.FILES))

    def test_bad_inputs_are_not_accepted_as_binaries_or_payload(self):
        nonelf = self.source / "bad"
        nonelf.write_bytes(b"not binary")
        nonelf.chmod(0o755)
        with self.assertRaises(ValueError):
            stage.verify_binary(nonelf)
        nonexec = self.source / "nonexec"
        nonexec.write_bytes(b"\x7fELF")
        nonexec.chmod(0o600)
        with self.assertRaises(ValueError):
            stage.verify_binary(nonexec)
        link = self.source / "symlink"
        link.symlink_to(self.source / "campaign")
        with self.assertRaises(ValueError):
            stage.verify_binary(link)
        private = self.root / "private"
        private.mkdir()
        for name in ("campaign", "campaign-native", "campaign-debug"):
            stage.copy_binary(self.source / name, private / name)
        with self.assertRaises(ValueError):
            stage.finalize_stage(private, self.license, {"profile": "release"})
        self.assertFalse((private / "manifest.json").exists())

    def test_release_command_and_immutable_git_snapshot(self):
        commands = []
        revision = stage.source_revision("HEAD")
        def fake_build(command, cwd, work, out):
            commands.append(command.copy())
            self.assertEqual((cwd / "Cargo.toml").read_bytes(),
                             stage.subprocess.check_output(["git", "show", f"{revision}:Cargo.toml"], cwd=stage.ROOT))
            self.assertIn("--locked", command)
            self.assertIn("--release", command)
            self.assertIn("--no-default-features", command)
            self.assertIn("--offline", command)
            self.assertNotIn("--all-features", command)
            self.assertNotIn("--features", command)
            target = Path(command[command.index("--target-dir")+1])
            triple = command[command.index("--target")+1]
            name = command[command.index("--bin")+1]
            dest = target / triple / "release"
            dest.mkdir(parents=True)
            stage.copy_binary(self.source / name, dest / name)
            stage.copy_binary(self.source / "campaign-debug", dest / "campaign-debug")
        with patch.object(stage, "build", fake_build):
            dest = stage.build_distribution(self.root / "output", revision, self.root, 1, True)
        self.assertEqual([cmd[-1] for cmd in commands], ["campaign", "campaign-native"])
        manifest = json.loads((dest / "manifest.json").read_text())
        self.assertEqual(manifest["build"]["sourceRevision"], revision)
        self.assertEqual(manifest["build"]["buildSource"], "git-archive")
        self.assertEqual(manifest["build"]["profile"], "release")
        self.assertEqual(manifest["build"]["features"], [])
        root_manifest=stage.tomllib.loads(stage.subprocess.check_output(["git","show",f"{revision}:Cargo.toml"],cwd=stage.ROOT,text=True))
        declared_workspace_license=root_manifest["workspace"]["package"].get("license")
        self.assertEqual(manifest["build"]["packageLicenseMetadata"]["campaign"],declared_workspace_license)
        for key, path in (("headless","Cargo.lock"), ("native","apps/campaign-native/Cargo.lock")):
            raw = stage.subprocess.check_output(["git", "show", f"{revision}:{path}"], cwd=stage.ROOT)
            self.assertEqual(manifest["build"]["lockfileSha256"][key], stage.hashlib.sha256(raw).hexdigest())
        self.assertEqual(set(entry.name for entry in dest.iterdir()), set(stage.FILES))
        self.assertEqual({p.name for p in self.root.iterdir()}, {"output", "build-output", "LICENSE"})

    def test_compiler_and_profile_overrides_are_not_inherited(self):
        overrides = {
            "RUSTC": "/invalid/compiler",
            "RUSTDOC": "/invalid/rustdoc",
            "RUSTC_WRAPPER": "/invalid/wrapper",
            "CARGO_BUILD_RUSTC": "/invalid/other",
            "CARGO_BUILD_RUSTFLAGS": "-C opt-level=0",
            "CARGO_PROFILE_RELEASE_DEBUG": "1",
            "CARGO_TARGET_DIR": "/invalid/target",
            "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS": "-C opt-level=0",
        }
        with patch.dict(os.environ, overrides):
            env = stage.conservative_build_environment()
        self.assertEqual(env["RUSTC"], os.path.abspath(stage.shutil.which("rustc")))
        for key in overrides.keys() - {"RUSTC"}:
            self.assertNotIn(key, env)

    def test_failed_build_cleans_only_private_directories(self):
        with patch.object(stage, "build", side_effect=RuntimeError("synthetic build failure")):
            with self.assertRaisesRegex(RuntimeError, "synthetic build failure"):
                stage.build_distribution(self.root / "output", "HEAD", self.root, 1, True)
        self.assertFalse((self.root / "output").exists())
        self.assertEqual({p.name for p in self.root.iterdir()}, {"build-output", "LICENSE"})


if __name__ == "__main__":
    unittest.main()
