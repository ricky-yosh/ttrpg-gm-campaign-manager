"""Check CLI pin catch-up, native note focus and a GM save in one fresh Trial.

Run on macOS after prepare and building the ordinary CLI and lab owner.
The disposable app uses a headless Metal host. It never arms a player.
"""

import json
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
        rows = [dict(id="session:one", body=dict(name="The crossing")),
                dict(id="map:ford", body=dict(name="Ford", width=300, height=200)),
                dict(id="pin:mill", body=dict(map="map:ford", label="Mill", x=60, y=80))]
        trial.cli("campaign.edit", trial.mutation("seed", {r["id"]: "0" for r in rows}, rows=rows))
        trial.gm("window.edit")
        trial.cli("pin.move", trial.mutation("move", {"pin:mill": "1", "map:ford": "1"},
                                            actor="agent", id="pin:mill", map="map:ford", x=180, y=120))
        trial.gm("window.save")
        final = trial.snapshot()
        if (final["session:one"]["body"]["text"] != "Unsent\nnote" or
                final["pin:mill"]["body"]["x"] != 180 or final["pin:mill"]["body"]["y"] != 120):
            raise AssertionError("The CLI and GM edits did not both persist.")
        trial.gm("window.puzzle")
        first = trial.snapshot()
        setup, = first.keys() - final.keys()
        pins = json.loads((ROOT / "scripts/puzzles.lock.json").read_bytes())
        body = dict(name="Hidden name", clue="Hidden clue", answer="Hidden answer", packageId="nine-lanterns",
                    packageVersion=1, digest=pins["nine-lanterns@1"]["digest"], setting=0)
        assert setup.startswith("puzzlesetup:") and first[setup] == dict(id=setup, body=body, version="4")
        body.update(setting=1, answer="Revised private answer")
        trial.cli("campaign.edit", trial.mutation("setup", {setup: "4"}, rows=[dict(id=setup, body=body)]))
        trial.gm("window.changed")
        draft = trial.snapshot()
        assert draft.keys() == first.keys() and draft[setup] == dict(id=setup, body=body, version="5")
        trial.gm("window.result")
        result = trial.snapshot()
        note, = [key for key in result if key.startswith("note:")]
        assert result[note]["version"] == "6" and result[note]["body"] == dict(
            session="session:one", links=[], visibility="private", shared=[],
            text="Nine Lanterns · Four Corners · Hidden name — Solved after 1 move.")
    print("Passed hidden Map, note draft, CLI catch-up, focus, setup, puzzle replay and explicit result save.")


if __name__ == "__main__":
    if sys.platform != "darwin" or len(sys.argv) != 3:
        raise SystemExit("Usage on macOS: python3 tests/gm/run.py LAB_BIN_DIR CLI_BIN_DIR")
    with tempfile.TemporaryDirectory(prefix="cgm-gm-") as temp:
        exercise(sys.argv[1], sys.argv[2], build(Path(temp)))
