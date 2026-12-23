"""Native diagnostics API probes on private synthetic state. No distribution CLI required."""

import fcntl
import json
import os
from pathlib import Path
import platform
import resource
import shutil
import signal
import stat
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

    def test_opt_in(self):
        del self.env["CGM_DIAGNOSTICS"]
        self.invoke("media")
        self.invoke("prune")
        self.assertEqual(self.listing()["incidents"], [])
        self.assertFalse(self.state.exists())
        self.env["CGM_DIAGNOSTICS"] = "true"
        self.invoke("media")
        self.assertFalse(self.state.exists())

    def test_private_recording_preference(self):
        del self.env["CGM_DIAGNOSTICS"]
        self.assertEqual(self.invoke("recording"), "false false")
        self.assertFalse(self.state.exists())
        self.invoke("enable")
        self.assertEqual(self.invoke("recording"), "true false")
        marker = self.state / "diagnostics-enabled"
        self.assertEqual(stat.S_IMODE(marker.stat().st_mode), 0o600)
        self.assertEqual(marker.read_bytes(), b"")
        self.invoke("media")
        self.assertEqual(len(self.listing()["incidents"]), 1)
        self.env["CGM_DIAGNOSTICS"] = "0"
        self.assertEqual(self.invoke("recording"), "false true")
        self.assertEqual(self.invoke("enable", status=1), "diagnostics.unavailable")
        self.invoke("media")
        del self.env["CGM_DIAGNOSTICS"]
        self.invoke("disable")
        self.assertFalse(marker.exists())
        self.invoke("media")
        self.assertEqual(len(self.listing()["incidents"]), 1)
        marker.symlink_to(self.log / "0.json")
        self.invoke("media")
        self.assertEqual(self.invoke("recording", status=1), "diagnostics.unavailable")
        self.assertEqual(len(self.listing()["incidents"]), 1)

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

    def test_unsafe_state(self):
        self.state.mkdir(mode=0o755)
        self.state.chmod(0o755)
        self.invoke("media")
        self.assertFalse(self.log.exists())
        self.assertEqual(self.invoke("list", status=1), "diagnostics.unavailable")
        self.state.chmod(0o700)
        target = self.root / "target"
        target.mkdir(mode=0o700)
        self.log.symlink_to(target)
        self.invoke("media")
        self.assertEqual(list(target.iterdir()), [])
        self.assertEqual(self.invoke("list", status=1), "diagnostics.unavailable")

    def test_rotation(self):
        self.invoke("media")
        listing = self.listing()
        self.assertEqual(len(listing["incidents"]), 1, listing)
        incident, = listing["incidents"]
        reference = incident["reference"]
        text = self.invoke("export", reference)
        self.assertEqual(text, self.invoke("rotate", reference))
        self.assertEqual(len(self.listing()["incidents"]), 32)
        self.assertEqual(self.invoke("export", reference, status=1), "diagnostics.unavailable")
        ring = self.listing()["incidents"]
        self.invoke("recovery")
        self.assertEqual(self.listing()["incidents"][1:], ring[:-1])

    def test_concurrent_rotation(self):
        def spawn():
            return subprocess.Popen([self.binary, "burst"], cwd=self.root, env=self.env,
                                    stdout=subprocess.PIPE, stderr=subprocess.PIPE)

        with spawn() as first, spawn() as second:
            for process in (first, second):
                self.assertEqual(process.communicate(timeout=30), (b"", b""))
                self.assertEqual(process.returncode, 0)
        listing = self.listing()
        self.assertFalse(listing["gap"])
        rows = listing["incidents"]
        self.assertEqual(len(rows), 32)
        self.assertEqual(len({row["reference"] for row in rows}), 32)
        self.assertEqual(len(list(self.log.iterdir())), 32)
        for directory in (self.state, self.log):
            self.assertEqual(stat.S_IMODE(directory.stat().st_mode), 0o700)
        for i, row in enumerate(rows):
            path = self.log / f"{i}.json"
            self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o600)
            self.assertLessEqual(path.stat().st_size, 1024)
            self.assertEqual(row, json.loads(path.read_bytes()))

    def test_damaged_and_expired(self):
        marker = "PRIVATE-MARKER"
        self.env["API_KEY"] = marker
        self.invoke("media", marker)
        selected = self.listing()["incidents"][0]
        self.assertEqual(selected["kind"], "media.write_failed")
        self.assertNotIn(marker, (self.log / "0.json").read_text())
        damaged = [
            {"version": 2}, {"extra": marker}, {"outcome": marker}, {"kind": marker},
            {"operation": marker}, {"phase": marker}, {"arch": marker}, {"os": marker},
            {"build": marker}, {"hour": selected["hour"] + 99}, {"hour": selected["hour"] - 168},
            {"outcome": "rolled_back"}, {"major": 0}, {"build": 0},
        ]
        expired = None
        rejected = [marker, str(uuid.uuid4())]
        for i, change in enumerate(damaged, 1):
            ref = str(uuid.uuid4())
            rejected.append(ref)
            path = self.log / f"{i}.json"
            path.write_text(json.dumps(dict(selected, reference=ref, **change)))
            path.chmod(0o600)
            if change.get("hour", selected["hour"]) < selected["hour"]:
                expired = path
        for i, data in enumerate([b'{"kind":', b'\xff', b"x" * 1025], len(damaged) + 1):
            path = self.log / f"{i}.json"
            path.write_bytes(data)
            path.chmod(0o600)
        (self.log / ".pending").write_text(marker)
        (self.log / "25.json").symlink_to(self.log / "0.json")
        os.mkfifo(self.log / "26.json", 0o600)
        self.assertEqual(self.listing(), {"gap": True, "incidents": [selected]})
        self.assertNotIn(marker, self.invoke("summaries"))
        for ref in rejected:
            self.assertEqual(self.invoke("export", ref, status=1), "diagnostics.unavailable")
        text = self.invoke("export", selected["reference"])
        self.assertIn("media.write_failed", text)
        for forbidden in (marker, selected["reference"], str(selected["hour"])):
            self.assertNotIn(forbidden, text)
        self.assertTrue(expired.exists())
        self.invoke("prune")
        self.assertFalse(expired.exists())

    def test_ambiguous_and_duplicate(self):
        self.invoke("unknown")
        row = self.listing()["incidents"][0]
        row.update(build=104, os="Linux", major=6, arch="x86_64")
        (self.log / "0.json").write_text(json.dumps(row))
        text = self.invoke("export", row["reference"])
        self.assertIn("build 104 on Linux 6 (x86_64)", text)
        self.assertIn("outcome is unknown", text)
        self.assertNotIn("rolled back", text)
        shutil.copy(self.log / "0.json", self.log / "1.json")
        self.assertEqual(self.listing(), {"incidents": [], "gap": True})
        self.assertEqual(self.invoke("export", row["reference"], status=1), "diagnostics.unavailable")

    def test_unavailable_storage(self):
        self.invoke("rollback")
        original = self.listing()
        locked = os.open(self.log, os.O_RDONLY)
        try:
            fcntl.flock(locked, fcntl.LOCK_EX)
            self.invoke("media")
            self.assertEqual(self.invoke("list", status=1), "diagnostics.unavailable")
        finally:
            os.close(locked)
        self.assertEqual(self.listing(), original)
        if os.geteuid() != 0:
            self.log.chmod(0o500)
            try:
                self.invoke("media")
            finally:
                self.log.chmod(0o700)
            self.assertEqual(self.listing(), original)

        def short_write():
            signal.signal(signal.SIGXFSZ, signal.SIG_IGN)
            resource.setrlimit(resource.RLIMIT_FSIZE, (1, 1))

        self.invoke("media", preexec_fn=short_write)
        self.assertEqual(self.listing(), original)
        self.assertFalse((self.log / ".pending").exists())
        self.invoke("media")
        self.assertEqual(len(self.listing()["incidents"]), 2)


if __name__ == "__main__":
    unittest.main()
