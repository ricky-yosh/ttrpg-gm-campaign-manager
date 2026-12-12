#!/usr/bin/python3
"""Independent native GM command/layout palette actual private X11 and AT-SPI proof.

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

# Owned synthetic host relay: log exact request identities and response envelopes.
if os.environ.get("CAMPAIGN_PALETTE_PROXY"):
    host=os.environ["CAMPAIGN_REAL_HOST"]
    child=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    try:
        with open(os.environ["CAMPAIGN_PALETTE_WIRE"],"w",buffering=1) as log:
            for line in sys.stdin:
                req=json.loads(line);log.write(json.dumps({"method":req["method"],"phase":"sent","params":req["params"]})+"\n")
                child.stdin.write(line);child.stdin.flush();response=child.stdout.readline()
                if not response:break
                row=json.loads(response)
                # Hold only a selected real elapsed acknowledgement, never an authoring RPC.
                arm=Path(os.environ["CAMPAIGN_PALETTE_WIRE"]).parent/"hold-heartbeat"
                release=arm.with_name("release-heartbeat")
                if req["method"]=="presentation.heartbeat" and arm.exists():
                    deadline=time.monotonic()+30
                    while not release.exists():
                        assert time.monotonic()<deadline, "heartbeat release timed out"
                        time.sleep(.025)
                    arm.unlink()
                log.write(json.dumps({"method":req["method"],"phase":"ack","ok":"result" in row,"result":row.get("result")})+"\n")
                sys.stdout.write(response);sys.stdout.flush()
    finally:
        child.stdin.close();child.wait(timeout=8)
    sys.exit()

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play

APP = Path(__file__).resolve().parent.parent
HOST = Path(os.environ.get("CAMPAIGN_HOST", APP.parent.parent / "target/debug/campaign")).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) == 2 else Path(tempfile.mkdtemp(prefix="native-a11y-proof-"))
OUT.mkdir(parents=True, exist_ok=True)
PACKAGE = Path(tempfile.mkdtemp(prefix="synthetic-", dir=OUT)) / "synthetic.campaign"
WIRE = OUT / "wire.jsonl"

PRIVATE=["PRIVATE_PALETTE_CAMPAIGN", "PRIVATE_PALETTE_NOTE", "PRIVATE_PALETTE_REF"]
PUBLIC="A Guide"

def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            row=json.loads(p.stdout.readline());assert "result" in row,row
            r=row["result"];rev=r.get("revision",rev) if isinstance(r,dict) else rev;return r
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name=PRIVATE[0])["campaign"]["id"]
        npc=edit("npc.create",name=PUBLIC)["npc"]
        npc["notes"]=[{"type":"p","children":[{"text":PRIVATE[1]}]}];npc["presentation"]["gmReference"]["secrets"]=PRIVATE[2];npc["presentation"]["playerDescription"]="Public guide."
        npc=edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],notes=npc["notes"])["npc"]
        north=edit("location.create",name="North Pass")["location"];south=edit("location.create",name="South Pass")["location"]
        a=edit("location.create",name="Twin Lantern",parentId=north["id"])["location"];b=edit("location.create",name="Twin Lantern",parentId=south["id"])["location"]
        twin=edit("npc.create",name="Twin Lantern")["npc"]
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action);return ws
        default=ws["state"]["activeLayout"]
        act(dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=npc["id"]),paneId=None));act(dict(kind="saveLayout"))
        alpha=act(dict(kind="createLayout",name="Alpha prep"))["state"]["activeLayout"]
        beta=act(dict(kind="createLayout",name="Beta prep"))["state"]["activeLayout"]
        act(dict(kind="switchLayout",layoutId=default))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,npc,a,b,twin,baseline,default,alpha,beta
CID,NPC,NORTH,SOUTH,TWIN,BASELINE,DEFAULT,ALPHA,BETA=seed()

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
            if value := fn(): return value
        except (GLib.Error, AssertionError, KeyError, IndexError, json.JSONDecodeError): pass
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
            x = launch(env, [xvfb, "-displayfd", "1", "-screen", "0", "2500x1640x24", "-nolisten", "tcp", "-ac"],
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST),
                       CAMPAIGN_PALETTE_PROXY="1", CAMPAIGN_PALETTE_WIRE=str(WIRE))
            native = launch(env, [NATIVE, str(PACKAGE)], stdout=open_log("native.log"), stderr=subprocess.STDOUT)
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
            def rows():return wait(lambda:walk(access,gm_ref))
            def light_rows():
                found=[]
                def descend(ref):
                    p=properties(access,ref,A)
                    found.append(dict(ref=ref,id=p.get("AccessibleId",""),name=p.get("Name","")))
                    for child in children(access,ref):descend(child)
                descend(gm_ref)
                return found
            def keyed(key):return wait(lambda:node(access,tuple(pick(light_rows(),key)["ref"])))
            def focused(key):return FOCUSED in keyed(key)["states"]
            def focus(key):
                xdo("windowactivate","--sync",gm_wid)
                def grab():
                    r=keyed(key)
                    if FOCUSED in r["states"]:return True
                    assert call(access,tuple(r["ref"]),COMPONENT,"GrabFocus")[0]
                    return focused(key)
                wait(grab)
            def fresh_elapsed_ack():
                # A palette may remain mounted during the elapsed worker.
                # Synchronize one authoritative gesture to a fresh real ACK,
                # then re-read the exact enabled target; never retry a click.
                assert not (OUT/"hold-heartbeat").exists()
                count=wire_count("presentation.heartbeat")
                wait(lambda:wire_count("presentation.heartbeat")>count
                    and wire_count("presentation.heartbeat",sent=True)==wire_count("presentation.heartbeat"))
            def click(key):
                if key.startswith("palette-") and key!="palette-stop":
                    fresh_elapsed_ack()
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                do_click(access,r)
            def exists(key):return any(r["id"]==key for r in rows())
            def settled():
                # Local palette triggers remain enabled during elapsed-only work.
                # Readiness for authoritative actions is a stricter condition.
                return wait(lambda:exists("layout-switcher-open")
                    and ENABLED in keyed("layout-switcher-open")["states"]
                    and ENABLED in keyed("shell-mode-gm")["states"]
                    and wire_count("presentation.heartbeat",sent=True)==wire_count("presentation.heartbeat"))
            def wire():return [json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            def actions(): return [r["params"]["action"] for r in wire() if r["phase"]=="sent" and r["method"]=="workspace.apply"]
            def after_action(before):
                wait(lambda:wire_count("workspace.apply")==before+1);settled()
                assert wire_count("workspace.apply",sent=True)==before+1
            def open_palette(kind="layout"):
                settled();focus("layout-switcher-open" if kind=="layout" else "command-search-open");xdo("key","ctrl+shift+l" if kind=="layout" else "ctrl+k");wait(lambda:exists("palette-input") and focused("palette-input"))
            def type_text(value):
                xdo("type","--delay","20",value)
            def replace(value):
                focus("palette-input");xdo("key","ctrl+a");type_text(value)
            def find_result(name):
                candidates=[r for r in light_rows() if r["id"].startswith("palette-result-") and name in r["name"]]
                assert len(candidates)<=1,(name,candidates)
                if candidates:
                    row=node(access,tuple(candidates[0]["ref"]))
                    if ENABLED in row["states"]:return row
            def select_result(name):
                fresh_elapsed_ack()
                item=wait(lambda:r if (r:=find_result(name)) and ENABLED in r["states"] else None);do_click(access,item)
            def choose_highlighted(name):
                fresh_elapsed_ack()
                row=wait(lambda:r if (r:=find_result(name)) and 20 in r["states"] else None)
                assert row and focused("palette-input")
                xdo("key","Return")
            def search(value,name):
                open_palette("search");type_text(value);wait(lambda:find_result(name));
                before=wire_count("workspace.apply");select_result(name);after_action(before)
            def manager():
                open_palette();type_text("manage");wait(lambda:find_result("Manage layouts"));choose_highlighted("Manage layouts");wait(lambda:exists("palette-save-as") and focused("palette-input"))
            def choose_layout(name):
                open_palette();type_text(name);wait(lambda:find_result(name));choose_highlighted(name)
            wait(lambda:exists("open-campaign") and ENABLED in keyed("open-campaign")["states"])
            click("open-campaign");wait(lambda:wire_count("campaign.open")==1);settled()
            # Focused rich text/ordinary editor cannot activate global chords.
            click("npc-edit");wait(lambda:exists("description-field") and ENABLED in keyed("description-field")["states"]);focus("description-field");xdo("key","ctrl+k");time.sleep(.25);assert not exists("palette-input")
            xdo("key","ctrl+shift+l");time.sleep(.25);assert not exists("palette-input")
            focus("shell-mode-gm");xdo("key","F1");wait(lambda:exists("keyboard-help-close"));help_rows=snapshot(access,gm_ref,"keyboard-help");assert "global search" in json.dumps(help_rows).lower() and "layout switcher" in json.dumps(help_rows).lower();xdo("key","Escape");settled()
            # Hold current public guide while all palette operations run.
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1);wait(lambda:ENABLED in keyed("play")["states"]);click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"));xdo("windowmove",player_wid,1720,70);player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            xdo("windowactivate","--sync",gm_wid);return_gm_after_play(access,gm_ref);wait(lambda:ENABLED in keyed("pause")["states"]);click("pause");wait(lambda:wire_count("presentation.pause")==1);settled()
            def held_capture(name):
                xdo("windowraise",player_wid);xdo("windowactivate","--sync",player_wid);wait(lambda:pick(walk(access,player_ref),"public-name")["name"]==PUBLIC);time.sleep(.2);capture(player_wid,name);assert int(run(env,"identify","-format","%k",OUT/(name+".png")))>16;xdo("windowactivate","--sync",gm_wid)
            held_capture("held-before")
            # Keyboard layout filtering and highlighted choice: exact Beta.
            before=wire_count("workspace.apply");open_palette();type_text("prep");wait(lambda:find_result("Alpha prep") and find_result("Beta prep"));snapshot(access,gm_ref,"layout-filter");capture(gm_wid,"layout-filter");xdo("key","Down");choose_highlighted("Beta prep");after_action(before);assert actions()[-1]==dict(kind="switchLayout",layoutId=BETA,disposition=None)
            # Read-only command/global query cancellation; no layout action.
            def extents(key):
                r=keyed(key);return call(access,tuple(r["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(1,)))[0]
            settled()
            check_rect_before=extents("check-host-state")
            workspace_y_before=extents("workspace-reopen")[1]
            shell_y_before=extents("shell-mode-gm")[1]
            wait(lambda:ENABLED in keyed("check-host-state")["states"] and wire_count("presentation.heartbeat",sent=True)==wire_count("presentation.heartbeat"))
            before_check_subscriptions=wire_count("state.subscribe",sent=True)
            capture(gm_wid,"heartbeat-host-check-idle")
            def stable_heartbeat_geometry():
                assert extents("check-host-state")==check_rect_before
                assert extents("workspace-reopen")[1]==workspace_y_before
                assert extents("shell-mode-gm")[1]==shell_y_before
            before=wire_count("workspace.apply");open_palette("search");type_text("Twin Lantern");wait(lambda:find_result("South Pass") and find_result("North Pass"));snapshot(access,gm_ref,"duplicate-search");capture(gm_wid,"duplicate-search");(OUT/"hold-heartbeat").touch();xdo("key","Escape");dismissed=wait(lambda:rs if (rs:=rows()) and [r["id"] for r in rs if FOCUSED in r["states"]]==["command-search-open"] and ENABLED in pick(rs,"command-search-open")["states"] else None);(OUT/"search-dismissed.json").write_text(json.dumps(dismissed,indent=2))
            wait(lambda:wire_count("presentation.heartbeat",sent=True)>wire_count("presentation.heartbeat") and ENABLED in keyed("shell-mode-gm")["states"])
            stable_heartbeat_geometry()
            wait(lambda:ENABLED not in keyed("check-host-state")["states"] and wire_count("presentation.heartbeat",sent=True)>wire_count("presentation.heartbeat"))
            capture(gm_wid,"heartbeat-host-check-held")
            assert wire_count("state.subscribe",sent=True)==before_check_subscriptions
            # Across the deliberately held checkpoint, the Search trigger is
            # the sole focus owner and Stop stays available. No refocusing.
            focus_frames=[]
            for _ in range(12):
                rs=rows();focus_keys=[r["id"] for r in rs if FOCUSED in r["states"]]
                focus_frames.append(focus_keys)
                assert focus_keys==["command-search-open"],focus_frames
                assert ENABLED in pick(rs,"command-search-open")["states"] and ENABLED in pick(rs,"layout-switcher-open")["states"]
                assert ENABLED in pick(rs,"shell-mode-gm")["states"] and ENABLED in pick(rs,"stop")["states"]
                assert ENABLED not in pick(rs,"check-host-state")["states"]
                time.sleep(.1)
            # Reopen from that same focus while held; local text may be
            # entered but query and workspace commands require authority.
            queries=wire_count("record.search",sent=True);writes=wire_count("workspace.apply",sent=True)
            xdo("key","ctrl+k");wait(lambda:exists("palette-input") and focused("palette-input"))
            type_text("Twin Lantern");time.sleep(.6);xdo("key","Return");time.sleep(.25)
            assert wire_count("record.search",sent=True)==queries and wire_count("workspace.apply",sent=True)==writes
            snapshot(access,gm_ref,"heartbeat-local-palette");capture(gm_wid,"heartbeat-local-palette")
            xdo("key","Escape");wait(lambda:[r["id"] for r in rows() if FOCUSED in r["states"]]==["command-search-open"])
            assert wire_count("presentation.heartbeat",sent=True)>wire_count("presentation.heartbeat")
            (OUT/"release-heartbeat").touch();settled()
            stable_heartbeat_geometry()
            wait(lambda:ENABLED in keyed("check-host-state")["states"] and wire_count("presentation.heartbeat",sent=True)==wire_count("presentation.heartbeat"))
            assert wire_count("state.subscribe",sent=True)==before_check_subscriptions
            capture(gm_wid,"heartbeat-host-check-restored")
            (OUT/"heartbeat-host-check-geometry.json").write_text(json.dumps(dict(check_rect=check_rect_before,workspace_y=workspace_y_before,shell_y=shell_y_before,unchanged_subscriptions=before_check_subscriptions),indent=2))
            for _ in range(5):
                rs=rows();focus_keys=[r["id"] for r in rs if FOCUSED in r["states"]]
                focus_frames.append(focus_keys);assert focus_keys==["command-search-open"],focus_frames
                time.sleep(.1)
            (OUT/"heartbeat-exclusive-focus.json").write_text(json.dumps(focus_frames,indent=2));assert wire_count("workspace.apply")==before
            search("Twin Lantern","South Pass");assert actions()[-1]["destination"]["recordId"]==SOUTH["id"]
            # Dirty named layout: keep editing, then discard and switch.
            before=wire_count("workspace.apply");choose_layout("Alpha");wait(lambda:exists("palette-confirm-cancel"));assert "Alpha prep" in keyed("palette-confirm-label")["name"];capture(gm_wid,"dirty-switch");click("palette-confirm-cancel");wait(lambda:focused("palette-input"));xdo("key","Escape");settled();assert wire_count("workspace.apply")==before
            choose_layout("Alpha");wait(lambda:exists("palette-confirm-discard"));click("palette-confirm-discard");after_action(before);assert actions()[-1]["disposition"]=="discard"
            search("Twin Lantern","North Pass");assert actions()[-1]["destination"]["recordId"]==NORTH["id"]
            before=wire_count("workspace.apply");choose_layout("Beta");wait(lambda:exists("palette-confirm-save"));click("palette-confirm-save");after_action(before);assert actions()[-1]["disposition"]=="save"
            before=wire_count("workspace.apply");choose_layout("Alpha");after_action(before);assert actions()[-1]["layoutId"]==ALPHA
            # Local duplicate validation and separate Save As.
            manager();before=wire_count("workspace.apply");replace("beta PREP");click("palette-save-as");wait(lambda:exists("palette-error"));assert "already in use" in keyed("palette-error")["name"];assert wire_count("workspace.apply")==before;snapshot(access,gm_ref,"duplicate-name");capture(gm_wid,"duplicate-name");replace("Gamma prep");click("palette-save-as");after_action(before);assert actions()[-1]==dict(kind="saveLayoutAs",name="Gamma prep")
            # Global command creates a new named layout.
            before=wire_count("workspace.apply");open_palette("search");type_text("create new layout");wait(lambda:find_result("Create new layout"));select_result("Create new layout");wait(lambda:exists("palette-create"));replace("Delta prep");click("palette-create");after_action(before);assert actions()[-1]["kind"]=="createLayout" and actions()[-1]["name"]=="Delta prep"
            search("Twin Lantern","South Pass")
            manager();before=wire_count("workspace.apply");click("palette-revert");wait(lambda:exists("palette-confirm-yes"));assert "Delta prep" in keyed("palette-confirm-label")["name"];click("palette-confirm-cancel");assert wire_count("workspace.apply")==before;click("palette-revert");wait(lambda:exists("palette-confirm-yes"));click("palette-confirm-yes");after_action(before);assert actions()[-1]==dict(kind="revertLayout")
            search("Twin Lantern","North Pass");manager();before=wire_count("workspace.apply");click("palette-save");wait(lambda:exists("palette-confirm-yes"));assert "Delta prep" in keyed("palette-confirm-label")["name"];click("palette-confirm-yes");after_action(before);assert actions()[-1]==dict(kind="saveLayout")
            manager();delete=next(r for r in rows() if r["id"].startswith("palette-delete-") and "Gamma prep" in r["name"]);before=wire_count("workspace.apply");click(delete["id"]);wait(lambda:exists("palette-confirm-yes"));assert "Gamma prep" in keyed("palette-confirm-label")["name"];click("palette-confirm-cancel");assert wire_count("workspace.apply")==before;click(delete["id"]);wait(lambda:exists("palette-confirm-yes"));click("palette-confirm-yes");after_action(before);assert actions()[-1]["kind"]=="deleteLayout"
            held_capture("held-after");same=subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"held-after.png"),"null:"],env=env,text=True,capture_output=True);assert same.returncode==0,(same.stdout,same.stderr)
            public=snapshot(access,player_ref,"held-player-tree");assert all(c not in json.dumps(public) for c in PRIVATE+[CID,NPC["id"],str(PACKAGE)])
            # Stop remains directly available even with palette active.
            open_palette();click("palette-stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"));settled()
            assert all(r["ok"] for r in wire() if r["phase"]=="ack"),wire()
        except Exception:
            try:
                snapshot(access,gm_ref,"failed-state")
                capture(gm_wid,"failed-state")
            except Exception:pass
            raise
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
rr=[json.loads(l)["result"] for l in subprocess.check_output([HOST,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests),text=True).splitlines()]
assert rr[0]["campaign"]==BASELINE and rr[2]["status"]=="stopped" and rr[3] is None
w=rr[1];assert {l["name"] for l in w["state"]["layouts"]}=={"Default","Alpha prep","Beta prep","Delta prep"}
assert w["state"]["working"]["tree"]["tabs"][-1]["destination"]["recordId"]==NORTH["id"] and not w["layoutDirty"]
rows=[json.loads(x) for x in WIRE.read_text().splitlines()];sent=[r for r in rows if r["phase"]=="sent"]; methods=[r["method"] for r in sent]
for a,b in zip(rows[::2],rows[1::2],strict=True):
    if a["method"]=="recovery.autoCheckpoint":
        assert b["method"]==a["method"] and b["phase"]=="ack" and b["ok"]
        assert b["result"]["capturedRevision"]==a["params"]["expectedRevision"]
        assert b["result"].get("draftFieldCount",0)==len(a["params"]["draftFields"])
q=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps({"method":"system.describe","params":{}})+"\n",text=True))["result"]
assert set(methods)<=set(q["queries"])|{"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
assert all(methods.count(m)==1 for m in ["campaign.open","presentation.stage","presentation.play","presentation.pause","presentation.stop"])
held=next(r["result"] for r in rows if r["phase"]=="ack" and r["method"]=="presentation.pause")
for key in ("live","next","liveSelection","nextSelection","checkpointPaused"):
    assert rr[2][key]==held[key],(key,rr[2][key],held[key])
assert all(c not in json.dumps([rr[2]["live"],rr[2]["next"]]) for c in PRIVATE+[CID,NPC["id"],str(PACKAGE)])
assert all(r["params"]["limit"]==100 and r["params"]["offset"]==0 for r in sent if r["method"]=="record.search")
workspace_actions=[r["params"]["action"] for r in sent if r["method"]=="workspace.apply"]
workspace_acks=[r["result"] for r in rows if r["phase"]=="ack" and r["method"]=="workspace.apply"]
def opened(record):return dict(kind="open",destination=dict(kind="record",recordKind="location",recordId=record["id"]),paneId=None)
def switch(lid,disposition=None):return dict(kind="switchLayout",layoutId=lid,disposition=disposition)
assert len(workspace_acks)==13
GAMMA=workspace_acks[6]["state"]["activeLayout"];DELTA=workspace_acks[7]["state"]["activeLayout"]
assert workspace_actions==[switch(BETA),opened(SOUTH),switch(ALPHA,"discard"),opened(NORTH),switch(BETA,"save"),switch(ALPHA),dict(kind="saveLayoutAs",name="Gamma prep"),dict(kind="createLayout",name="Delta prep",disposition=None),opened(SOUTH),dict(kind="revertLayout"),opened(NORTH),dict(kind="saveLayout"),dict(kind="deleteLayout",layoutId=GAMMA)],workspace_actions
assert [a["state"]["activeLayout"] for a in workspace_acks]==[BETA,BETA,ALPHA,ALPHA,BETA,ALPHA,GAMMA,DELTA,DELTA,DELTA,DELTA,DELTA,DELTA]
assert [a["layoutDirty"] for a in workspace_acks]==[False,True,False,True,False,False,False,False,True,False,True,False,False]
expected_destinations=[[],[SOUTH["id"]],[],[NORTH["id"]],[],[NORTH["id"]],[NORTH["id"]],[],[SOUTH["id"]],[],[NORTH["id"]],[NORTH["id"]],[NORTH["id"]]]
assert [[t["destination"]["recordId"] for t in a["state"]["working"]["tree"]["tabs"]] for a in workspace_acks]==expected_destinations
assert w["state"]["activeLayout"]==DELTA
(OUT/"readback.json").write_text(json.dumps(rr,indent=2));print("Actual GM command/layout palette, keyboard, exact workspace and held privacy PASS",OUT)
