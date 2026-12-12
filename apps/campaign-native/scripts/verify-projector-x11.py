#!/usr/bin/python3
"""Actual single-screen X11 projector proof on an isolated virtual desktop.

Requires Xvfb, xfwm4, dbus-daemon, AT-SPI, system python3-gi, xdotool,
xprop, xwininfo, ImageMagick import, Pillow and built native + headless
host binaries. All UI actions address current semantic controls, not
historical fixed coordinates. Only read-only observation is retried.
Use CAMPAIGN_XVFB/CAMPAIGN_XDOTOOL for nonstandard binary paths.
This does not establish physical multi-monitor, DPI or hotplug behavior.
"""
import ctypes
import ctypes.util
import hashlib
import json
import os
from pathlib import Path
import re
import select
import subprocess
import sys
import tempfile
import time

from PIL import Image
from gi.repository import Gio, GLib
from presenter_mode_proof import wait_mode
from replay_evidence import safe_output

app = Path(__file__).resolve().parent.parent
host = Path(os.environ.get("CAMPAIGN_HOST", app.parent.parent / "target/debug/campaign")).resolve()
binary = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", app / "target/debug/campaign-native")).resolve()
xvfb = os.environ.get("CAMPAIGN_XVFB", "Xvfb")
xdotool = os.environ.get("CAMPAIGN_XDOTOOL", "xdotool")
wm = os.environ.get("CAMPAIGN_X11_WM", "xfwm4")
display = None
screen = (1600, 1000)
out = safe_output(Path(sys.argv[1])) if len(sys.argv) > 1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True, exist_ok=True)
work = Path(tempfile.mkdtemp(prefix="projector-packages-", dir=out))
private = Path(tempfile.mkdtemp(prefix="projector-private-", dir=out))
for name in ("home", "runtime", "cache", "config", "data", "state"):
    (private / name).mkdir(mode=0o700)
base_env = dict(os.environ, HOME=str(private / "home"), XDG_RUNTIME_DIR=str(private / "runtime"),
                XDG_CACHE_HOME=str(private / "cache"), XDG_CONFIG_HOME=str(private / "config"),
                XDG_DATA_HOME=str(private / "data"), XDG_STATE_HOME=str(private / "state"),
                CAMPAIGN_HOST=str(host), GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0")
for name in ("DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "XAUTHORITY",
             "AT_SPI_BUS_ADDRESS", "DBUS_SESSION_BUS_ADDRESS", "DBUS_STARTER_ADDRESS",
             "DBUS_STARTER_BUS_TYPE", "CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",
             "CAMPAIGN_WORKER_PLAY_RELEASE"):
    base_env.pop(name, None)
proxy = app / "scripts/worker-host-proxy.py"
PNG = "iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg=="

def wait_for(fn, description="native window/host state", seconds=30):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        try:
            result = fn()
            if result:
                return result
        except GLib.Error as error:
            # Settled remounts can replace a path during a read-only tree walk.
            if not any(name in str(error) for name in (
                "org.freedesktop.DBus.Error.UnknownObject", "org.freedesktop.DBus.Error.UnknownInterface",
                "org.freedesktop.DBus.Error.NameHasNoOwner",
            )):
                raise
        time.sleep(.05)
    raise AssertionError("Timed out waiting for " + description)


def command(*args, required=True):
    return subprocess.run([str(a) for a in args], env=base_env, text=True, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, check=required, timeout=15).stdout.strip()


def xdo(*args, required=True):
    return command(xdotool, *args, required=required)


def window(title):
    return next(iter(xdo("search", "--onlyvisible", "--name", f"^{title}$", required=False).splitlines()), None)


A = "org.a11y.atspi.Accessible"
ACTION = "org.a11y.atspi.Action"
COMPONENT = "org.a11y.atspi.Component"
PROPERTIES = "org.freedesktop.DBus.Properties"
REGISTRY = ("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root")
ENABLED, FOCUSED = 8, 12


def connect(address):
    flags = Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION
    return Gio.DBusConnection.new_for_address_sync(address, flags, None, None)


def call(conn, ref, interface, method, args=None):
    return conn.call_sync(*ref, interface, method, args, None, Gio.DBusCallFlags.NONE, 3000, None).unpack()


def props(conn, ref, interface=A):
    return call(conn, ref, PROPERTIES, "GetAll", GLib.Variant("(s)", (interface,)))[0]


def children(conn, ref):
    return [tuple(x) for x in call(conn, ref, A, "GetChildren")[0]]


def states(conn, ref):
    words = call(conn, ref, A, "GetState")[0]
    return [32*i+j for i, word in enumerate(words) for j in range(32) if word & (1 << j)]


def own_app(conn, pid):
    for ref in children(conn, REGISTRY):
        candidate_pid = call(conn, ("org.freedesktop.DBus", "/org/freedesktop/DBus"),
                             "org.freedesktop.DBus", "GetConnectionUnixProcessID",
                             GLib.Variant("(s)", (ref[0],)))[0]
        if candidate_pid == pid:
            return ref


def rows(conn, root):
    pending = [root]
    seen = set()
    result = []
    while pending:
        ref = pending.pop()
        assert ref not in seen and len(seen) < 2500
        seen.add(ref)
        p = props(conn, ref)
        row = dict(ref=ref, id=p.get("AccessibleId", ""), name=p.get("Name", ""),
                   states=states(conn, ref), role=call(conn, ref, A, "GetRole")[0])
        interfaces = call(conn, ref, A, "GetInterfaces")[0]
        if ACTION in interfaces:
            count = props(conn, ref, ACTION)["NActions"]
            row["actions"] = [call(conn, ref, ACTION, "GetName", GLib.Variant("(i)", (i,)))[0]
                              for i in range(count)]
        result.append(row)
        pending.extend(reversed(children(conn, ref)))
    return result


def admitted(conn, gm, key, *, enabled=True, name=None):
    previous = None
    def observe():
        nonlocal previous
        found = [row for row in rows(conn, gm) if row["id"] == key]
        if len(found) != 1:
            previous = None
            return None
        row = found[0]
        active = ENABLED in row["states"]
        if ((enabled is not None and active != enabled) or
                ("click" in row.get("actions", [])) != active or
                name is not None and row["name"] != name or row["role"] not in (43, 62)):
            previous = None
            return None
        semantic = (row["ref"], row["id"], row["name"], row["role"], tuple(row.get("actions", ())))
        stable = semantic == previous
        previous = semantic
        return row if stable else None
    return wait_for(observe, f"stable {'enabled' if enabled else 'disabled'} {key}")


def click(conn, gm, key, name=None):
    row = admitted(conn, gm, key, name=name)
    index = row["actions"].index("click")
    assert call(conn, row["ref"], ACTION, "DoAction", GLib.Variant("(i)", (index,)))[0]


def snapshot(conn, gm, name):
    value = wait_for(lambda: rows(conn, gm), "fresh GM accessibility tree")
    (out / (name + ".json")).write_text(json.dumps(value, indent=2) + "\n")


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


def sent(path, method):
    return sum(row["method"] == method and row["phase"] == "sent" for row in trace(path))


def seed(name):
    package = work / (name + ".campaign")
    child = subprocess.Popen([host, "serve"], env=base_env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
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


def launch(conn, name, mode):
    package = seed(name)
    wire = out / (name + "-wire.jsonl")
    release = private / (name + "-play-release")
    env = dict(base_env, CAMPAIGN_HOST=str(proxy), CAMPAIGN_REAL_HOST=str(host),
               CAMPAIGN_WORKER_TEST_MODE=mode, CAMPAIGN_WORKER_TEST_LOG=str(wire))
    if mode == "delay-play":
        env["CAMPAIGN_WORKER_PLAY_RELEASE"] = str(release)
    with (out / (name + "-native.log")).open("w") as log:
        process = subprocess.Popen([binary], env=env, stdout=log, stderr=subprocess.STDOUT)
    try:
        gm = wait_for(lambda: window("Campaign Manager"))
        xdo("windowsize", gm, 1450, 900)
        xdo("windowmove", gm, 20, 20)
        xdo("windowactivate", "--sync", gm)
        app_ref = wait_for(lambda: own_app(conn, process.pid), "exact native process AX registration")
        gm_ref = wait_for(lambda: next((ref for ref in children(conn, app_ref)
                                       if props(conn, ref).get("Name") == "Campaign Manager"), None),
                          "GM accessibility window")
        def path_entry():
            found = [row for row in rows(conn, gm_ref) if row["id"] == "open-path"]
            return found[0] if len(found) == 1 else None
        entry = wait_for(path_entry, "unique Open path")
        assert call(conn, entry["ref"], COMPONENT, "GrabFocus")[0]
        wait_for(lambda: FOCUSED in states(conn, entry["ref"]), "Open path focus")
        xdo("key", "ctrl+a")
        xdo("type", "--delay", 7, package)
        click(conn, gm_ref, "open-campaign", "Open")
        wait_for(lambda: count(wire, "campaign.open") == 1, "one genuine package-open acknowledgement")
        assert sent(wire, "campaign.open") == 1
        admitted(conn, gm_ref, "play", name="Play")
        snapshot(conn, gm_ref, name + "-opened")
        capture(gm, name + "-opened")
        return process, gm, gm_ref, package, wire, release
    except BaseException:
        process.terminate()
        process.wait(timeout=10)
        raise


def select_projector(conn, gm, gm_ref, prefix):
    click(conn, gm_ref, "shell-mode-presenter", "Presenter workspace")
    wait_mode(conn, gm_ref, "presenter")
    click(conn, gm_ref, "presenter-output-toggle", "Output: Windowed")
    monitor = admitted(conn, gm_ref, "presenter-output-monitor-0")
    assert f"{screen[0]}×{screen[1]}" in monitor["name"], monitor
    snapshot(conn, gm_ref, prefix + "-monitor-list")
    capture(gm, prefix + "-monitor-list")
    # The isolated virtual desktop has exactly one screen and one enabled
    # target. This semantic action is dispatched once, not in wait/retry.
    assert not any(row["id"].startswith("presenter-output-monitor-") and row["id"] != monitor["id"]
                   for row in wait_for(lambda: rows(conn, gm_ref)))
    click(conn, gm_ref, monitor["id"], monitor["name"])
    admitted(conn, gm_ref, "presenter-output-toggle", name="Output: Projector")
    snapshot(conn, gm_ref, prefix + "-monitor-selected")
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
    rows = [json.loads(line) for line in subprocess.check_output([host,"run"],env=base_env,input=wire,text=True).splitlines()]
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


def startup_line(process):
    ready, _, _ = select.select([process.stdout], [], [], 10)
    assert ready, process.args
    line = process.stdout.readline().strip()
    assert line, process.args
    return line


def assert_exact_play_stop(wire):
    for method in ("presentation.play", "presentation.stop"):
        assert sent(wire, method) == count(wire, method) == 1, trace(wire)


def binary_hash(path):
    digest = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


hashes = {"host": binary_hash(host), "native": binary_hash(binary)}
(out / "binary-sha256.json").write_text(json.dumps(hashes, indent=2) + "\n")
xv = bus = wm_process = current = None
try:
    with (out / "xvfb.log").open("w") as log:
        xv = subprocess.Popen([xvfb, "-displayfd", "1", "-screen", "0", f"{screen[0]}x{screen[1]}x24",
                               "-nolisten", "tcp", "-ac"], env=base_env,
                              stdout=subprocess.PIPE, stderr=log, text=True)
    display_number = startup_line(xv)
    assert display_number.isdigit(), display_number
    display = base_env["DISPLAY"] = ":" + display_number
    with (out / "dbus.log").open("w") as log:
        bus = subprocess.Popen(["dbus-daemon", "--session", "--nofork", "--print-address=1"], env=base_env,
                               stdout=subprocess.PIPE, stderr=log, text=True)
    base_env["DBUS_SESSION_BUS_ADDRESS"] = startup_line(bus)
    session = connect(base_env["DBUS_SESSION_BUS_ADDRESS"])
    bus_ref = ("org.a11y.Bus", "/org/a11y/bus")
    call(session, bus_ref, PROPERTIES, "Set", GLib.Variant("(ssv)", ("org.a11y.Status", "IsEnabled", GLib.Variant("b", True))))
    base_env["AT_SPI_BUS_ADDRESS"] = call(session, bus_ref, "org.a11y.Bus", "GetAddress")[0]
    access = connect(base_env["AT_SPI_BUS_ADDRESS"])
    children(access, REGISTRY)
    with (out / "wm.log").open("w") as log:
        wm_process = subprocess.Popen([wm, "--compositor=off", "--replace"],
                                       env=base_env, stdout=log, stderr=subprocess.STDOUT)
    wait_for(lambda: "# 0x" in command("xprop", "-root", "_NET_SUPPORTING_WM_CHECK",required=False))
    assert "_NET_WM_STATE_FULLSCREEN" in command("xprop","-root","_NET_SUPPORTED")
    (out/"displays.txt").write_text(command("xrandr","--listmonitors")+"\n")

    # Ordinary windowed playback remains the explicit default.
    current, gm, gm_ref, package, wire, release = launch(access, "local", "pass-through")
    click(access, gm_ref, "play", "Play")
    wait_for(lambda: count(wire, "presentation.play") == 1, "windowed Play acknowledgement")
    player = wait_for(lambda: window("Player preview"))
    assert geometry(player)[2:] == (720,520) and not fullscreen(player)
    capture(player,"local-windowed")
    xdo("windowactivate","--sync",gm)
    wait_mode(access, gm_ref, "presenter")
    click(access,gm_ref,"stop","Stop")
    wait_for(lambda:not window("Player preview"))
    wait_for(lambda:count(wire,"presentation.stop")==1)
    assert_exact_play_stop(wire)
    terminate(current); current=None
    readback(package,"local")

    # A real blank fullscreen window exists before delayed Play can publish.
    current,gm,gm_ref,package,wire,release=launch(access,"projector","delay-play")
    select_projector(access,gm,gm_ref,"projector")
    click(access,gm_ref,"play","Play")
    wait_for(lambda:event(wire,"presentation.play","delayed"))
    player=wait_for(lambda:window("Player projector"))
    assert fullscreen(player) and geometry(player)==(0,0,*screen)
    assert black_frame(capture(player,"blank-before-play-ack"))
    assert count(wire,"presentation.play")==0
    release.touch()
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
    wait_mode(access,gm_ref,"gm")
    capture(gm,"fullscreen-lost")
    # Invalidated projector cannot silently route Play to a local window.
    click(access,gm_ref,"shell-mode-presenter","Presenter workspace")
    wait_mode(access,gm_ref,"presenter")
    admitted(access,gm_ref,"presenter-output-toggle",name="Output: Unavailable")
    # Wait for an enabled actual Play rather than accidentally targeting a
    # transiently disabled button while the previous Stop is reconciling.
    # The output-policy guard, not the test driver, must reject this click.
    click(access,gm_ref,"play","Play")
    time.sleep(.7)
    assert_exact_play_stop(wire)
    assert not window("Player projector") and not window("Player preview")
    admitted(access,gm_ref,"presenter-output-toggle",name="Output: Unavailable")
    snapshot(access,gm_ref,"fullscreen-lost-unavailable")
    capture(gm,"fullscreen-lost-unavailable")
    terminate(current); current=None
    readback(package,"projector")

    # Escape during delayed Play is sticky; no late output may reappear.
    current,gm,gm_ref,package,wire,release=launch(access,"delayed-stop","delay-play")
    select_projector(access,gm,gm_ref,"delayed-stop")
    click(access,gm_ref,"play","Play")
    wait_for(lambda:event(wire,"presentation.play","delayed"))
    player=wait_for(lambda:window("Player projector"))
    assert black_frame(capture(player,"pending-play-blank"))
    xdo("windowactivate","--sync",player)
    xdo("key","Escape")
    wait_for(lambda:not window("Player projector"), "Escape closes still-blank window before held Play ack",seconds=10)
    assert count(wire,"presentation.play")==0
    release.touch()
    wait_for(lambda:count(wire,"presentation.stop")==1)
    assert_exact_play_stop(wire)
    assert not window("Player projector") and not window("Player preview")
    xdo("windowactivate","--sync",gm)
    capture(gm,"delayed-stop-complete")
    terminate(current); current=None
    readback(package,"delayed-stop")
    # Losing placement after authorization but before Play ack must never publish.
    current,gm,gm_ref,package,wire,release=launch(access,"delayed-placement-loss","delay-play")
    select_projector(access,gm,gm_ref,"delayed-placement-loss")
    click(access,gm_ref,"play","Play")
    wait_for(lambda:event(wire,"presentation.play","delayed"))
    player=wait_for(lambda:window("Player projector"))
    assert fullscreen(player) and geometry(player)==(0,0,*screen)
    assert black_frame(capture(player,"pending-placement-blank"))
    request_fullscreen_exit(player)
    wait_for(lambda:not window("Player projector"), "fullscreen loss closes blank target before held Play ack",seconds=10)
    assert count(wire,"presentation.play")==0
    release.touch()
    wait_for(lambda:count(wire,"presentation.stop")==1)
    assert_exact_play_stop(wire)
    assert not window("Player projector") and not window("Player preview")
    terminate(current); current=None
    readback(package,"delayed-placement-loss")
    assert hashes == {"host": binary_hash(host), "native": binary_hash(binary)}
    (out / "report.json").write_text(json.dumps(dict(passed=True, hashes=hashes,
        exactPlayStopPerJourney=True, blankFirst=True, revokedBeforeAcknowledgement=True,
        fullscreen=(0,0,*screen), scope="isolated synthetic X11; not physical macOS acceptance"), indent=2) + "\n")
    print("Actual X11 projector placement, blank-first, fullscreen loss and delayed Stop verified:",out)
finally:
    if current is not None and current.poll() is None:
        current.kill()
        current.wait(timeout=10)
    for process in (wm_process, bus, xv):
        if process is not None:
            if process.poll() is None:
                process.terminate()
            process.wait(timeout=10)
