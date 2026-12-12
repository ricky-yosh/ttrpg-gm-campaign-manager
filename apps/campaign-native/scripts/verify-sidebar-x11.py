#!/usr/bin/python3
"""Actual private Linux X11/AT-SPI proof of independent sidebar preferences.

Only a fresh synthetic campaign, never the user's desktop or package.
Requires system python3 with Gio/GLib (python3-gi), Xvfb, xfwm4,
xdotool, xprop, and ImageMagick import. No screen reader is required.
"""
import hashlib
import json
import sqlite3
import os
from pathlib import Path
import subprocess
import select
import sys
import tempfile
import time

# Owned synthetic host relay: log exact request identities and response envelopes.
if os.environ.get("CAMPAIGN_SIDEBAR_PROXY"):
    host=os.environ["CAMPAIGN_REAL_HOST"]
    child=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    try:
        with open(os.environ["CAMPAIGN_SIDEBAR_WIRE"],"w",buffering=1) as log:
            for line in sys.stdin:
                req=json.loads(line);log.write(json.dumps({"method":req["method"],"phase":"sent","params":req["params"]})+"\n")
                child.stdin.write(line);child.stdin.flush();response=child.stdout.readline()
                if not response:break
                row=json.loads(response);log.write(json.dumps({"method":req["method"],"phase":"ack","ok":"result" in row,"result":row.get("result")})+"\n")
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
HASHES={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
MEASUREMENTS={}

PRIVATE=["PRIVATE_SIDEBAR_CAMPAIGN", "PRIVATE_SIDEBAR_NOTE", "PRIVATE_SIDEBAR_REF"]
PUBLIC="A Guide"
OLDER=os.environ.get("CAMPAIGN_EXPECT_SIDEBAR")=="0"

def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            row=json.loads(p.stdout.readline());assert row["id"]==serial and "result" in row,row
            r=row["result"];rev=r.get("revision",rev) if isinstance(r,dict) else rev;return r
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name=PRIVATE[0])["campaign"]["id"]
        npc=edit("npc.create",name=PUBLIC)["npc"]
        npc["notes"]=[{"type":"p","children":[{"text":PRIVATE[1]}]}];npc["presentation"]["gmReference"]["secrets"]=PRIVATE[2];npc["presentation"]["playerDescription"]="Public guide."
        npc=edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],notes=npc["notes"])["npc"]
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action);return ws
        act(dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=npc["id"]),paneId=None));act(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,npc,baseline,ws
CID,NPC,BASELINE,BASELINE_WS=seed()
seed_conn=sqlite3.connect((PACKAGE/"campaign.sqlite").as_uri()+"?mode=ro",uri=True)
try:BASELINE_SCHEMA_VERSION=seed_conn.execute("PRAGMA user_version").fetchone()[0]
finally:seed_conn.close()
assert BASELINE_SCHEMA_VERSION==26 if OLDER else BASELINE_SCHEMA_VERSION>=27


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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST),
                       CAMPAIGN_SIDEBAR_PROXY="1", CAMPAIGN_SIDEBAR_WIRE=str(WIRE))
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
            def keyed(key):return wait(lambda:pick(walk(access,gm_ref),key))
            def click(key):
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                do_click(access,r)
            def exists(key): return any(r["id"]==key for r in rows())
            def enabled(key): return exists(key) and ENABLED in keyed(key)["states"]
            def wire():return [json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            def actions(): return [r["params"]["action"] for r in wire() if r["phase"]=="sent" and r["method"]=="workspace.apply"]
            def ack_action(key,expected):
                before=len(actions());click(key);wait(lambda:wire_count("workspace.apply")==before+1)
                wait(lambda:len([r for r in wire() if r["phase"]=="ack" and r["method"]=="workspace.status"])>=2*(before+1)+1)
                assert actions()[-1]==expected,(actions(),expected)
            def extents(key):
                row=keyed(key)
                return tuple(call(access,tuple(row["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0])
            def drag(key,dx,expected=None,cancel=False):
                before=len(actions());wait(lambda:exists(key));x,y,w,h=extents(key);assert w>0 and h>0,(x,y,w,h)
                original_x=x;x+=w//2;y+=min(h//2,80)
                xdo("windowactivate","--sync",gm_wid);xdo("mousemove",x,y);xdo("mousedown",1);xdo("mousemove",x+dx,y);time.sleep(.2)
                # Actual preview changes pixels, but no host write before release.
                assert len(actions())==before
                wait(lambda:abs(extents(key)[0]-original_x-dx)<=1)
                assert len(actions())==before
                MEASUREMENTS["drag-"+key+str(before)]={"beforeX":original_x,"previewX":extents(key)[0],"delta":dx,"cancel":cancel}
                capture(gm_wid,"resize-preview-"+key+str(before))
                if cancel:xdo("key","Escape")
                xdo("mouseup",1)
                if cancel:
                    time.sleep(.25);assert len(actions())==before
                    wait(lambda:abs(extents(key)[0]-original_x)<=1)
                else:
                    wait(lambda:wire_count("workspace.apply")==before+1);assert actions()[-1]==expected,(actions(),expected)
            wait(lambda:enabled("open-campaign"));click("open-campaign");wait(lambda:wire_count("campaign.open")==1);wait(lambda:enabled("workspace-sidebar"))
            # The center trigger is centered between equal nav/presentation clusters.
            sx,sy,sw,sh=extents("command-search-open")
            geometry=dict(line.split("=",1) for line in xdo("getwindowgeometry","--shell",gm_wid).splitlines() if "=" in line)
            assert abs(sx+sw/2-(int(geometry["X"])+int(geometry["WIDTH"])/2))<20,(sx,sw,geometry)
            MEASUREMENTS["centerSearch"]={"centerX":sx+sw/2,"windowCenterX":int(geometry["X"])+int(geometry["WIDTH"])/2}
            initial_handle_x=extents("gm-sidebar-resize")[0]
            snapshot(access,gm_ref,"gm-initial-tree");capture(gm_wid,"gm-initial")
            if OLDER:
                click("shell-mode-presenter");wait(lambda:enabled("presenter-sidebar-toggle"));assert keyed("presenter-sidebar-toggle")["name"]=="Hide sidebar"
                click("presenter-sidebar-toggle");wait(lambda:wire_count("system.describe")==1);wait(lambda:not enabled("presenter-sidebar-toggle"));assert len(actions())==0
                assert exists("presenter-sidebar-wider") and not enabled("presenter-sidebar-wider") and keyed("presenter-sidebar-toggle")["name"]=="Hide sidebar";snapshot(access,gm_ref,"legacy-default-sidebar");capture(gm_wid,"legacy-default-sidebar");click("shell-mode-gm");wait(lambda:enabled("workspace-sidebar"));ack_action("workspace-sidebar",dict(kind="setSidebar",open=False,width=256.0));wait(lambda:keyed("workspace-sidebar")["name"]=="Show sidebar")
                return
            # A focused private text draft must block sidebar/mode changes without sending an action.
            click("npc-edit");wait(lambda:enabled("description-field"))
            field=keyed("description-field");assert call(access,tuple(field["ref"]),COMPONENT,"GrabFocus")[0]
            wait(lambda:FOCUSED in keyed("description-field")["states"]);xdo("key","End");xdo("type"," PRIVATE_SIDEBAR_DRAFT")
            wait(lambda:not enabled("workspace-sidebar") and enabled("shell-mode-presenter"));assert len(actions())==0
            click("shell-mode-presenter");wait(lambda:enabled("draft-nav-cancel"))
            snapshot(access,gm_ref,"dirty-mode-disposition")
            click("draft-nav-cancel");wait(lambda:enabled("description-field"))
            assert "PRIVATE_SIDEBAR_DRAFT" in keyed("description-field")["text"] and len(actions())==0
            assert not enabled("workspace-sidebar")
            snapshot(access,gm_ref,"dirty-guard-tree");click("discard");wait(lambda:enabled("workspace-sidebar"));assert len(actions())==0
            # Start and pause a public-only guide; every preference change must leave actual player pixels unchanged.
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1);click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"));player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            xdo("windowactivate","--sync",gm_wid);return_gm_after_play(access,gm_ref);click("pause");wait(lambda:wire_count("presentation.pause")==1)
            def held_capture(name):
                xdo("windowraise",player_wid);xdo("windowactivate","--sync",player_wid);wait(lambda:pick(walk(access,player_ref),"public-name")["name"]==PUBLIC);time.sleep(.2);capture(player_wid,name);assert int(run(env,"identify","-format","%k",OUT/(name+".png")))>16;xdo("windowactivate","--sync",gm_wid)
            held_capture("held-before")
            ack_action("gm-sidebar-wider",dict(kind="setSidebar",open=True,width=280.0));wait(lambda:enabled("gm-sidebar-wider"));drag("gm-sidebar-resize",40,dict(kind="setSidebar",open=True,width=320.0));wait(lambda:enabled("workspace-sidebar"));snapshot(access,gm_ref,"gm-wide-tree");capture(gm_wid,"gm-wide")
            # Escape cancels a real pointer resize; exact final width stays 320.
            drag("gm-sidebar-resize",-60,cancel=True);wait(lambda:enabled("workspace-sidebar"));ack_action("workspace-sidebar",dict(kind="setSidebar",open=False,width=320.0));wait(lambda:keyed("workspace-sidebar")["name"]=="Show sidebar" and not exists("gm-sidebar-resize"));capture(gm_wid,"gm-hidden")
            click("shell-mode-presenter");wait(lambda:enabled("presenter-sidebar-toggle"));assert keyed("presenter-sidebar-toggle")["name"]=="Hide sidebar"
            # Lazy capability discovery occurs once for this actual owned v27 host.
            ack_action("presenter-sidebar-narrower",dict(kind="setPresenterSidebar",open=True,width=232.0));wait(lambda:enabled("presenter-sidebar-wider"));drag("presenter-sidebar-resize",68,dict(kind="setPresenterSidebar",open=True,width=300.0));wait(lambda:enabled("presenter-sidebar-toggle"));snapshot(access,gm_ref,"presenter-wide-tree");capture(gm_wid,"presenter-wide")
            ack_action("presenter-sidebar-toggle",dict(kind="setPresenterSidebar",open=False,width=300.0));wait(lambda:keyed("presenter-sidebar-toggle")["name"]=="Show sidebar" and not exists("presenter-sidebar-resize"));capture(gm_wid,"presenter-hidden")
            click("shell-mode-gm");wait(lambda:enabled("workspace-sidebar"));assert keyed("workspace-sidebar")["name"]=="Show sidebar" and not exists("gm-sidebar-resize")
            ack_action("workspace-sidebar",dict(kind="setSidebar",open=True,width=320.0));wait(lambda:enabled("workspace-sidebar"));assert keyed("workspace-sidebar")["name"]=="Hide sidebar"
            held_capture("held-after");same=subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"held-after.png"),"null:"],env=env,text=True,capture_output=True);assert same.returncode==0,(same.stdout,same.stderr)
            public=snapshot(access,player_ref,"held-player-tree");assert all(c not in json.dumps(public) for c in PRIVATE+[CID,NPC["id"],str(PACKAGE)])
            # A direct Stop during an active sidebar drag cancels the preview, closes
            # the actual player immediately, and cannot turn a late release into a write.
            before=len(actions());x,y,w,h=extents("gm-sidebar-resize");xdo("mousemove",x+w//2,y+min(h//2,80));xdo("mousedown",1);xdo("mousemove",x+w//2+20,y+min(h//2,80));wait(lambda:abs(extents("gm-sidebar-resize")[0]-(x+20))<=1)
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"));xdo("mouseup",1);wait(lambda:enabled("workspace-sidebar"));assert len(actions())==before and abs(extents("gm-sidebar-resize")[0]-x)<=1
            click("close-campaign");wait(lambda:wire_count("campaign.close")==1);wait(lambda:enabled("open-campaign"));click("open-campaign");wait(lambda:wire_count("campaign.open")==2);wait(lambda:enabled("workspace-sidebar"));assert keyed("workspace-sidebar")["name"]=="Hide sidebar";assert abs(extents("gm-sidebar-resize")[0]-(initial_handle_x+64))<=1;capture(gm_wid,"gm-reopened")
            click("shell-mode-presenter");wait(lambda:enabled("presenter-sidebar-toggle"));assert keyed("presenter-sidebar-toggle")["name"]=="Show sidebar" and not exists("presenter-sidebar-resize") and not window("Player preview");capture(gm_wid,"presenter-reopened")
            assert wire_count("system.describe")==1
            assert all(r["ok"] for r in wire() if r["phase"]=="ack"), wire()
        finally:
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()

proof()
requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("workspace.status",{}),("presentation.status",{}),("presentation.live",{})]
rr=[json.loads(l)["result"] for l in subprocess.check_output([HOST,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests),text=True).splitlines()]
assert rr[0]["campaign"]==BASELINE and rr[2]["status"]=="stopped" and rr[3] is None
rows=[json.loads(x) for x in WIRE.read_text().splitlines()];sent=[r for r in rows if r["phase"]=="sent"]; methods=[r["method"] for r in sent]
for a,b in zip(rows[::2],rows[1::2],strict=True):
    if a["method"]=="recovery.autoCheckpoint":
        assert b["method"]==a["method"] and b["phase"]=="ack" and b["ok"]
        assert b["result"]["capturedRevision"]==a["params"]["expectedRevision"]
        assert b["result"].get("draftFieldCount",0)==len(a["params"]["draftFields"])
q=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps({"method":"system.describe","params":{}})+"\n",text=True))["result"]
allowed={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","campaign.close","recovery.autoCheckpoint"}
assert set(methods)<=set(q["queries"])|allowed, set(methods)-set(q["queries"])-allowed
workspace_actions=[r["params"]["action"] for r in sent if r["method"]=="workspace.apply"]
workspace_acks=[r["result"] for r in rows if r["phase"]=="ack" and r["method"]=="workspace.apply"]
def set_gm(open,width):return dict(kind="setSidebar",open=open,width=width)
def set_presenter(open,width):return dict(kind="setPresenterSidebar",open=open,width=width)
if OLDER:
    assert workspace_actions==[set_gm(False,256.0)] and methods.count("system.describe")==1
    assert all(m not in methods for m in ["presentation.stage","presentation.play","presentation.pause","presentation.stop"])
else:
    assert workspace_actions==[set_gm(True,280.),set_gm(True,320.),set_gm(False,320.),set_presenter(True,232.),set_presenter(True,300.),set_presenter(False,300.),set_gm(True,320.)],workspace_actions
    assert all(methods.count(m)==1 for m in ["presentation.stage","presentation.play","presentation.pause","presentation.stop","campaign.close","system.describe"])
    assert methods.count("campaign.open")==2
    held=next(r["result"] for r in rows if r["phase"]=="ack" and r["method"]=="presentation.pause")
    for key in ("live","next","liveSelection","nextSelection","checkpointPaused"):
        assert rr[2][key]==held[key],(key,rr[2][key],held[key])
    assert all(c not in json.dumps([rr[2]["live"],rr[2]["next"]]) for c in PRIVATE+[CID,NPC["id"],str(PACKAGE)])
expected=json.loads(json.dumps(BASELINE_WS["state"]))
for action,ack in zip(workspace_actions,workspace_acks,strict=True):
    pref=dict(open=action["open"],width=action["width"])
    if action["kind"]=="setSidebar":expected["working"]["sidebar"]=pref
    else:expected["presenterSidebar"]=pref
    assert ack["state"]==expected and ack["layoutDirty"]
assert rr[1]["state"]==expected and rr[1]["layoutDirty"]
assert all(r["ok"] for r in rows if r["phase"]=="ack")
for i,row in enumerate(rows):
    if row["phase"]=="sent" and row["method"]=="workspace.apply":
        assert [(r["phase"],r["method"]) for r in rows[i-2:i+4]]==[("sent","workspace.status"),("ack","workspace.status"),("sent","workspace.apply"),("ack","workspace.apply"),("sent","workspace.status"),("ack","workspace.status")]
        before,ack,readback=rows[i-1]["result"],rows[i+1]["result"],rows[i+3]["result"]
        assert row["params"]["expectedWorkspaceRevision"]==before["workspaceRevision"] and ack["workspaceRevision"]==before["workspaceRevision"]+1 and ack==readback
conn=sqlite3.connect((PACKAGE/"campaign.sqlite").as_uri()+"?mode=ro",uri=True)
try:version=conn.execute("PRAGMA user_version").fetchone()[0]
finally:conn.close()
assert version==BASELINE_SCHEMA_VERSION
assert HASHES=={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
(OUT/"report.json").write_text(json.dumps({"hashes":HASHES,"olderHost":OLDER,"databaseVersion":version,"measurements":MEASUREMENTS,"workspaceActions":workspace_actions,"heldPixelAE":None if OLDER else 0},indent=2))
(OUT/"readback.json").write_text(json.dumps(rr,indent=2));print("Actual independent sidebar/held privacy" if not OLDER else "Actual v26 unsupported sidebar default/no mutation", "PASS",OUT)
