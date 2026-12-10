#!/usr/bin/python3
"""Independent native GM/Presenter shell and v25 navigation proof over private X11 + AT-SPI.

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
from presenter_mode_proof import return_gm_after_play, wait_mode

APP = Path(__file__).resolve().parent.parent
HOST = Path(os.environ.get("CAMPAIGN_HOST", APP.parent.parent / "target/debug/campaign")).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()
assert sys.argv[2:] in ([], ["--port-save-shortcut"]), "unexpected shell verifier argument"
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) >= 2 else Path(tempfile.mkdtemp(prefix="native-a11y-proof-"))
OUT.mkdir(parents=True, exist_ok=True)
PACKAGE = Path(tempfile.mkdtemp(prefix="synthetic-", dir=OUT)) / "synthetic.campaign"
WIRE = OUT / "wire.jsonl"
SAVE_SHORTCUT = "--port-save-shortcut" in sys.argv[2:] or os.environ.get("CAMPAIGN_PORT_SAVE_SHORTCUT") == "1"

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
        hidden = edit("npc.create", name="Second Guide")["npc"]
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


def do_click(connection, row):
    assert row["name"], row
    assert row["role"] in (BUTTON,62) and ENABLED in row["states"] and "click" in row.get("actions", []), row
    index = row["actions"].index("click")
    assert call(connection, tuple(row["ref"]), ACTION, "DoAction", GLib.Variant("(i)", (index,)))[0]


def snapshot(connection, ref, name):
    rows = wait(lambda: walk(connection, ref))
    (OUT / (name + ".json")).write_text(json.dumps(rows, indent=2, ensure_ascii=False) + "\n")
    return rows


def wait(fn, seconds=15):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        try:
            if value := fn():
                return value
        except GLib.Error as error:
            # Native Rune rebuilds accessible children during accepted host
            # transitions. Only retry the read-only observation of vanished
            # object paths; never repeat an attempted UI action or mutation.
            if not any(name in str(error) for name in (
                "org.freedesktop.DBus.Error.UnknownObject",
                "org.freedesktop.DBus.Error.UnknownInterface",
            )):
                raise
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
            def gm_rows():
                return wait(lambda: walk(access, gm_ref))

            def ready_row(key):
                found = [r for r in walk(access, gm_ref) if r["id"] == key]
                assert len(found) <= 1, (key, found)
                if found and ENABLED in found[0]["states"] and "click" in found[0].get("actions", []):
                    return found[0]
                return None

            def click(key):
                # Retry only a complete read-only tree until the correct
                # action is enabled, then invoke once with no action retry.
                do_click(access, wait(lambda: ready_row(key)))
            time.sleep(.4)
            initial = snapshot(access, gm_ref, "gm-initial")
            for key in ["play","pause","resume","stop"]:
                disabled=pick(initial,key)
                assert ENABLED not in disabled["states"] and ACTION not in disabled["interfaces"], disabled
            path_entry=pick(initial,"open-path")
            assert call(access,tuple(path_entry["ref"]),COMPONENT,"GrabFocus")[0]
            wait(lambda:FOCUSED in state(access,tuple(path_entry["ref"])))
            xdo("type","--delay",4,PACKAGE)
            xdo("key","F1")
            time.sleep(.2)
            assert not any(r["id"]=="keyboard-help-close" for r in gm_rows())
            click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1)
            time.sleep(.6)
            click("npc-0")
            wait(lambda:wire_count("npc.get")>=2)
            time.sleep(.6)
            gm=snapshot(access,gm_ref,"gm-mode")
            assert pick(gm,"npc-0")["name"]==PUBLIC_NAME
            assert pick(gm,"shell-mode-gm")["role"]==62 and 20 in pick(gm,"shell-mode-gm")["states"]
            assert not any(r["id"]=="presenter-nav-back" for r in gm)
            capture(gm_wid,"gm-mode")
            # Keyboard help and Escape use actual late GM key handling.
            mode_button=pick(gm,"shell-mode-gm")
            assert call(access,tuple(mode_button["ref"]),COMPONENT,"GrabFocus")[0]
            wait(lambda:FOCUSED in state(access,tuple(mode_button["ref"])))
            xdo("key","F1")
            time.sleep(.4)
            help_rows=snapshot(access,gm_ref,"gm-help")
            assert any(r["id"]=="keyboard-help-close" for r in help_rows)
            xdo("key","Escape")
            time.sleep(.4)
            assert not any(r["id"]=="keyboard-help-close" for r in gm_rows())
            if SAVE_SHORTCUT:
                # Actual Linux primary shortcut counterpart to the pure Mac
                # chord tests. An editor keeps its key; only the explicit
                # shell action outside focused text may dispatch Save.
                editor = pick(gm_rows(), "open-path")
                assert call(access, tuple(editor["ref"]), COMPONENT, "GrabFocus")[0]
                wait(lambda: FOCUSED in state(access, tuple(editor["ref"])))
                xdo("key", "ctrl+s")
                time.sleep(.5)
                assert wire_count("campaign.save", sent=True) == 0
                button = pick(gm_rows(), "shell-mode-gm")
                assert call(access, tuple(button["ref"]), COMPONENT, "GrabFocus")[0]
                wait(lambda: FOCUSED in state(access, tuple(button["ref"])))
                xdo("key", "ctrl+s")
                wait(lambda: wire_count("campaign.save") == 1)
                assert wire_count("campaign.save", sent=True) == 1
                capture(gm_wid, "guarded-keyboard-save")
            # Explicit stage/play/pause remains available in GM mode.
            click("stage-npc")
            wait(lambda:wire_count("presentation.stage")==1)
            click("play")
            wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"))
            player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            xdo("windowactivate","--sync",gm_wid)
            wait_mode(access,gm_ref,"presenter")
            capture(gm_wid,"automatic-presenter-after-play")
            click("pause")
            wait(lambda:wire_count("presentation.pause")==1)
            time.sleep(.5)
            def player_name(expected):
                ref=native_windows(access,app_ref).get("Player preview")
                if not ref:return False
                return any(row["id"]=="public-name" and row["name"]==expected for row in walk(access,ref))
            def capture_player(name,expected):
                xdo("windowraise",player_wid)
                xdo("windowactivate","--sync",player_wid)
                wait(lambda:player_name(expected))
                time.sleep(.35)
                capture(player_wid,name)
                assert int(run(env,"identify","-format","%k",OUT/(name+".png")))>16,"Player screenshot blank"
                xdo("windowactivate","--sync",gm_wid)
            capture_player("held-player",PUBLIC_NAME)
            # Explicit return to GM after the acknowledged automatic entry.
            # It must be a local mode choice, not a host workspace mutation.
            baseline={m:wire_count(m,sent=True) for m in ["presentation.stage","presentation.tabs.apply","workspace.apply","presentation.play","presentation.pause"]}
            return_gm_after_play(access,gm_ref)
            assert all(wire_count(m,sent=True)==n for m,n in baseline.items())
            # Mode transition is local only; navigation query is read-only.
            prior_nav_reads=wire_count("presentation.tabs.navigation")
            click("shell-mode-presenter")
            wait(lambda:wire_count("presentation.tabs.navigation")>prior_nav_reads)
            time.sleep(.6)
            assert all(wire_count(m,sent=True)==n for m,n in baseline.items())
            mode=snapshot(access,gm_ref,"presenter-mode")
            assert not any(r["id"]=="npc-0" for r in mode)
            assert pick(mode,"shell-mode-presenter")["role"]==62 and 20 in pick(mode,"shell-mode-presenter")["states"]
            assert pick(mode,"presenter-source-0")["name"]==PUBLIC_NAME
            assert ENABLED not in pick(mode,"presenter-nav-back")["states"]
            capture(gm_wid,"presenter-mode")
            # Retain First as an explicit tab, then stage and retain Second.
            click("presenter-tab-open")
            wait(lambda:wire_count("presentation.tabs.apply")==1)
            time.sleep(.8)
            click("presenter-source-1")
            wait(lambda:wire_count("presentation.stage")==2)
            time.sleep(.6)
            click("presenter-tab-open")
            wait(lambda:wire_count("presentation.tabs.apply")==2)
            time.sleep(.8)
            # Back via actual keyboard (Linux Alt+Left), Forward via AT-SPI.
            xdo("windowactivate","--sync",gm_wid)
            xdo("key","Alt_L+Left")
            wait(lambda:wire_count("presentation.tabs.apply")==3)
            time.sleep(.7)
            click("presenter-nav-forward")
            wait(lambda:wire_count("presentation.tabs.apply")==4)
            time.sleep(.7)
            # Close Second tab and explicitly reopen with monotonic fresh ID.
            click("presenter-tab-close-2")
            wait(lambda:wire_count("presentation.tabs.apply")==5)
            time.sleep(.8)
            click("presenter-nav-reopen")
            wait(lambda:wire_count("presentation.tabs.apply")==6)
            time.sleep(.8)
            history=snapshot(access,gm_ref,"presenter-history")
            assert any(r["id"]=="presenter-tab-activate-3" for r in history)
            assert not any(r["id"]=="presenter-tab-activate-2" for r in history)
            capture(gm_wid,"presenter-history")
            capture_player("held-after-history",PUBLIC_NAME)
            same=subprocess.run(["compare","-metric","AE",str(OUT/"held-player.png"),str(OUT/"held-after-history.png"),"null:"],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
            assert same.returncode==0,(same.stderr,same.stdout)
            before_return={m:wire_count(m,sent=True) for m in ["presentation.tabs.apply","presentation.stage","workspace.apply"]}
            click("shell-mode-gm")
            time.sleep(.8)
            returned=snapshot(access,gm_ref,"gm-return")
            assert pick(returned,"npc-0")["name"]==PUBLIC_NAME
            assert not any(r["id"]=="presenter-nav-back" for r in returned)
            assert all(wire_count(m,sent=True)==n for m,n in before_return.items())
            capture(gm_wid,"gm-return")
            click("resume")
            wait(lambda:wire_count("presentation.resume")==1)
            xdo("windowraise",player_wid)
            xdo("windowactivate","--sync",player_wid)
            wait(lambda:player_name("Second Guide"))
            player_ref=native_windows(access,app_ref)["Player preview"]
            player=snapshot(access,player_ref,"resumed-player")
            assert pick(player,"public-name")["name"]=="Second Guide"
            assert all(token not in json.dumps(player) for token in PRIVATE+[str(PACKAGE),GUIDE,HIDDEN])
            capture_player("resumed-player","Second Guide")
            xdo("windowactivate","--sync",gm_wid)
            click("shell-mode-presenter")
            wait_mode(access,gm_ref,"presenter")
            click("stop")
            wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            wait_mode(access,gm_ref,"gm")
            capture(gm_wid,"automatic-gm-after-stop")
            assert not wire_count("npc.update",sent=True)
            assert wire_count("campaign.save", sent=True) == int(SAVE_SHORTCUT)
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
# Independent real CLI reopen verifies saved Presenter navigation and unchanged GM record.
requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("npc.get",dict(npcId=GUIDE)),("presentation.status",{}),("presentation.tabs.navigation",{}),("presentation.live",{})]
rows=[json.loads(line) for line in subprocess.check_output([HOST,"run"],text=True,input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)).splitlines()]
assert all("result" in row for row in rows),rows
npc=rows[1]["result"]["npc"]
assert npc["notes"][0]["children"][0]["text"]==PRIVATE[1]
assert npc["presentation"]["gmReference"]["secrets"]==PRIVATE[2]
status=rows[2]["result"]
assert status["status"]=="stopped" and rows[4]["result"] is None
assert status["liveSelection"]=={"kind":"npc","npcId":HIDDEN}
assert status["tabs"]["activeTabId"]==3
assert [t["id"] for t in status["tabs"]["tabs"]]==[1,3]
assert rows[3]["result"]["presentationRevision"]==status["presentationRevision"]
print("Actual X11 AT-SPI independent GM/Presenter mode, keyboard navigation and held player readback verified:",OUT)
