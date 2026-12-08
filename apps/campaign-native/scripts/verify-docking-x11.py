#!/usr/bin/python3
"""Actual cross-pane GM docking with real pointer input and fresh host readback over private X11.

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
            initial=snapshot(access,gm_ref,"initial")
            path=pick(initial,"open-path")
            assert call(access,tuple(path["ref"]),COMPONENT,"GrabFocus")[0]
            wait(lambda:FOCUSED in state(access,tuple(path["ref"])))
            xdo("type","--delay",4,PACKAGE)
            do_click(access,pick(walk(access,gm_ref),"open-campaign"))
            wait(lambda:wire_count("campaign.open")==1)
            time.sleep(.6)
            do_click(access,pick(walk(access,gm_ref),"npc-0"))
            time.sleep(.7)
            do_click(access,pick(walk(access,gm_ref),"npc-1"))
            time.sleep(.7)
            def tab(rows,name):
                return next(r for r in rows if r["id"].startswith("t-tab-") and r["name"]==name)
            def pane_for(rows,tab_row):
                index=rows.index(tab_row)
                for row in reversed(rows[:index]):
                    if row["depth"]<tab_row["depth"] and row["id"].startswith("pane-") and row["id"].endswith("-tabs-list"):
                        return int(row["id"].split("-")[1])
                raise AssertionError("tab pane missing")
            def extent(row):
                return call(access,tuple(row["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
            def move_to(x,y):
                xdo("mousemove","--sync",round(x),round(y))
                time.sleep(.14)
            def drag(name,target_name,edge,expected,preview_name,cancel=False,resize_cancel=False):
                rows=walk(access,gm_ref)
                source=tab(rows,name)
                target=tab(rows,target_name)
                source_pane=pane_for(rows,source)
                target_pane=pane_for(rows,target)
                sx,sy,sw,sh=extent(source)
                x,y,w,h=extent(pick(rows,f"pane-{target_pane}-viewport"))
                assert w>100 and h>100,(x,y,w,h)
                goal={"center":(x+w/2,y+h/2),"left":(x+8,y+h/2),"right":(x+w-8,y+h/2)}[edge]
                before=wire_count("workspace.apply",sent=True)
                move_to(sx+sw*.35,sy+sh/2)
                xdo("mousedown",1)
                time.sleep(.12)
                # Detach vertically first, then follow a real pointer path
                # to the target pane body in screen coordinates.
                move_to(sx+sw*.35,sy+sh/2+65)
                for i in range(1,8):
                    a=i/7
                    move_to((sx+sw*.35)*(1-a)+goal[0]*a,(sy+sh/2+65)*(1-a)+goal[1]*a)
                wait(lambda:any(r["id"]==f"pane-{target_pane}-focus-state" and r["name"]==expected for r in walk(access,gm_ref)))
                assert wire_count("workspace.apply",sent=True)==before,"hover mutated workspace"
                snapshot(access,gm_ref,preview_name);capture(gm_wid,preview_name)
                if cancel or resize_cancel:
                    if resize_cancel:
                        xdo("windowsize",gm_wid,1500,1400)
                        time.sleep(.5)
                    else:
                        xdo("key","Escape")
                    time.sleep(.2)
                    xdo("mouseup",1)
                    time.sleep(.5)
                    assert wire_count("workspace.apply",sent=True)==before,"canceled drag mutated workspace"
                    if resize_cancel:
                        xdo("windowsize",gm_wid,1600,1500)
                        time.sleep(.5)
                else:
                    xdo("mouseup",1)
                    wait(lambda:wire_count("workspace.apply")==before+1)
                    time.sleep(.6)
                return source_pane,target_pane
            initial_tabs=walk(access,gm_ref)
            assert pane_for(initial_tabs,tab(initial_tabs,PUBLIC_NAME))==pane_for(initial_tabs,tab(initial_tabs,"Second Guide"))
            # Existing same-strip reorder must remain one guarded Move; no
            # tear preview or second cross-pane command on release.
            a=tab(initial_tabs,PUBLIC_NAME);b=tab(initial_tabs,"Second Guide")
            ax,ay,aw,ah=extent(a);bx,by,bw,bh=extent(b)
            before=wire_count("workspace.apply",sent=True)
            move_to(bx+bw*.4,by+bh/2);xdo("mousedown",1);time.sleep(.12)
            for fraction in [.25,.5,.75,1.]:
                move_to((bx+bw*.4)*(1-fraction)+(ax+5)*fraction,by+bh/2)
            assert wire_count("workspace.apply",sent=True)==before
            xdo("mouseup",1);wait(lambda:wire_count("workspace.apply")==before+1);time.sleep(.6)
            reordered=snapshot(access,gm_ref,"same-strip-reorder")
            assert reordered.index(tab(reordered,"Second Guide"))<reordered.index(tab(reordered,PUBLIC_NAME))
            drag("Second Guide",PUBLIC_NAME,"right","Dock →","edge-right-preview")
            split=snapshot(access,gm_ref,"split-right")
            assert pane_for(split,tab(split,PUBLIC_NAME))!=pane_for(split,tab(split,"Second Guide"))
            capture(gm_wid,"split-right")
            drag("Second Guide",PUBLIC_NAME,"center","Dock here","center-preview")
            merged=snapshot(access,gm_ref,"merged")
            assert pane_for(merged,tab(merged,PUBLIC_NAME))==pane_for(merged,tab(merged,"Second Guide"))
            capture(gm_wid,"merged")
            drag("Second Guide",PUBLIC_NAME,"left","Dock ←","edge-left-cancel",cancel=True)
            canceled=snapshot(access,gm_ref,"canceled")
            assert pane_for(canceled,tab(canceled,PUBLIC_NAME))==pane_for(canceled,tab(canceled,"Second Guide"))
            drag("Second Guide",PUBLIC_NAME,"left","Dock ←","edge-resize-cancel",resize_cancel=True)
            drag("Second Guide",PUBLIC_NAME,"left","Dock ←","edge-left-preview")
            final=snapshot(access,gm_ref,"split-left")
            assert pane_for(final,tab(final,PUBLIC_NAME))!=pane_for(final,tab(final,"Second Guide"))
            capture(gm_wid,"split-left")
            assert not any(window(title) for title in ["Player preview","Player projector"])
            assert wire_count("workspace.apply",sent=True)==wire_count("workspace.apply")==6
            assert all(not wire_count(m,sent=True) for m in ["presentation.stage","presentation.play","presentation.pause","presentation.tabs.apply","npc.update","campaign.save"])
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
requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("workspace.status",{}),("presentation.status",{}),("presentation.live",{})]
rows=[json.loads(line) for line in subprocess.check_output([HOST,"run"],text=True,input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)).splitlines()]
assert all("result" in r for r in rows),rows
tree=rows[1]["result"]["state"]["working"]["tree"]
assert tree["kind"]=="split" and tree["axis"]=="horizontal"
assert tree["first"]["tabs"][0]["destination"]["recordId"]==HIDDEN
assert tree["second"]["tabs"][0]["destination"]["recordId"]==GUIDE
assert rows[2]["result"]["status"]=="stopped" and rows[2]["result"]["liveSelection"]=={"kind":"blank"} and rows[3]["result"] is None
print("Actual X11 center move and left/right split previews, cancel and exact persisted workspace verified:",OUT)
