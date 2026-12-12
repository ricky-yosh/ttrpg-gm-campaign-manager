#!/usr/bin/env python3
"""Portable unit tests; an actual macOS run is a separate platform gate."""
import importlib.util
import json
from pathlib import Path
import plistlib
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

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
            "manifest_path": str(stage.ROOT / ("crates/campaign-cli/Cargo.toml"
                                              if binary.name == stage.HOST
                                              else "apps/campaign-native/Cargo.toml")),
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

    def metadata(self):
        return {
            "bundleMinimumOS": "15.0",
            "architecture": "arm64",
            "binaries": {
                binary.name: {"minimumOS": minimum, "sdk": "15.4", "architecture": "arm64",
                              "sha256": stage.digest(binary)}
                for binary, minimum in ((self.host, "14.0"), (self.native, "15.0"))
            },
        }

    def test_exact_release_binary_only(self):
        finished = {"reason": "build-finished", "success": True}
        path = self.log(self.artifact(self.host), finished)
        self.assertEqual(stage.release_artifact(path, stage.HOST), self.host.resolve())
        invalid = (
            (self.artifact(self.host), self.artifact(self.native), finished),
            (self.artifact(self.host, features=["development-fixture"]), finished),
            (self.artifact(self.host, fresh=True), finished),
            (self.artifact(self.host, manifest_path="/other/checkout/Cargo.toml"), finished),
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
        stage.stage_files(out, self.host, self.native, self.metadata())
        stage.verify_stage(out)
        private = out / stage.APP / "Contents" / "MacOS"
        self.assertEqual((private / stage.HOST).read_bytes(), self.host.read_bytes())
        self.assertEqual((private / stage.NATIVE).read_bytes(), self.native.read_bytes())
        self.assertEqual(plistlib.loads((private.parent / "Info.plist").read_bytes())
                         ["LSMinimumSystemVersion"], "15.0")
        manifest = json.loads((out / "manifest.json").read_text())
        self.assertEqual(manifest["format"], stage.FORMAT)
        self.assertIs(manifest["experimentalDocumentIngress"], False)
        plist = plistlib.loads((private.parent / "Info.plist").read_bytes())
        self.assertNotIn("CFBundleDocumentTypes", plist)
        self.assertNotIn("UTExportedTypeDeclarations", plist)
        self.assertEqual([entry["mode"] for entry in manifest["files"]],
                         ["0644", "0755", "0755", "0644", "0644"])
        (private / stage.HOST).chmod(0o700)
        with self.assertRaises(AssertionError):
            stage.verify_stage(out)
        (private / stage.HOST).chmod(0o755)
        stage.verify_stage(out)
        (private / "campaign-debug").write_bytes(b"unexpected")
        with self.assertRaises(ValueError):
            stage.verify_stage(out)
        (private / "campaign-debug").unlink()
        (private / stage.NATIVE).write_bytes(b"tampered")
        with self.assertRaises(AssertionError):
            stage.verify_stage(out)

    def test_symlink_and_extra_directory_rejected(self):
        out = self.root / "manager"
        stage.stage_files(out, self.host, self.native, self.metadata())
        extra = out / "extra"
        extra.mkdir()
        with self.assertRaises(ValueError):
            stage.verify_stage(out)
        extra.rmdir()
        extra.symlink_to(self.root, target_is_directory=True)
        with self.assertRaises(ValueError):
            stage.verify_stage(out)

    def test_experimental_document_ingress_is_explicit_and_exact(self):
        out = self.root / "experimental"
        stage.stage_files(out, self.host, self.native, self.metadata(),
                          experimental_document_ingress=True)
        stage.verify_stage(out)
        bundle = out / stage.APP / "Contents"
        plist = plistlib.loads((bundle / "Info.plist").read_bytes())
        manifest = json.loads((out / "manifest.json").read_text())
        self.assertIs(manifest["experimentalDocumentIngress"], True)
        self.assertEqual(plist["UTExportedTypeDeclarations"], [{
            "UTTypeIdentifier": "io.github.ricky-yosh.campaign-package",
            "UTTypeDescription": "Campaign GM Campaign Package",
            "UTTypeConformsTo": ["com.apple.package"],
            "UTTypeTagSpecification": {"public.filename-extension": ["campaign"]},
        }])
        self.assertEqual(plist["CFBundleDocumentTypes"], [{
            "CFBundleTypeName": "Campaign GM Campaign Package",
            "CFBundleTypeRole": "Editor",
            "LSHandlerRank": "Alternate",
            "LSItemContentTypes": ["io.github.ricky-yosh.campaign-package"],
            "LSTypeIsPackage": True,
        }])
        self.assertIn(stage.EXPERIMENTAL_INGRESS_WARNING, (out / "README.txt").read_text())
        # A wrong declaration must fail even if all internal payload digests
        # have been recalculated by the creator of a malformed archive.
        plist["CFBundleDocumentTypes"][0]["LSHandlerRank"] = "Owner"
        (bundle / "Info.plist").write_bytes(plistlib.dumps(plist))
        manifest["files"] = [stage.file_entry(out, name) for name in stage.PAYLOAD]
        (out / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
        (out / "SHA256SUMS").write_text("".join(
            f"{stage.digest(out / name)}  {name}\n" for name in (*stage.PAYLOAD, "manifest.json")))
        with self.assertRaises(AssertionError):
            stage.verify_stage(out)

    def test_verify_only_does_not_enable_experimental_ingress(self):
        out = self.root / "ordinary-stage"
        stage.stage_files(out, self.host, self.native, self.metadata())
        command = [sys.executable, stage.__file__, "--verify-stage", str(out)]
        self.assertEqual(subprocess.run(command, capture_output=True).returncode, 0)
        result = subprocess.run([*command, "--experimental-document-ingress"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)
        self.assertIn("--verify-stage must be used alone", result.stderr)
        stage.verify_stage(out)

    def test_macho_version_records_are_exact(self):
        output = """binary:
Load command 11
      cmd LC_BUILD_VERSION
  cmdsize 32
 platform MACOS
    minos 15.0
      sdk 15.4
   ntools 1
     tool LD
  version 1115.7.3
"""
        self.assertEqual(stage.macho_versions(output), {"minimumOS": "15.0", "sdk": "15.4"})
        self.assertEqual(stage.version_tuple("15.0"), stage.version_tuple("15.0.0"))
        invalid = (output.replace("MACOS", "IOS"), output.replace("15.4", "14.0"),
                   output.replace("15.0", "invalid"), output + output,
                   output.replace("LC_BUILD_VERSION", "LC_VERSION_MIN_MACOSX"))
        for value in invalid:
            with self.subTest(value=value), self.assertRaises(ValueError):
                stage.macho_versions(value)

    def test_inspection_checks_slice_and_expected_target(self):
        output = "cmd LC_BUILD_VERSION\nplatform MACOS\nminos 15.0\nsdk 15.4"
        with patch.object(stage, "capture", side_effect=["Mach-O 64-bit executable arm64", "arm64",
                                                        output, "binary:\n /usr/lib/libSystem.B.dylib"]), \
                patch.object(stage.subprocess, "run") as run:
            run.return_value.returncode = 0
            run.return_value.stdout = ""
            run.return_value.stderr = "Signature=adhoc"
            facts = stage.inspect_macho(self.host, "arm64", "15.0.0")
            self.assertEqual(facts["minimumOS"], "15.0")
            self.assertEqual(facts["architecture"], "arm64")
            self.assertEqual(facts["sha256"], stage.digest(self.host))
            self.assertEqual(facts["linkedLibraries"], ["/usr/lib/libSystem.B.dylib"])
        with patch.object(stage, "capture", side_effect=["Mach-O executable universal", "arm64 x86_64"]):
            with self.assertRaises(ValueError):
                stage.inspect_macho(self.host, "arm64", "15.0")
        with patch.object(stage, "capture", side_effect=["Mach-O executable arm64", "arm64", output]):
            with self.assertRaises(ValueError):
                stage.inspect_macho(self.host, "arm64", "14.0")

    def test_checkout_source_must_stay_clean_and_match(self):
        with patch.object(stage, "capture", side_effect=["", "a" * 40]):
            self.assertEqual(stage.checkout_revision("a" * 40), "a" * 40)
        with patch.object(stage, "capture", side_effect=["", "b" * 40]):
            with self.assertRaises(ValueError):
                stage.checkout_revision("a" * 40)
        with patch.object(stage, "capture", return_value=" M changed-file"):
            with self.assertRaises(ValueError):
                stage.checkout_revision(None)

    def test_destination_uses_resolved_parent_and_rejects_campaign_ancestors(self):
        ordinary = self.root / "ordinary"
        ordinary.mkdir()
        alias = self.root / "alias"
        alias.symlink_to(ordinary, target_is_directory=True)
        self.assertEqual(stage.unused_destination(alias / "stage"), ordinary.resolve() / "stage")
        renamed = self.root / "renamed-package"
        renamed.mkdir()
        (renamed / "campaign.sqlite").touch()
        nested = renamed / "nested"
        nested.mkdir()
        alias.unlink()
        alias.symlink_to(nested, target_is_directory=True)
        with self.assertRaises(ValueError):
            stage.unused_destination(alias / "stage")
        package = self.root / "name.CaMpAiGn"
        package.mkdir()
        alias.unlink()
        alias.symlink_to(package, target_is_directory=True)
        with self.assertRaises(ValueError):
            stage.unused_destination(alias / "stage")
        with self.assertRaises(ValueError):
            stage.unused_destination(self.root / "new.CAMPAIGN")
        dangling = self.root / "dangling"
        dangling.symlink_to(self.root / "missing")
        with self.assertRaises(FileExistsError):
            stage.unused_destination(dangling)
        with self.assertRaises(FileExistsError):
            stage.unused_destination(ordinary)


if __name__ == "__main__":
    unittest.main()
