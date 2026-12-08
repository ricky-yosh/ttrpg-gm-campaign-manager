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
            self.assertNotIn("--message-format=json-render-diagnostics", command)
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

    def collector(self, name="campaign"):
        target = self.root / "private-target"
        source = self.root / "secret-absolute-source"
        binary = target / "x86_64-unknown-linux-gnu" / "release" / name
        return stage.BuildEvidence(source, target, binary, self.root / "secret-cargo-home",
                                   self.root / "secret-rust-sysroot",
                                   {"registry+https://github.com/rust-lang/crates.io-index",
                                    "git+https://github.com/anomalyco/rune?rev="+"1"*40})

    @staticmethod
    def artifact(collector, *, name=None, package=None, features=None, executable=None):
        name = name or collector.expected_binary.name
        exe = executable or str(collector.expected_binary)
        package_dir = "crates/campaign-cli" if name == "campaign" else "apps/campaign-native"
        package = package or f"path+{collector.source.as_uri()}/{package_dir}#0.1.0"
        return {
            "reason": "compiler-artifact", "package_id": package,
            "target": {"name": name, "kind": ["bin"], "crate_types": ["bin"],
                       "src_path": "/private/NEVER_STORE_SOURCE_PATH.rs"},
            "profile": {"opt_level": "3", "test": False, "debug_assertions": False, "overflow_checks": False},
            "features": features or [], "filenames": [exe], "executable": exe, "fresh": False,
        }

    @staticmethod
    def feed(collector, *messages):
        raw = "".join(json.dumps(message)+"\n" for message in messages).encode()
        # Split across arbitrary read boundaries; no assumptions about pipe reads.
        for i in range(0, len(raw), 17):
            collector.feed(raw[i:i+17])

    def test_bounded_cargo_messages_and_sensitive_fields_are_not_retained(self):
        collector = self.collector()
        artifact = self.artifact(collector)
        build_script = {
            "reason": "build-script-executed",
            "package_id": "registry+https://github.com/rust-lang/crates.io-index#libwebp-sys@0.1.0",
            "linked_libs": ["static=webp", "static=/private/SECRET"],
            "linked_paths": [f"native={collector.target}/release/build/webp/out", "native=/private/SECRET"],
            "cfgs": ['feature="PRIVATE_CFG_VALUE"', "foo"],
            "env": [["PRIVATE_ENV_KEY", "PRIVATE_ENV_VALUE"]],
            "out_dir": "/private/PRIVATE_DIRECTORY",
        }
        self.feed(collector, build_script, {"reason": "compiler-message", "message": {"rendered": "PRIVATE_DIAGNOSTIC"}},
                  artifact, {"reason": "build-finished", "success": True})
        out = collector.result(self.source / "campaign", ["cargo", "build", str(collector.target)])
        self.assertEqual(out["sha256"], stage.digest(self.source / "campaign"))
        self.assertEqual(out["messages"], 4)
        self.assertEqual(len(out["artifacts"]), 2)
        script, exe = out["artifacts"]
        self.assertEqual(script["package"]["id"], build_script["package_id"])
        self.assertEqual(script["linkedLibs"], ["static=webp", "<redacted>"])
        self.assertEqual(script["linkedPaths"], ["native=target/release/build/webp/out", "native=<external-path>"])
        self.assertEqual(script["cfgNames"], ["feature", "foo"])
        self.assertEqual(exe["package"]["id"], "path+source/crates/campaign-cli#0.1.0")
        self.assertEqual(exe["executable"], "target/x86_64-unknown-linux-gnu/release/campaign")
        serialized = json.dumps(out)
        for forbidden in ("PRIVATE", "SECRET", str(self.root), "secret-absolute-source"):
            self.assertNotIn(forbidden, serialized)
        with self.assertRaises(ValueError):
            self.feed(collector, artifact)

    def test_incomplete_wrong_target_wrong_profile_and_malformed_stream_fail_closed(self):
        for change in (
            {"target": {"name": "campaign-debug", "kind": ["bin"], "crate_types": ["bin"]}},
            {"features": ["development-diagnostics"]},
            {"profile": {"opt_level": "0", "test": False, "debug_assertions": True, "overflow_checks": False}},
            {"package_id": 2},
            {"target": {"kind": ["bin"]}},
        ):
            with self.subTest(change=change):
                collector = self.collector()
                artifact = dict(self.artifact(collector), **change)
                with self.assertRaises(ValueError):
                    self.feed(collector, artifact)
        collector = self.collector()
        self.feed(collector, self.artifact(collector))
        with self.assertRaises(ValueError):
            collector.result(self.source / "campaign", ["cargo"])
        self.feed(collector, {"reason": "build-finished", "success": True})
        self.assertTrue(collector.result(self.source / "campaign", ["cargo"])["sha256"])
        for invalid in (b"not-json\n", b'{"reason":"unexpected"}\n', b'{"reason":"build-finished","success":false}\n', b'{"reason":"compiler-message","reason":"build-finished","success":true}\n'):
            with self.assertRaises(ValueError):
                self.collector().feed(invalid)
        with patch.object(stage, "MAX_BUILD_LINE", 20):
            with self.assertRaises(ValueError):
                self.collector().feed(b"x"*21)
        with patch.object(stage, "MAX_BUILD_ROWS", 1):
            with self.assertRaises(ValueError):
                self.feed(self.collector(), self.artifact(self.collector()), self.artifact(self.collector()))

    def test_owned_pipe_reader_bounds_and_drains_split_stream(self):
        # Only synthetic Python stdout; no Rust, binary execution or packages.
        proc = stage.subprocess.Popen([stage.sys.executable, "-c", "import sys; sys.stdout.write('a'*4000)"],
                                      stdout=stage.subprocess.PIPE, start_new_session=True)
        try:
            with self.assertRaisesRegex(ValueError, "bounded budget"):
                stage.bounded_pipe(proc, lambda _: None, maximum=100)
        finally:
            stage.stop_build(proc)
            proc.stdout.close()
        proc = stage.subprocess.Popen([stage.sys.executable, "-c", "import sys; sys.stdout.write('abc')"],
                                      stdout=stage.subprocess.PIPE, start_new_session=True)
        out = bytearray()
        checks = []
        try:
            stage.bounded_pipe(proc, out.extend, maximum=10, check=lambda: checks.append(True), timeout=5)
            self.assertEqual(bytes(out), b"abc")
            self.assertEqual(proc.returncode, 0)
            self.assertTrue(checks)
        finally:
            stage.stop_build(proc)
            proc.stdout.close()

    def test_pipe_does_not_wait_forever_for_inherited_stdout_after_leader_exit(self):
        proc = stage.subprocess.Popen(
            [stage.sys.executable, "-c", "import subprocess,sys; subprocess.Popen([sys.executable,'-c','import time;time.sleep(60)'])"],
            stdout=stage.subprocess.PIPE, start_new_session=True)
        try:
            with patch.object(stage, "PIPE_EXIT_GRACE_SECONDS", 0.05):
                with self.assertRaisesRegex(TimeoutError, "remained open"):
                    stage.bounded_pipe(proc, lambda _: None, maximum=100, timeout=5)
            self.assertIsNotNone(proc.returncode)
        finally:
            stage.stop_evidence_process(proc)
            proc.stdout.close()

    def test_package_and_elf_path_redaction(self):
        collector = self.collector()
        git = "git+https://github.com/anomalyco/rune?rev="+"1"*40+"#rune@0.1.0"
        self.assertEqual(collector.package(git), {"id": git})
        secret = collector.package("git+https://secret-user:secret-password@github.com/repo?token=PRIVATE#crate@1.0")
        self.assertEqual(secret, {"id": "<redacted-source>#crate@1.0", "sourceRedacted": True})
        self.assertEqual(collector.package("git+https://github.com/PRIVATE/SECRET?rev="+"1"*40+"#crate@1.0"),
                         {"id": "<redacted-source>#crate@1.0", "sourceRedacted": True})
        sample = (
            " ELF Header:\n Class: ELF64\n Program Headers:\n"
            " [Requesting program interpreter: /lib64/ld-linux-x86-64.so.2]\n"
            " Dynamic section at offset 0x100 contains 4 entries:\n"
            " (NEEDED) Shared library: [libc.so.6]\n"
            " (RUNPATH) Library runpath: [/private/SECRET WITH SPACE:$ORIGIN:/usr/lib/example]\n"
            " (NEEDED) Shared library: [/private/PRIVATE.so]\n"
            " (SONAME) Library soname: [/private/SECRET WITH SPACE]\n"
            " (AUDIT) Audit library: [https://private.example/SECRET]\n"
            " Version needs section '.gnu.version_r' contains 1 entries:\n"
            " 000000: Version: 1 File: libc.so.6 Cnt: 1\n"
            " 0x0001: Name: GLIBC_2.34 Flags: none Version: 2\n"
            " Displaying notes found in: .note.unknown\n"
            " Unknown note: PRIVATE SECRET 0123456789abcdef\n"
            " Description data: 68 65 6c 6c 6f PRIVATE\n"
            " Name: PRIVATE\n Build ID: 1111111111111111111111111111111111111111\n"
            " Displaying notes found in: .note.gnu.build-id\n"
            " GNU 0x00000014 NT_GNU_BUILD_ID (unique build ID bitstring) Build ID: 2222222222222222222222222222222222222222\n"
        )
        out = stage.sanitize_elf_output(sample, collector)
        self.assertIn("system:/lib64/ld-linux-x86-64.so.2", out)
        self.assertIn("[libc.so.6]", out)
        self.assertIn("<external-path>:$ORIGIN:system:/usr/lib/example", out)
        self.assertIn("GLIBC_2.34", out)
        self.assertIn("Version file: libc.so.6 count=1", out)
        self.assertIn("Build ID: "+"2"*40, out)
        self.assertNotIn("1"*40, out)
        self.assertNotIn("PRIVATE", out)
        self.assertNotIn("SECRET", out)
        with self.assertRaises(ValueError):
            stage.sanitize_elf_output("bad\x00", collector)

    def test_opt_in_evidence_is_separate_and_hash_bound_without_extra_build(self):
        commands = []
        def fake_build(command, cwd, work, out, *, evidence=None, evidence_parent=None):
            commands.append(command.copy())
            self.assertIsNotNone(evidence)
            self.assertEqual(evidence_parent, self.root)
            self.assertIn("--message-format=json-render-diagnostics", command)
            exe = evidence.expected_binary
            exe.parent.mkdir(parents=True)
            stage.copy_binary(self.source / exe.name, exe)
            self.feed(evidence, self.artifact(evidence), {"reason": "build-finished", "success": True})
        def fake_elf(readelf, binary, collector):
            return {"binary": binary.name, "sha256": stage.digest(binary), "sanitizedOutput": "synthetic ELF evidence"}
        with patch.object(stage, "build", fake_build), patch.object(stage, "elf_evidence", fake_elf):
            output = stage.build_distribution(self.root / "output", "HEAD", self.root, 1, True,
                                              self.root / "evidence")
        self.assertEqual(len(commands), 2)
        self.assertEqual({p.name for p in output.iterdir()}, set(stage.FILES))
        directory = self.root / "evidence"
        index = json.loads((directory / "evidence.json").read_text())
        self.assertEqual(index["format"], stage.EVIDENCE_FORMAT)
        self.assertEqual(index["stageManifestSha256"], stage.digest(output / "manifest.json"))
        self.assertEqual(index["stageChecksumsSha256"], stage.digest(output / "SHA256SUMS"))
        self.assertEqual(set(p.name for p in directory.iterdir()),
                         {"campaign-build.json", "campaign-elf.json", "campaign-native-build.json",
                          "campaign-native-elf.json", "evidence.json", "SHA256SUMS"})
        for file in index["files"]:
            self.assertEqual(file["sha256"], stage.digest(directory / file["name"]))
            self.assertEqual((directory / file["name"]).stat().st_mode & 0o777, 0o600)
        for name in ("campaign", "campaign-native"):
            for suffix in ("build", "elf"):
                row = json.loads((directory / f"{name}-{suffix}.json").read_text())
                self.assertEqual(row["sha256"], stage.digest(output / name))
            self.assertEqual(index["executables"][name], stage.digest(output / name))
        for line in (directory / "SHA256SUMS").read_text().splitlines():
            checksum, name = line.split("  ", 1)
            self.assertEqual(checksum, stage.digest(directory / name))
        self.assertEqual({p.name for p in self.root.iterdir()}, {"output", "evidence", "build-output", "LICENSE"})

    def test_opt_in_second_publication_race_preserves_candidate_evidence_and_competitor(self):
        output = self.root / "output"
        evidence_dest = self.root / "evidence"
        def fake_build(command, cwd, work, out, *, evidence=None, evidence_parent=None):
            exe = evidence.expected_binary
            exe.parent.mkdir(parents=True)
            stage.copy_binary(self.source / exe.name, exe)
            self.feed(evidence, self.artifact(evidence), {"reason": "build-finished", "success": True})
        def fake_elf(readelf, binary, collector):
            return {"binary": binary.name, "sha256": stage.digest(binary), "sanitizedOutput": "synthetic"}
        rename = stage.publish_no_replace
        def race(private, destination):
            if destination == output:
                destination.mkdir()
                (destination / "competitor").write_text("untouched")
            rename(private, destination)
        with patch.object(stage, "build", fake_build), patch.object(stage, "elf_evidence", fake_elf), \
             patch.object(stage, "publish_no_replace", race):
            with self.assertRaises(FileExistsError):
                stage.build_distribution(output, "HEAD", self.root, 1, True, evidence_dest)
        self.assertEqual((output / "competitor").read_text(), "untouched")
        self.assertEqual(set(p.name for p in output.iterdir()), {"competitor"})
        candidate = json.loads((evidence_dest / "evidence.json").read_text())
        self.assertEqual(candidate["releaseStatus"], "local-review-only")
        self.assertEqual(candidate["executables"]["campaign"], stage.digest(self.source / "campaign"))
        self.assertEqual({p.name for p in self.root.iterdir()}, {"output", "evidence", "build-output", "LICENSE"})

    def test_opt_in_evidence_validation_and_failed_capture_do_not_publish(self):
        output = self.root / "output"
        with self.assertRaises(ValueError):
            stage.build_distribution(output, "HEAD", self.root, 1, True, output)
        existing = self.root / "existing"
        existing.mkdir()
        with self.assertRaises(FileExistsError):
            stage.build_distribution(output, "HEAD", self.root, 1, True, existing)
        with patch.object(stage, "build", side_effect=ValueError("synthetic evidence failure")):
            with self.assertRaisesRegex(ValueError, "synthetic evidence failure"):
                stage.build_distribution(output, "HEAD", self.root, 1, True, self.root / "evidence")
        self.assertFalse(output.exists())
        self.assertFalse((self.root / "evidence").exists())
        self.assertEqual({p.name for p in self.root.iterdir()}, {"build-output", "LICENSE", "existing"})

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
