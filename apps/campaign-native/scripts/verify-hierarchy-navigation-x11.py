#!/usr/bin/python3
"""Actual accepted location/faction hierarchy and exact read-only linked navigation, private synthetic X11."""
import base64, hashlib, io, json, os, select, shutil, subprocess, sys, tempfile, time
from pathlib import Path
SOURCE_SCRIPTS=Path(os.environ.get("CAMPAIGN_NATIVE_SCRIPTS",Path(__file__).resolve().parent)).resolve()
assert (SOURCE_SCRIPTS/"compact_evidence.py").is_file()
sys.path.insert(0,str(SOURCE_SCRIPTS))
from compact_evidence import capture_full_readback, exact_result
if os.environ.get("CAMPAIGN_DOSSIER_ART_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_DOSSIER_ART_WIRE"],"w",buffering=1) as log:
        try:
            for line in sys.stdin:
                req=json.loads(line)
                log.write(json.dumps(dict(method=req["method"],phase="sent",params=req["params"],id=req["id"],jsonrpc=req["jsonrpc"]))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                row=json.loads(response)
                assert row["id"]==req["id"] and row["jsonrpc"]==req["jsonrpc"]=="2.0"
                log.write(json.dumps(dict(method=req["method"],phase="ack",id=row["id"],jsonrpc=row["jsonrpc"],
                    ok="result" in row,result=row.get("result"),error=row.get("error"),
                    **capture_full_readback(child, req, row, ('campaign.open',))))+"\n")
                sys.stdout.write(response);sys.stdout.flush()
        finally:
            child.stdin.close()
            assert child.wait(timeout=15)==0
    Path(os.environ["CAMPAIGN_DOSSIER_ART_WIRE"]).with_name("relay-closed.json").write_text(
        json.dumps(dict(closed=True,hostExit=0))+"\n")
    sys.exit()

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play
from PIL import Image, ImageChops

APP = SOURCE_SCRIPTS.parent
HOST = Path(os.environ.get("CAMPAIGN_HOST", APP.parent.parent / "target/debug/campaign")).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) >= 2 else Path(tempfile.mkdtemp(prefix="native-a11y-proof-"))
AUDIT_ONLY=sys.argv[2:]==["--audit-existing"]
assert len(sys.argv)<=2 or AUDIT_ONLY
if AUDIT_ONLY:
    assert OUT.is_dir()
    packages=list(OUT.glob("synthetic-*/synthetic.campaign"))
    assert len(packages)==1 and packages[0].resolve().is_relative_to(OUT)
    PACKAGE=packages[0]
else:
    OUT.mkdir(parents=True, exist_ok=False)
    PACKAGE = Path(tempfile.mkdtemp(prefix="synthetic-", dir=OUT)) / "synthetic.campaign"
WIRE = OUT / "wire.jsonl"
HASHES={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
MEASUREMENTS={}
DISPATCHES=[]


# Distinct, high-contrast synthetic raster fixtures; no user artwork.
def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            row=json.loads(p.stdout.readline());assert row["id"]==serial and "result" in row,row
            r=row["result"];rev=r.get("revision",rev) if isinstance(r,dict) else rev;return r
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name="PRIVATE synthetic hierarchy")["campaign"]["id"]
        npc=edit("npc.create",name="Synthetic guide")["npc"]
        npc["presentation"]["playerDescription"]="Public held guide."
        npc=edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],notes=[{"type":"p","children":[{"text":"PRIVATE HELD NOTE"}]}])["npc"]
        missing_npc=edit("npc.create",name="Historical guide")["npc"]
        records={"npc":npc,"missing_npc":missing_npc}
        def location(label,name,parent=None):
            r=edit("location.create",name=name)["location"]
            if parent:r["parentId"]=records[parent]["id"];r=edit("location.update",location=r)["location"]
            records[label]=r;return r
        def faction(label,name,parent=None):
            r=edit("faction.create",name=name)["faction"]
            if parent:edit("faction.structure.set",factionId=r["id"],structure=dict(parentId=records[parent]["id"],allies=[],rivals=[]))
            records[label]=r;return r
        location("north","North region");location("south","South region")
        location("north_twin","Twin harbor","north");location("south_twin","Twin harbor","south")
        location("inn","Harbor inn","north_twin")
        location("old","Archived ridge");location("hamlet","Retained hamlet","old")
        location("zeta","Zeta terminus")
        for i in range(40):location("filler-"+str(i),f"South village {i:02}","south")
        faction("north_faction","North guild");faction("south_faction","South guild")
        faction("north_chapter","Twin chapter","north_faction");faction("south_chapter","Twin chapter","south_faction")
        faction("old_faction","Archived council");faction("retained_chapter","Retained chapter","old_faction")
        records["north_twin"]["associatedNpcs"]=[dict(targetId=npc["id"],label="Exact private guide"),dict(targetId=missing_npc["id"],label="Retained unavailable guide")]
        records["north_twin"]["associatedFactions"]=[dict(targetId=records["north_chapter"]["id"],label="Exact private association")]
        records["north_twin"]=edit("location.update",location=records["north_twin"])["location"]
        for kind,label in (("location","old"),("faction","old_faction"),("npc","missing_npc")):
            edit("record.archive",target=dict(kind=kind,id=records[label]["id"]))
        target=dict(kind="npc",id=missing_npc["id"])
        call("record.deletePreview",target=target)
        edit("record.deletePermanent",target=target,confirmation=dict(target=target,confirmed=True))
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action)
            return ws
        tabs={}
        for label,dest in (("npc",dict(kind="record",recordKind="npc",recordId=npc["id"])),("locations",dict(kind="directory",directory="locations")),("factions",dict(kind="directory",directory="factions"))):
            act(dict(kind="open",destination=dest));tabs[label]=ws["state"]["working"]["tree"]["activeTab"]
        act(dict(kind="focus",tabId=tabs["npc"]));act(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=8)==0
        assert next(r for r in baseline["locations"] if r["id"]==records["hamlet"]["id"])["parentId"]==records["old"]["id"]
        assert next(r for r in baseline["locations"] if r["id"]==records["north_twin"]["id"])["associatedNpcs"][1]["targetId"]==missing_npc["id"]
        return cid,tabs,baseline,{k:r["id"] for k,r in records.items()}
if AUDIT_ONLY:
    evidence=json.loads((OUT/"measurements.json").read_text())
    assert {k:evidence[k] for k in HASHES}==HASHES
    IDS=evidence["ids"];TABS=evidence["tabs"]
    BASELINE=next(exact_result(r)["campaign"] for r in map(json.loads,WIRE.read_text().splitlines())
                  if r["phase"]=="ack" and r["method"]=="campaign.open" and r["result"]["campaign"] is not None)
    CID=BASELINE["id"]
else:
    CID,TABS,BASELINE,IDS=seed()
ARCHIVED={(r["kind"],r["id"]) for r in BASELINE["recordLifecycle"]["archived"]}
INDEX={kind:{r["id"]:i for i,r in enumerate(r for r in BASELINE[kind+"s"] if (kind,r["id"]) not in ARCHIVED)} for kind in ("location","faction")}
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


def pick(rows, accessible_id):
    found = [row for row in rows if row["id"] == accessible_id]
    assert len(found) == 1, (accessible_id, found)
    return found[0]


def do_click(connection, row):
    assert row["name"], row
    assert row["role"] in (BUTTON,37,62) and ENABLED in row["states"] and "click" in row.get("actions", []), row
    index = row["actions"].index("click")
    assert call(connection, tuple(row["ref"]), ACTION, "DoAction", GLib.Variant("(i)", (index,)))[0]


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
    with tempfile.TemporaryDirectory(prefix="campaign-a11y-",ignore_cleanup_errors=True) as private:
        runtime = Path(private)
        for name in ("runtime", "cache", "config", "data", "state", "home"):
            (runtime / name).mkdir(mode=0o700)
        env = dict({k:v for k,v in os.environ.items() if not k.startswith("CAMPAIGN_")},
                   XDG_RUNTIME_DIR=str(runtime / "runtime"),
                   XDG_CACHE_HOME=str(runtime / "cache"), XDG_CONFIG_HOME=str(runtime / "config"),
                   XDG_DATA_HOME=str(runtime / "data"), XDG_STATE_HOME=str(runtime/"state"),
                   HOME=str(runtime/"home"),GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0")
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
            x = launch(env, [xvfb, "-displayfd", "1", "-screen", "0", "3000x1800x24", "-nolisten", "tcp", "-ac"],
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_DOSSIER_ART_PROXY="1", CAMPAIGN_DOSSIER_ART_WIRE=str(WIRE),
                       CAMPAIGN_NATIVE_SCRIPTS=str(SOURCE_SCRIPTS))
            native = launch(env, [NATIVE, str(PACKAGE)], stdout=open_log("native.log"), stderr=subprocess.STDOUT)
            assert os.path.samefile(f"/proc/{native.pid}/exe",NATIVE)
            def exact_sibling():
                for pid in run(env,"ps","-o","pid=","--ppid",native.pid,required=False).split():
                    try:
                        argv=Path(f"/proc/{pid}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                        if argv[1:]!=[os.fsencode(Path(__file__).resolve()),b"serve"]:continue
                        assert f"PPid:\t{native.pid}" in Path(f"/proc/{pid}/status").read_text().splitlines()
                        for hp in run(env,"ps","-o","pid=","--ppid",pid,required=False).split():
                            if os.path.samefile(f"/proc/{hp}/exe",HOST):
                                host_argv=Path(f"/proc/{hp}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                                assert host_argv==[os.fsencode(HOST),b"serve"]
                                assert f"PPid:\t{pid}" in Path(f"/proc/{hp}/status").read_text().splitlines()
                                return dict(nativePid=native.pid,relayPid=int(pid),hostPid=int(hp),
                                    relayArgv=[os.fsdecode(x) for x in argv],hostArgv=[os.fsdecode(x) for x in host_argv])
                    except FileNotFoundError:pass
            MEASUREMENTS["sibling"]=wait(exact_sibling)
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
            def light_rows():
                found=[]
                def descend(ref):
                    props=properties(access,ref,A)
                    found.append(dict(ref=ref,id=props.get("AccessibleId",""),name=props.get("Name","")))
                    for child in children(access,ref):descend(child)
                descend(gm_ref)
                return found
            def rows():return wait(light_rows)
            def keyed(key):return wait(lambda:node(access,tuple(pick(rows(),key)["ref"])))
            def exists(key): return any(r["id"]==key for r in rows())
            def enabled(key): return exists(key) and ENABLED in keyed(key)["states"]
            def wire():
                if not WIRE.exists():return []
                return [json.loads(l) for l in WIRE.read_text().splitlines() if l.endswith("}")]
            def complete_wire():
                if not WIRE.exists():return []
                raw=WIRE.read_text()
                if not raw or not raw.endswith("\n"):return []
                try:return [json.loads(line) for line in raw.splitlines()]
                except json.JSONDecodeError:return []
            def closed(trace):
                if not trace or len(trace)%2:return False
                ids=[r.get("id") for r in trace[::2]]
                return None not in ids and len(ids)==len(set(ids)) and all(
                    s["phase"]=="sent" and a["phase"]=="ack" and s["method"]==a["method"]
                    and s["id"]==a["id"] and s["jsonrpc"]==a["jsonrpc"]=="2.0" and a["ok"] and a["error"] is None
                    for s,a in zip(trace[::2],trace[1::2],strict=True))
            def last_heartbeat(trace):
                return next((r for r in reversed(trace) if r["phase"]=="ack"
                             and r["method"]=="presentation.heartbeat" and r["ok"]),None)
            def stable_action(key, guard=None, rect=False, require_heartbeat_after=None):
                previous=[None]
                def admitted():
                    last=previous[0];previous[0]=None
                    trace=complete_wire()
                    if not closed(trace):return None
                    snap=rows(); target=pick(snap,key)
                    row=node(access,tuple(target["ref"]))
                    if (not row["name"] or ENABLED not in row["states"]
                            or row.get("actions",[]).count("click")!=1):
                        return None
                    mode=next((x["name"] for x in snap if x["id"]=="presenter-status"),None)
                    hb=last_heartbeat(trace)
                    if mode=="Paused • Live held":
                        elapsed=next((x["name"] for x in snap if x["id"]=="presenter-elapsed"),None)
                        if hb is None:return None
                        if (not hb["result"].get("checkpointed")
                                or elapsed!=f"Checkpoint elapsed: {hb['result']['elapsedMs']//1000} s"):
                            return None
                        if require_heartbeat_after is not None and hb["id"]<=require_heartbeat_after:
                            return None
                    elif require_heartbeat_after is not None:return None
                    if guard is not None and not guard(snap,trace):return None
                    geometry=call(access,tuple(row["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0] if rect else None
                    if geometry is not None:
                        x,y,w,h=geometry
                        if not(w>0 and h>0 and 0<x<1600 and 400<y<1500):return None
                    end=complete_wire()
                    if not closed(end) or end!=trace:return None
                    token=(tuple(row["ref"]),row["name"],row["role"],tuple(row["actions"]),geometry)
                    if require_heartbeat_after is not None:
                        token+=(hb["id"],len(trace))
                    previous[0]=token
                    if token!=last:return None
                    return dict(row=row,geometry=geometry,heartbeat=hb,wirePairs=len(trace)//2,
                                workspace=workspace(),mode=mode,tree=snap)
                return wait(admitted,45)
            def click(key,guard=None,require_heartbeat_after=None):
                admission=stable_action(key,guard,require_heartbeat_after=require_heartbeat_after)
                row=admission["row"];ref=tuple(row["ref"])
                assert ENABLED in state(access,ref)
                assert properties(access,ref,A)["Name"]==row["name"]
                do_click(access,row)
                DISPATCHES.append(dict(kind="atspi",key=key,ref=row["ref"],wirePairs=admission["wirePairs"]))
                return admission
            def workspace():
                for r in reversed(wire()):
                    if r["phase"]=="ack" and r["method"] in ("workspace.status","workspace.apply") and r["ok"]:return r["result"]
            def active():
                w=workspace();tree=w["state"]["working"]["tree"]
                assert tree["kind"]=="pane",tree
                return next(t for t in tree["tabs"] if t["id"]==tree["activeTab"])
            def destination(kind,label):return dict(kind="record",recordKind=kind,recordId=IDS[label])
            def navigate(key,expected):
                before=active()["destination"];count=wire_count("workspace.apply",sent=True)
                click(key,guard=lambda snap,trace:active()["destination"]==before and wire_count("workspace.apply",sent=True)==count)
                wait(lambda:active()["destination"]==expected)
                assert wire_count("workspace.apply",sent=True)==count+1
            def dkey(kind,label):return f"directory-2-dossier-{INDEX[kind][IDS[label]]}"
            def toggle(kind,label):return f"directory-2-hierarchy-toggle-{INDEX[kind][IDS[label]]}"
            def replace(key,value):
                r=wait(lambda:r if (r:=keyed(key)) and EDITABLE in r["states"] and ENABLED in r["states"] else None)
                assert call(access,tuple(r["ref"]),COMPONENT,"GrabFocus")[0]
                wait(lambda:FOCUSED in keyed(key)["states"])
                xdo("key","ctrl+a");time.sleep(.15)
                if value:xdo("type","--clearmodifiers",value)
                else:xdo("key","BackSpace")
                DISPATCHES.append(dict(kind="native-input",key=key,text=value))
                wait(lambda:keyed(key).get("text","")==value)
            def local_click(key,transition):
                before=wire_count("workspace.apply",sent=True)
                click(key)
                wait(transition)
                assert wire_count("workspace.apply",sent=True)==before
            def screenshot(name):capture(gm_wid,name)
            def pointer(key, name, expected_destination, expected_scroll, expected_count):
                # A previously enabled row and its rectangle are not enough:
                # the physical cursor move itself changes hover, and a paused
                # Presenter heartbeat can remount the interactive surface.
                # Admit the exact visible row again after moving and after a
                # newly accepted elapsed checkpoint; never retry the click.
                def bounds(ref):
                    return tuple(call(access,tuple(ref),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0])
                def hit_inside(point,ref):
                    hit=call(access,gm_ref,COMPONENT,"GetAccessibleAtPoint",GLib.Variant("(iiu)",(*point,0)))[0]
                    if not isinstance(hit,(tuple,list)) or len(hit)!=2 or not all(hit):return None
                    current=tuple(hit)
                    for _ in range(24):
                        if current==tuple(ref):return tuple(hit)
                        parent=properties(access,current,A).get("Parent")
                        if not isinstance(parent,(tuple,list)) or len(parent)!=2 or not all(parent):return None
                        current=tuple(parent)
                    return None
                def owner_still_current(snap,trace):
                    target=pick(snap,key)
                    return (target["name"]==name and
                            active()["destination"]==expected_destination and
                            active()["id"]==TABS["locations"] and
                            active()["position"]["scrollY"]==expected_scroll and
                            sum(r["method"]=="workspace.apply" for r in trace[::2])==expected_count and
                            not any(r["id"]=="draft-navigation-confirmation" for r in snap))
                initial=stable_action(key,guard=owner_still_current,rect=True)
                x,y,w,h=initial["geometry"]
                assert 477<y and y+h<1455
                point=(int(x+w/2),int(y+h/2))
                xdo("mousemove","--sync",*point)
                floor=last_heartbeat(wire())["id"]
                epoch=[None,None]
                def post_move(snap,trace):
                    if not owner_still_current(snap,trace):return False
                    hb=last_heartbeat(trace)
                    if hb is None or hb["id"]<=floor:return False
                    if epoch[0]!=hb["id"]:
                        epoch[:]=[hb["id"],time.monotonic()]
                    # Stay in the short post-adoption window rather than
                    # selecting just before the next periodic checkpoint.
                    if time.monotonic()-epoch[1]>2.5:return False
                    ref=tuple(pick(snap,key)["ref"])
                    rect=bounds(ref);window_bounds=bounds(gm_ref)
                    gx,gy,gw,gh=window_bounds
                    if rect!=(x,y,w,h) or not(gx<=x and gy<=y and x+w<=gx+gw and y+h<=gy+gh):return False
                    if int(xdo("getwindowfocus"),0)!=int(gm_wid,0):return False
                    return bool(hit_inside(point,ref))
                admission=stable_action(key,guard=post_move,rect=True,require_heartbeat_after=floor)
                row=admission["row"];ref=tuple(row["ref"])
                assert ENABLED in state(access,ref) and bounds(ref)==(x,y,w,h)
                hit=hit_inside(point,ref);assert hit
                final_trace=complete_wire()
                assert closed(final_trace) and len(final_trace)//2==admission["wirePairs"]
                assert last_heartbeat(final_trace)==admission["heartbeat"] and post_move(admission["tree"],final_trace)
                assert complete_wire()==final_trace
                witness=dict(kind="physical",key=key,name=name,ref=row["ref"],rect=[x,y,w,h],
                             point=list(point),hit=list(hit),heartbeat=admission["heartbeat"],
                             wirePairs=admission["wirePairs"],workspace=admission["workspace"],dispatches=0)
                (OUT/"lower-row-physical-admission.json").write_text(json.dumps(witness,indent=2))
                xdo("click",1)
                witness["dispatches"]=1
                DISPATCHES.append(witness)
                (OUT/"lower-row-physical-admission.json").write_text(json.dumps(witness,indent=2))
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and enabled("stage-npc"))
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1)
            click("play");wait(lambda:wire_count("presentation.play")==1)
            player=wait(lambda:window("Player preview"));xdo("windowmove",player,1700,30)
            xdo("windowactivate","--sync",gm_wid);return_gm_after_play(access,gm_ref);click("pause");wait(lambda:wire_count("presentation.pause")==1)
            capture(player,"held-before")
            local_dir=dict(kind="directory",directory="locations")
            navigate(f"t-tab-{TABS['locations']}",local_dir)
            wait(lambda:enabled(dkey("location","north")))
            assert IDS["north_twin"] in keyed(dkey("location","north_twin"))["name"]
            assert IDS["south_twin"] in keyed(dkey("location","south_twin"))["name"]
            disabled=[r for r in rows() if "Archived ridge" in r["name"] and "historical" in r["name"]]
            assert len(disabled)==1 and ENABLED not in node(access,tuple(disabled[0]["ref"]))["states"],disabled
            assert enabled(dkey("location","hamlet"))
            screenshot("location-tree")
            navigate(dkey("location","hamlet"),destination("location","hamlet"))
            wait(lambda:exists("location-link-breadcrumbs-0"))
            assert IDS["old"] in keyed("location-link-breadcrumbs-0")["name"] and not enabled("location-link-breadcrumbs-0")
            screenshot("archived-ancestor-breadcrumb")
            navigate("workspace-back",local_dir)
            local_click(toggle("location","north"),lambda:not exists(dkey("location","north_twin")))
            screenshot("location-collapsed")
            local_click(toggle("location","north"),lambda:exists(dkey("location","north_twin")))
            before=wire_count("workspace.apply",sent=True)
            replace("directory-2-hierarchy-search","North region / Twin harbor")
            wait(lambda:exists(dkey("location","north_twin")) and not exists(dkey("location","south_twin")))
            assert wire_count("workspace.apply",sent=True)==before
            assert any("North region / Twin harbor" in r["name"] for r in rows())
            screenshot("location-path-search")
            navigate(dkey("location","north_twin"),destination("location","north_twin"))
            wait(lambda:enabled("location-link-breadcrumbs-0"))
            assert IDS["north"] in keyed("location-link-breadcrumbs-0")["name"]
            assert IDS["inn"] in keyed("location-link-children-0")["name"]
            assert IDS["npc"] in keyed("location-link-associated-npcs-0")["name"]
            assert IDS["missing_npc"] in keyed("location-link-associated-npcs-1")["name"]
            assert not enabled("location-link-associated-npcs-1")
            assert IDS["north_chapter"] in keyed("location-link-associated-factions-0")["name"]
            screenshot("location-exact-links")
            navigate("location-link-breadcrumbs-0",destination("location","north"))
            navigate("location-link-children-0",destination("location","north_twin"))
            navigate("location-link-children-0",destination("location","inn"))
            navigate("workspace-back",destination("location","north_twin"))
            navigate("workspace-forward",destination("location","inn"))
            navigate("workspace-back",destination("location","north_twin"))
            navigate("location-link-associated-npcs-0",destination("npc","npc"))
            navigate("workspace-back",destination("location","north_twin"))
            navigate("location-link-associated-factions-0",destination("faction","north_chapter"))
            navigate("workspace-back",destination("location","north_twin"))
            click("dossier-edit");wait(lambda:enabled("dossier-name"))
            replace("dossier-name","UNSUBMITTED LOCAL NAME")
            assert not exists("location-link-breadcrumbs-0") and not exists("location-link-children-0")
            before=wire_count("workspace.apply",sent=True)
            dirty_destination=destination("location","north_twin")
            def dirty_checkpoint():
                trace=wire()
                if not closed(trace):return None
                for sent,ack in zip(trace[::2],trace[1::2],strict=True):
                    if sent["method"]!="recovery.autoCheckpoint":continue
                    fields=sent["params"].get("draftFields",[])
                    if len(fields)!=2 or fields[0]!=[
                        f'Dossier {{ kind: Location, id: "{IDS["north_twin"]}" }}: Name',"UNSUBMITTED LOCAL NAME"]:
                        continue
                    if fields[1][0]!="Native dossier text draft recovery v1":continue
                    envelope=json.loads(fields[1][1])
                    if (envelope.get("version")!=1 or envelope.get("kind")!="location"
                            or envelope.get("id")!=IDS["north_twin"]
                            or envelope.get("fields")!=[dict(field="name",baseline="Twin harbor",input="UNSUBMITTED LOCAL NAME")]):
                        continue
                    payload=ack["result"]
                    receipt_digest=hashlib.sha256(json.dumps(fields,separators=(",",":"),ensure_ascii=False).encode()).hexdigest()
                    if (payload.get("draftFieldCount")!=2 or payload.get("draftFieldsSha256")!=receipt_digest
                            or payload.get("campaignId")!=CID or payload.get("capturedRevision")!=1):continue
                    return dict(sent=sent,ack=ack)
                return None
            checkpoint=wait(dirty_checkpoint,30)
            def dirty_navigation_guard(snap,trace):
                owner=pick(snap,"dossier-name"); control=pick(snap,"workspace-locations")
                if (control["name"]!="Locations" or any(r["id"]=="draft-nav-cancel" for r in snap)
                        or active()["destination"]!=dirty_destination or wire_count("workspace.apply",sent=True)!=before):
                    return False
                draft=node(access,tuple(owner["ref"]))
                return EDITABLE in draft["states"] and draft.get("text")=="UNSUBMITTED LOCAL NAME" and (
                    pick(snap,"dirty-indicator")["name"]=="UNSAVED CHANGES")
            dirty_admission=click("workspace-locations",guard=dirty_navigation_guard,
                                  require_heartbeat_after=checkpoint["ack"]["id"])
            (OUT/"dirty-nav-admission.json").write_text(json.dumps(dict(checkpoint=checkpoint,
                current=dirty_admission,dispatches=1),indent=2))
            wait(lambda:enabled("draft-nav-cancel"))
            assert exists("draft-navigation-confirmation")
            screenshot("dirty-navigation-prompt")
            (OUT/"dirty-navigation-prompt.json").write_text(json.dumps(rows(),indent=2))
            click("draft-nav-cancel")
            wait(lambda:not exists("draft-nav-cancel"))
            assert wire_count("workspace.apply",sent=True)==before
            assert keyed("dossier-name")["text"]=="UNSUBMITTED LOCAL NAME"
            screenshot("dirty-navigation-guard")
            click("dossier-discard");wait(lambda:enabled("location-link-breadcrumbs-0") and not exists("dossier-name"))
            navigate(f"t-tab-{TABS['locations']}",local_dir)
            assert keyed("directory-2-hierarchy-search")["text"]=="North region / Twin harbor"
            replace("directory-2-hierarchy-search","")
            wait(lambda:exists(dkey("location","filler-35")))
            # Actual direct wheel on the mounted directory, not an action shortcut.
            xdo("mousemove","--window",gm_wid,850,1000);xdo("click","--repeat",30,5)
            wait(lambda:active()["position"]["scrollY"]>200)
            time.sleep(1.)
            bottom=active()["position"]["scrollY"];assert bottom>200
            screenshot("location-directory-scrolled")
            # Click an actual visible lower tree row, not a clipped last item.
            lower=dkey("location","filler-35")
            r=keyed(lower);x,y,w,h=call(access,tuple(r["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
            assert 477<y and y+h<1455,(lower,x,y,w,h)
            count=wire_count("workspace.apply",sent=True)
            pointer(lower,"South village 35",local_dir,bottom,count)
            wait(lambda:active()["destination"]==destination("location","filler-35"))
            assert wire_count("workspace.apply",sent=True)==count+1
            navigate("workspace-back",local_dir)
            assert active()["position"]["scrollY"]==bottom
            wait(lambda:enabled(lower))
            def row_extents():
                r=keyed(lower)
                return call(access,tuple(r["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
            wait(lambda:abs(row_extents()[1]-y)<=2)
            screenshot("location-directory-restored")
            faction_dir=dict(kind="directory",directory="factions")
            navigate(f"t-tab-{TABS['factions']}",faction_dir)
            assert IDS["north_chapter"] in keyed(dkey("faction","north_chapter"))["name"]
            assert not enabled(next(r["id"] for r in rows() if "Archived council" in r["name"] and "historical" in r["name"]))
            local_click(toggle("faction","north_faction"),lambda:not exists(dkey("faction","north_chapter")))
            local_click(toggle("faction","north_faction"),lambda:exists(dkey("faction","north_chapter")))
            before=wire_count("workspace.apply",sent=True)
            replace("directory-2-hierarchy-search","South guild / Twin chapter")
            wait(lambda:exists(dkey("faction","south_chapter")) and not exists(dkey("faction","north_chapter")))
            assert wire_count("workspace.apply",sent=True)==before
            screenshot("faction-path-search")
            navigate(dkey("faction","south_chapter"),destination("faction","south_chapter"))
            navigate(f"t-tab-{TABS['factions']}",faction_dir)
            assert keyed("directory-2-hierarchy-search")["text"]=="South guild / Twin chapter"
            navigate(f"t-tab-{TABS['locations']}",local_dir)
            # At the restored lower viewport the empty text field is clipped
            # and AT-SPI omits its Text interface. Both duplicate branches
            # and the exact lower row must be mounted, proving no faction
            # filter leaked into this independent Location directory.
            assert keyed("directory-2-hierarchy-search").get("text","")==""
            assert exists(dkey("location","north_twin")) and exists(dkey("location","south_twin")) and exists(lower)
            assert active()["position"]["scrollY"]==bottom
            screenshot("location-directory-after-faction")
            capture(player,"held-after")
            assert (OUT/"held-before.png").read_bytes()==(OUT/"held-after.png").read_bytes()
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            (OUT/"measurements.json").write_text(json.dumps(dict(**HASHES,scrollY=bottom,ids=IDS,tabs=TABS,
                **MEASUREMENTS,dispatches=DISPATCHES),indent=2))
            xdo("windowactivate","--sync",gm_wid);xdo("key","alt+F4")
            assert native.wait(timeout=30)==0
            wait(lambda:(OUT/"relay-closed.json").is_file(),30)
            assert json.loads((OUT/"relay-closed.json").read_text())==dict(closed=True,hostExit=0)
        except Exception as error:
            try:
                screenshot("failure-gm")
                (OUT/"failure-atspi.json").write_text(json.dumps([node(access,tuple(r["ref"])) for r in rows()],indent=2))
            except Exception:pass
            (OUT/"failure-context.json").write_text(json.dumps(dict(error=repr(error),dispatches=DISPATCHES,
                wireTail=wire()[-20:] if WIRE.exists() else []),indent=2))
            raise
        finally:
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()

if not AUDIT_ONLY:proof()
requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("campaign.inspect",{}),("workspace.status",{}),("presentation.status",{}),("presentation.live",{})]
rows=[json.loads(x) for x in subprocess.check_output([HOST,"run"],text=True,input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)).splitlines()]
assert all("result" in row for row in rows),rows
assert rows[1]["result"]["campaign"]==BASELINE
assert not rows[1]["result"]["dirty"]
(OUT/"raw-readback.json").write_text(json.dumps([r["result"] for r in rows],indent=2)+"\n")
assert rows[3]["result"]["status"]=="stopped" and rows[4]["result"] is None
wire=[json.loads(l) for l in WIRE.read_text().splitlines()]
assert len(wire)%2==0
ids=[r.get("id") for r in wire[::2]]
assert None not in ids and len(ids)==len(set(ids))
assert all(a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"]
           and a["id"]==b["id"] and a["jsonrpc"]==b["jsonrpc"]=="2.0"
           and b["ok"] and b["error"] is None for a,b in zip(wire[::2],wire[1::2],strict=True))
assert (OUT/"held-before.png").read_bytes()==(OUT/"held-after.png").read_bytes()
description=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps(dict(method="system.describe",params={}))+ "\n",text=True))["result"]
mutations=[r["method"] for r in wire if r["phase"]=="sent" and r["method"] in description["mutations"]]
assert set(mutations)<={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"},mutations
for m in ("campaign.open","presentation.stage","presentation.play","presentation.pause","presentation.stop"):assert mutations.count(m)==1
actions=[r["params"] for r in wire if r["phase"]=="sent" and r["method"]=="workspace.apply"]
assert [r["expectedWorkspaceRevision"] for r in actions]==list(range(actions[0]["expectedWorkspaceRevision"],actions[0]["expectedWorkspaceRevision"]+len(actions)))
assert all(r["campaignId"]==CID for r in actions)
expected_opens=[("location","hamlet"),("location","north_twin"),("location","north"),("location","north_twin"),("location","inn"),("npc","npc"),("faction","north_chapter"),("location","filler-35"),("faction","south_chapter")]
assert [r["action"] for r in actions if r["action"]["kind"]=="open"]==[dict(kind="open",paneId=2,destination=dict(kind="record",recordKind=k,recordId=IDS[n])) for k,n in expected_opens]
assert [r["action"]["direction"] for r in actions if r["action"]["kind"]=="navigate"]==["back","back","forward","back","back","back","back"]
assert [r["action"] for r in actions if r["action"]["kind"]=="focus"]==[dict(kind="focus",tabId=TABS[n]) for n in ("locations","locations","factions","factions","locations")]
assert all(r["action"]["kind"] in ("open","focus","navigate","setPosition") for r in actions)
positions=[r["action"] for r in actions if r["action"]["kind"]=="setPosition"]
assert positions and all(a["tabId"]==TABS["locations"] for a in positions)
assert positions[-1]["position"]["scrollY"]==json.loads((OUT/"measurements.json").read_text())["scrollY"]
for r in actions:
    a=r["action"]
    if a["kind"]=="setPosition":
        assert a["tabId"] in TABS.values()
        pos=a["position"];assert pos==dict(scrollX=0.0,scrollY=pos["scrollY"],camera=None,selectedPinId=None,selectedRecordId=None,inspector=None,catalog=None,filter="")
        assert 0<=pos["scrollY"]<10000
last=next(r["result"] for r in reversed(wire) if r["phase"]=="ack" and r["method"] in ("workspace.apply","workspace.status"))
# Reopening creates a fresh workspace revision stream at 1. Every
# persisted workspace field (focus, tab/history, position, layout) must match.
assert rows[2]["result"]["workspaceRevision"]==1
assert last["workspaceRevision"]==actions[-1]["expectedWorkspaceRevision"]+1
assert rows[2]["result"]==dict(last,workspaceRevision=1)
held=dict(kind="npc",name="Synthetic guide",description="Public held guide.",portraitUrl=None)
paused=[r["result"] for r in wire if r["phase"]=="ack" and r["method"] in ("presentation.status","presentation.pause") and r["result"]["status"]=="paused"]
assert paused and all(r["live"]==held and r["next"]==held for r in paused),paused
assert HASHES=={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
print(("PASS retrospective exact audit of completed actual UI evidence" if AUDIT_ONLY else "PASS exact accepted hierarchy paths, local browsing, linked navigation, retained scroll/history, held privacy"),OUT)
