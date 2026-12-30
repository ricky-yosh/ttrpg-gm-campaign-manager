"""Check CLI pin catch-up, native note focus and a GM save in one fresh Trial.

Run on macOS after fetching locked dependencies and building the ordinary CLI and lab owner.
The disposable app uses a headless Metal host. Only the lab receiver gets the reviewed frames.
"""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/lab"))
from host import Trial, encode


def build(work):
    claims = work / "claims"
    subprocess.run(["clang", "-std=c23", "-fobjc-arc", ROOT / "tests/gm/claims.m",
                    "-o", claims, "-framework", "AppKit", "-framework", "CoreGraphics"], check=True)
    subprocess.run([claims], check=True)
    shutil.copytree(ROOT / "pkg", work / "pkg")
    shutil.copyfile(ROOT / "workspace.blood", work / "workspace.blood")
    shutil.copyfile(ROOT / "package.lock", work / "package.lock")
    command = work / "cmd/gm"
    command.mkdir(parents=True)
    shutil.copyfile(ROOT / "cmd/gm/package.blood", command / "package.blood")
    shutil.copyfile(ROOT / "tests/gm/main.blood", command / "main.blood")
    shutil.copyfile(ROOT / "tests/gm/window.blood", work / "pkg/desktop/smoke.blood")
    shutil.copyfile(ROOT / "tests/gm/route.m", work / "pkg/routing/route.m")
    binary = work / "window"
    env = dict(os.environ, BLOOD_NO_VERDICT_CACHE="1", BLOOD_JOBS="1")
    env.pop("BLOOD_DB", None)
    subprocess.run([ROOT / "scripts/blood", "--frozen", "pkg", "fetch", "--offline"],
                   check=True, cwd=work, env=env)
    subprocess.run([ROOT / "scripts/blood", "build", "--dev", "gm.main", "-o", binary],
                   check=True, cwd=work, env=env)
    return binary


def check_boards(events, barriers):
    """The lease after each Review must precede that board on the wire."""
    assert len(barriers) == 2 and barriers[0] < barriers[1]
    generation = events[0]["value"]["generation"]
    stream = []
    previous = 0
    for event in events:
        if event["kind"] == "wire":
            packet = event["value"]
            assert packet["generation"] == generation
            if "pixels" not in packet and "fence" not in packet:
                lease = dict(generation=generation, deadline=packet["deadline"])
                if not previous:
                    lease["route"] = "1|1|1,1.2.3.4,0,0,1920,1080,2,3,0,3840,2160|-|2,5.6.7.8,1920,0,1280,720,1,2,0,1280,720"
                assert event["raw"] == encode(lease) + "\n"
                assert packet["deadline"] > previous
                previous = packet["deadline"]
                if packet["deadline"] not in barriers:
                    continue
        stream.append(event)
    assert stream[0] == dict(kind="effect", effect="ready", redraw=False)
    ready = dict(generation=generation, fence="ready", sequence=0, frame=0, digest="")
    assert stream[1] == dict(kind="ack", raw=encode(ready) + "\n")
    stream = stream[2:]
    assert [e["kind"] for e in stream] == ["wire", "wire", "swap", "ack", "wire", "effect", "ack"] * 2 + ["blank"]
    for i, board in enumerate((186, 0)):
        marker, wire, swap, ack, fence, effect, receipt = stream[i * 7:i * 7 + 7]
        assert marker["value"]["deadline"] == barriers[i]
        pixels = "".join("121d30" if x % 8 in (0, 7) or y % 8 in (0, 7)
                         else "ffd681" if board >> (3 * (y // 8) + x // 8) & 1 else "314664"
                         for y in range(24) for x in range(24))
        digest = hashlib.sha256(("RGB8/24/24/" + pixels).encode()).hexdigest()
        proof = dict(generation=generation, frame=i + 1, digest=digest)
        packet = dict(generation=generation, frame=i + 1, deadline=wire["value"]["deadline"], digest=digest,
                      width=24, height=24, offset=0, pixels=pixels)
        assert wire["raw"] == encode(packet) + "\n"
        assert swap == dict(kind="swap", width=24, height=24, pixels=pixels, redraw=True)
        assert ack["raw"] == encode(proof) + "\n"
        action = "blank" if i else "pause"
        control = dict(generation=generation, fence=action, sequence=i+1)
        assert fence["raw"] == encode(dict(control, through=i+1, deadline=fence["value"]["deadline"])) + "\n"
        assert effect == dict(kind="effect", effect=action, redraw=bool(i))
        applied = dict(control, frame=0 if i else 1, digest="" if i else digest)
        assert receipt == dict(kind="ack", raw=encode(applied) + "\n")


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
        trial.attach_receiver()
        barriers = trial.gm("window.puzzle")
        check_boards(trial.blank(), barriers)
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
    print("Passed hidden Map, note draft, CLI catch-up, focus, setup, Publish, Pause, Resume and explicit result save.")


if __name__ == "__main__":
    if sys.platform != "darwin" or len(sys.argv) != 3:
        raise SystemExit("Usage on macOS: python3 tests/gm/run.py LAB_BIN_DIR CLI_BIN_DIR")
    with tempfile.TemporaryDirectory(prefix="cgm-gm-") as temp:
        exercise(sys.argv[1], sys.argv[2], build(Path(temp)))
