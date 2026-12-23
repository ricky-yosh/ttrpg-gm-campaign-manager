"""Release-owner reference for the pending Mac diagnostics comparison."""
from contextlib import ExitStack
import hashlib
import os
from pathlib import Path
import subprocess
import time

from lab import host


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inventory(package):
    files = {}
    for path in sorted(package.rglob("*")):
        assert not path.is_symlink()
        if path.is_file():
            files[str(path.relative_to(package))] = dict(bytes=path.stat().st_size, sha256=digest(path))
    assert {"campaign.db", "manifest.json", "owner.lock"} <= files.keys()
    return files


class Campaign(host.Trial):
    """Hold an explicit release owner so closure can be proved before rename."""

    def __init__(self, release):
        super().__init__(distribution=True, release=release)

    def launch(self):
        assert self.owner is None and self._identity() == self.identity
        self.record("closed", "before", inventory(self.package))
        self.session = ExitStack()
        self.owner = self.spawn(self.release / "campaign-owner", self.package, stdin=subprocess.DEVNULL)
        runtime = Path("/tmp").resolve() / f"cgm-{os.geteuid()}"
        self.endpoint = runtime / (self.identity + ".sock")
        gate = runtime / (self.identity + ".lock")
        deadline = time.monotonic() + host.TIMEOUT
        while self.owner.poll() is None:
            if self.endpoint.exists() and gate.exists():
                fields = gate.read_text().split()
                if len(fields) == 4 and fields[1] == str(self.owner.pid):
                    break
            assert time.monotonic() < deadline, "owner failed to advertise"
            time.sleep(0.01)
        else:
            raise AssertionError("owner exited during admission")
        self.record("owner", "ready", dict(pid=self.owner.pid, identity=self.identity))
        super().launch()

    def stop(self):
        process = self.owner
        super().stop()
        if process is not None:
            assert process.returncode == 0 and not self.endpoint.exists()
            self.record("owner", "exited", dict(pid=process.pid, code=process.returncode))
            self.record("closed", "after", inventory(self.package))

    def state(self):
        return dict(head=self.rpc("state.head"), rows=self.snapshot(),
                    activity=self.rpc("activity.list"), stacks=self.rpc("history.status"))

    def edit(self, key, bodies, **versions):
        return self.mutation(key, versions, rows=[dict(id=k, body=v) for k, v in bodies.items()])
