"""Mac signed-bundle comparison retained until both drivers agree."""
import hashlib
import json
import os
import plistlib
import subprocess
import sys
import unittest

from lab.host import ROOT


@unittest.skipUnless(sys.platform == "darwin", "Use the native debug suite on Linux.")
class Debug(unittest.TestCase):
    def test_j2_s6_release_artifacts(self):
        release = ROOT / "build/release"
        manifest = json.loads((release / "manifest.json").read_text())
        build = manifest["build"]
        self.assertIs(type(build), int)
        self.assertTrue(10_000 <= build < 100_000_000)
        if "CGM_BUILD_NUMBER" in os.environ:
            self.assertEqual(str(build), os.environ["CGM_BUILD_NUMBER"])
        self.assertTrue(manifest["revision"])
        self.assertTrue(manifest["compiler"])
        names = set(manifest["files"])
        self.assertEqual({p.name for p in release.iterdir()}, names | {"manifest.json"})
        expected = {"campaign", "campaign-owner"}
        if sys.platform == "darwin":
            expected.update({"campaign-gm", "campaign-player", "campaign-launcher", "campaign-puzzle"})
            contents = ROOT / "build/Campaign GM.app/Contents"
            executables = contents / "MacOS"
            subprocess.run(["/usr/bin/codesign", "--verify", "--deep", "--strict", contents.parent], check=True)
            signature = subprocess.check_output(["/usr/bin/codesign", "-dv", contents.parent], stderr=subprocess.STDOUT)
            self.assertIn(b"Signature=adhoc", signature.splitlines())
            self.assertEqual({p.name for p in contents.iterdir()}, {"MacOS", "Resources", "Info.plist", "_CodeSignature"})
            self.assertEqual({p.name for p in (contents / "_CodeSignature").iterdir()}, {"CodeResources"})
            self.assertEqual({p.name for p in (contents / "Resources").iterdir()}, {"manifest.json", "LICENSE"})
            self.assertEqual({p.name for p in executables.iterdir()}, expected)
            self.assertEqual(json.loads((contents / "Resources/manifest.json").read_bytes()),
                             {key: manifest[key] for key in ("build", "compiler", "revision")})
            info = plistlib.loads((contents / "Info.plist").read_bytes())
            major, minor, patch = map(int, info["CFBundleVersion"].split("."))
            self.assertTrue(1 <= major <= 9999 and 0 <= minor <= 99 and 0 <= patch <= 99)
            self.assertEqual(major * 10000 + minor * 100 + patch, build)
            self.assertEqual(info["CFBundleExecutable"], "campaign-launcher")
            self.assertEqual(info["CFBundlePackageType"], "APPL")
            kind, = info["UTExportedTypeDeclarations"]
            self.assertIn("com.apple.package", kind["UTTypeConformsTo"])
            self.assertEqual(kind["UTTypeTagSpecification"]["public.filename-extension"], ["campaign"])
            doc, = info["CFBundleDocumentTypes"]
            self.assertEqual(doc["LSItemContentTypes"], [kind["UTTypeIdentifier"]])
            self.assertEqual(doc["CFBundleTypeRole"], "Editor")
            self.assertTrue(doc["LSTypeIsPackage"])
        self.assertEqual(names, expected)
        inspect = ["otool", "-L"] if sys.platform == "darwin" else ["readelf", "-d"]
        checks = [(release / name, digest) for name, digest in manifest["files"].items()]
        if sys.platform == "darwin":
            for name, digest in manifest["files"].items():
                bundled = executables / name
                self.assertFalse(bundled.is_symlink())
                if name == "campaign-launcher":
                    checks.append((bundled, manifest["appLauncherSha256"]))
                else:
                    self.assertEqual(hashlib.sha256(bundled.read_bytes()).hexdigest(), digest)
        for path, pinned in checks:
            self.assertFalse(path.is_symlink())
            data = path.read_bytes()
            self.assertEqual(hashlib.sha256(data).hexdigest(), pinned)
            linked = subprocess.check_output([*inspect, path])
            symbols = subprocess.check_output(["nm", "-g", path])
            for marker in (
                b"campaign-debug", b"campaign-lab-owner", b"labowner", b"labtool", b"--receiver",
                b"debug.arm", b"debug.binding", b"debug.status", b"save.before_commit", b"large-v1",
                b"clue-v1", b"presenter-v1", b"host-v1", b"pkg/verify/", b"verify.ShrinkCursor",
                b"verification.advance", b"campaign-tear", b"test-inspector",
            ):
                if any(marker in part for part in (data, linked, symbols)):
                    self.fail(f"test-only marker {marker!r} in {path.name}")
