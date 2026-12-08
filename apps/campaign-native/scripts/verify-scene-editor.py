#!/usr/bin/env python3
"""Actual Rune Scene editor, scripted native picker and real v22 CLI readback.

Synthetic PNG and fresh campaign only. X11 physical pointer proof is separate;
this harness supplies the picker answer through Rune's real dialog event API.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from PIL import Image, ImageDraw

app = Path(__file__).resolve().parent.parent
host = Path(os.environ.get("CAMPAIGN_HOST", app.parent.parent / "target/debug/campaign")).resolve()
binary = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", app / "target/debug/campaign-native")).resolve()
out = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True, exist_ok=True)


def rpc(path, requests):
    wire = "".join(json.dumps({"method": m, "params": p}) + "\n" for m, p in requests)
    rows = [json.loads(row) for row in subprocess.check_output([host, "run"], input=wire, text=True).splitlines()]
    assert all("result" in row for row in rows), rows
    return [row["result"] for row in rows]


def capture(name, at):
    work = Path(tempfile.mkdtemp(prefix="scene-editor-", dir=out))
    package, image_path = work / "scene.campaign", work / "cue.png"
    im = Image.new("RGB", (400, 240), "#295c82")
    draw = ImageDraw.Draw(im)
    draw.ellipse((115, 35, 285, 205), fill="#f5cc70")
    draw.rectangle((0, 170, 400, 240), fill="#2b473d")
    im.save(image_path)
    rpc(package, [
        ("campaign.new", {"name": "Synthetic Scene draft", "expectedRevision": 0}),
        ("campaign.save", {"path": str(package), "expectedRevision": 1}),
    ])
    events = []
    def tap(t, key):
        events.append(dict(t=t, type="tap", key=key, hold=.04, window="gm"))
    def answer(t, path=None):
        event = dict(t=t, type="file-dialog" if path else "file-dialog-cancel", window="gm")
        if path:
            event["path"] = str(path)
        events.append(event)
    def type_at(t, value):
        events.append(dict(t=t, type="type", text=value, every=.02, window="gm"))
    tap(.5, "browse-open"); answer(.9, package); tap(1.4, "open-campaign")
    tap(2.9, "workspace-scenes"); tap(3.7, "scene-library-new")
    tap(4.4, "scene-name"); type_at(4.55, "PRIVATE_SCENE_CANARY")
    tap(5.3, "scene-title"); type_at(5.45, "Moonrise")
    tap(6.0, "scene-browse"); answer(6.45)
    tap(7.0, "scene-browse"); answer(7.45, image_path)
    tap(8.0, "scene-prepare")
    tap(10.0, "scene-apply")
    tap(12.0, "save-campaign")
    tap(13.8, "stage-scene")
    tap(15.0, "shell-mode-presenter")
    tap(16.0, "presenter-tab-open")
    tap(17.5, "play")
    tap(20.5, "stop")
    script = work / "journey.json"
    script.write_text(json.dumps({"events": events}))
    wire = out / (name + "-wire.jsonl")
    env = dict(os.environ, CAMPAIGN_HOST=str(app / "scripts/worker-host-proxy.py"),
               CAMPAIGN_REAL_HOST=str(host), CAMPAIGN_WORKER_TEST_MODE="pass-through",
               CAMPAIGN_WORKER_TEST_LOG=str(wire))
    with (out / (name + ".log")).open("w") as log:
        subprocess.run([binary, "--realtime", "--window", "gm", "--size", "1700x1180", "--scale", "1",
                        "--script", script, "--at", str(at), "--snap", out / (name + ".png"),
                        "--tree", out / (name + ".json")], env=env, cwd=work, stdout=log, stderr=subprocess.STDOUT, check=True)
    tree = json.loads((out / (name + ".json")).read_text())
    trace = [json.loads(line) for line in wire.read_text().splitlines()]
    opened, scenes, presenter, live, workspace = rpc(package, [
        ("campaign.open", {"path": str(package), "expectedRevision": 0}),
        ("scene.list", {}), ("presentation.status", {}), ("presentation.live", {}), ("workspace.status", {}),
    ])
    return tree, trace, opened, scenes, presenter, live, workspace


def count(trace, method):
    return sum(row["phase"] == "ack" and row["ok"] and row["method"] == method for row in trace)


tree, trace, _, scenes, presenter, live, _ = capture("prepared-only", 9.3)
assert count(trace, "operation.start") == count(trace, "operation.takeResult") == 1 and count(trace, "operation.status") >= 1 and count(trace, "asset.prepareImage") == 0
assert count(trace, "scene.create") == count(trace, "campaign.save") == count(trace, "presentation.stage") == count(trace, "presentation.tabs.apply") == 0
assert scenes["scenes"] == [] and presenter["live"] == {"kind":"blank"} and live is None
assert any("Prepared explicit clean public Scene artwork" in (e.get("text") or "") for e in tree["elements"]), tree

tree, trace, opened, scenes, presenter, live, workspace = capture("saved-scene", 22.2)
assert count(trace, "operation.start") == count(trace, "operation.takeResult") == count(trace, "scene.create") == count(trace, "campaign.save") == 1 and count(trace, "operation.status") >= 1 and count(trace, "asset.prepareImage") == 0
assert count(trace, "presentation.stage") == count(trace, "presentation.tabs.apply") == count(trace, "presentation.play") == count(trace, "presentation.stop") == 1
scene = opened["campaign"]["scenes"][0]
assert scenes["scenes"] == [{"id":scene["id"],"gmName":"PRIVATE_SCENE_CANARY","publicTitle":"Moonrise","width":400,"height":240}]
assert presenter["live"] == presenter["next"] == {"kind":"scene","title":"Moonrise","width":400,"height":240,"imageUrl":scene["image"]["url"]}
assert presenter["status"] == "stopped" and live is None
assert "PRIVATE_" not in json.dumps(presenter["live"])
assert presenter["tabs"]["tabs"][0]["selection"] == {"kind":"scene","sceneId":scene["id"]}
tabs = workspace["state"]["working"]["tree"]["tabs"]
assert any(t["destination"] == {"kind":"directory","directory":"scenes"} for t in tabs)
print("Native Scene picker cancel/select, Prepare without mutation, create/save/explicit stage and persisted directory verified:", out)
