#!/usr/bin/python3
"""Actual private Linux X11/AT-SPI proof of narrow/short GM sidebar directory and roster reachability.

Only a fresh synthetic campaign, never the user's desktop or package.
Requires system python3 with Gio/GLib (python3-gi), Xvfb, xfwm4,
xdotool, xprop, and ImageMagick import. No screen reader is required.
"""
import argparse
import copy
import math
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
                req=json.loads(line);assert req["jsonrpc"]=="2.0";log.write(json.dumps({"id":req["id"],"method":req["method"],"phase":"sent","params":req["params"]})+"\n")
                child.stdin.write(line);child.stdin.flush();response=child.stdout.readline()
                if not response:break
                row=json.loads(response);assert row["id"]==req["id"] and row["jsonrpc"]=="2.0";log.write(json.dumps({"id":row["id"],"method":req["method"],"phase":"ack","ok":"result" in row,"result":row.get("result"),"error":row.get("error")})+"\n")
                sys.stdout.write(response);sys.stdout.flush()
    finally:
        child.stdin.close();child.wait(timeout=8)
    sys.exit()

from gi.repository import Gio, GLib


parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument("native",type=Path)
parser.add_argument("evidence",type=Path)
parser.add_argument("--toolbar-copy-toggle",action="store_true",
                    help="Additionally prove stable saved-campaign toolbar while opening/closing the Save Copy form; never create a copy")
args=parser.parse_args()
NATIVE=args.native.absolute()
HOST=NATIVE.with_name("campaign")
assert NATIVE.name=="campaign-native" and NATIVE.is_file() and HOST.is_file()
assert not NATIVE.is_symlink() and not HOST.is_symlink()
assert os.access(NATIVE,os.X_OK) and os.access(HOST,os.X_OK)
OUT=args.evidence.absolute()
OUT.mkdir(parents=True,exist_ok=False)
PACKAGE=OUT/"synthetic.campaign"
WIRE=OUT/"wire.jsonl"
HASHES={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
MEASUREMENTS={}
PRIVATE=["PRIVATE_SIDEBAR_CAMPAIGN","PRIVATE_SIDEBAR_NOTE","PRIVATE_SIDEBAR_REF","PRIVATE_SIDEBAR_DRAFT"]
PUBLIC="A Guide"
LABELS={
 "workspace-search":"Search","workspace-archive":"Archive","workspace-characters":"Characters",
 "workspace-maps":"Maps","workspace-locations":"Locations","workspace-factions":"Factions",
 "workspace-items":"Item catalog","workspace-inventory":"Inventory","workspace-sessions":"Sessions",
 "workspace-threads":"Story threads","workspace-scenes":"Scenes",
}
ROSTER={f"npc-{i}":("A Guide" if i==0 else f"Synthetic NPC {i:02}") for i in range(13)}
ACTIONS=[]

def seed():
    with tempfile.TemporaryDirectory(prefix="sidebar-directory-seed-") as root:
        root=Path(root)
        for sub in ("home","state","data","cache","config","runtime"):(root/sub).mkdir(mode=0o700)
        seed_env={k:v for k,v in os.environ.items() if not k.startswith("CAMPAIGN_")}
        seed_env.update(HOME=str(root/"home"),XDG_STATE_HOME=str(root/"state"),XDG_DATA_HOME=str(root/"data"),
            XDG_CACHE_HOME=str(root/"cache"),XDG_CONFIG_HOME=str(root/"config"),XDG_RUNTIME_DIR=str(root/"runtime"))
        return seed_with_env(seed_env)

def seed_with_env(env):
    with subprocess.Popen([HOST,"serve"],env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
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
        for i in range(1,len(ROSTER)):
            edit("npc.create",name=ROSTER[f"npc-{i}"])
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action);return ws
        act(dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=npc["id"]),paneId=None))
        act(dict(kind="setSidebar",open=True,width=200.0))
        act(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,npc,baseline,ws
CID,NPC,BASELINE,BASELINE_WS=seed()
seed_conn=sqlite3.connect((PACKAGE/"campaign.sqlite").as_uri()+"?mode=ro",uri=True)
try:BASELINE_SCHEMA_VERSION=seed_conn.execute("PRAGMA user_version").fetchone()[0]
finally:seed_conn.close()
assert BASELINE_SCHEMA_VERSION>=27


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


def walk_once(connection, ref):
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


def walk(connection, ref):
    # An elapsed-only worker can remount a button between GetInterfaces
    # and Action.GetAll. The actual v4 observation was specifically
    # UnknownInterface org.a11y.atspi.Action. Discard *all* partial rows
    # and reacquire a full tree (same exact owned root), at most 3 retries.
    # No semantic input, focus/action dispatch or scroll occurs here.
    for attempt in range(4):
        try:
            return walk_once(connection,ref)
        except GLib.Error as error:
            message=str(error)
            if ("org.freedesktop.DBus.Error.UnknownInterface" not in message
                or "Unknown interface 'org.a11y.atspi.Action'" not in message):
                raise
            with (OUT/"read-only-tree-retries.jsonl").open("a") as log:
                log.write(json.dumps(dict(root=list(ref),attempt=attempt+1,
                    error=message,discardedPartialTree=True))+"\n")
            if attempt==3:raise
            time.sleep(.10)
    raise AssertionError("unreachable complete-tree retry")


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
        for name in ("runtime", "cache", "config", "data", "state", "home"):
            (runtime / name).mkdir(mode=0o700)
        env = dict({k:v for k,v in os.environ.items() if not k.startswith("CAMPAIGN_")}, XDG_RUNTIME_DIR=str(runtime / "runtime"),
                   XDG_CACHE_HOME=str(runtime / "cache"), XDG_CONFIG_HOME=str(runtime / "config"),
                   XDG_DATA_HOME=str(runtime / "data"), XDG_STATE_HOME=str(runtime / "state"), HOME=str(runtime / "home"), GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0")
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
            x = launch(env, [xvfb, "-displayfd", "1", "-screen", "0", "3200x2300x24", "-nolisten", "tcp", "-ac"],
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
            assert os.path.samefile(f"/proc/{native.pid}/exe",NATIVE)
            def lineage():
                for relay in run(env,"ps","-o","pid=","--ppid",native.pid,required=False).split():
                    try:
                        args=Path(f"/proc/{relay}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                        if os.fsencode(Path(__file__).resolve()) not in args:continue
                        for host in run(env,"ps","-o","pid=","--ppid",relay,required=False).split():
                            if os.path.samefile(f"/proc/{host}/exe",HOST):
                                argv=Path(f"/proc/{host}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                                assert argv==[os.fsencode(HOST),b"serve"]
                                return dict(native=native.pid,relay=int(relay),host=int(host),hostArgv=[os.fsdecode(x) for x in argv])
                    except FileNotFoundError:continue
            MEASUREMENTS["lineage"]=wait(lineage)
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
            def rows():return walk(access,gm_ref)
            def row(key):
                matches=[r for r in rows() if r["id"]==key]
                assert len(matches)<=1,(key,matches)
                return matches[0] if matches else None
            def enabled(key):
                r=row(key)
                return r and ENABLED in r["states"]
            def wire():
                if not WIRE.exists():return None
                raw=WIRE.read_text()
                if not raw or not raw.endswith("\n"):return None
                trace=[json.loads(x) for x in raw.splitlines()]
                if len(trace)%2:return None
                ids=set()
                for q,r in zip(trace[::2],trace[1::2],strict=True):
                    assert q["phase"]=="sent" and r["phase"]=="ack" and q["method"]==r["method"]
                    assert q["id"]==r["id"] and q["id"] not in ids and r["ok"] and r["error"] is None
                    ids.add(q["id"])
                return trace
            def settled():return wait(wire,45)
            def receipts(trace,method):
                return [(q,r) for q,r in zip(trace[::2],trace[1::2],strict=True) if q["method"]==method]
            def acknowledged(method,prior):
                def accepted():
                    now=wire()
                    if not now:return None
                    assert now[:len(prior)]==prior
                    found=receipts(now[len(prior):],method)
                    assert len(found)<=1,(method,found)
                    return found[0] if found else None
                return wait(accepted,45)
            def latest_workspace(trace=None):
                trace=trace or settled()
                return next(r["result"] for r in reversed(trace) if r["phase"]=="ack" and r["method"] in ("workspace.status","workspace.apply"))
            def latest_presentation(trace=None):
                trace=trace or settled()
                return next(r["result"] for r in reversed(trace) if r["phase"]=="ack" and r["method"].startswith("presentation.")
                    and isinstance(r["result"],dict) and "live" in r["result"] and "next" in r["result"])
            def rect(r):
                if not r:return None
                return tuple(call(access,tuple(r["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0])
            def window_geometry():
                g=dict(l.split("=",1) for l in xdo("getwindowgeometry","--shell",gm_wid).splitlines() if "=" in l)
                return tuple(int(g[k]) for k in ("X","Y","WIDTH","HEIGHT"))
            def sidebar_bounds():
                # The old handle-only body included the sidebar's 16pt
                # padding and fixed width controls; a center in that body
                # was not proof a scrolling row was actually visible.
                current=rows()
                content=pick(current,"gm-sidebar-content")
                roster=pick(current,"roster")
                handle=pick(current,"gm-sidebar-resize")
                footer=pick(current,"status-footer")
                sx,sy,sw,sh=rect(content)
                rx,ry,rw,rh=rect(roster)
                hx,hy,hw,hh=rect(handle)
                fx,fy,fw,fh=rect(footer)
                width=latest_workspace()["state"]["working"]["sidebar"]["width"]
                assert 200<=width<=400 and hh>30 and sw>0 and sh>0
                # Actual measured viewport, intersected with the actual
                # roster's padded interior (source padding 16pt), handle
                # body and footer. This remains conservative if an adapter
                # reports the scroll content's unclipped height.
                bounds=(max(sx,rx+16,hx-width+16),max(sy,ry+16,hy),
                        min(sx+sw,rx+rw-16,hx-16),min(sy+sh,ry+rh-16,hy+hh,fy))
                assert bounds[2]-bounds[0]>20 and bounds[3]-bounds[1]>30,dict(
                    content=[sx,sy,sw,sh],roster=[rx,ry,rw,rh],handle=[hx,hy,hw,hh],
                    footer=[fx,fy,fw,fh],bounds=bounds)
                return bounds
            def inside(r,region):
                box=rect(r)
                if not box:return False
                x,y,w,h=box
                if w<=0 or h<=0:return False
                cx,cy=x+w/2,y+h/2
                left,top,right,bottom=region() if callable(region) else region
                # Complete control interior, not just a center that happens
                # to lie within the much larger resize-handle rectangle.
                return (x>=left-1 and y>=top-1 and x+w<=right+1 and y+h<=bottom+1
                    and left+2<=cx<=right-2 and top+2<=cy<=bottom-2)
            def record_action(key,kind,ref,box,before):
                ACTIONS.append(dict(key=key,kind=kind,ref=ref,box=box,beforePairs=len(before)//2,
                                    heartbeatAdmission=last_admission))
                (OUT/"actions.json").write_text(json.dumps(ACTIONS,indent=2))
            pulse=None
            last_admission=None
            def fresh_heartbeat():
                # A completed native wire alone is not proof of the UI's
                # adoption or a sufficiently fresh interval. Observe a new
                # ACK, then admit only after its exact elapsed label appears.
                nonlocal pulse
                prior=settled()
                presentation=latest_presentation(prior)
                if presentation["status"] not in ("live","paused"):
                    pulse=None
                    return None
                seen={q["id"] for q,r in receipts(prior,"presentation.heartbeat")}
                if (pulse and pulse["id"]==max(seen,default=0)
                    and pulse["revision"]==presentation["presentationRevision"]
                    and time.monotonic()-pulse["seenAt"]<1.25):
                    return pulse
                def newer():
                    current=wire()
                    if not current:return None
                    assert current[:len(prior)]==prior
                    found=[(q,r) for q,r in receipts(current,"presentation.heartbeat") if q["id"] not in seen]
                    return found[-1] if found else None
                q,r=wait(newer,15)
                ack=r["result"]
                assert q["params"]["campaignId"]==ack["campaignId"]==CID
                assert q["params"]["expectedPresentationRevision"]==ack["presentationRevision"]==presentation["presentationRevision"]
                pulse=dict(id=q["id"],revision=ack["presentationRevision"],
                    elapsed=f"Checkpoint elapsed: {ack['elapsedMs']//1000} s",seenAt=time.monotonic())
                return pulse
            def admission(key,name=None,region=None):
                nonlocal last_admission,pulse
                last_admission=None
                prior=settled()
                full=[r["result"] for q,r in receipts(prior,"presentation.status") if isinstance(r["result"],dict)]
                current_presentation=latest_presentation(prior) if full else None
                active=bool(current_presentation and current_presentation["status"] in ("live","paused"))
                # Pre-dispatch waiting only. The current real 5s heartbeat
                # scheduler disables authoritative controls during checkout.
                # Four bounded admission intervals; never replay an action.
                for _ in range(4 if active else 1):
                    current_pulse=fresh_heartbeat() if active else None
                    limit=time.monotonic()+45 if current_pulse is None else current_pulse["seenAt"]+2.5
                    prev=None
                    while time.monotonic()<limit:
                        try:
                            before=wire()
                            if not before:prev=None;time.sleep(.05);continue
                            if current_pulse and any(q["id"]>current_pulse["id"] for q,a in receipts(before,"presentation.heartbeat")):break
                            all_rows=rows()
                            if not all_rows:prev=None;continue
                            found=[r for r in all_rows if r["id"]==key]
                            assert len(found)<=1,(key,found)
                            r=found[0] if found else None
                            elapsed=[row for row in all_rows if row["id"]=="presenter-elapsed"]
                            if current_pulse and (len(elapsed)!=1 or elapsed[0]["name"]!=current_pulse["elapsed"]):
                                prev=None;continue
                            if not r or ENABLED not in r["states"] or (name and r["name"]!=name):
                                prev=None;continue
                            box=rect(r)
                            if region and not inside(r,region):prev=None;continue
                            if wire()!=before or int(xdo("getwindowfocus"),0)!=int(gm_wid,0):prev=None;continue
                            # Exact targeted second observation avoids a slow
                            # second whole accessibility traversal consuming
                            # the bounded heartbeat interval.
                            same=node(access,tuple(r["ref"]));box2=rect(same)
                            if (same["id"]!=key or same["name"]!=r["name"] or same["role"]!=r["role"]
                                or ENABLED not in same["states"] or box2!=box
                                or (region and not inside(same,region))
                                or wire()!=before or int(xdo("getwindowfocus"),0)!=int(gm_wid,0)):prev=None;continue
                            if current_pulse:
                                adopted=node(access,tuple(elapsed[0]["ref"]))
                                if adopted["id"]!="presenter-elapsed" or adopted["name"]!=current_pulse["elapsed"]:continue
                            elif prev is None:
                                # Preserve the original stopped-state
                                # two-frame admission for ordinary controls.
                                prev=(r["ref"],r["name"],r["states"],box,len(before))
                                time.sleep(.1);continue
                            elif prev!=(r["ref"],r["name"],r["states"],box,len(before)):
                                prev=None;continue
                            if time.monotonic()>=limit:break
                            if current_pulse:
                                last_admission=dict(heartbeatId=current_pulse["id"],elapsed=current_pulse["elapsed"],
                                    ageSeconds=time.monotonic()-current_pulse["seenAt"],wirePairs=len(before)//2)
                            return same,box,before
                        except GLib.Error as error:
                            if not any(s in str(error) for s in ("UnknownObject","UnknownInterface","NoReply")):raise
                            prev=None
                        time.sleep(.05)
                    pulse=None
                raise AssertionError(("no bounded fresh admission; no semantic action dispatched",key,last_admission))
            def click(key,name=None,region=None,physical=False):
                r,b,before=admission(key,name,region)
                if last_admission:
                    assert pulse and time.monotonic()-pulse["seenAt"]<2.5 and wire()==before
                record_action(key,"physical-click" if physical else "AT-SPI-click",r["ref"],b,before)
                if physical:
                    x,y,w,h=b;assert w>0 and h>0
                    xdo("mousemove",round(x+w/2),round(y+h/2));xdo("click",1)
                else:do_click(access,r)
                return before
            def workspace_action(key,name,action,region=None,physical=False):
                before=click(key,name,region,physical)
                prior=latest_workspace(before);q,r=acknowledged("workspace.apply",before)
                assert q["params"]["action"]==action and q["params"]["campaignId"]==CID
                assert q["params"]["expectedWorkspaceRevision"]==prior["workspaceRevision"]
                accepted=r["result"]
                assert accepted["workspaceRevision"]==prior["workspaceRevision"]+1
                wait(lambda:latest_workspace()==accepted,45)
                return accepted
            def present(key,name,method,status):
                before=click(key,name)
                prior=latest_presentation(before);q,r=acknowledged(method,before)
                assert q["params"]["campaignId"]==CID and q["params"]["expectedPresentationRevision"]==prior["presentationRevision"]
                result=r["result"];assert result["status"]==status and result["presentationRevision"]==prior["presentationRevision"]+1
                return result
            def mode(want,dispatch=True):
                key="shell-mode-"+want
                opp="shell-mode-"+("gm" if want=="presenter" else "presenter")
                if dispatch:click(key,"GM workspace" if want=="gm" else "Presenter workspace")
                wait(lambda:(a:=row(key)) and (b:=row(opp)) and 20 in a["states"] and 20 not in b["states"],45)
            def public_capture(label):
                player=wait(lambda:window("Player preview"),45)
                pref=wait(lambda:native_windows(access,app_ref).get("Player preview"),45)
                xdo("windowmove",player,2350,30)
                r=wait(lambda:(r:=walk(access,pref)) and pick(r,"public-name")["name"]==PUBLIC and r,45)
                assert pick(r,"public-description")["name"]=="Public guide."
                assert all(v not in json.dumps(r) for v in PRIVATE+[CID,NPC["id"],str(PACKAGE)])
                assert all(EDITABLE not in v["states"] for v in r)
                (OUT/(label+".json")).write_text(json.dumps(r,indent=2))
                capture(player,label)
                assert int(run(env,"identify","-format","%k",OUT/(label+".png")))>16
                xdo("windowactivate","--sync",gm_wid)
                return player
            def unique_keys(expect_sidebar):
                r=rows()
                for k in LABELS:
                    assert len([x for x in r if x["id"]==k])<=1,(k,"duplicate")
                if not expect_sidebar:
                    assert all(not any(x["id"]==k for x in r) for k in ROSTER)
                return r
            def focus(key,name,region):
                r,box,before=admission(key,name,region)
                assert FOCUSABLE in r["states"],r
                if last_admission:
                    assert pulse and time.monotonic()-pulse["seenAt"]<2.5 and wire()==before
                record_action(key,"GrabFocus",r["ref"],box,before)
                entry=ACTIONS[-1]
                ref=tuple(r["ref"])
                assert call(access,ref,COMPONENT,"GrabFocus")[0]
                # Observe the exact real focused node immediately through
                # its current reference rather than a full-tree poll that
                # may miss focus before the next heartbeat disables it.
                # No repeat GrabFocus or semantic input if that one fails.
                def focused_now():
                    current=node(access,ref)
                    if current["id"]!=key or current["name"]!=name:return None
                    return current if FOCUSED in current["states"] and inside(current,region) else None
                try:
                    f=wait(focused_now,3 if last_admission else 45)
                except Exception:
                    entry["focusFailureWire"]=wire();entry["focusFailureRow"]=row(key)
                    (OUT/"actions.json").write_text(json.dumps(ACTIONS,indent=2))
                    raise
                assert f["name"]==name and f["ref"]==r["ref"]
                assert not receipts(settled()[len(before):],"workspace.apply")
                entry["focusWitness"]=dict(row=f,box=rect(f))
                (OUT/"actions.json").write_text(json.dumps(ACTIONS,indent=2))
                return rect(f)
            def toolbar_copy_toggle():
                # Positive adopted saved campaign, before any presentation is
                # staged or played. Only the optional controls are local.
                prior_names={
                    "campaign-title":PRIVATE[0],
                    "dirty-indicator":"NATIVE RUNE",
                    "active-path":str(PACKAGE),
                    "close-campaign":"Close campaign",
                    "toggle-recovery":"Recovery…",
                    "campaign-name":"New campaign name",
                    "new-campaign":"New",
                    "open-path":"Package folder path",
                    "browse-open":"Browse…",
                    "open-campaign":"Open",
                    "save-campaign":"Save",
                }
                action_keys={"close-campaign","toggle-recovery","new-campaign",
                             "browse-open","open-campaign","save-campaign"}
                copy_keys={"copy-path","browse-copy","create-saved-copy"}
                def exact_toolbar(opened,expected=None):
                    current=rows(); index={}
                    for k in set(prior_names)|copy_keys|{"toggle-save-copy","presenter-status"}:
                        found=[r for r in current if r["id"]==k]
                        assert len(found)<=1,(k,found)
                        if found:index[k]=found[0]
                    if any(k not in index for k in prior_names):return None
                    if any(index[k]["name"]!=name for k,name in prior_names.items()):return None
                    toggle=index.get("toggle-save-copy")
                    if not toggle or toggle["name"]!=("Hide Save Copy" if opened else "Save Copy…"):
                        return None
                    if toggle["role"]!=BUTTON or ENABLED not in toggle["states"]:return None
                    if not all(index[k]["role"]==BUTTON and ENABLED in index[k]["states"] and index[k].get("actions")==["click"]
                               for k in action_keys):return None
                    if index.get("presenter-status",{}).get("name")!="Stopped • saved checkpoint":return None
                    if opened:
                        if not copy_keys<=index.keys():return None
                        field=index["copy-path"]
                        if (field["name"]!="Unused .campaign copy path" or field["role"]!=TEXT_ENTRY
                            or not {EDITABLE,ENABLED}<=set(field["states"]) or field.get("text","")!=""):return None
                        for k,label in (("browse-copy","Browse…"),("create-saved-copy","Create saved copy")):
                            r=index[k]
                            if r["name"]!=label or r["role"]!=BUTTON or ENABLED not in r["states"] or r.get("actions")!=["click"]:return None
                    elif copy_keys&index.keys():return None
                    # Stable actual prior identities, values, roles, geometry,
                    # actions and availability, ignoring only current focus.
                    prior={k:dict(ref=index[k]["ref"],name=index[k]["name"],role=index[k]["role"],
                        enabled=ENABLED in index[k]["states"],editable=EDITABLE in index[k]["states"],
                        text=index[k].get("text"),actions=index[k].get("actions",[]),box=rect(index[k]))
                        for k in prior_names}
                    if expected is not None and prior!=expected:return None
                    return current,prior,toggle
                first,prior,toggle=wait(lambda:exact_toolbar(False),45)
                before=settled(); initial=latest_workspace(before); stopped=latest_presentation(before)
                snapshot(access,gm_ref,"toolbar-copy-before-tree");capture(gm_wid,"toolbar-copy-before")
                click("toggle-save-copy","Save Copy…")
                opened,_,opened_toggle=wait(lambda:exact_toolbar(True,prior),45)
                assert opened_toggle["ref"]==toggle["ref"]
                snapshot(access,gm_ref,"toolbar-copy-open-tree");capture(gm_wid,"toolbar-copy-open")
                click("toggle-save-copy","Hide Save Copy")
                closed,_,closed_toggle=wait(lambda:exact_toolbar(False,prior),45)
                assert closed_toggle["ref"]==toggle["ref"]
                snapshot(access,gm_ref,"toolbar-copy-closed-tree");capture(gm_wid,"toolbar-copy-closed")
                after=settled()
                assert after[:len(before)]==before
                # Exact sibling determines which methods are queries; no
                # campaign.copy, Save, workspace, recovery or public write.
                contract=json.loads(subprocess.check_output([HOST,"run"],env=env,input=json.dumps({"method":"system.describe","params":{}})+"\n",text=True))["result"]
                tail=[q["method"] for q in after[len(before)::2]]
                assert set(tail)<=set(contract["queries"]),tail
                assert latest_workspace(after)==initial and latest_presentation(after)==stopped
                assert not window("Player preview")
                assert sorted(p.name for p in OUT.glob("*.campaign"))==[PACKAGE.name]
                assert "unkeyed sibling shift under \"gm-window/campaign-toolbar\"" not in (OUT/"native.log").read_text()
                MEASUREMENTS["saveCopyToolbar"]=dict(priorControls=prior,toggleRef=toggle["ref"],
                    beforeWirePairs=len(before)//2,afterWirePairs=len(after)//2,readOnlyTail=tail,
                    localToggles=2,copyCreated=False,unkeyedCampaignToolbarWarning=False)
            def verify_npc_scroll_positions(trace,npc_id):
                # Exact existing record-editor view-position checkpoint
                # contract: only the intended focused NPC4 vertical position
                # and its history mirrors may change. Independent before/
                # after workspace.status receipts are mandatory, not a loose
                # allowlist of arbitrary workspace mutations.
                validated=[]
                destination=dict(kind="record",recordKind="npc",recordId=npc_id)
                for i,q in enumerate(trace):
                    if q["phase"]!="sent" or q["method"]!="workspace.apply" or q["params"]["action"]["kind"]!="setPosition":continue
                    assert i>=2 and i+3<len(trace),(q,"incomplete position checkpoint")
                    before_req,before_ack=trace[i-2:i]
                    after_ack,read_req,read_ack=trace[i+1:i+4]
                    for req,ack in ((before_req,before_ack),(read_req,read_ack)):
                        assert req["phase"]=="sent" and req["method"]=="workspace.status" and req["params"]=={}
                        assert ack["phase"]=="ack" and ack["method"]=="workspace.status" and ack["ok"] and ack["id"]==req["id"]
                    assert after_ack["phase"]=="ack" and after_ack["id"]==q["id"] and after_ack["ok"]
                    before=before_ack["result"];params=q["params"];action=params["action"]
                    assert set(params)=={"campaignId","expectedWorkspaceRevision","action"}
                    assert params["campaignId"]==before["campaignId"]==CID and params["expectedWorkspaceRevision"]==before["workspaceRevision"]
                    assert before["persisted"] and set(action)=={"kind","tabId","position"} and action["tabId"]==4
                    expected=copy.deepcopy(before);state=expected["state"];working=state["working"];pane=working["tree"]
                    assert pane["kind"]=="pane" and pane["id"]==working["focusedPane"]==2 and pane["activeTab"]==4
                    tabs=[t for t in pane["tabs"] if t["id"]==4]
                    assert len(tabs)==1 and tabs[0]["destination"]==destination
                    tab=tabs[0];y=action["position"]["scrollY"]
                    assert type(y) in (int,float) and math.isfinite(y) and 0<=y<=1e9 and abs(y-tab["position"]["scrollY"])>=.5
                    assert action["position"]==dict(tab["position"],scrollY=y)
                    tab["position"]=copy.deepcopy(action["position"])
                    for key in ("history","recentlyClosed"):
                        for visit in state[key]:
                            if visit["layoutId"]==state["activeLayout"] and visit["tab"]["destination"]==destination:
                                visit["paneId"]=pane["id"];visit["tab"]=copy.deepcopy(tab)
                    saved=[layout["saved"] for layout in state["layouts"] if layout["id"]==state["activeLayout"]]
                    assert len(saved)==1
                    expected["layoutDirty"]=working!=saved[0];expected["workspaceRevision"]+=1
                    assert after_ack["result"]==read_ack["result"]==expected,(q,after_ack["result"],expected)
                    validated.append(dict(id=q["id"],beforeRevision=before["workspaceRevision"],
                        afterRevision=expected["workspaceRevision"],scrollY=y))
                return validated
            def npc_owner(rows_,npc):
                ws=latest_workspace();working=ws["state"]["working"];pane=working["tree"]
                assert ws["campaignId"]==CID
                if (working["focusedPane"],pane["kind"],pane["id"],pane["activeTab"])!=(2,"pane",2,4):return False
                selected=[r for r in rows_ if r["id"]=="t-tab-4"]
                focus=[r for r in rows_ if r["id"]=="pane-2-focus-state"]
                if len(selected)!=1 or selected[0]["name"]!=npc["name"] or 23 not in selected[0]["states"]:return False
                if len(focus)!=1 or focus[0]["name"]!="Focused pane":return False
                if sum(r["id"].startswith("t-tab-") and 23 in r["states"] for r in rows_)!=1:return False
                tabs=[t for t in pane["tabs"] if t["id"]==4]
                return len(tabs)==1 and tabs[0]["destination"]==dict(kind="record",recordKind="npc",recordId=npc["id"])
            def central_viewport(npc):
                current=rows()
                assert npc_owner(current,npc),"central scroll owner changed"
                pane=pick(current,"pane-2-viewport")
                # Scope-generated exact mounted record scroll key contains
                # its campaign, pane2/tab4, typed NPC identity and focus.
                matches=[r for r in current if r["id"].startswith("directory-scroll-")
                    and CID in r["id"] and ('-2-4-Record { record_kind: Npc, record_id: "'+npc["id"]+'"' ) in r["id"]
                    and r["id"].endswith("-true")]
                assert len(matches)==1,matches
                vx,vy,vw,vh=rect(pane);sx,sy,sw,sh=rect(matches[0]);fx,fy,fw,fh=rect(pick(current,"status-footer"))
                bounds=(max(vx,sx),max(vy,sy),min(vx+vw,sx+sw),min(vy+vh,sy+sh,fy))
                assert bounds[2]-bounds[0]>30 and bounds[3]-bounds[1]>24,bounds
                return bounds
            def settled_position_trace():
                def complete():
                    current=wire()
                    if not current:return None
                    for i,q in enumerate(current):
                        if (q["phase"]=="sent" and q["method"]=="workspace.apply"
                            and q["params"]["action"]["kind"]=="setPosition" and i+3>=len(current)):
                            return None
                    return current
                return wait(complete,45)
            def central_seek(key,name,npc,direction="down"):
                # Actual local scroll only; owner and short window stay
                # fixed. If a 240pt X11 wheel notch overshoots, a mounted
                # target can be revealed once via ordinary accessible scroll.
                before=settled_position_trace();used_hint=False;previous_wheel=None
                def visible(row_,viewport):
                    if not row_ or row_["name"]!=name:return False
                    if inside(row_,viewport):return True
                    # The literal multiline field may be taller than the
                    # short body during a draft confirmation. Require actual
                    # usable intersecting text surface, exact editable scope
                    # and then actual keyboard focus (never click clipped text).
                    if key!="description-field" or row_["role"]!=TEXT_ENTRY or EDITABLE not in row_["states"]:return False
                    x,y,w,h=rect(row_);l,t,r,b=viewport
                    return h>b-t and w>0 and min(x+w,r)-max(x,l)>30 and min(y+h,b)-max(y,t)>=24
                for attempt in range(20):
                    current=rows()
                    assert npc_owner(current,npc)
                    viewport=central_viewport(npc)
                    row_=next((r for r in current if r["id"]==key),None)
                    box=rect(row_) if row_ else None
                    if visible(row_,viewport):
                        # No hidden pending scroll may be flushed as part of
                        # the next semantic action. View-position debounce is
                        # 220ms; allow actual wheel motion to settle.
                        time.sleep(.45)
                        again=row(key)
                        if again and again["ref"]==row_["ref"] and visible(again,central_viewport(npc)):
                            after=settled_position_trace()
                            assert after[:len(before)]==before
                            assert all(q["params"]["action"]["kind"]=="setPosition" for q,r in receipts(after[len(before):],"workspace.apply"))
                            verify_npc_scroll_positions(after,npc["id"])
                            return again
                    chosen=direction;method="wheel"
                    if box:
                        x,y,w,h=box
                        if y<viewport[1]:chosen="up"
                        elif y+h>viewport[3]:chosen="down"
                        partial=y<viewport[3] and y+h>viewport[1]
                        overshot=previous_wheel is not None and chosen!=previous_wheel
                        if (row_["name"]==name and (partial or overshot) and not used_hint):
                            method="ScrollIntoView"
                            assert call(access,tuple(row_["ref"]),COMPONENT,"ScrollTo",GLib.Variant("(u)",(6,)))[0]
                            used_hint=True
                    if method=="wheel":
                        l,t,r,b=viewport
                        xdo("mousemove",round((l+r)/2),round((t+b)/2))
                        xdo("click",4 if chosen=="up" else 5)
                        previous_wheel=chosen
                    time.sleep(.3)
                    seen=row(key)
                    with (OUT/"central-dossier-reexposure.jsonl").open("a") as log:
                        log.write(json.dumps(dict(key=key,method=method,direction=chosen if method=="wheel" else None,
                            viewport=list(viewport),before=box,after=rect(seen) if seen else None))+"\n")
                    after=settled_position_trace()
                    assert after[:len(before)]==before
                    assert all(q["params"]["action"]["kind"]=="setPosition" for q,r in receipts(after[len(before):],"workspace.apply"))
                    verify_npc_scroll_positions(after,npc["id"])
                raise AssertionError(("central dossier control not reached at exact short viewport",key,npc["id"]))
            def wheel(direction):
                left,top,right,bottom=sidebar_bounds()
                xdo("mousemove",round((left+right)/2),round((top+bottom)/2))
                xdo("click",4 if direction=="up" else 5)
                # Local scroll only. Never dispatch another semantic action
                # to repair a missed click.
                time.sleep(.18)
            def seek(key,name,direction):
                initial=row(key);first=rect(initial) if initial else None
                before=settled()
                wheel_steps=0
                used_hint=False
                previous_wheel=None
                for n in range(30):
                    r=row(key);viewport=sidebar_bounds()
                    box=rect(r) if r else None
                    if r and r["name"]==name and inside(r,viewport):
                        # Two actual geometry observations before any focus or
                        # physical navigation. A later action is separately
                        # admitted against live viewport geometry.
                        again=row(key)
                        if again and again["ref"]==r["ref"] and rect(again)==box and inside(again,sidebar_bounds()):
                            current=settled()
                            assert current[:len(before)]==before
                            assert not receipts(current[len(before):],"workspace.apply")
                            return wheel_steps,first,box
                        continue
                    method="wheel"
                    chosen=direction
                    if box:
                        x,y,w,h=box
                        if y<viewport[1]:chosen="up"
                        elif y+h>viewport[3]:chosen="down"
                        partial=(y<viewport[3] and y+h>viewport[1])
                        overshot=previous_wheel is not None and chosen!=previous_wheel
                        # One X11 notch moved 240pt in the v5 proof, more
                        # than the short viewport. For a mounted clipped
                        # intermediate row, use the normal local accessible
                        # ScrollIntoView operation once, rather than
                        # oscillating across an unreachable wheel gap.
                        # The last NPC at the end first receives a real down
                        # wheel so the viewport can reach its clamped end.
                        allow_hint=(key!="npc-12" or direction!="down" or wheel_steps>0)
                        if (r["name"]==name and (partial or overshot)
                            and not used_hint and allow_hint):
                            method="ScrollIntoView"
                            ref=tuple(r["ref"])
                            assert COMPONENT in r["interfaces"]
                            assert call(access,ref,COMPONENT,"ScrollTo",GLib.Variant("(u)",(6,)))[0]
                            used_hint=True
                            time.sleep(.18)
                    if method=="wheel":
                        wheel(chosen)
                        wheel_steps+=1
                        previous_wheel=chosen
                    observed=row(key)
                    log_entry=dict(key=key,name=name,method=method,
                        direction=chosen if method=="wheel" else None,before=box,
                        viewport=list(viewport),after=rect(observed) if observed else None)
                    with (OUT/"sidebar-reexposure.jsonl").open("a") as log:
                        log.write(json.dumps(log_entry)+"\n")
                    current=settled()
                    assert current[:len(before)]==before
                    assert not receipts(current[len(before):],"workspace.apply")
                raise AssertionError(("not fully exposed in actual sidebar viewport",key,first,sidebar_bounds()))
            before=click("open-campaign","Open")
            q,r=acknowledged("campaign.open",before)
            assert q["params"]["path"]==str(PACKAGE)
            source_revision=r["result"]["revision"]
            wait(lambda:enabled("stage-npc"),45)
            assert latest_workspace()["state"]["working"]["sidebar"]==dict(open=True,width=200.0)
            if args.toolbar_copy_toggle:
                toolbar_copy_toggle()
            present("stage-npc","Stage saved NPC","presentation.stage","stopped")
            present("play","Play","presentation.play","live")
            mode("presenter",False)
            # Play opens/activates the independent Player. The previous
            # verifier correctly refused Pause while the GM X window did
            # not have focus, but it had never returned focus to that window.
            # Explicitly attach and move the actual owned Player away from
            # the GM before reacquiring the exact GM focus, no semantic replay.
            player_before_pause=wait(lambda:window("Player preview"),45)
            owned_player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"),45)
            focus_before=int(xdo("getwindowfocus"),0)
            xdo("windowmove",player_before_pause,2350,30)
            xdo("windowactivate","--sync",gm_wid)
            focus_after=wait(lambda:f if (f:=int(xdo("getwindowfocus"),0))==int(gm_wid,0) else None,45)
            assert focus_after==int(gm_wid,0)
            MEASUREMENTS["playFocus"]=dict(playerWindow=player_before_pause,
                playerRef=list(owned_player_ref),gmWindow=gm_wid,
                beforeFocus=focus_before,afterFocus=focus_after)
            snapshot(access,gm_ref,"pre-pause-gm-tree")
            capture(gm_wid,"pre-pause-gm")
            held=present("pause","Pause","presentation.pause","paused")
            mode("gm")
            player=public_capture("held-before")
            assert player==player_before_pause
            assert held["live"]["description"]==held["next"]["description"]=="Public guide."
            # Narrowest supported preference and a short actual GM window.
            xdo("windowsize",gm_wid,1100,720)
            wait(lambda:window_geometry()[2:]==(1100,720),45)
            MEASUREMENTS["shortWindow"]=window_geometry();MEASUREMENTS["narrowBounds"]=sidebar_bounds()
            # Initial short viewport cannot already expose the last NPC.
            first_last=row("npc-12")
            assert not inside(first_last,sidebar_bounds()),("short viewport failed to exercise clipping",rect(first_last))
            unique_keys(True)
            # Actual keyboard traversal from Search to the next adjacent
            # Archive button. Focus-only interactions issue no workspace RPC.
            sought=seek("workspace-search",LABELS["workspace-search"],"up")
            focus("workspace-search","Search",sidebar_bounds)
            prior=settled();xdo("key","Tab")
            wait(lambda:(r:=row("workspace-archive")) and FOCUSED in r["states"] and inside(r,sidebar_bounds()),45)
            assert not receipts(settled()[len(prior):],"workspace.apply")
            MEASUREMENTS["keyboardTab"]={"from":"workspace-search","to":"workspace-archive","initial":sought}
            reached={}
            # Every directory action must be uniquely mounted, focusable and
            # physically exposed, not merely an offscreen AT-SPI action.
            for k,name in LABELS.items():
                n,initial,final=seek(k,name,"down")
                reached[k]=dict(scrollSteps=n,initial=initial,exposed=focus(k,name,sidebar_bounds))
            # Formerly fixed Create NPC and roster entries now live in the
            # same scroller. Prove all of them can be physically exposed.
            for k,name in {"npc-name":"New NPC name","create-npc":"Create NPC",**ROSTER}.items():
                n,initial,final=seek(k,name,"down")
                reached[k]=dict(scrollSteps=n,initial=initial,exposed=focus(k,name,sidebar_bounds))
            assert sum(v["scrollSteps"] for v in reached.values())>0
            MEASUREMENTS["narrowReachability"]=reached
            snapshot(access,gm_ref,"narrow-last-npc-tree");capture(gm_wid,"narrow-last-npc")
            last_npc=BASELINE["npcs"][-1]
            seek("npc-12",ROSTER["npc-12"],"down")
            opened=workspace_action("npc-12",ROSTER["npc-12"],dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=last_npc["id"]),paneId=None),sidebar_bounds,True)
            def accepted_owner():
                actual=rows()
                if not npc_owner(actual,last_npc):return None
                wire_now=settled()
                exact_npc=[a["result"] for q,a in receipts(wire_now,"npc.get")
                    if q["params"]==dict(npcId=last_npc["id"]) and a["result"]==dict(npc=last_npc,revision=source_revision)]
                lifecycle=[a["result"] for q,a in receipts(wire_now,"record.lifecycle.get")
                    if q["params"]==dict(target=dict(kind="npc",id=last_npc["id"]))
                    and a["result"]==dict(revision=source_revision,record=dict(target=dict(kind="npc",id=last_npc["id"]),
                        name=last_npc["name"],nameTruncated=False,status="active"))]
                return actual if exact_npc and lifecycle else None
            owner=wait(accepted_owner,45)
            assert window_geometry()[2:]==(1100,720)
            snapshot(access,gm_ref,"narrow-npc-owner-tree");capture(gm_wid,"narrow-npc-owner")
            # At this exact short viewport the record lifecycle and connected
            # sessions are visible first; the editable dossier is below them.
            # Reveal it without resizing or switching owner.
            central_seek("npc-edit","Edit NPC",last_npc)
            assert npc_owner(rows(),last_npc)
            heading=row("selected-npc")
            if heading:assert heading["name"]==last_npc["name"]
            snapshot(access,gm_ref,"narrow-dossier-edit-revealed-tree");capture(gm_wid,"narrow-dossier-edit-revealed")
            click("npc-edit","Edit NPC",lambda:central_viewport(last_npc))
            # Dirty navigation from the now scroll-displaced roster: reveal
            # the exact local field, then focus and type once.
            field=central_seek("description-field","Description for Players",last_npc)
            assert field.get("text","")=="" and EDITABLE in field["states"]
            ref,box,prior=admission("description-field","Description for Players")
            assert ref["ref"]==field["ref"] and EDITABLE in ref["states"] and ref.get("text","")==""
            l,t,r,b=central_viewport(last_npc);x,y,w,h=rect(ref)
            assert min(x+w,r)-max(x,l)>30 and min(y+h,b)-max(y,t)>=24
            if last_admission:
                assert pulse and time.monotonic()-pulse["seenAt"]<2.5 and wire()==prior
            record_action("description-field","GrabFocus",ref["ref"],box,prior)
            assert call(access,tuple(ref["ref"]),COMPONENT,"GrabFocus")[0]
            focused_field=wait(lambda:r if (r:=node(access,tuple(ref["ref"]))) and r["id"]=="description-field"
                and FOCUSED in r["states"] and EDITABLE in r["states"] else None,3)
            assert focused_field.get("text","")==""
            xdo("type","--clearmodifiers","--delay","35",PRIVATE[3])
            wait(lambda:(r:=row("description-field")) and r.get("text")==PRIVATE[3],45)
            seek("workspace-characters","Characters","up")
            before=click("workspace-characters","Characters",sidebar_bounds,True)
            guarded_workspace=latest_workspace(before)
            wait(lambda:enabled("draft-nav-cancel") and enabled("draft-nav-save") and enabled("draft-nav-discard"),45)
            assert not receipts(settled()[len(before):],"workspace.apply")
            snapshot(access,gm_ref,"dirty-directory-cancel-tree");capture(gm_wid,"dirty-directory-cancel")
            cancel_prefix=click("draft-nav-cancel","Cancel")
            wait(lambda:not row("draft-navigation-confirmation") and npc_owner(rows(),last_npc),45)
            cancel_after=settled()
            assert not receipts(cancel_after[len(cancel_prefix):],"workspace.apply")
            assert latest_workspace(cancel_after)==guarded_workspace
            field=central_seek("description-field","Description for Players",last_npc)
            assert field.get("text")==PRIVATE[3],"dirty Cancel lost exact local text"
            central_seek("discard","Cancel",last_npc,"up")
            click("discard","Cancel",lambda:central_viewport(last_npc))
            # Editor dismissal may leave the read-only content below a long
            # scroll. Verify owner and actual clean shell status, not merely
            # invisibility of a scrolled-out editor field.
            wait(lambda:enabled("workspace-sidebar") and npc_owner(rows(),last_npc),45)
            central_seek("npc-edit","Edit NPC",last_npc,"up")
            assert not row("description-field")
            assert window_geometry()[2:]==(1100,720)
            # A real narrow scroll action opens the last directory; prior
            # Cancel did not issue a request. Then widen using the actual
            # sidebar width controls/drag.
            seek("workspace-scenes","Scenes","down")
            scenes=workspace_action("workspace-scenes","Scenes",dict(kind="open",destination=dict(kind="directory",directory="scenes"),paneId=None),sidebar_bounds,True)
            expected=latest_workspace()
            assert expected==scenes
            xdo("windowsize",gm_wid,2200,1500)
            wait(lambda:window_geometry()[2:]==(2200,1500),45)
            before=settled()
            hrow=wait(lambda:row("gm-sidebar-resize"),45)
            box=rect(hrow);assert settled()==before
            x,y,w,h=box;assert w>0 and h>0
            # Resize handle is a drag-only control. Exact single physical
            # edge gesture; no semantic write before release.
            xdo("mousemove",round(x+w/2),round(y+min(80,h/2)));xdo("mousedown",1)
            xdo("mousemove",round(x+w/2+120),round(y+min(80,h/2)))
            wait(lambda:abs(rect(row("gm-sidebar-resize"))[0]-x-120)<=1,45)
            assert not receipts(settled()[len(before):],"workspace.apply")
            xdo("mouseup",1)
            q,r=acknowledged("workspace.apply",before)
            assert q["params"]==dict(campaignId=CID,expectedWorkspaceRevision=scenes["workspaceRevision"],action=dict(kind="setSidebar",open=True,width=320.0))
            assert r["result"]["workspaceRevision"]==scenes["workspaceRevision"]+1
            wide=r["result"];MEASUREMENTS["wideBounds"]=sidebar_bounds()
            # At wide size all sidebar category/roster controls are again
            # independently reachable by actual focus; no duplicate keys.
            unique_keys(True)
            seek("workspace-search","Search","up")
            wide_reached={}
            for k,name in {**LABELS,"npc-name":"New NPC name","create-npc":"Create NPC",**ROSTER}.items():
                n,_,_=seek(k,name,"down")
                wide_reached[k]=dict(scrollSteps=n,box=focus(k,name,sidebar_bounds))
            MEASUREMENTS["wideReachability"]=wide_reached
            snapshot(access,gm_ref,"wide-sidebar-tree");capture(gm_wid,"wide-sidebar")
            hidden=workspace_action("workspace-sidebar","Hide sidebar",dict(kind="setSidebar",open=False,width=320.0))
            wait(lambda:not row("gm-sidebar-resize") and row("workspace-sidebar")["name"]=="Show sidebar",45)
            hidden_rows=unique_keys(False)
            # Full-width toolbar fallback, same labels/keys exactly once.
            wx,wy,ww,wh=window_geometry();whole=(wx,wy,wx+ww,wy+wh)
            for k,name in LABELS.items():
                assert sum(r["id"]==k for r in hidden_rows)==1,(k,"missing fallback")
                focus(k,name,whole)
            snapshot(access,gm_ref,"hidden-fallback-tree");capture(gm_wid,"hidden-fallback")
            fallback=workspace_action("workspace-characters","Characters",dict(kind="open",destination=dict(kind="directory",directory="characters"),paneId=None),whole,True)
            visible=workspace_action("workspace-sidebar","Show sidebar",dict(kind="setSidebar",open=True,width=320.0))
            wait(lambda:row("gm-sidebar-resize"),45)
            unique_keys(True)
            assert player==public_capture("held-after")
            same=subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"held-after.png"),"null:"],env=env,text=True,capture_output=True)
            assert same.returncode==0,(same.stdout,same.stderr)
            now=latest_presentation()
            for k in ("status","live","next","liveSelection","nextSelection","checkpointPaused"):
                assert now[k]==held[k],(k,now[k],held[k])
            present("stop","Stop","presentation.stop","stopped")
            wait(lambda:not window("Player preview"),45)
            before=click("close-campaign","Close campaign")
            acknowledged("campaign.close",before)
            final_trace=settled()
            expected_actions=[
                dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=last_npc["id"]),paneId=None),
                dict(kind="open",destination=dict(kind="directory",directory="scenes"),paneId=None),
                dict(kind="setSidebar",open=True,width=320.0),
                dict(kind="setSidebar",open=False,width=320.0),
                dict(kind="open",destination=dict(kind="directory",directory="characters"),paneId=None),
                dict(kind="setSidebar",open=True,width=320.0),
            ]
            actual_actions=[q["params"]["action"] for q,r in receipts(final_trace,"workspace.apply")]
            position_receipts=verify_npc_scroll_positions(final_trace,last_npc["id"])
            assert position_receipts,"central scroll never produced accepted exact view positions"
            assert [a for a in actual_actions if a["kind"]!="setPosition"]==expected_actions
            first_open=actual_actions.index(expected_actions[0]);scenes_open=actual_actions.index(expected_actions[1])
            assert all(first_open < i < scenes_open for i,a in enumerate(actual_actions) if a["kind"]=="setPosition")
            MEASUREMENTS["centralPositionReceipts"]=position_receipts
            methods=[q["method"] for q in final_trace[::2]]
            for m in ("campaign.open","campaign.close","presentation.stage","presentation.play","presentation.pause","presentation.stop"):
                assert methods.count(m)==1,(m,methods)
            contracts=json.loads(subprocess.check_output([HOST,"run"],env=env,input=json.dumps({"method":"system.describe","params":{}})+"\n",text=True))["result"]
            allowed={"campaign.open","campaign.close","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
            assert set(methods)<=set(contracts["queries"])|allowed,set(methods)-set(contracts["queries"])-allowed
            # Fresh independent raw readback after ordinary GUI close.
            inputs=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("campaign.inspect",{}),("workspace.status",{}),("presentation.status",{}),("presentation.live",{})]
            rr=[json.loads(l)["result"] for l in subprocess.check_output([HOST,"run"],env=env,input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in inputs),text=True).splitlines()]
            assert rr[0]["campaign"]==rr[1]["campaign"]==BASELINE and not rr[1]["dirty"]
            assert rr[2]["state"]==visible["state"] and rr[2]["persisted"]
            assert rr[3]["status"]=="stopped" and rr[4] is None
            assert all(v not in json.dumps([rr[3]["live"],rr[3]["next"]]) for v in PRIVATE+[CID,NPC["id"],str(PACKAGE)])
            (OUT/"readback.json").write_text(json.dumps(rr,indent=2))
            assert HASHES=={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
            if args.toolbar_copy_toggle:
                assert "unkeyed sibling shift under \"gm-window/campaign-toolbar\"" not in (OUT/"native.log").read_text()
            (OUT/"report.json").write_text(json.dumps(dict(passed=True,hashes=HASHES,
                verifierSha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
                scope="private synthetic actual X11",measurements=MEASUREMENTS,actions=actual_actions,expectedNavigationActions=expected_actions,heldPixelAE=0,wirePairs=len(final_trace)//2),indent=2))
        except Exception as error:
            (OUT/"failure.json").write_text(json.dumps(dict(error=repr(error),hashes=HASHES,measurements=MEASUREMENTS),indent=2))
            try:
                if (wid:=window("Campaign Manager")):capture(wid,"failed-gm")
                snapshot(access,gm_ref,"failed-gm-tree")
            except Exception:pass
            raise
        finally:
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()

proof()
assert HASHES=={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
print("PASS: actual GM directory/roster minimum-width short and wide sidebar, focus/wheel, guarded dirty Cancel, fallback and held Player privacy")
