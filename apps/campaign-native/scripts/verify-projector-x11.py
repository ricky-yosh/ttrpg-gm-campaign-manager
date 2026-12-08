#!/usr/bin/env python3
"""Actual single-screen X11 projector proof on an isolated virtual desktop.

Requires Xvfb, xfwm4, dbus-run-session, xdotool, xprop, xwininfo,
ImageMagick import, Pillow and built native + headless host binaries.
Use CAMPAIGN_XVFB/CAMPAIGN_XDOTOOL for nonstandard binary paths.
This does not establish physical multi-monitor, DPI or hotplug behavior.
"""
import ctypes
import ctypes.util
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import tempfile
import time

from PIL import Image

app = Path(__file__).resolve().parent.parent
host = Path(os.environ.get("CAMPAIGN_HOST", app.parent.parent / "target/debug/campaign")).resolve()
binary = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", app / "target/debug/campaign-native")).resolve()
xvfb = os.environ.get("CAMPAIGN_XVFB", "Xvfb")
xdotool = os.environ.get("CAMPAIGN_XDOTOOL", "xdotool")
wm = os.environ.get("CAMPAIGN_X11_WM", "xfwm4")
display = os.environ.get("CAMPAIGN_X11_TEST_DISPLAY", ":107")
screen = (1600, 1000)
out = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True, exist_ok=True)
work = Path(tempfile.mkdtemp(prefix="projector-packages-", dir=out))
base_env = dict(os.environ, DISPLAY=display, CAMPAIGN_HOST=str(host))
proxy = app / "scripts/worker-host-proxy.py"
PNG = "iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg=="

# Actual client-relative pointer coordinates in a fixed 1280×900 GM window.
# Overrides support a different desktop theme/font without changing the proof.
def point(name, default):
    return tuple(int(v) for v in os.environ.get("CAMPAIGN_PROJECTOR_" + name, default).split(","))


OPEN_PATH = point("OPEN_PATH", "450,89")
OPEN = point("OPEN", "730,89")
OUTPUT = point("OUTPUT", "1170,267")
SELECT_MONITOR = point("SELECT_MONITOR", "1060,645")
PLAY = point("PLAY", "950,449")
STOP = point("STOP", "1155,449")


def wait_for(fn, seconds=15):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        result = fn()
        if result:
            return result
        time.sleep(.05)
    raise AssertionError("Timed out waiting for native window/host state")


def command(*args, required=True):
    return subprocess.run([str(a) for a in args], env=base_env, text=True, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, check=required).stdout.strip()


def xdo(*args, required=True):
    return command(xdotool, *args, required=required)


def window(title):
    return next(iter(xdo("search", "--onlyvisible", "--name", f"^{title}$", required=False).splitlines()), None)


def click(gm, where, delay=.7):
    xdo("mousemove", "--window", gm, *where, "click", 1)
    time.sleep(delay)


def capture(wid, name):
    path = out / (name + ".png")
    subprocess.run(["import", "-window", wid, str(path)], env=base_env, check=True)
    return path


def geometry(wid):
    text = command("xwininfo", "-id", wid)
    (x, y, w, h) = [int(re.search(pattern, text).group(1)) for pattern in
                      (r"Absolute upper-left X:\s*(-?\d+)", r"Absolute upper-left Y:\s*(-?\d+)",
                       r"Width:\s*(\d+)", r"Height:\s*(\d+)")]
    return x, y, w, h


def fullscreen(wid):
    return "_NET_WM_STATE_FULLSCREEN" in command("xprop", "-id", wid, "_NET_WM_STATE", required=False)


def black_frame(path):
    with Image.open(path) as im:
        return all(maximum <= 16 for _, maximum in im.convert("RGB").getextrema())


def trace(path):
    if not path.exists():
        return []
    # A buffered test proxy may append the next line while this reads.
    return [json.loads(line) for line in path.read_text().splitlines() if line.endswith("}")]


def event(path, method, phase):
    return any(row["method"] == method and row["phase"] == phase for row in trace(path))


def count(path, method):
    return sum(row["method"] == method and row["phase"] == "ack" and row["ok"] for row in trace(path))


def seed(name):
    package = work / (name + ".campaign")
    child = subprocess.Popen([host, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    serial = revision = 0
    def call(method, **params):
        nonlocal serial, revision
        serial += 1
        child.stdin.write(json.dumps(dict(jsonrpc="2.0", id=serial, method=method, params=params)) + "\n")
        child.stdin.flush()
        row = json.loads(child.stdout.readline())
        assert "result" in row, row
        result = row["result"]
        if isinstance(result, dict):
            revision = result.get("revision", revision)
        return result
    call("campaign.new", name="Synthetic projector proof", expectedRevision=0)
    prepared = call("asset.prepareImage", base64=PNG)
    scene = call("scene.create", gmName="PRIVATE_PROJECTOR_CANARY", publicTitle="Projection cue",
                 imageUrl=prepared["dataUrl"], expectedRevision=revision)["scene"]
    call("campaign.save", path=str(package), expectedRevision=revision)
    status = call("presentation.status")
    call("presentation.tabs.apply", campaignId=status["campaignId"],
         expectedPresentationRevision=status["presentationRevision"],
         action={"kind":"open", "selection":{"kind":"scene", "sceneId":scene["id"]}})
    child.stdin.close()
    assert child.wait(timeout=10) == 0
    return package


def launch(name, mode):
    package = seed(name)
    wire = out / (name + "-wire.jsonl")
    env = dict(base_env, CAMPAIGN_HOST=str(proxy), CAMPAIGN_REAL_HOST=str(host),
               CAMPAIGN_WORKER_TEST_MODE=mode, CAMPAIGN_WORKER_TEST_LOG=str(wire))
    with (out / (name + "-native.log")).open("w") as log:
        process = subprocess.Popen([binary], env=env, stdout=log, stderr=subprocess.STDOUT)
    gm = wait_for(lambda: window("Campaign Manager"))
    xdo("windowsize", gm, 1280, 900)
    xdo("windowmove", gm, 20, 20)
    xdo("windowactivate", "--sync", gm)
    time.sleep(1)
    click(gm, OPEN_PATH, .1)
    xdo("type", "--delay", 7, package)
    click(gm, OPEN, 2)
    capture(gm, name + "-opened")
    return process, gm, package, wire


def select_projector(gm, prefix):
    click(gm, OUTPUT)
    capture(gm, prefix + "-monitor-list")
    click(gm, SELECT_MONITOR)
    capture(gm, prefix + "-monitor-selected")


def terminate(process):
    if process.poll() is None:
        process.terminate()
    process.wait(timeout=10)
    wait_for(lambda: not window("Campaign Manager"))


def readback(package, name):
    time.sleep(.5)
    wire = "".join(json.dumps(dict(method=method, params=params))+"\n" for method,params in [
        ("campaign.open", dict(path=str(package),expectedRevision=0)),
        ("presentation.status", {}), ("presentation.live", {}),
    ])
    rows = [json.loads(line) for line in subprocess.check_output([host,"run"],input=wire,text=True).splitlines()]
    assert all("result" in r for r in rows), rows
    status = rows[1]["result"]
    assert status["status"] == "stopped" and rows[2]["result"] is None
    assert status["live"]["kind"] == "scene" and status["live"]["title"] == "Projection cue"
    assert "PRIVATE_" not in json.dumps(status["live"])
    (out / (name + "-readback.json")).write_text(json.dumps(status))


def request_fullscreen_exit(wid):
    """Standard EWMH remove-fullscreen ClientMessage to the private test WM."""
    lib = ctypes.CDLL(ctypes.util.find_library("X11"))
    lib.XOpenDisplay.argtypes = [ctypes.c_char_p]
    lib.XOpenDisplay.restype = ctypes.c_void_p
    lib.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
    lib.XDefaultRootWindow.restype = ctypes.c_ulong
    lib.XInternAtom.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int]
    lib.XInternAtom.restype = ctypes.c_ulong
    class ClientMessage(ctypes.Structure):
        _fields_ = [("type", ctypes.c_int), ("serial", ctypes.c_ulong), ("send_event", ctypes.c_int),
                    ("display", ctypes.c_void_p), ("window", ctypes.c_ulong),
                    ("message_type", ctypes.c_ulong), ("format", ctypes.c_int),
                    ("data", ctypes.c_long * 5)]
    class XEvent(ctypes.Union):
        _fields_ = [("client", ClientMessage), ("pad", ctypes.c_long * 24)]
    lib.XSendEvent.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int, ctypes.c_long,
                              ctypes.POINTER(XEvent)]
    lib.XFlush.argtypes = [ctypes.c_void_p]
    lib.XCloseDisplay.argtypes = [ctypes.c_void_p]
    connection = lib.XOpenDisplay(display.encode())
    assert connection
    try:
        event = XEvent()
        event.client.type = 33  # ClientMessage
        event.client.display = connection
        event.client.window = int(wid)
        event.client.message_type = lib.XInternAtom(connection, b"_NET_WM_STATE", 0)
        event.client.format = 32
        event.client.data[0] = 0  # _NET_WM_STATE_REMOVE
        event.client.data[1] = lib.XInternAtom(connection, b"_NET_WM_STATE_FULLSCREEN", 0)
        event.client.data[3] = 1  # application source
        assert lib.XSendEvent(connection, lib.XDefaultRootWindow(connection), 0,
                              (1 << 19) | (1 << 20), ctypes.byref(event))
        lib.XFlush(connection)
    finally:
        lib.XCloseDisplay(connection)


with (out / "xvfb.log").open("w") as log:
    xv = subprocess.Popen([xvfb, display, "-screen", "0", f"{screen[0]}x{screen[1]}x24",
                           "-nolisten", "tcp", "-ac"], stdout=log, stderr=subprocess.STDOUT)
wm_process = current = None
try:
    time.sleep(.7)
    with (out / "wm.log").open("w") as log:
        wm_process = subprocess.Popen(["dbus-run-session", "--", wm, "--compositor=off", "--replace"],
                                       env=base_env, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
    wait_for(lambda: "# 0x" in command("xprop", "-root", "_NET_SUPPORTING_WM_CHECK",required=False))
    assert "_NET_WM_STATE_FULLSCREEN" in command("xprop","-root","_NET_SUPPORTED")
    (out/"displays.txt").write_text(command("xrandr","--listmonitors")+"\n")

    # Ordinary windowed playback remains the explicit default.
    current, gm, package, wire = launch("local", "pass-through")
    click(gm, PLAY)
    player = wait_for(lambda: window("Player preview"))
    assert geometry(player)[2:] == (720,520) and not fullscreen(player)
    capture(player,"local-windowed")
    xdo("windowactivate","--sync",gm)
    click(gm,STOP)
    wait_for(lambda:not window("Player preview"))
    terminate(current); current=None
    readback(package,"local")

    # A real blank fullscreen window exists before delayed Play can publish.
    current,gm,package,wire=launch("projector","delay-play")
    select_projector(gm,"projector")
    click(gm,PLAY,.05)
    wait_for(lambda:event(wire,"presentation.play","delayed"))
    player=wait_for(lambda:window("Player projector"))
    assert fullscreen(player) and geometry(player)==(0,0,*screen)
    assert black_frame(capture(player,"blank-before-play-ack"))
    wait_for(lambda:event(wire,"presentation.play","ack"))
    time.sleep(1.5)
    assert not black_frame(capture(player,"verified-fullscreen"))
    assert fullscreen(player) and geometry(player)==(0,0,*screen)
    (out/"actual-placement.txt").write_text(command("xwininfo","-id",player)+"\n"+
                                             command("xprop","-id",player,"_NET_WM_STATE")+"\n")
    request_fullscreen_exit(player)
    wait_for(lambda:not window("Player projector"))
    wait_for(lambda:count(wire,"presentation.stop")==1)
    xdo("windowactivate","--sync",gm)
    capture(gm,"fullscreen-lost")
    # Invalidated projector cannot silently route Play to a local window.
    click(gm,PLAY)
    assert count(wire,"presentation.play")==1 and not window("Player projector") and not window("Player preview")
    terminate(current); current=None
    readback(package,"projector")

    # Escape during delayed Play is sticky; no late output may reappear.
    current,gm,package,wire=launch("delayed-stop","delay-play")
    select_projector(gm,"delayed-stop")
    click(gm,PLAY,.05)
    wait_for(lambda:event(wire,"presentation.play","delayed"))
    player=wait_for(lambda:window("Player projector"))
    assert black_frame(capture(player,"pending-play-blank"))
    xdo("windowactivate","--sync",player)
    xdo("key","Escape")
    wait_for(lambda:not window("Player projector"))
    wait_for(lambda:count(wire,"presentation.stop")==1)
    assert count(wire,"presentation.play")==1 and not window("Player projector") and not window("Player preview")
    xdo("windowactivate","--sync",gm)
    capture(gm,"delayed-stop-complete")
    terminate(current); current=None
    readback(package,"delayed-stop")
    # Losing placement after authorization but before Play ack must never publish.
    current,gm,package,wire=launch("delayed-placement-loss","delay-play")
    select_projector(gm,"delayed-placement-loss")
    click(gm,PLAY,.05)
    wait_for(lambda:event(wire,"presentation.play","delayed"))
    player=wait_for(lambda:window("Player projector"))
    assert fullscreen(player) and geometry(player)==(0,0,*screen)
    assert black_frame(capture(player,"pending-placement-blank"))
    request_fullscreen_exit(player)
    wait_for(lambda:not window("Player projector"))
    wait_for(lambda:count(wire,"presentation.stop")==1)
    assert count(wire,"presentation.play")==1 and not window("Player projector") and not window("Player preview")
    terminate(current); current=None
    readback(package,"delayed-placement-loss")
    print("Actual X11 projector placement, blank-first, fullscreen loss and delayed Stop verified:",out)
finally:
    if current is not None and current.poll() is None:
        current.kill()
        current.wait(timeout=10)
    if wm_process is not None:
        os.killpg(wm_process.pid,signal.SIGTERM)
        wm_process.wait(timeout=10)
    xv.terminate()
    xv.wait(timeout=10)
