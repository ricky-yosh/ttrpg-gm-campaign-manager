#!/usr/bin/env python3
"""Synthetic real X11 proof: held framing, retained tab, scene, heartbeat Stop/crash.

Requires Xvfb, xdotool, ImageMagick import, Pillow and a built native binary.
Use CAMPAIGN_HOST for the stable v21+ CLI, CAMPAIGN_XVFB/CAMPAIGN_XDOTOOL
for nonstandard executable paths, CAMPAIGN_X11_TEST_DISPLAY for a free display.
This is a single virtual desktop, not a physical projector/hotplug test.
"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
from PIL import Image, ImageChops

app = Path(__file__).resolve().parent.parent
host = os.environ.get("CAMPAIGN_HOST", str(app.parent.parent / "target/debug/campaign"))
binary = os.environ.get("CAMPAIGN_NATIVE_BIN", str(app / "target/debug/campaign-native"))
xvfb = os.environ.get("CAMPAIGN_XVFB", "Xvfb")
xdotool = os.environ.get("CAMPAIGN_XDOTOOL", "xdotool")
out = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True, exist_ok=True)
work = Path(tempfile.mkdtemp(prefix="presenter-tab-packages-", dir=out))
display = os.environ.get("CAMPAIGN_X11_TEST_DISPLAY", ":98")
base_env = dict(os.environ, DISPLAY=display, CAMPAIGN_HOST=host)
proxy = app / "scripts/worker-host-proxy.py"
png = "iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg=="


class Host:
    def __init__(self, path=None):
        self.process = subprocess.Popen([host, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.serial = self.revision = 0
        if path:
            self.call("campaign.open", path=str(path), expectedRevision=0)

    def call(self, method, **params):
        self.serial += 1
        self.process.stdin.write(json.dumps(dict(jsonrpc="2.0", id=self.serial, method=method, params=params)) + "\n")
        self.process.stdin.flush()
        row = json.loads(self.process.stdout.readline())
        assert "result" in row, row
        result = row["result"]
        if isinstance(result, dict):
            self.revision = result.get("revision", self.revision)
        return result

    def edit(self, method, **params):
        return self.call(method, expectedRevision=self.revision, **params)

    def tab(self, action):
        status = self.call("presentation.status")
        return self.call("presentation.tabs.apply", campaignId=status["campaignId"],
                         expectedPresentationRevision=status["presentationRevision"], action=action)

    def close(self):
        self.process.stdin.close()
        assert self.process.wait(timeout=10) == 0


def seed_map():
    path = work / "map.campaign"
    ids = json.loads(subprocess.check_output([sys.executable, str(app / "scripts/map-fixture.py"), str(path)], env=base_env))
    cli = Host(path)
    cli.tab({"kind":"open", "selection":{"kind":"inventory"}})
    cli.tab({"kind":"open", "selection":{"kind":"map", "mapId":ids["map"]}})
    cli.close()
    return path


def seed_scene():
    path = work / "scene.campaign"
    cli = Host()
    cli.edit("campaign.new", name="Synthetic Scene proof")
    image = cli.call("asset.prepareImage", base64=png)
    scene = cli.edit("scene.create", gmName="PRIVATE_SCENE_CANARY", publicTitle="Lantern above the harbor",
                     imageUrl=image["dataUrl"])["scene"]
    cli.edit("campaign.save", path=str(path))
    cli.tab({"kind":"open", "selection":{"kind":"scene", "sceneId":scene["id"]}})
    cli.close()
    return path


def wait_for(fn, seconds=15):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        result = fn()
        if result:
            return result
        time.sleep(.07)
    raise AssertionError("Timed out waiting for native UI/proxy")


def xdo(*args, required=True):
    return subprocess.run([xdotool, *map(str, args)], env=base_env, text=True,
                          stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, check=required).stdout.strip()


def window(title):
    return next(iter(xdo("search", "--name", f"^{title}$", required=False).splitlines()), None)


def click(gm, x, y, settle=1.5):
    xdo("mousemove", "--window", gm, x, y, "click", 1)
    time.sleep(settle)


def capture(window_id, name):
    path = out / (name + ".png")
    subprocess.run(["import", "-window", window_id, str(path)], env=base_env, check=True)
    return path


def identical(a, b):
    with Image.open(a) as left, Image.open(b) as right:
        return left.size == right.size and ImageChops.difference(left.convert("RGB"), right.convert("RGB")).getbbox() is None


def launch(path, mode=None):
    env = base_env.copy()
    name = mode or "map"
    wire = out / (name + "-wire.jsonl")
    if mode:
        env.update(CAMPAIGN_HOST=str(proxy), CAMPAIGN_REAL_HOST=host,
                   CAMPAIGN_WORKER_TEST_MODE=mode, CAMPAIGN_WORKER_TEST_LOG=str(wire))
    with (out / (name + "-native.log")).open("w") as log:
        process = subprocess.Popen([binary], env=env, stdout=log, stderr=subprocess.STDOUT)
    gm = wait_for(lambda: window("Campaign Manager"))
    xdo("windowmove", gm, 20, 20)
    xdo("windowsize", gm, 1280, 1180)
    xdo("windowfocus", gm)
    time.sleep(1)
    click(gm, 454, 89, .2)
    xdo("type", "--delay", 7, path)
    click(gm, 730, 89, 2.5)
    capture(gm, name + "-opened")
    return process, gm, wire


def start(gm):
    click(gm, 950, 449, .1)
    player = wait_for(lambda: window("Player preview"))
    xdo("windowmove", player, 1330, 50)
    xdo("windowfocus", gm)
    time.sleep(2)
    return player


def terminate(process, abrupt=False):
    if process.poll() is None:
        process.kill() if abrupt else process.terminate()
    process.wait(timeout=10)
    wait_for(lambda: not window("Campaign Manager"))


def status(path, name):
    # Wait for the owned host's pipe close to release the package writer lock.
    time.sleep(1)
    cli = Host(path)
    result = cli.call("presentation.status")
    assert cli.call("presentation.live") is None and result["status"] == "stopped"
    assert "PRIVATE_" not in json.dumps(result["live"])
    cli.close()
    (out / (name + "-readback.json")).write_text(json.dumps(result))
    return result


def trace(wire):
    return [json.loads(line) for line in wire.read_text().splitlines()]


map_path = seed_map()
scene_path = seed_scene()
crash_path = work / "crash.campaign"
shutil.copytree(scene_path, crash_path)
with (out / "xvfb.log").open("w") as log:
    server = subprocess.Popen([xvfb, display, "-screen", "0", "2100x1250x24", "-nolisten", "tcp", "-ac"],
                              stdout=log, stderr=subprocess.STDOUT)
current = None
try:
    time.sleep(1)
    current, gm, _ = launch(map_path)
    player = start(gm)
    fit = capture(player, "fit")
    click(gm, 1013, 449)
    held = capture(player, "held")
    click(gm, 1005, 678)
    click(gm, 1138, 678)
    capture(gm, "next-framed")
    after = capture(player, "held-after-next")
    assert identical(fit, held) and identical(held, after)
    click(gm, 1087, 449, 3)
    crop = capture(player, "resumed-crop")
    assert not identical(crop, fit)
    click(gm, 967, 599, 3)
    inventory = capture(player, "tab-inventory")
    assert not identical(inventory, crop)
    click(gm, 1039, 629, 3)
    assert identical(crop, capture(player, "tab-restored-crop"))
    click(gm, 1156, 449, 2)
    assert not window("Player preview")
    terminate(current)
    current = None
    saved = status(map_path, "map")
    assert saved["live"] == saved["next"]
    assert saved["live"]["viewport"]["zoom"] == 1.5
    active = saved["tabs"]["activeTabId"]
    assert next(t for t in saved["tabs"]["tabs"] if t["id"] == active)["viewport"] == saved["live"]["viewport"]

    current, gm, wire = launch(scene_path, "delay-heartbeat")
    player = start(gm)
    scene = capture(player, "scene-player")
    click(gm, 1013, 449)
    assert identical(scene, capture(player, "scene-held"))
    wait_for(lambda: any(r["method"] == "presentation.heartbeat" and r["phase"] == "delayed" for r in trace(wire)))
    click(gm, 1156, 449, .25)
    assert not window("Player preview")
    capture(gm, "stop-before-heartbeat-ack")
    time.sleep(3)
    assert not window("Player preview")
    capture(gm, "stopped-after-heartbeat-ack")
    terminate(current)
    current = None
    rows = trace(wire)
    ack = next(i for i, r in enumerate(rows) if r["method"] == "presentation.heartbeat" and r["phase"] == "ack")
    stop = next(i for i, r in enumerate(rows) if r["method"] == "presentation.stop" and r["phase"] == "sent")
    assert ack < stop and not any(r["method"] == "presentation.live" for r in rows[ack+1:stop])
    assert rows[ack]["heartbeat"]["checkpointed"]
    saved = status(scene_path, "delay")
    assert saved["checkpointPaused"] and saved["live"]["title"] == "Lantern above the harbor"
    assert saved["elapsedMs"] >= rows[ack]["heartbeat"]["elapsedMs"]

    current, gm, wire = launch(crash_path, "pass-through")
    start(gm)
    heartbeat = wait_for(lambda: next((r["heartbeat"] for r in trace(wire)
                                      if r["method"] == "presentation.heartbeat" and r["phase"] == "ack"), None))
    assert heartbeat["checkpointed"] and heartbeat["elapsedMs"] >= 5000
    capture(gm, "heartbeat-before-crash")
    terminate(current, abrupt=True)
    current = None
    rows = trace(wire)
    assert rows[-1]["method"] == "presentation.heartbeat"
    assert not any(r["method"] == "presentation.stop" for r in rows)
    saved = status(crash_path, "crash")
    assert saved["elapsedMs"] == heartbeat["elapsedMs"] and saved["live"]["kind"] == "scene"
    print("Native Presenter tabs, exact held pixels, scenes, delayed heartbeat Stop and crash recovery verified:", out)
finally:
    if current is not None and current.poll() is None:
        current.kill()
        current.wait(timeout=10)
    server.terminate()
    server.wait(timeout=10)
