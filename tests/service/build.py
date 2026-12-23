"""Build the test subscriber separately so it cannot enter the shipped workspace."""

import os
from pathlib import Path
import shutil
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[2]


def main():
    target = ROOT / "build/dev/campaign-subscriber"
    target.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=ROOT / "build", prefix="subscriber-") as tmp:
        work = Path(tmp)
        # This isolated build has no UI packages from the desktop workspace.
        (work / "workspace.blood").write_text('Workspace { members: ["pkg/*", "cmd/*"] }\n')
        for name in ("contract", "client", "maps", "sync", "audit", "history"):
            shutil.copytree(ROOT / "pkg" / name, work / "pkg" / name)
        directory = work / "cmd/subscriber"
        directory.mkdir(parents=True)
        for source in Path(__file__).parent.glob("*.blood"):
            shutil.copyfile(source, directory / source.name)
        for command in (["check", "cmd/subscriber"], ["lint", "cmd/subscriber"],
                        ["build", "subscriber.main", "-o", target]):
            subprocess.run([ROOT / "scripts/blood", *command], cwd=work, check=True,
                           env=dict(os.environ, BLOOD_NO_VERDICT_CACHE="1", BLOOD_JOBS="1"))


if __name__ == "__main__":
    main()
