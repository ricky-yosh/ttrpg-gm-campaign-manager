#!/usr/bin/python3
"""Actual private Linux X11 proof of immutable visible GM comparisons.

Only a fresh synthetic campaign, never the user's desktop or package.
Requires system python3 with Gio/GLib (python3-gi), Xvfb, xfwm4,
xdotool, xprop, and ImageMagick import. No screen reader is required.
"""
import hashlib
import base64
import struct
import zlib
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
if os.environ.get("CAMPAIGN_COMPARISON_PROXY"):
    host=os.environ["CAMPAIGN_REAL_HOST"]
    child=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    delayed=False
    focus_session=False
    try:
        with open(os.environ["CAMPAIGN_COMPARISON_WIRE"],"w",buffering=1) as log:
            for line in sys.stdin:
                req=json.loads(line);log.write(json.dumps({"method":req["method"],"phase":"sent","params":req["params"]})+"\n")
                if req["method"]=="workspace.apply" and req["params"]["action"]=={"kind":"focus","tabId":int(os.environ["CAMPAIGN_COMPARISON_SESSION_TAB"])}:
                    focus_session=True
                if focus_session and not delayed and req["method"]=="npc.get" and req["params"]["npcId"]==os.environ["CAMPAIGN_COMPARISON_NPC"]:
                    delayed=True
                    release=Path(os.environ["CAMPAIGN_COMPARISON_RELEASE"])
                    deadline=time.monotonic()+20
                    while not release.exists() and time.monotonic()<deadline: time.sleep(.02)
                child.stdin.write(line);child.stdin.flush();response=child.stdout.readline()
                if not response:break
                row=json.loads(response);log.write(json.dumps({"method":req["method"],"phase":"ack","ok":"result" in row,"result":row.get("result")})+"\n")
                sys.stdout.write(response);sys.stdout.flush()
    finally:
        child.stdin.close()
        try:child.wait(timeout=8)
        except subprocess.TimeoutExpired:child.kill();child.wait()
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


PRIVATE=["PRIVATE_COMPARISON_CAMPAIGN","PRIVATE_GUIDE_NOTE","PRIVATE_GUIDE_SECRET","PRIVATE_DUPLICATE_HIDDEN","PRIVATE_SESSION_PREP"]
PUBLIC="Same guide"
def note(s):return [{"type":"p","children":[{"text":s,"bold":True}]}]
def png():
    width,height=180,110
    def chunk(tag,data):return struct.pack(">I",len(data))+tag+data+struct.pack(">I",zlib.crc32(tag+data)&0xffffffff)
    raster=b"".join(b"\0"+bytes([68,140,166])*90+bytes([218,172,97])*90 if y<55 else b"\0"+bytes([95,158,104])*180 for y in range(height))
    return b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">IIBBBBB",width,height,8,2,0,0,0))+chunk(b"IDAT",zlib.compress(raster))+chunk(b"IEND",b"")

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
        npc["notes"]=note(PRIVATE[1]);npc["presentation"]["gmReference"]["secrets"]=PRIVATE[2];npc["presentation"]["playerDescription"]="Public guide."
        npc=edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],notes=npc["notes"])["npc"]
        dup=edit("npc.create",name=PUBLIC)["npc"]
        dup=edit("npc.update",npcId=dup["id"],notes=note(PRIVATE[3]))["npc"]
        session=edit("session.create",title="Market day",date="2026-12-05",whereLeftOff=note("Reached harbor"),prep=note(PRIVATE[4]),happened=note("Private events"),summary=note("GM draft recap"))["session"]
        prepared=call("asset.prepareImage",base64=base64.b64encode(png()).decode())
        map_=edit("map.create",name="Decorative market chart",kind="City",image=dict(type="img",url=prepared["dataUrl"]),width=180,height=110,locationIds=[],pins=[],party=None)["map"]
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action);return ws
        def open_(kind,id,pane=None):
            act(dict(kind="open",destination=dict(kind="record",recordKind=kind,recordId=id),paneId=pane))
            pane=ws["state"]["working"]["focusedPane"]
            def find(n):
                if n["kind"]=="pane": return n if n["id"]==pane else None
                return find(n["first"]) or find(n["second"])
            return pane,find(ws["state"]["working"]["tree"])["activeTab"]
        np,nt=open_("npc",npc["id"])
        _,dt=open_("npc",dup["id"],np)
        _,mt=open_("map",map_["id"],np)
        act(dict(kind="split",tabId=mt,targetPaneId=np,axis="horizontal",side="after"));mp=ws["state"]["working"]["focusedPane"]
        _,st=open_("session",session["id"],np)
        act(dict(kind="split",tabId=st,targetPaneId=np,axis="vertical",side="after"));sp=ws["state"]["working"]["focusedPane"]
        act(dict(kind="focus",tabId=nt));act(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"];history=call("history.status")["history"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,npc,dup,session,map_,baseline,history,ws,(np,nt,dt,mp,mt,sp,st)
CID,NPC,DUP,SESSION,MAP,BASELINE,HISTORY,BASELINE_WS,IDS=seed()
NP,NT,DT,MP,MT,SP,ST=IDS
# Campaign edit history is host-local; compare independent fresh-open baseline.
initial_requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("history.status",{})]
HISTORY=json.loads(subprocess.check_output([HOST,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in initial_requests),text=True).splitlines()[-1])["result"]["history"]
RELEASE=PACKAGE.parent/"release-comparison-read"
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
    assert row["role"] in (BUTTON,37,62) and ENABLED in row["states"] and "click" in row.get("actions", []), row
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
                       CAMPAIGN_COMPARISON_PROXY="1", CAMPAIGN_COMPARISON_WIRE=str(WIRE),
                       CAMPAIGN_COMPARISON_NPC=NPC["id"],CAMPAIGN_COMPARISON_SESSION_TAB=str(ST),
                       CAMPAIGN_COMPARISON_RELEASE=str(RELEASE))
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
            def action_click(key,expected):
                # A heartbeat or pure-read completion may briefly disable an
                # authoritative control after the accessibility observation.
                # Repeat only a locally ignored click with zero sent requests;
                # the trace must contain exactly one successful action.
                before=len(actions())
                for _ in range(3):
                    click(key)
                    deadline=time.monotonic()+1.5
                    while len(actions())==before and time.monotonic()<deadline: time.sleep(.05)
                    if len(actions())>before:break
                wait(lambda:wire_count("workspace.apply")==before+1)
                assert actions()[before:]==[expected],(actions()[before:],expected)

            def all_text():return json.dumps(rows(),ensure_ascii=False)
            def has(canary):return canary in all_text()
            def held_capture(name):
                xdo("windowraise",player_wid);xdo("windowactivate","--sync",player_wid);wait(lambda:pick(walk(access,player_ref),"public-name")["name"]==PUBLIC);time.sleep(.2);capture(player_wid,name);xdo("windowactivate","--sync",gm_wid)
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1);wait(lambda:has(PRIVATE[4]))
            assert has("Decorative market chart") and has("GM read-only comparison")
            assert not has(PRIVATE[3])
            assert not any(r["method"]=="npc.get" and r["phase"]=="sent" and r["params"]["npcId"]==DUP["id"] for r in wire())
            snapshot(access,gm_ref,"initial-comparisons");capture(gm_wid,"initial-comparisons")
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1);click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"));player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            # Disjoint real X11 window geometry prevents an occluding GM window
            # from appearing in a player capture after a focus change.
            xdo("windowmove",player_wid,1720,30)
            xdo("windowactivate","--sync",gm_wid);return_gm_after_play(access,gm_ref);click("pause");wait(lambda:wire_count("presentation.pause")==1);held_capture("held-before")
            action_click(f"focus-pane-{SP}",dict(kind="focus",tabId=ST))
            # Query is delayed at the relay, not simulated. Quick Capture is
            # locally editable while the pure background host read is in flight.
            wait(lambda:wire_count("npc.get",sent=True)>wire_count("npc.get"))
            field=keyed("session-capture-text");assert call(access,tuple(field["ref"]),COMPONENT,"GrabFocus")[0]
            wait(lambda:FOCUSED in keyed("session-capture-text")["states"])
            xdo("type","PRIVATE_LOCAL_CAPTURE_DRAFT")
            wait(lambda:"PRIVATE_LOCAL_CAPTURE_DRAFT" in keyed("session-capture-text").get("text",""))
            assert wire_count("npc.get",sent=True)>wire_count("npc.get"),"input was not exercised during the delayed pure read"
            RELEASE.write_text("typed while read pending\n")
            wait(lambda:has(PRIVATE[1]) and has(PRIVATE[2]));assert "PRIVATE_LOCAL_CAPTURE_DRAFT" in keyed("session-capture-text").get("text","")
            assert not has(PRIVATE[3])
            wait(lambda:enabled(f"focus-pane-{NP}"))
            snapshot(access,gm_ref,"dirty-session-comparison");capture(gm_wid,"dirty-session-comparison")
            before=wire_count("workspace.apply",sent=True);queries=wire_count("npc.get",sent=True)+wire_count("session.get",sent=True)+wire_count("map.get",sent=True)
            # Actual clicks on tab/close/move and Back while focus owns a draft
            # cannot send a workspace mutation or reread private records.
            for key in [f"focus-pane-{NP}",f"t-tab-{NT}",f"close-tab-{NT}",f"move-tab-{NT}-to-{SP}","workspace-back"]:
                # These exact available actions all change focus and now
                # require the owner's explicit draft disposition. A passive
                # worker may temporarily disable them, not skip the gesture.
                wait(lambda:enabled(key))
                click(key)
                wait(lambda:enabled("draft-nav-cancel"))
                click("draft-nav-cancel")
                wait(lambda:not exists("draft-nav-cancel"))
                assert "PRIVATE_LOCAL_CAPTURE_DRAFT" in keyed("session-capture-text").get("text","")
                assert wire_count("workspace.apply",sent=True)==before
                assert wire_count("npc.get",sent=True)+wire_count("session.get",sent=True)+wire_count("map.get",sent=True)==queries
            # Actual dirty tear-out drag cannot dock or navigate.
            source=keyed(f"t-tab-{NT}")
            target=keyed(f"pane-{MP}-viewport")
            sx,sy,sw,sh=call(access,tuple(source["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
            tx,ty,tw,th=call(access,tuple(target["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
            xdo("mousemove",sx+sw//3,sy+sh//2);xdo("mousedown",1);xdo("mousemove",sx+sw//3,sy+sh//2+60);xdo("mousemove",tx+tw//2,ty+th//2);xdo("mouseup",1)
            time.sleep(.3)
            assert wire_count("workspace.apply",sent=True)==before
            assert wire_count("npc.get",sent=True)+wire_count("session.get",sent=True)+wire_count("map.get",sent=True)==queries
            assert "PRIVATE_LOCAL_CAPTURE_DRAFT" in keyed("session-capture-text").get("text","")
            click("session-capture-discard");wait(lambda:enabled(f"focus-pane-{NP}"))
            # Explicitly promote exact same-name NPC tab, then select its
            # hidden sibling. Independent private identity must change.
            action_click(f"focus-pane-{NP}",dict(kind="focus",tabId=NT));wait(lambda:exists("npc-edit") and not exists("description-field"));wait(lambda:has(PRIVATE[4]))
            wait(lambda:enabled(f"focus-pane-{SP}"))
            action_click(f"t-tab-{DT}",dict(kind="focus",tabId=DT));wait(lambda:has(PRIVATE[3]));assert not has(PRIVATE[1])
            wait(lambda:enabled(f"focus-pane-{SP}"))
            action_click(f"focus-pane-{SP}",dict(kind="focus",tabId=ST));wait(lambda:exists("session-capture-text") and has(PRIVATE[3]))
            assert not has(PRIVATE[1]);snapshot(access,gm_ref,"duplicate-promoted");capture(gm_wid,"duplicate-promoted")
            # Back then Forward are exact tab identity transitions, not
            # automatic promotion or public selection changes.
            action_click("workspace-back",dict(kind="navigate",direction="back",disposition=None));wait(lambda:exists("npc-edit") and not exists("description-field"));wait(lambda:enabled(f"focus-pane-{SP}"))
            action_click("workspace-forward",dict(kind="navigate",direction="forward",disposition=None));wait(lambda:exists("session-capture-text"));wait(lambda:enabled(f"focus-pane-{NP}"))
            # Physical split-handle drag retains the same accepted comparison.
            split_id=BASELINE_WS["state"]["working"]["tree"]["id"]
            handle=keyed(f"split-handle-{split_id}")
            x,y,w,h=call(access,tuple(handle["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
            before=wire_count("workspace.apply",sent=True)
            xdo("mousemove",x+w//2,y+h//2);xdo("mousedown",1);xdo("mousemove",x+w//2+60,y+h//2);xdo("mouseup",1)
            wait(lambda:wire_count("workspace.apply")==before+1)
            assert actions()[-1]["kind"]=="resize" and actions()[-1]["splitId"]==split_id
            wait(lambda:enabled(f"focus-pane-{NP}"));assert has(PRIVATE[3])
            # Move duplicate NPC into the session pane. Exact previous NPC
            # becomes the visible background record, and the duplicate remains
            # editable only as the explicit focused owner.
            action_click(f"move-tab-{DT}-to-{SP}",dict(kind="move",tabId=DT,paneId=SP,index=0))
            wait(lambda:exists("npc-edit") and not exists("description-field") and has(PRIVATE[1]));wait(lambda:enabled(f"focus-pane-{NP}"))
            # Focus the session explicitly again; the moved duplicate is now
            # hidden, not fetched or displayed by the immutable comparison.
            action_click(f"t-tab-{ST}",dict(kind="focus",tabId=ST));wait(lambda:exists("session-capture-text") and enabled(f"focus-pane-{NP}"))
            assert has(PRIVATE[1]) and not has(PRIVATE[3])
            before=len(actions())
            for _ in range(3):
                if exists("layout-confirm-confirm"):break
                click("save-layout");time.sleep(.4)
            wait(lambda:enabled("layout-confirm-confirm"))
            assert len(actions())==before
            action_click("layout-confirm-confirm",dict(kind="saveLayout"))
            snapshot(access,gm_ref,"moved-and-resized");capture(gm_wid,"moved-and-resized")
            held_capture("held-after");same=subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"held-after.png"),"null:"],env=env,text=True,capture_output=True);assert same.returncode==0,(same.stdout,same.stderr)
            public=snapshot(access,player_ref,"held-player-tree");assert all(c not in json.dumps(public) for c in PRIVATE+[CID,NPC["id"],DUP["id"],str(PACKAGE)])
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"));wait(lambda:enabled("open-campaign"))
            assert all(r["ok"] for r in wire() if r["phase"]=="ack"), wire()
        finally:
            # Unblock the owned relay even if an assertion fails during the
            # deliberately delayed read; parent pipe closure then reaps it.
            RELEASE.touch(exist_ok=True)
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()


proof()
requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("workspace.status",{}),("presentation.status",{}),("presentation.live",{}),("history.status",{})]
rr=[json.loads(l)["result"] for l in subprocess.check_output([HOST,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests),text=True).splitlines()]
assert rr[0]["campaign"]==BASELINE and rr[4]["history"]==HISTORY and rr[2]["status"]=="stopped" and rr[3] is None
rows=[json.loads(x) for x in WIRE.read_text().splitlines()];sent=[r for r in rows if r["phase"]=="sent"];methods=[r["method"] for r in sent]
q=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps({"method":"system.describe","params":{}})+"\n",text=True))["result"]
allowed={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
assert set(methods)<=set(q["queries"])|allowed, set(methods)-set(q["queries"])-allowed
assert all(methods.count(m)==1 for m in ["presentation.stage","presentation.play","presentation.pause","presentation.stop"])
# Verify actual adjacent private record replies/canonical campaign+workspace
# readback, not only absence of extra mutations. Two nonfocused visible
# active records exist in each comparison batch; the hidden tab is excluded.
pairs=list(zip(rows[::2],rows[1::2],strict=True))
assert all(a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"] for a,b in pairs)
for a,b in pairs:
    if a["method"]=="recovery.autoCheckpoint":
        assert b["result"]["capturedRevision"]==a["params"]["expectedRevision"]
        assert b["result"].get("draftFieldCount",0)==len(a["params"]["draftFields"])
record_methods={"npc.get":("npcId","npc","npcs"),"session.get":("sessionId","session","sessions"),"map.get":("mapId","map","maps")}
def active_background(n,focused):
    if n["kind"]=="split":return active_background(n["first"],focused)+active_background(n["second"],focused)
    if n["id"]==focused:return []
    return [t["destination"]["recordId"] for t in n["tabs"] if t["id"]==n["activeTab"] and t["destination"]["kind"]=="record"]
batches=[]
for i in range(2,len(pairs)-1):
    if pairs[i][0]["method"]!="campaign.inspect" or pairs[i+1][0]["method"]!="workspace.status" or not all(pairs[j][0]["method"] in record_methods for j in (i-2,i-1)):
        continue
    snap=pairs[i][1]["result"];workspace=pairs[i+1][1]["result"]["state"]["working"]
    received=[]
    for j in (i-2,i-1):
        req,ack=pairs[j];param,key,registry=record_methods[req["method"]];id_=req["params"][param];received.append(id_)
        assert ack["result"]["revision"]==snap["revision"]
        assert ack["result"][key]==next(r for r in snap["campaign"][registry] if r["id"]==id_)
    assert sorted(received)==sorted(active_background(workspace["tree"],workspace["focusedPane"]))
    batches.append(received)
assert len(batches)>=6,batches
last_workspace=next(r["result"] for r in reversed(rows) if r["phase"]=="ack" and r["method"]=="workspace.apply")
assert rr[1]["state"]==last_workspace["state"] and not rr[1]["layoutDirty"]
held=next(r["result"] for r in rows if r["phase"]=="ack" and r["method"]=="presentation.pause")
for key in ("live","next","liveSelection","nextSelection","checkpointPaused"):
    assert rr[2][key]==held[key],(key,rr[2][key],held[key])
assert HASHES=={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
(OUT/"report.json").write_text(json.dumps({"hashes":HASHES,"heldPixelAE":0,"verifiedComparisonBatches":batches,"workspaceActions":[r["params"]["action"] for r in sent if r["method"]=="workspace.apply"]},indent=2))
(OUT/"readback.json").write_text(json.dumps(rr,indent=2))
print("Actual private split-pane session/NPC/map comparison and held Presenter proof PASS",OUT)
