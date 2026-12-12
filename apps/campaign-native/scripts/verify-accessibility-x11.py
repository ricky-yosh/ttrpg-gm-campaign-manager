#!/usr/bin/python3
"""Linux AT-SPI baseline over private X11 + session/accessibility D-Bus.

Only a fresh synthetic campaign, never the user's desktop or package.
Requires system python3 with Gio/GLib (python3-gi), Xvfb, xfwm4,
xdotool, xprop, and ImageMagick import. No screen reader is required.
"""
import json
import os
from pathlib import Path
import subprocess
import select
import sys
import tempfile
import time

from gi.repository import Gio, GLib
from presenter_mode_proof import wait_mode

APP = Path(__file__).resolve().parent.parent
HOST = Path(os.environ.get("CAMPAIGN_HOST", APP.parent.parent / "target/debug/campaign")).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) == 2 else Path(tempfile.mkdtemp(prefix="native-a11y-proof-"))
OUT.mkdir(parents=True, exist_ok=True)
PACKAGE = Path(tempfile.mkdtemp(prefix="synthetic-", dir=OUT)) / "synthetic.campaign"
WIRE = OUT / "wire.jsonl"

PRIVATE = ["PRIVATE_CAMPAIGN_CANARY", "PRIVATE_NOTES_CANARY", "PRIVATE_REFERENCE_CANARY",
           "PRIVATE_RELATIONSHIP_CANARY", "PRIVATE_TARGET_CANARY"]
PUBLIC_NAME = "A Guide"
PUBLIC_DESCRIPTION = "A patient public guide."


def seed():
    with subprocess.Popen([HOST, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as p:
        revision = serial = 0

        def edit(method, **params):
            nonlocal revision, serial
            serial += 1
            p.stdin.write(json.dumps(dict(jsonrpc="2.0", id=serial, method=method,
                                         params=dict(expectedRevision=revision, **params))) + "\n")
            p.stdin.flush()
            row = json.loads(p.stdout.readline())
            assert "result" in row, row
            result = row["result"]
            revision = result["revision"]
            return result

        campaign = edit("campaign.new", name=PRIVATE[0])["campaign"]["id"]
        guide = edit("npc.create", name=PUBLIC_NAME)["npc"]
        hidden = edit("npc.create", name=PRIVATE[4])["npc"]
        guide["presentation"]["playerDescription"] = PUBLIC_DESCRIPTION
        guide["presentation"]["gmReference"]["secrets"] = PRIVATE[2]
        guide["presentation"]["relationships"] = [{"targetId": hidden["id"], "label": PRIVATE[3]}]
        notes = [{"type": "p", "children": [{"text": PRIVATE[1]}]}]
        edit("npc.update", npcId=guide["id"], presentation=guide["presentation"], notes=notes)
        edit("campaign.save", path=str(PACKAGE))
        p.stdin.close()
        assert p.wait(timeout=5) == 0
        return campaign, guide["id"], hidden["id"]


CAMPAIGN, GUIDE, HIDDEN = seed()
A = "org.a11y.atspi.Accessible"
ACTION = "org.a11y.atspi.Action"
COMPONENT = "org.a11y.atspi.Component"
TEXT = "org.a11y.atspi.Text"
EDITABLE_TEXT = "org.a11y.atspi.EditableText"
PROPERTIES = "org.freedesktop.DBus.Properties"
DBUS_NAME = "org.freedesktop.DBus"
DBUS_PATH = "/org/freedesktop/DBus"
REGISTRY = ("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root")
# AT-SPI StateType enum positions, not Rune-specific flags.
EDITABLE, ENABLED, FOCUSABLE, FOCUSED, SENSITIVE = 7, 8, 11, 12, 24
FRAME, LABEL, BUTTON, TEXT_ENTRY = 23, 29, 43, 79
PROCESSES = []
LOGS = []


def connect(address):
    flags = Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION
    return Gio.DBusConnection.new_for_address_sync(address, flags, None, None)


def call(connection, ref, interface, method, args=None, timeout=3000):
    return connection.call_sync(*ref, interface, method, args, None,
                                Gio.DBusCallFlags.NONE, timeout, None).unpack()


def properties(connection, ref, interface):
    return call(connection, ref, PROPERTIES, "GetAll", GLib.Variant("(s)", (interface,)))[0]


def set_property(connection, ref, interface, key, value):
    return call(connection, ref, PROPERTIES, "Set", GLib.Variant("(ssv)", (interface, key, value)))


def children(connection, ref):
    return [tuple(x) for x in call(connection, ref, A, "GetChildren")[0]]


def state(connection, ref):
    words = call(connection, ref, A, "GetState")[0]
    return [32 * w + bit for w, word in enumerate(words) for bit in range(32) if word & (1 << bit)]


def node(connection, ref):
    props = properties(connection, ref, A)
    interfaces = call(connection, ref, A, "GetInterfaces")[0]
    row = dict(ref=list(ref), name=props.get("Name", ""), description=props.get("Description", ""),
               id=props.get("AccessibleId", ""), role=call(connection, ref, A, "GetRole")[0],
               states=state(connection, ref), interfaces=interfaces,
               attributes=call(connection, ref, A, "GetAttributes")[0])
    if ACTION in interfaces:
        n = properties(connection, ref, ACTION)["NActions"]
        assert 0 <= n <= 32, n
        row["actions"] = [call(connection, ref, ACTION, "GetName", GLib.Variant("(i)", (i,)))[0]
                          for i in range(n)]
    if TEXT in interfaces:
        row["text"] = call(connection, ref, TEXT, "GetText", GLib.Variant("(ii)", (0, -1)))[0]
    if "org.a11y.atspi.Value" in interfaces:
        row["value"] = properties(connection, ref, "org.a11y.atspi.Value")
    return row


def walk(connection, ref):
    result, seen = [], set()

    def descend(current, depth):
        assert current not in seen and depth < 80 and len(seen) < 2500
        seen.add(current)
        row = node(connection, current)
        row["depth"] = depth
        result.append(row)
        for child in children(connection, current):
            descend(child, depth + 1)

    descend(ref, 0)
    return result


def pick(rows, accessible_id):
    found = [row for row in rows if row["id"] == accessible_id]
    assert len(found) == 1, (accessible_id, found)
    return found[0]


def do_click(connection, row, name):
    assert row["name"] == name, row
    assert row["role"] == BUTTON and ENABLED in row["states"] and "click" in row.get("actions", []), row
    index = row["actions"].index("click")
    assert call(connection, tuple(row["ref"]), ACTION, "DoAction", GLib.Variant("(i)", (index,)))[0]


def snapshot(connection, ref, name):
    rows = walk(connection, ref)
    (OUT / (name + ".json")).write_text(json.dumps(rows, indent=2, ensure_ascii=False) + "\n")
    return rows


def wait(fn, seconds=15):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if value := fn():
            return value
        time.sleep(.1)
    raise AssertionError("Timed out waiting for native accessibility/UI transition")


def wire_count(method, *, sent=False):
    if not WIRE.exists():
        return 0
    return sum(row["method"] == method and
               (row["phase"] == "sent" if sent else row["phase"] == "ack" and row.get("ok"))
               for row in (json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")))


def launch(env, argv, **kwargs):
    p = subprocess.Popen(argv, env=env, **kwargs)
    PROCESSES.append(p)
    return p


def startup_line(process):
    ready, _, _ = select.select([process.stdout], [], [], 10)
    assert ready, f"Startup timed out: {process.args[0]}"
    line = process.stdout.readline().strip()
    assert line, f"Startup output missing: {process.args[0]}"
    return line


def open_log(name):
    f = (OUT / name).open("w")
    LOGS.append(f)
    return f


def run(env, *argv, required=True):
    return subprocess.run([str(a) for a in argv], env=env, text=True, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, check=required, timeout=15).stdout.strip()


def native_windows(connection, app_ref):
    return {properties(connection, ref, A)["Name"]: ref for ref in children(connection, app_ref)}


def proof():
    # Private temporary XDG dirs and bus; no global accessibility setting or user profile changes.
    with tempfile.TemporaryDirectory(prefix="campaign-a11y-") as private:
        runtime = Path(private)
        for name in ("runtime", "cache", "config", "data"):
            (runtime / name).mkdir(mode=0o700)
        env = dict(os.environ, XDG_RUNTIME_DIR=str(runtime / "runtime"),
                   XDG_CACHE_HOME=str(runtime / "cache"), XDG_CONFIG_HOME=str(runtime / "config"),
                   XDG_DATA_HOME=str(runtime / "data"), GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0")
        for name in ("DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "XAUTHORITY",
                     "AT_SPI_BUS_ADDRESS", "DBUS_SESSION_BUS_ADDRESS", "DBUS_STARTER_ADDRESS",
                     "DBUS_STARTER_BUS_TYPE", "CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):
            env.pop(name, None)
        xvfb = os.environ.get("CAMPAIGN_XVFB", "Xvfb")
        xdotool = os.environ.get("CAMPAIGN_XDOTOOL", "xdotool")
        wm = os.environ.get("CAMPAIGN_X11_WM", "xfwm4")

        def xdo(*args, required=True):
            return run(env, xdotool, *args, required=required)

        def window(title):
            return next(iter(xdo("search", "--onlyvisible", "--name", f"^{title}$", required=False).splitlines()), None)

        def capture(wid, name):
            run(env, "import", "-window", wid, str(OUT / (name + ".png")))

        try:
            x = launch(env, [xvfb, "-displayfd", "1", "-screen", "0", "1800x1640x24", "-nolisten", "tcp", "-ac"],
                       stdout=subprocess.PIPE, stderr=open_log("xvfb.log"), text=True)
            display = startup_line(x)
            assert display.isdigit(), "Xvfb did not allocate a private display"
            env["DISPLAY"] = ":" + display
            b = launch(env, ["dbus-daemon", "--session", "--nofork", "--print-address=1"],
                       stdout=subprocess.PIPE, stderr=open_log("dbus.log"), text=True)
            env["DBUS_SESSION_BUS_ADDRESS"] = startup_line(b)
            session = connect(env["DBUS_SESSION_BUS_ADDRESS"])
            bus_ref = ("org.a11y.Bus", "/org/a11y/bus")
            set_property(session, bus_ref, "org.a11y.Status", "IsEnabled", GLib.Variant("b", True))
            env["AT_SPI_BUS_ADDRESS"] = call(session, bus_ref, "org.a11y.Bus", "GetAddress")[0]
            access = connect(env["AT_SPI_BUS_ADDRESS"])
            # Activate the registry before launching the native adapter.
            children(access, REGISTRY)
            launch(env, [wm, "--compositor=off", "--replace"], stdout=open_log("wm.log"), stderr=subprocess.STDOUT)
            wait(lambda: "# 0x" in run(env, "xprop", "-root", "_NET_SUPPORTING_WM_CHECK", required=False))
            env.update(CAMPAIGN_HOST=str(APP / "scripts/worker-host-proxy.py"), CAMPAIGN_REAL_HOST=str(HOST),
                       CAMPAIGN_WORKER_TEST_MODE="pass-through", CAMPAIGN_WORKER_TEST_LOG=str(WIRE))
            native = launch(env, [NATIVE], stdout=open_log("native.log"), stderr=subprocess.STDOUT)
            gm_wid = wait(lambda: window("Campaign Manager"))
            xdo("windowsize", gm_wid, 1600, 1500)
            xdo("windowmove", gm_wid, 10, 10)
            xdo("windowactivate", "--sync", gm_wid)

            def registered():
                # Ignore WM or other helper accessibles; inspect only the exact native process.
                for ref in children(access, REGISTRY):
                    pid = call(access, (DBUS_NAME, DBUS_PATH), DBUS_NAME, "GetConnectionUnixProcessID",
                               GLib.Variant("(s)", (ref[0],)))[0]
                    if pid == native.pid:
                        return ref
                return None

            app_ref = wait(registered)
            gm_ref = wait(lambda: native_windows(access, app_ref).get("Campaign Manager"))
            time.sleep(.4)
            initial = snapshot(access, gm_ref, "gm-initial")
            close = pick(initial, "close-campaign")
            assert close["name"] == "Close campaign" and close["role"] == BUTTON
            assert ENABLED not in close["states"] and SENSITIVE not in close["states"] and ACTION not in close["interfaces"]
            entry = pick(initial, "campaign-name")
            assert entry["name"] == "New campaign name" and entry["role"] == TEXT_ENTRY
            assert all(flag in entry["states"] for flag in (EDITABLE, ENABLED, FOCUSABLE))
            # Use actual accessible Component focus, then native keyboard entry.
            path_entry = pick(initial, "open-path")
            assert path_entry["name"] == "Package folder path" and FOCUSABLE in path_entry["states"]
            layout_focus = call(access, tuple(path_entry["ref"]), COMPONENT, "GrabFocus")[0]
            assert layout_focus, path_entry
            wait(lambda: FOCUSED in state(access, tuple(path_entry["ref"])))
            focused = snapshot(access, gm_ref, "gm-focused")
            assert FOCUSED in pick(focused, "open-path")["states"]
            xdo("type", "--delay", 4, PACKAGE)
            # Explicit AT-SPI button actions, checked by real host acknowledgements.
            do_click(access, pick(walk(access, gm_ref), "open-campaign"), "Open")
            wait(lambda: wire_count("campaign.open") == 1)
            time.sleep(.6)
            choose = pick(walk(access, gm_ref), "npc-0")
            assert choose["name"] == PUBLIC_NAME, choose
            do_click(access, choose, PUBLIC_NAME)
            wait(lambda: wire_count("npc.get") >= 2)
            time.sleep(.6)
            dossier = snapshot(access, gm_ref, "gm-private-dossier")
            assert PRIVATE[0] in json.dumps(dossier) and PRIVATE[1] in json.dumps(dossier), "private GM fixture not visible"
            do_click(access, pick(dossier, "relationship-open"), "Private record links…")
            time.sleep(.5)
            gm = snapshot(access, gm_ref, "gm-private-links")
            assert all(token in json.dumps(gm) for token in (PRIVATE[0], PRIVATE[3], PRIVATE[4]))
            apply = pick(gm, "relationship-apply")
            assert apply["name"] == "Apply private links" and apply["role"] == BUTTON
            assert ENABLED not in apply["states"] and SENSITIVE not in apply["states"] and ACTION not in apply["interfaces"]
            label = pick(gm, "relationship-label-0")
            assert label["name"] == "Relationship label" and label["text"] == PRIVATE[3] and EDITABLE in label["states"]
            capture(gm_wid, "gm-private-links")
            do_click(access, pick(gm, "stage-npc"), "Stage saved NPC")
            wait(lambda: wire_count("presentation.stage") == 1)
            time.sleep(.45)
            do_click(access, pick(walk(access, gm_ref), "play"), "Play")
            wait(lambda: wire_count("presentation.play") == 1)
            player_wid = wait(lambda: window("Player preview"))
            player_ref = wait(lambda: native_windows(access, app_ref).get("Player preview"))
            wait_mode(access, gm_ref, "presenter")
            time.sleep(.6)
            player = snapshot(access, player_ref, "player-public")
            capture(player_wid, "player-public")
            player_raw = json.dumps(player, ensure_ascii=False)
            assert pick(player, "public-name")["name"] == PUBLIC_NAME and pick(player, "public-name")["role"] == LABEL
            assert pick(player, "public-description")["name"] == PUBLIC_DESCRIPTION and pick(player, "public-description")["role"] == LABEL
            assert all(row["name"] in ("", "Player preview", "PLAYER VIEW", "NPC", PUBLIC_NAME, PUBLIC_DESCRIPTION) for row in player)
            assert all(token not in player_raw for token in PRIVATE + [str(PACKAGE), CAMPAIGN, GUIDE, HIDDEN])
            assert all(EDITABLE not in row["states"] and EDITABLE_TEXT not in row["interfaces"]
                       and row["role"] != TEXT_ENTRY and ACTION not in row["interfaces"] for row in player), player
            # Stop via GM accessibility action, not the player window.
            xdo("windowactivate", "--sync", gm_wid)
            gm_live = snapshot(access, gm_ref, "gm-live")
            do_click(access, pick(gm_live, "stop"), "Stop")
            wait(lambda: wire_count("presentation.stop") == 1 and not window("Player preview"))
            wait(lambda: "Player preview" not in native_windows(access, app_ref))
            wait_mode(access, gm_ref, "gm")
            stopped = snapshot(access, gm_ref, "gm-stopped")
            capture(gm_wid, "gm-stopped")
            assert pick(stopped, "presenter-status")["name"] == "Stopped • saved checkpoint"
            assert not wire_count("npc.update", sent=True) and not wire_count("campaign.save", sent=True)
            selected = {key: pick(rows, key) for rows, key in (
                (initial, "close-campaign"), (initial, "campaign-name"), (focused, "open-path"),
                (dossier, "relationship-open"), (gm, "relationship-apply"),
                (gm, "relationship-label-0"), (gm, "stage-npc"), (gm_live, "stop"), (stopped, "presenter-status"))}
            summary = dict(gm=selected, player=player, atspi_actions=["open-campaign", "npc-0", "relationship-open",
                           "stage-npc", "play", "stop"], player_window_removed=True,
                           guard_note="Scoped per-window tree; OS accessibility clients may inspect both windows.",
                           limitations=dict(initial_presenter_controls={key: pick(initial, key) for key in ("play", "pause", "resume", "stop")},
                                            empty_path_exposes_text_interface=TEXT in path_entry["interfaces"]))
            (OUT / "accessibility-summary.json").write_text(json.dumps(summary, indent=2, ensure_ascii=False) + "\n")
        finally:
            for p in reversed(PROCESSES):
                if p.poll() is None:
                    p.terminate()
            for p in reversed(PROCESSES):
                try:
                    p.wait(timeout=8)
                except subprocess.TimeoutExpired:
                    p.kill()
                    p.wait()
            for f in LOGS:
                f.close()


proof()
# Independent real CLI reopen verifies fixture was not authored via accessibility
# navigation, and that the saved checkpoint opens stopped.
requests = [("campaign.open", dict(path=str(PACKAGE), expectedRevision=0)),
            ("npc.get", dict(npcId=GUIDE)), ("presentation.status", {}), ("presentation.live", {})]
rows = [json.loads(line) for line in subprocess.check_output(
    [HOST, "run"], text=True, input="".join(json.dumps(dict(method=m, params=p)) + "\n" for m, p in requests)).splitlines()]
assert all("result" in row for row in rows), rows
npc = rows[1]["result"]["npc"]
assert npc["notes"][0]["children"][0]["text"] == PRIVATE[1]
assert npc["presentation"]["gmReference"]["secrets"] == PRIVATE[2]
assert npc["presentation"]["relationships"] == [{"targetId": HIDDEN, "label": PRIVATE[3]}]
assert npc["presentation"]["playerDescription"] == PUBLIC_DESCRIPTION
assert rows[2]["result"]["status"] == "stopped" and rows[3]["result"] is None
print("Actual Linux AT-SPI GM names/focus/disabled, actions, player-only tree and Stop verified:", OUT)
