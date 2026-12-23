"""Check CLI catch-up, native focus and an unrelated GM save in one fresh Trial.

Run on macOS after prepare and building the ordinary CLI and lab owner.
The disposable app uses a headless Metal host. It never arms a player.
"""

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/lab"))
from host import Trial


def build(work):
    shutil.copytree(ROOT / "pkg", work / "pkg")
    shutil.copyfile(ROOT / "workspace.blood", work / "workspace.blood")
    command = work / "cmd/gm"
    command.mkdir(parents=True)
    shutil.copyfile(ROOT / "cmd/gm/package.blood", command / "package.blood")
    shutil.copyfile(ROOT / "tests/gm/main.blood", command / "main.blood")
    shutil.copyfile(ROOT / "tests/gm/window.blood", work / "pkg/desktop/smoke.blood")
    binary = work / "window"
    env = dict(os.environ, BLOOD_NO_VERDICT_CACHE="1", BLOOD_JOBS="1")
    env.pop("BLOOD_DB", None)
    subprocess.run([ROOT / "scripts/blood", "build", "--dev", "gm.main", "-o", binary],
                   check=True, cwd=work, env=env)
    return binary


def exercise(dev, release, binary):
    with Trial(dev, release, gm=binary, debug=False) as trial:
        rows = [dict(id="npc:one", body=dict(name="Ash")),
                dict(id="npc:two", body=dict(name="Fern"))]
        trial.cli("campaign.edit", trial.mutation("seed", {r["id"]: "0" for r in rows}, rows=rows))
        trial.gm("window.edit")
        trial.cli("npc.update", trial.mutation("rename", {"npc:two": "1"},
                                              patch=dict(id="npc:two", name="Willow")))
        trial.gm("window.save")
        final = trial.snapshot()
        if final["npc:one"]["body"]["text"] != "Unsent note" or final["npc:two"]["body"]["name"] != "Willow":
            raise AssertionError("The CLI and GM edits did not both persist.")
    print("Passed hidden GM draft, CLI catch-up, native focus and GM save.")


if __name__ == "__main__":
    if sys.platform != "darwin" or len(sys.argv) != 3:
        raise SystemExit("Usage on macOS: python3 tests/gm/run.py LAB_BIN_DIR CLI_BIN_DIR")
    with tempfile.TemporaryDirectory(prefix="cgm-gm-") as temp:
        exercise(sys.argv[1], sys.argv[2], build(Path(temp)))
