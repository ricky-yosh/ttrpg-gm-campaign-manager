"""Mac emitter metadata comparison pending native verification."""

import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile
import unittest
import uuid


ROOT = Path(__file__).resolve().parents[2]


def build(work):
    (work / "workspace.blood").write_text('Workspace { members: ["pkg/*", "probe"] }\n')
    for name in ("contract", "diagnostics"):
        shutil.copytree(ROOT / "pkg" / name, work / "pkg" / name)
    probe = work / "probe"
    probe.mkdir()
    shutil.copyfile(Path(__file__).with_name("driver.blood"), probe / "driver.blood")
    (probe / "package.blood").write_text(
        'Package { name: "probe", ffi: Ffi {}, caps: [.Clock, .Env, .Random, .Stdio], deps: [Dep { name: "contract" }, '
        'Dep { name: "diagnostics", caps: [.Clock, .Env, .Random], allow_ffi: true }] }\n'
    )
    binary = work / "run"
    subprocess.run(
        [ROOT / "scripts/blood", "build", "probe.main", "-o", binary], cwd=work,
        env=dict(os.environ, BLOOD_JOBS="1", BLOOD_NO_VERDICT_CACHE="1"), check=True,
    )
    return binary


@unittest.skipUnless(platform.system() == "Darwin", "Use the native diagnostics suite on Linux.")
class Offline(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        work = tempfile.TemporaryDirectory()
        cls.addClassCleanup(work.cleanup)
        cls.binary = build(Path(work.name).resolve())

    def setUp(self):
        fixture = tempfile.TemporaryDirectory()
        self.addCleanup(fixture.cleanup)
        self.root = Path(fixture.name).resolve()
        self.state = self.root / "state"
        self.log = self.state / "diagnostics"
        self.env = {"HOME": str(self.root), "CGM_STATE_DIR": str(self.state), "CGM_DIAGNOSTICS": "1"}

    def invoke(self, *args, status=0, **kwargs):
        result = subprocess.run([self.binary, *args], env=self.env, cwd=self.root,
                                capture_output=True, timeout=10, **kwargs)
        self.assertEqual(result.stderr, b"")
        self.assertEqual(result.returncode, status, result.stdout)
        return result.stdout.decode()

    def listing(self):
        return json.loads(self.invoke("list"))

    def test_emitter(self):
        del self.env["CGM_STATE_DIR"]
        self.invoke("media")
        row, = self.listing()["incidents"]
        self.assertTrue((self.root / ".campaign-gm" / "diagnostics" / "0.json").is_file())
        self.assertEqual(set(row), {
            "version", "reference", "hour", "build", "os", "major", "arch",
            "operation", "phase", "kind", "outcome",
        })
        self.assertEqual(row["build"], 1)
        self.assertEqual(uuid.UUID(row["reference"]).version, 4)
        mac = platform.system() == "Darwin"
        version = platform.mac_ver()[0] if mac else platform.release()
        self.assertEqual(row["os"], "macOS" if mac else "Linux")
        self.assertEqual(row["major"], int(version.split(".")[0]))
        self.assertEqual(row["arch"], "arm64" if platform.machine() in {"aarch64", "arm64"} else "x86_64")

if __name__ == "__main__":
    unittest.main()
