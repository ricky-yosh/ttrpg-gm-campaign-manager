#!/usr/bin/python3
"""Actual AT-SPI/X11 acceptance for paged ordinary GM map authoring.

Synthetic package only. One admitted AT-SPI dispatch per explicit action; exact private
identities, bounded pages, local discard/cancel, one durable update, held player privacy.
"""
import base64, hashlib, io, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path
from datetime import datetime

SCRIPT_DIR = Path(__file__).resolve().parent
APP_CANDIDATE = Path(os.environ.get("CAMPAIGN_NATIVE_APP_DIR", SCRIPT_DIR.parent if SCRIPT_DIR.name == "scripts" else Path.cwd() / "apps/campaign-native")).resolve()
APP = APP_CANDIDATE if (APP_CANDIDATE / "scripts/presenter_mode_proof.py").is_file() else (Path.cwd() / "apps/campaign-native").resolve()
sys.path.insert(0, str(APP / "scripts"))
from compact_evidence import capture_full_readback, exact_result

HOST = Path(os.environ.get("CAMPAIGN_HOST", APP.parent.parent / "target/debug/campaign")).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()
PROXY_MODE = bool(os.environ.get("CAMPAIGN_MAP_PAGER_PROXY"))
if PROXY_MODE:
    WIRE = Path(os.environ["CAMPAIGN_MAP_PAGER_WIRE"]).resolve()
    CLOSED = Path(os.environ["CAMPAIGN_MAP_PAGER_CLOSED"]).resolve()
else:
    assert len(sys.argv)==2, "Pass a fresh evidence directory"
    OUT = Path(sys.argv[1]).resolve()
    OUT.mkdir(parents=True, exist_ok=False)
    WORK = Path(tempfile.mkdtemp(prefix="synthetic-paged-map-authoring-", dir=OUT))
    PACKAGE = WORK / "Synthetic paged map authoring.campaign"
    WIRE = OUT / "wire.jsonl"

if PROXY_MODE:
    child = subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"], "serve"], stdin=subprocess.PIPE,
                             stdout=subprocess.PIPE, text=True)
    try:
        with WIRE.open("w", buffering=1) as log:
            try:
                for line in sys.stdin:
                    req = json.loads(line)
                    sent = dict(jsonrpc=req.get("jsonrpc"), requestId=req.get("id"), method=req["method"],
                                phase="sent", params=req["params"])
                    log.write(json.dumps(sent) + "\n")
                    child.stdin.write(line); child.stdin.flush()
                    response = child.stdout.readline()
                    if not response: break
                    row = json.loads(response)
                    details = capture_full_readback(child, req, row, ("campaign.open","campaign.save"))
                    ack = dict(jsonrpc=row.get("jsonrpc"), requestId=row.get("id"), method=req["method"],
                               phase="ack", ok="result" in row, **details)
                    if "result" in row: ack["result"] = row["result"]
                    if "error" in row: ack["error"] = row["error"]
                    log.write(json.dumps(ack) + "\n")
                    sys.stdout.write(response); sys.stdout.flush()
            finally:
                log.flush()
    finally:
        try: child.stdin.close()
        except BrokenPipeError: pass
        exit_code = child.wait(timeout=15)
        CLOSED.write_text(json.dumps(dict(childExitCode=exit_code, closed=True)) + "\n")
    raise SystemExit(0)

from gi.repository import Gio, GLib
from PIL import Image, ImageChops
from presenter_mode_proof import return_gm_after_play

A = "org.a11y.atspi.Accessible"
ACTION = "org.a11y.atspi.Action"
COMPONENT = "org.a11y.atspi.Component"
TEXT = "org.a11y.atspi.Text"
PROPERTIES = "org.freedesktop.DBus.Properties"
DBUS = "org.freedesktop.DBus"
DBUS_PATH = "/org/freedesktop/DBus"
REGISTRY = ("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root")
ENABLED, FOCUSED, SELECTED = 8, 12, 23
PROCESSES, LOGS = [], []


PRIVATE_LOCATION = "PRIVATE_DUPLICATE_LOCATION_CANARY"
PRIVATE_MAP = "PRIVATE_DUPLICATE_MAP_CANARY"
PRIVATE_SOURCE = "PRIVATE_SOURCE_MAP_CANARY"
PRIVATE_PIN = "PRIVATE_PIN_LABEL_CANARY"
PUBLIC_TITLE = "Public chart"
PUBLIC_ALIAS = "Public landmark"
PIN_ID = "synthetic-private-pin"
WITNESS_PIN_ID = "synthetic-witness-pin"
LOC_COUNT = 270
MAP_COUNT = 263


def host_seed():
    """Only public RPCs; duplicate names and archival history are intentional."""
    image=Image.new("RGB",(64,48),"#52776a")
    image.paste((210,20,173),(48,0,64,48))
    raster=io.BytesIO(); image.save(raster,format="PNG")
    with subprocess.Popen([str(HOST),"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1
            p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n")
            p.stdin.flush()
            assert select.select([p.stdout],[],[],120)[0],method
            row=json.loads(p.stdout.readline())
            assert row.get("id")==serial and "result" in row,(method,serial,row)
            result=row["result"]
            if isinstance(result,dict):rev=result.get("revision",rev)
            return result
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name="Synthetic paged map authoring")["campaign"]["id"]
        locs=[edit("location.create",name=PRIVATE_LOCATION if i in (1,256) else f"PRIVATE_LOC_{i:03}")["location"]["id"] for i in range(LOC_COUNT)]
        unavailable=edit("location.create",name="PRIVATE_UNAVAILABLE_LOCATION")["location"]["id"]
        prepared=call("asset.prepareImage",base64=base64.b64encode(raster.getvalue()).decode())
        base_map=dict(kind="Region",image=dict(type="img",url=prepared["dataUrl"]),width=64,height=48,
                      locationIds=[],pins=[],party=None)
        maps=[edit("map.create",name=PRIVATE_MAP if i in (1,256) else f"PRIVATE_MAP_{i:03}",**base_map)["map"]["id"] for i in range(MAP_COUNT)]
        old_pin=dict(id=PIN_ID,x=.60,y=.50,locationId=locs[0],label=PRIVATE_PIN,destinationMapId=maps[0])
        witness=dict(id=WITNESS_PIN_ID,x=.25,y=.35,locationId=locs[2],label="PRIVATE_WITNESS_LABEL",destinationMapId=None)
        map_data=dict(base_map,locationIds=locs+[unavailable],pins=[old_pin,witness])
        mid=edit("map.create",name=PRIVATE_SOURCE,**map_data)["map"]["id"]
        edit("record.archive",target=dict(kind="location",id=unavailable))
        edit("map.visibility.setTitle",mapId=mid,publicTitle=PUBLIC_TITLE)
        edit("map.visibility.set",mapId=mid,target=dict(kind="pin",pinId=WITNESS_PIN_ID),visible=True,publicLabel=PUBLIC_ALIAS)
        edit("map.fog.paint",mapId=mid,mode="reveal",rects=[dict(min=dict(x=0,y=0),max=dict(x=.75,y=1))])
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],
                action=dict(kind="open",destination=dict(kind="record",recordKind="map",recordId=mid)))
        ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=60)==0
    active_locations=[r for r in baseline["locations"] if r["id"]!=unavailable]
    eligible_maps=[r for r in baseline["maps"] if r["id"]!=mid]
    # Actual display order is the campaign overview order, not assumed sort.
    assert len(active_locations)==LOC_COUNT and len(eligible_maps)==MAP_COUNT
    assert [r["id"] for r in active_locations]==locs and [r["id"] for r in eligible_maps]==maps, "seed order changed; do not guess numeric controls"
    assert active_locations[1]["name"]==active_locations[256]["name"]==PRIVATE_LOCATION
    assert eligible_maps[1]["name"]==eligible_maps[256]["name"]==PRIVATE_MAP
    source=next(r for r in baseline["maps"] if r["id"]==mid)
    assert source["pins"]==[old_pin,witness] and source["locationIds"]==locs+[unavailable]
    assert dict(kind="location",id=unavailable) in baseline["recordLifecycle"]["archived"]
    ids=dict(map=mid,locEarly=locs[1],locLate=locs[256],destEarly=maps[1],destLate=maps[256],
             locUnavailable=unavailable,selectedLate=locs[257],pin=PIN_ID)
    (OUT/"seed-index.json").write_text(json.dumps(dict(ids=ids,locations=locs,maps=maps,source=source),indent=2)+"\n")
    return cid,ids,baseline,ws,source

def connect(address):
    return Gio.DBusConnection.new_for_address_sync(address,
        Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,
        None, None)


def call(conn, ref, interface, method, args=None, timeout=3000):
    return conn.call_sync(*ref, interface, method, args, None, Gio.DBusCallFlags.NONE, timeout, None).unpack()


def props(conn, ref, interface=A):
    return call(conn, ref, PROPERTIES, "GetAll", GLib.Variant("(s)", (interface,)))[0]


def children(conn, ref): return [tuple(c) for c in call(conn, ref, A, "GetChildren")[0]]

def states(conn, ref):
    words = call(conn, ref, A, "GetState")[0]
    return [32*i+j for i,w in enumerate(words) for j in range(32) if w & (1 << j)]


def node(conn, ref):
    p = props(conn, ref); interfaces = call(conn, ref, A, "GetInterfaces")[0]
    row = dict(ref=tuple(ref), name=p.get("Name", ""), id=p.get("AccessibleId", ""),
               states=states(conn, ref), interfaces=interfaces,
               role=call(conn, ref, A, "GetRole")[0])
    if ACTION in interfaces:
        count = props(conn, ref, ACTION)["NActions"]
        row["actions"] = [call(conn, ref, ACTION, "GetName", GLib.Variant("(i)", (i,)))[0] for i in range(count)]
    if TEXT in interfaces:
        row["text"] = call(conn, ref, TEXT, "GetText", GLib.Variant("(ii)", (0, -1)))[0]
    return row


def tree(conn, root):
    result=[]; seen=set()
    def walk(ref, depth=0):
        assert ref not in seen and len(seen)<4000 and depth<80
        seen.add(ref); result.append(node(conn, ref))
        for child in children(conn, ref): walk(child, depth+1)
    walk(root); return result


def wait(fn, description, seconds=30):
    deadline=time.monotonic()+seconds
    while time.monotonic()<deadline:
        try:
            if value:=fn(): return value
        except (GLib.Error, AssertionError, IndexError, KeyError, OSError): pass
        time.sleep(.12)
    raise AssertionError("Timed out: "+description)


def spawn(env, argv, **kwargs):
    p=subprocess.Popen(argv, env=env, **kwargs); PROCESSES.append(p); return p

def startup(p):
    ready,_,_=select.select([p.stdout],[],[],10); assert ready, p.args
    return p.stdout.readline().strip()

def log(name):
    f=(OUT/name).open("w"); LOGS.append(f); return f


def main():
    assert HOST.name=="campaign" and NATIVE.name=="campaign-native"
    assert HOST.parent==NATIVE.parent,"Pass exact sibling candidate files"
    assert HOST.is_file() and NATIVE.is_file() and os.access(HOST,os.X_OK) and os.access(NATIVE,os.X_OK)
    cid,ids,baseline,workspace_before,source=host_seed()
    (OUT/"campaign-before.json").write_text(json.dumps(baseline,indent=2,ensure_ascii=False)+"\n")
    hashes=dict(host=hashlib.sha256(HOST.read_bytes()).hexdigest(), native=hashlib.sha256(NATIVE.read_bytes()).hexdigest())
    with tempfile.TemporaryDirectory(prefix="paged-map-authoring-private-xdg-", ignore_cleanup_errors=True) as private:
        root=Path(private)
        for name in ("runtime","cache","config","data","state","home","caller"): (root/name).mkdir(mode=0o700)
        env=dict({k:v for k,v in os.environ.items() if not k.startswith("CAMPAIGN_")},
                 XDG_RUNTIME_DIR=str(root/"runtime"), XDG_CACHE_HOME=str(root/"cache"),
                 XDG_CONFIG_HOME=str(root/"config"), XDG_DATA_HOME=str(root/"data"),
                 XDG_STATE_HOME=str(root/"state"), HOME=str(root/"home"),
                 GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0")
        for name in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","AT_SPI_BUS_ADDRESS",
                     "DBUS_SESSION_BUS_ADDRESS","DBUS_STARTER_ADDRESS","CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):
            env.pop(name,None)
        try:
            xvfb=spawn(env,[os.environ.get("CAMPAIGN_XVFB","Xvfb"),"-displayfd","1","-screen","0","3000x1800x24","-nolisten","tcp","-ac"],stdout=subprocess.PIPE,stderr=log("xvfb.log"),text=True)
            display=startup(xvfb); assert display.isdigit(); env["DISPLAY"]=":"+display
            bus=spawn(env,["dbus-daemon","--session","--nofork","--print-address=1"],stdout=subprocess.PIPE,stderr=log("dbus.log"),text=True)
            env["DBUS_SESSION_BUS_ADDRESS"]=startup(bus)
            session=connect(env["DBUS_SESSION_BUS_ADDRESS"]); bus_ref=("org.a11y.Bus","/org/a11y/bus")
            call(session,bus_ref,PROPERTIES,"Set",GLib.Variant("(ssv)",("org.a11y.Status","IsEnabled",GLib.Variant("b",True))))
            env["AT_SPI_BUS_ADDRESS"]=call(session,bus_ref,"org.a11y.Bus","GetAddress")[0]
            access=connect(env["AT_SPI_BUS_ADDRESS"]); children(access,("org.a11y.atspi.Registry","/org/a11y/atspi/accessible/root"))
            spawn(env,[os.environ.get("CAMPAIGN_X11_WM","xfwm4"),"--compositor=off","--replace"],stdout=log("wm.log"),stderr=subprocess.STDOUT)
            wait(lambda:"# 0x" in subprocess.run(["xprop","-root","_NET_SUPPORTING_WM_CHECK"],env=env,text=True,capture_output=True).stdout,"window manager")
            closed_marker=OUT/"wire-closed.json"
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_REAL_HOST=str(HOST),
                       CAMPAIGN_NATIVE_APP_DIR=str(APP),
                       CAMPAIGN_MAP_PAGER_PROXY="1",CAMPAIGN_MAP_PAGER_WIRE=str(WIRE),
                       CAMPAIGN_MAP_PAGER_CLOSED=str(closed_marker))
            native=spawn(env,[str(NATIVE),str(PACKAGE)],cwd=root/"caller",
                         stdout=log("native.log"),stderr=subprocess.STDOUT)
            assert os.path.samefile(f"/proc/{native.pid}/exe",NATIVE)
            def exact_relay_child():
                if native.poll() is not None:
                    raise RuntimeError(f"native exited before its exact relay child appeared: {native.returncode}")
                parent_rows=subprocess.run(["ps","-o","pid=","--ppid",str(native.pid)],
                                           text=True,capture_output=True,check=False)
                # procps returns status 1 when the live native process has no
                # children yet. That is a pending readiness observation.
                if not parent_rows.stdout.strip():
                    if native.poll() is not None:
                        raise RuntimeError(f"native exited before its exact relay child appeared: {native.returncode}")
                    if parent_rows.returncode not in (0,1):
                        raise RuntimeError(f"could not inspect native child readiness: {parent_rows.stderr.strip()}")
                    return None
                if parent_rows.returncode != 0:
                    raise RuntimeError(f"could not inspect native children: {parent_rows.stderr.strip()}")
                for pid in parent_rows.stdout.split():
                    try:
                        relay_argv=Path(f"/proc/{pid}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                        if relay_argv[1:]!=[os.fsencode(Path(__file__).resolve()),b"serve"]:continue
                        relay_exe=Path(f"/proc/{pid}/exe").resolve()
                        if "python" not in relay_exe.name.lower():continue
                        assert f"PPid:\t{native.pid}" in Path(f"/proc/{pid}/status").read_text().splitlines()
                        for hp in subprocess.check_output(["ps","-o","pid=","--ppid",pid],text=True).split():
                            if os.path.samefile(f"/proc/{hp}/exe",HOST):
                                host_argv=Path(f"/proc/{hp}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                                assert host_argv==[os.fsencode(HOST),b"serve"]
                                assert f"PPid:\t{pid}" in Path(f"/proc/{hp}/status").read_text().splitlines()
                                return dict(nativePid=native.pid,relayPid=int(pid),hostPid=int(hp),
                                            relayArgv=[os.fsdecode(x) for x in relay_argv],
                                            hostArgv=[os.fsdecode(x) for x in host_argv])
                    except (FileNotFoundError,subprocess.CalledProcessError):pass
            sibling=wait(exact_relay_child,"exact native relay and campaign host child")
            def app_ref():
                for ref in children(access,("org.a11y.atspi.Registry","/org/a11y/atspi/accessible/root")):
                    pid=call(access,("org.freedesktop.DBus","/org/freedesktop/DBus"),"org.freedesktop.DBus","GetConnectionUnixProcessID",GLib.Variant("(s)",(ref[0],)))[0]
                    if pid==native.pid:return ref
            app=wait(app_ref,"native accessibility app")
            def window_ref(title):
                current=app_ref()
                if current is None:return None
                refs=children(access,current)
                return next((ref for ref in refs if props(access,ref).get("Name")==title),None)
            gm=wait(lambda:window_ref("Campaign Manager"),"GM window")
            def xid(title):
                result=subprocess.run([os.environ.get("CAMPAIGN_XDOTOOL","xdotool"),"search","--onlyvisible","--name",f"^{title}$"],env=env,text=True,capture_output=True,check=True)
                found=result.stdout.splitlines();assert len(found)==1,(title,found);return found[0]
            gm_xid=xid("Campaign Manager")
            xdotool=os.environ.get("CAMPAIGN_XDOTOOL","xdotool")
            subprocess.run([xdotool,"windowsize",gm_xid,"1600","1500"],env=env,check=True)
            subprocess.run([xdotool,"windowmove",gm_xid,"10","10"],env=env,check=True)
            subprocess.run([xdotool,"windowactivate","--sync",gm_xid],env=env,check=True)
            gm_id=props(access,gm).get("AccessibleId")
            def current_gm():
                current_app=app_ref()
                if not current_app:return None
                refs=[ref for ref in children(access,current_app) if props(access,ref).get("Name")=="Campaign Manager"]
                if len(refs)!=1:return None
                return refs[0]
            def gm_rows():
                return wait(lambda:tree(access,ref) if (ref:=current_gm()) else None,"fresh current GM accessibility tree",seconds=25)
            def light_rows():
                def observe():
                    root=current_gm()
                    if not root:return None
                    pending=[root]; seen=set(); rows={}
                    while pending:
                        ref=pending.pop()
                        if ref in seen or len(seen)>4000:return None
                        seen.add(ref)
                        p=props(access,ref); key=p.get("AccessibleId","")
                        if key:rows.setdefault(key,[]).append((ref,p.get("Name","")))
                        pending.extend(reversed(children(access,ref)))
                    return rows
                return wait(observe,"fresh GM key index",seconds=25)
            def keyed(key):
                def unique():
                    matches=light_rows().get(key,[])
                    return node(access,matches[0][0]) if len(matches)==1 else None
                return wait(unique,"unique current ref: "+key)
            def component_rect(ref):
                assert COMPONENT in call(access,ref,A,"GetInterfaces")[0],ref
                x,y,w,h=call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                rect=tuple(float(v) for v in (x,y,w,h))
                assert all(v>=0 for v in rect) and rect[2]>0 and rect[3]>0,(ref,rect)
                return rect
            def intersection_area(rect,viewport):
                x,y,w,h=rect;vx,vy,vw,vh=viewport
                return max(0.,min(x+w,vx+vw)-max(x,vx))*max(0.,min(y+h,vy+vh)-max(y,vy))
            def fully_inside(rect,viewport):
                x,y,w,h=rect;vx,vy,vw,vh=viewport
                return (w>0 and h>0 and x>=vx and y>=vy
                        and x+w<=vx+vw and y+h<=vy+vh)
            def observed_rect(ref):
                try:
                    x,y,w,h=call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                    rect=tuple(float(v) for v in (x,y,w,h))
                    return rect if rect[2]>0 and rect[3]>0 else None
                except GLib.Error:return None
            dispatches=[]
            def click(key,expected_name=None,page_context=None):
                placement=key in ("map-edit-confirm-placement","map-edit-cancel-placement")
                staging=key=="map-edit-relink"
                if key.startswith("map-edit-") and not placement and not staging and page_context is None:
                    scroll_control_into_view(key)
                previous=[None,0]
                def admitted():
                    rows=light_rows().get(key,[])
                    if len(rows)!=1:return None
                    row=node(access,rows[0][0])
                    if row["id"]!=key or row["role"]!=43 or ENABLED not in row["states"] or row.get("actions")!=["click"]:return None
                    if expected_name is not None and row["name"]!=expected_name:return None
                    semantic=(tuple(row["ref"]),row["id"],row["name"],row["role"],tuple(row.get("actions",())))
                    if semantic==previous[0]:previous[1]+=1
                    else:previous[:]=[semantic,1]
                    return row if previous[1]>=2 else None
                # No retry after dispatch. The two placement controls at the
                # scroll tail require fresh stable geometry before this sole
                # semantic dispatch; other controls retain their exact AT-SPI
                # semantic admission and existing bounded scroll path.
                r=(admit_page_control(key,expected_name,*page_context) if page_context is not None else
                   admit_placement_control(key,expected_name) if placement else
                   admit_stage_control(key,expected_name) if staging else
                   wait(admitted,key+" stable unique enabled exact semantic target",seconds=35))
                i=r["actions"].index("click")
                dispatches.append(dict(key=key,name=r["name"],ref=r["ref"],role=r["role"],actionIndex=i))
                (OUT/"dispatches.json").write_text(json.dumps(dispatches,indent=2)+"\n")
                assert call(access,r["ref"],ACTION,"DoAction",GLib.Variant("(i)",(i,)))[0],r
            def all_text(rows):return "\n".join(" ".join(x for x in (r.get("name",""),r.get("text","")) if x) for r in rows)
            def capture_gm(name):
                rows=gm_rows()
                (OUT/(name+".json")).write_text(json.dumps(rows,indent=2,ensure_ascii=False))
                subprocess.run(["import","-window",gm_xid,str(OUT/(name+".png"))],env=env,check=True)
            def wire_rows():
                if not WIRE.exists():return []
                return [json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            def closed_prefix(rows):
                if len(rows)%2:return False
                ids_=[r.get("requestId") for r in rows[::2]]
                if None in ids_ or len(ids_)!=len(set(ids_)):return False
                return all(sent["phase"]=="sent" and ack["phase"]=="ack" and sent["jsonrpc"]==ack["jsonrpc"]=="2.0"
                           and sent["requestId"]==ack["requestId"] and sent["method"]==ack["method"]
                           and ack["ok"] and "result" in ack and "error" not in ack
                           for sent,ack in zip(rows[::2],rows[1::2],strict=True))
            def settled_wire():
                rows=wire_rows()
                return rows if rows and closed_prefix(rows) else None
            def current_workspace():
                return next((r["result"] for r in reversed(wire_rows()) if r["phase"]=="ack" and r["ok"]
                             and r["method"] in ("workspace.status","workspace.apply")),None)

            wait(lambda:keyed("open-campaign"),"campaign open control");click("open-campaign")
            package_ack=wait(lambda:next((r for r in wire_rows() if r["phase"]=="ack" and
                r["method"]=="campaign.open" and r["ok"]),None),"exact package-open acknowledgement")
            opened=exact_result(package_ack)
            assert opened["campaign"]==baseline and opened["path"]==str(PACKAGE) and not opened["dirty"]
            assert opened["campaign"]["id"]==cid
            wait(lambda:keyed("stage-map") and ENABLED in keyed("stage-map")["states"],"Stage map ready")
            click("stage-map")
            click("play")
            player=wait(lambda:window_ref("Player preview"),"actual Player window")
            player_id=xid("Player preview")
            subprocess.run([xdotool,"windowmove",player_id,"1700","30"],env=env,check=True)
            subprocess.run([xdotool,"windowactivate","--sync",gm_xid],env=env,check=True)
            return_gm_after_play(access,wait(current_gm,"exact current GM mode window"))
            click("pause")
            paused=wait(lambda:next((r["result"] for r in reversed(wire_rows()) if r["phase"]=="ack" and r["ok"]
                and r["method"]=="presentation.pause" and r["result"]["status"]=="paused"),None),"paused acknowledgement")
            live_before=paused["live"];next_before=paused["next"]
            assert live_before==next_before
            assert set(live_before)=={"kind","title","width","height","imageUrl","markers"}
            assert (live_before["kind"],live_before["title"],live_before["width"],live_before["height"])==("map",PUBLIC_TITLE,64,48)
            assert live_before["markers"]==[dict(kind="pin",x=.25,y=.35,label=PUBLIC_ALIAS)],live_before
            assert live_before["imageUrl"].startswith("data:image/webp;base64,")
            secrets=("PRIVATE_",PIN_ID,WITNESS_PIN_ID,*ids.values(),*(r["id"] for r in baseline["locations"]),*(r["id"] for r in baseline["maps"]))
            def assert_public(value):
                content=json.dumps(value,ensure_ascii=False)
                for secret in secrets:
                    assert secret not in content,secret
            assert_public(live_before)
            def player_rows_ready():
                fresh=window_ref("Player preview")
                if fresh is None:return None
                rows=tree(access,fresh)
                keyed_rows={r["id"]:r for r in rows}
                if "public-name" not in keyed_rows or keyed_rows["public-name"]["name"]!=PUBLIC_TITLE:return None
                labels=[r["name"] for r in rows if r["id"].startswith("public-marker-label-")]
                if labels!=[PUBLIC_ALIAS]:return None
                assert not any(r["id"].startswith("map-edit-") or 7 in r["states"] for r in rows)
                assert_public(rows)
                return rows
            def capture_player(label):
                rows=wait(player_rows_ready,"exact public Player title and redacted landmark")
                (OUT/(label+"-tree.json")).write_text(json.dumps(rows,indent=2,ensure_ascii=False)+"\n")
                subprocess.run(["import","-window",player_id,str(OUT/(label+".png"))],env=env,check=True)
                if label!="held-before":
                    with Image.open(OUT/"held-before.png") as first, Image.open(OUT/(label+".png")) as after:
                        assert first.size==after.size and ImageChops.difference(first.convert("RGB"),after.convert("RGB")).getbbox() is None
            capture_player("held-before")
            accepted_workspace=current_workspace()
            assert accepted_workspace["state"]==workspace_before["state"]
            active_layout=accepted_workspace["state"]["activeLayout"]
            pane_state=next(x["saved"] for x in accepted_workspace["state"]["layouts"] if x["id"]==active_layout)
            focused_pane=pane_state["focusedPane"]
            viewport_key=f"pane-{focused_pane}-viewport"
            scroll_observations=[]
            scroll_context={"sourceMapId":ids["map"]}
            def save_scroll_observations():
                (OUT/"scroll-observations.json").write_text(
                    json.dumps(dict(context=scroll_context,observations=scroll_observations),
                               indent=2,ensure_ascii=False)+"\n")
            def workspace_nodes(value):
                if isinstance(value,dict):
                    yield value
                    for child in value.values():
                        yield from workspace_nodes(child)
                elif isinstance(value,list):
                    for child in value:
                        yield from workspace_nodes(child)
            focused_nodes=[n for n in workspace_nodes(pane_state["tree"])
                           if n.get("kind")=="pane" and n.get("id")==focused_pane]
            assert len(focused_nodes)==1,focused_nodes
            focused_node=focused_nodes[0]
            active_tab_id=focused_node["activeTab"]
            active_tabs=[t for t in focused_node["tabs"] if t["id"]==active_tab_id]
            assert len(active_tabs)==1 and active_tabs[0]["destination"]==dict(
                kind="record",recordKind="map",recordId=ids["map"]),active_tabs
            source_tab_key=f"t-tab-{active_tab_id}"
            scroll_context["sourceTabKey"]=source_tab_key
            click("toggle-map-authoring")
            wait(lambda:keyed("map-edit-attach-page-next"),"paged authoring ready")
            checkpoints={}
            pending_witnesses=[]
            def save_pending_witnesses():
                (OUT/"placement-negative-witnesses.json").write_text(
                    json.dumps(dict(context=scroll_context,witnesses=pending_witnesses),
                               indent=2,ensure_ascii=False)+"\n")
            def checkpoint(label):
                rows=wait(settled_wire,"closed successful native wire prefix")
                checkpoints[label]=len(rows)
                (OUT/"wire-checkpoints.json").write_text(json.dumps(checkpoints,indent=2)+"\n")
                return rows
            def visible_exact(key,current=None):
                if current is None:current=gm_rows()
                rows=[r for r in current if r["id"]==key]
                if len(rows)!=1:return None
                row=rows[0]
                rect=component_rect(row["ref"])
                view_rows=[r for r in current if r["id"]==viewport_key]
                if len(view_rows)!=1:return None
                viewport=component_rect(view_rows[0]["ref"])
                if not fully_inside(rect,viewport):return None
                return row
            def pending_absent(expected_status=None):
                # The toggle is at the top of the pane while placement
                # controls are at the bottom. Capture separate fresh,
                # geometry-backed observations with only local pane scrolling
                # between them; no semantic control dispatch may intervene.
                scroll_control_into_view("toggle-map-authoring")
                top=gm_rows()
                tabs=[r for r in top if r["id"]==source_tab_key]
                toggles=[r for r in top if r["id"]=="toggle-map-authoring"]
                toggle=visible_exact("toggle-map-authoring",top)
                if (len(tabs)!=1 or tabs[0]["name"]!=source["name"]
                        or SELECTED not in tabs[0]["states"] or len(toggles)!=1
                        or toggles[0]["name"]!="Close map editing" or toggle is None):
                    return False
                # Capture the top-snapshot extents before scrolling. AT-SPI
                # references can be remounted or become unavailable when the
                # pane moves to its bottom controls.
                top_viewport=[r for r in top if r["id"]==viewport_key]
                assert len(top_viewport)==1
                top_geometry=dict(
                    viewportRect=component_rect(top_viewport[0]["ref"]),
                    sourceTabRect=component_rect(tabs[0]["ref"]),
                    toggleRect=component_rect(toggle["ref"]))
                top_dispatch_count=len(dispatches)
                scroll_control_into_view("map-edit-confirm-placement")
                scroll_control_into_view("map-edit-cancel-placement")
                bottom=gm_rows()
                tabs2=[r for r in bottom if r["id"]==source_tab_key]
                confirm=visible_exact("map-edit-confirm-placement",bottom)
                cancel=visible_exact("map-edit-cancel-placement",bottom)
                status=next((r for r in bottom if r["id"]=="status"),None)
                exact_tab=(len(tabs2)==1 and tabs2[0]["name"]==source["name"]
                           and SELECTED in tabs2[0]["states"])
                # The exact selected source tab and open-editor toggle are
                # witnessed at the top; exact same tab plus disabled,
                # viewport-visible controls and no ghost are witnessed at
                # the bottom. Never infer absence from clipping.
                valid=(exact_tab and confirm is not None and cancel is not None
                       and status is not None
                       and (expected_status is None or status["name"].startswith(expected_status))
                       and ENABLED not in confirm["states"] and ENABLED not in cancel["states"]
                       and not any(r["id"]=="map-edit-ghost" for r in bottom)
                       and len(dispatches)==top_dispatch_count)
                if valid:
                    bottom_viewport=[r for r in bottom if r["id"]==viewport_key]
                    assert len(bottom_viewport)==1
                    pending_witnesses.append(dict(
                        status=status["name"],
                        top=dict(sourceTab=tabs[0],toggle=toggle,**top_geometry),
                        bottom=dict(sourceTab=tabs2[0],confirm=confirm,cancel=cancel,
                                    viewportRect=component_rect(bottom_viewport[0]["ref"]),
                                    sourceTabRect=component_rect(tabs2[0]["ref"]),
                                    confirmRect=component_rect(confirm["ref"]),
                                    cancelRect=component_rect(cancel["ref"]),
                                    ghostPresent=False),
                        semanticDispatchCount=top_dispatch_count))
                    save_pending_witnesses()
                return valid
            def require_exact_editor_after_ack():
                # An acknowledged map update can rebuild the authoring pane
                # and reset its page geometry. A one-shot scroll followed by
                # a second full tree may observe an obsolete visible ref.
                # Obtain exact, separate stable top and bottom observations
                # with bounded read-only pane scroll. Do not dispatch a
                # semantic control or retry the acknowledged update.
                nonlocal post_ack_witness
                original_dispatch_count=len(dispatches)
                prefix=wait(settled_wire,"closed wire after exact map update")
                prior_updates=[r for r in prefix if r["phase"]=="ack" and r["method"]=="map.update"]
                assert prior_updates==[update_ack] and update_ack["ok"]
                update_index=prefix.index(update_ack)
                revision=update_ack["result"]["revision"]
                accepted_map=update_ack["result"]["map"]
                assert accepted_map["id"]==ids["map"]
                pin=[p for p in accepted_map["pins"] if p["id"]==ids["pin"]]
                assert len(pin)==1 and pin[0]["locationId"]==ids["locLate"] and pin[0]["destinationMapId"]==ids["destLate"]
                allowed={"campaign.inspect","map.list","map.get","token.list","record.lifecycle.get",
                         "workspace.status","presentation.status","presentation.live","presentation.heartbeat","recovery.autoCheckpoint"}
                def guard(wire):
                    assert len(dispatches)==original_dispatch_count
                    assert wire[:len(prefix)]==prefix
                    tail=wire[update_index+1:]
                    assert closed_prefix(tail) and all(r["method"] in allowed for r in tail[::2]),tail
                    assert all(r["method"] not in ("map.update","campaign.save") for r in tail)
                    ws=current_workspace()
                    assert ws and ws["campaignId"]==cid and ws["workspaceRevision"]==accepted_workspace["workspaceRevision"]
                    assert ws["state"]==accepted_workspace["state"]
                    for r in tail[1::2]:
                        if r["method"]=="presentation.status":
                            assert r["result"]["status"]=="paused" and r["result"]["live"]==live_before and r["result"]["next"]==next_before
                    reads=[r for r in tail[1::2] if r["method"]=="map.get"]
                    if not reads:return False
                    assert any(r["result"]["revision"]==revision and r["result"]["map"]==accepted_map for r in reads)
                    return True
                def closed_accepted():
                    wire=settled_wire()
                    return wire if wire and guard(wire) else None
                wait(closed_accepted,"exact accepted map readback before read-only editor witness",seconds=45)
                result=dict(target="post-ack-editor-view",result="post-ack-not-admitted",
                    scope=dict(campaignId=cid,layoutId=active_layout,paneId=focused_pane,sourceTabKey=source_tab_key,
                               mapId=ids["map"],mapUpdateRequestId=update_ack["requestId"],acceptedRevision=revision),
                    initialWireCount=len(prefix),semanticDispatchCount=original_dispatch_count,groups=[])
                def persist():
                    if result not in scroll_observations:scroll_observations.append(result)
                    save_scroll_observations()
                def stable_controls(keys,group,direction):
                    expected={"toggle-map-authoring":"Close map editing",
                              "map-edit-confirm-placement":"Confirm placement",
                              "map-edit-cancel-placement":"Cancel placement"}
                    deadline=time.monotonic()+65
                    moves=0;previous=None
                    evidence=dict(group=group,keys=keys,scrollCount=0,observations=[],admitted=False)
                    result["groups"].append(evidence);persist()
                    while time.monotonic()<deadline:
                        wire=closed_accepted()
                        if not wire:
                            previous=None;time.sleep(.12);continue
                        try:
                            rows=light_rows()
                            tabs=rows.get(source_tab_key,[]);views=rows.get(viewport_key,[])
                            statuses=rows.get("status",[])
                            if len(tabs)!=1 or len(views)!=1 or len(statuses)!=1:
                                previous=None;time.sleep(.12);continue
                            tab=node(access,tabs[0][0]);view_ref=views[0][0];viewport=component_rect(view_ref)
                            status=node(access,statuses[0][0])
                            assert tab["name"]==source["name"] and SELECTED in tab["states"],tab
                            if not status["name"].startswith("Record applied"):
                                previous=None;time.sleep(.12);continue
                            controls={};rects={}
                            visible=True;semantic=True
                            for key in keys:
                                matches=rows.get(key,[])
                                assert len(matches)<=1,(key,matches)
                                if not matches:
                                    visible=False;semantic=False;continue
                                control=node(access,matches[0][0]);bounds=observed_rect(control["ref"])
                                controls[key]=control;rects[key]=bounds
                                visible=visible and bounds is not None and fully_inside(bounds,viewport)
                                expected_enabled=key=="toggle-map-authoring"
                                semantic=semantic and control["id"]==key and control["name"]==expected[key] and control["role"]==43
                                semantic=semantic and (ENABLED in control["states"])==expected_enabled
                                semantic=semantic and (control.get("actions")==["click"] if expected_enabled else "click" not in control.get("actions",[]))
                            ghost=rows.get("map-edit-ghost",[])
                            if group=="bottom":
                                semantic=semantic and not ghost
                            tab_rect=component_rect(tab["ref"])
                            observation=dict(sourceTab=tab,sourceTabRect=tab_rect,viewportRect=viewport,
                                controls=controls,rects=rects,status=status,ghostPresent=bool(ghost),wireCount=len(wire))
                            if settled_wire()!=wire:
                                previous=None;time.sleep(.12);continue
                            guard(wire)
                            if visible and semantic:
                                signature=(tab["ref"],view_ref,viewport,tab_rect,status["name"],len(wire),
                                    tuple((key,tuple(controls[key]["ref"]),tuple(controls[key]["states"]),rects[key]) for key in keys))
                                evidence["observations"].append(dict(result="ready-observation",**observation))
                                if signature==previous:
                                    evidence["admitted"]=True
                                    evidence["scrollCount"]=moves;persist()
                                    return observation
                                previous=signature;time.sleep(.25);continue
                            previous=None
                            # Known top/bottom control groups; if a currently
                            # mounted target is clipped, follow its exact
                            # geometry. Otherwise continue toward its known
                            # location. This is wheel-only before readback.
                            if not visible and moves<80:
                                actual_direction=direction
                                for bounds in rects.values():
                                    if bounds is not None and not fully_inside(bounds,viewport):
                                        actual_direction="up" if bounds[1]<viewport[1] else "down"
                                        break
                                evidence["observations"].append(dict(result="bounded-read-only-reexpose",
                                    direction=actual_direction,**observation))
                                workspace_scroll_once(actual_direction);moves+=1;evidence["scrollCount"]=moves
                                time.sleep(.20)
                            else:
                                evidence["observations"].append(dict(result="waiting-exact-post-ack-controls",**observation))
                                time.sleep(.12)
                        except (GLib.Error,IndexError,KeyError,OSError):
                            previous=None;time.sleep(.12)
                    persist()
                    raise AssertionError("source-map editor controls not stably visible after acknowledged update: "+group)
                try:
                    top=stable_controls(("toggle-map-authoring",),"top","up")
                    bottom=stable_controls(("map-edit-confirm-placement","map-edit-cancel-placement"),"bottom","down")
                    assert not bottom["ghostPresent"] and len(dispatches)==original_dispatch_count
                    post_ack_witness=dict(status=bottom["status"]["name"],
                        top=dict(sourceTab=top["sourceTab"],toggle=top["controls"]["toggle-map-authoring"],
                            viewportRect=top["viewportRect"],sourceTabRect=top["sourceTabRect"],
                            toggleRect=top["rects"]["toggle-map-authoring"]),
                        bottom=dict(sourceTab=bottom["sourceTab"],confirm=bottom["controls"]["map-edit-confirm-placement"],
                            cancel=bottom["controls"]["map-edit-cancel-placement"],viewportRect=bottom["viewportRect"],
                            sourceTabRect=bottom["sourceTabRect"],confirmRect=bottom["rects"]["map-edit-confirm-placement"],
                            cancelRect=bottom["rects"]["map-edit-cancel-placement"],ghostPresent=False),
                        semanticDispatchCount=original_dispatch_count)
                    result["result"]="post-ack-editor-stably-visible";persist()
                except Exception:
                    persist();raise
            post_ack_witness=None
            def wait_confirmed_absent():
                # The preceding exact post-ACK read-only journey already
                # witnessed both fully visible disabled controls at the
                # same accepted owner (and the distinct visible top toggle).
                # Preserve the original negative witness format without
                # repeating a potentially remounting geometric sweep.
                assert post_ack_witness is not None
                assert post_ack_witness["semanticDispatchCount"]==len(dispatches)
                assert post_ack_witness["status"].startswith("Record applied")
                bottom=post_ack_witness["bottom"]
                assert ENABLED not in bottom["confirm"]["states"] and ENABLED not in bottom["cancel"]["states"]
                assert not bottom["ghostPresent"]
                pending_witnesses.append(post_ack_witness)
                save_pending_witnesses()
            def state_caption(key,expected):
                if key.startswith("map-edit-") or key=="toggle-map-authoring":
                    scroll_control_into_view(key)
                return wait(lambda:(r if (r:=keyed(key))["name"]==expected else None),key+" exact "+expected,seconds=35)
            def workspace_scroll_once(direction):
                # Anchor to the focused pane viewport recorded by workspace
                # state. The bottom inset stays below the map canvas, avoiding
                # map wheel zoom while scrolling the pane's outer content.
                row=keyed(viewport_key)
                x,y,w,h=component_rect(row["ref"])
                assert w>64 and h>64,(viewport_key,x,y,w,h)
                point=(round(x+w-32),round(y+h-32))
                canvas=light_rows().get("gm-map-canvas",[])
                if canvas:
                    cx,cy,cw,ch=call(access,canvas[0][0],COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                    assert not (cx<=point[0]<cx+cw and cy<=point[1]<cy+ch),("scroll anchor overlaps map canvas",point,(cx,cy,cw,ch))
                subprocess.run([xdotool,"mousemove",str(point[0]),str(point[1]),"click", "4" if direction=="up" else "5"],env=env,check=True)
                time.sleep(.15)
            def scroll_geometry_signature(target_key):
                rows=light_rows()
                view_matches=rows.get(viewport_key,[])
                assert len(view_matches)==1,("exact scroll viewport",viewport_key,len(view_matches))
                viewport=component_rect(view_matches[0][0])
                assert viewport[2]>64 and viewport[3]>64,(viewport_key,viewport)
                all_keys=sorted(rows)
                stride=max(1,(len(all_keys)+47)//48)
                sample_keys=all_keys[::stride]
                if all_keys and sample_keys[-1]!=all_keys[-1]:sample_keys.append(all_keys[-1])
                if target_key in rows and target_key not in sample_keys:sample_keys.append(target_key)
                visible=[]
                for key in sample_keys:
                    for ref,_name in rows[key]:
                        rect=observed_rect(ref)
                        if rect is not None and intersection_area(rect,viewport)>0:
                            visible.append((key,tuple(round(v,2) for v in rect)))
                            break
                target_matches=rows.get(target_key,[])
                try:target_rect=component_rect(target_matches[0][0]) if len(target_matches)==1 else None
                except (GLib.Error,AssertionError):target_rect=None
                packed=json.dumps(visible,separators=(",",":"),ensure_ascii=False).encode()
                return dict(viewport=tuple(round(v,2) for v in viewport),
                            sampleCount=len(sample_keys),visibleSampleCount=len(visible),
                            sampledVisibleGeometrySha256=hashlib.sha256(packed).hexdigest(),
                            visibleGeometrySample=visible[:12],
                            targetRect=(tuple(round(v,2) for v in target_rect) if target_rect else None),
                            targetMatches=len(target_matches))
            def scroll_control_into_view(key):
                # A stable set of accessibility keys is not proof the viewport
                # stopped moving: mounted children can retain their keys while
                # their actual extents shift. Require the exact target's full
                # rect inside the exact pane viewport, and stop only after
                # repeated unchanged geometry or this bounded sweep's cap.
                initial=scroll_geometry_signature(key)
                matches=light_rows().get(key,[])
                if len(matches)==1 and initial["targetRect"] and fully_inside(initial["targetRect"],initial["viewport"]):
                    scroll_observations.append(dict(target=key,result="already-visible",**initial))
                    save_scroll_observations();return
                trace=[]
                # Placement rows are at the tail of the same pane. A missing
                # registration or bottom-clipped rect is not a reason to sweep
                # toward the top first; prefer the known toward-tail direction.
                placement=key in ("map-edit-confirm-placement","map-edit-cancel-placement","map-edit-ghost")
                below=(initial["targetRect"] is None or
                       initial["targetRect"][1]+initial["targetRect"][3]>
                       initial["viewport"][1]+initial["viewport"][3])
                directions=("down","up") if placement and below else ("up","down")
                for direction in directions:
                    previous=scroll_geometry_signature(key);stalled=0
                    for step in range(80):
                        before=previous
                        workspace_scroll_once(direction)
                        current=scroll_geometry_signature(key)
                        if current["viewport"]!=before["viewport"]:
                            raise AssertionError(("pane viewport changed during bounded scroll",key,before["viewport"],current["viewport"]))
                        matches=light_rows().get(key,[])
                        visible=(len(matches)==1 and current["targetRect"] is not None
                                 and fully_inside(current["targetRect"],current["viewport"]))
                        moved=(current["sampledVisibleGeometrySha256"]!=before["sampledVisibleGeometrySha256"]
                               or current["visibleSampleCount"]!=before["visibleSampleCount"])
                        trace.append(dict(direction=direction,step=step+1,moved=moved,visible=visible,
                                          before=before,after=current))
                        if visible:
                            scroll_observations.append(dict(target=key,result="visible",steps=trace))
                            save_scroll_observations();return
                        stalled=0 if moved else stalled+1
                        previous=current
                        if stalled>=3:break
                scroll_observations.append(dict(target=key,result="not-visible-after-bounded-search",steps=trace))
                save_scroll_observations()
                raise AssertionError(("exact control not visible after bounded geometric scroll",key,
                                      "inspect scroll-observations.json"))
            def admit_placement_control(key,expected_name):
                # Staged relinking changes the end-of-pane layout. The scroll
                # target may be registered during an animation and clipped again
                # after the next remount (the previous one-shot scroll did exactly
                # that). Reacquire only before dispatch: same exact source tab,
                # staged ghost, enabled role/action, two fresh settled geometries
                # with interior margin, no intervening semantic or host write.
                expected={"map-edit-confirm-placement":"Confirm placement",
                          "map-edit-cancel-placement":"Cancel placement"}
                assert expected_name==expected[key],(key,expected_name)
                original_dispatch_count=len(dispatches)
                original_wire=wait(settled_wire,"closed prefix before placement admission")
                bracket=checkpoints["attachment_discard_end" if key=="map-edit-cancel-placement"
                                    else "before_confirm"]
                allowed={"presentation.heartbeat","presentation.status","presentation.live",
                         "recovery.autoCheckpoint"}
                margin=4.
                deadline=time.monotonic()+40
                max_scrolls=18
                moves=0
                previous=None
                trace=[]
                def record(result,**extra):
                    trace.append(dict(result=result,**extra))
                def persist(result):
                    scroll_observations.append(dict(target=key,result=result,
                        scope=dict(campaignId=cid,layoutId=active_layout,paneId=focused_pane,
                                   sourceTabKey=source_tab_key,mapId=ids["map"]),
                        initialSemanticDispatchCount=original_dispatch_count,
                        initialWireCount=len(original_wire),interiorMargin=margin,
                        scrollCount=moves,steps=trace))
                    save_scroll_observations()
                def wire_guard(current):
                    assert len(dispatches)==original_dispatch_count
                    assert current[:len(original_wire)]==original_wire
                    local=current[bracket:]
                    assert closed_prefix(local) and all(r["method"] in allowed for r in local[::2]),(
                        "unexpected request during pre-dispatch placement admission",key,
                        [r["method"] for r in local[::2]])
                    for r in local[1::2]:
                        if r["method"]=="presentation.status":
                            assert r["result"]["status"]=="paused"
                            assert r["result"]["live"]==live_before and r["result"]["next"]==next_before
                    workspace=current_workspace()
                    assert workspace is not None and workspace["campaignId"]==cid
                    assert workspace["workspaceRevision"]==accepted_workspace["workspaceRevision"]
                    assert workspace["state"]==accepted_workspace["state"],(
                        "exact workspace owner changed before placement dispatch",key)
                try:
                    while time.monotonic()<deadline:
                        wire=settled_wire()
                        if wire is None:
                            previous=None
                            record("wire-in-flight")
                            time.sleep(.12);continue
                        wire_guard(wire)
                        try:
                            rows=light_rows()
                            tabs=rows.get(source_tab_key,[])
                            view=rows.get(viewport_key,[])
                            if len(tabs)!=1 or len(view)!=1:
                                previous=None
                                record("exact-source-or-viewport-remount",tabCount=len(tabs),viewportCount=len(view))
                                time.sleep(.12);continue
                            tab=node(access,tabs[0][0])
                            viewport=component_rect(view[0][0])
                            if not (tab["id"]==source_tab_key and tab["name"]==source["name"]
                                    and SELECTED in tab["states"]):
                                raise RuntimeError(("exact selected source-map tab lost before placement dispatch",key,tab))
                            if int(subprocess.run([xdotool,"getwindowfocus"],env=env,text=True,
                                    capture_output=True,check=True).stdout.strip(),0)!=int(gm_xid,0):
                                previous=None
                                record("gm-focus-not-current")
                                time.sleep(.12);continue
                            matches=rows.get(key,[])
                            ghosts=rows.get("map-edit-ghost",[])
                            target=node(access,matches[0][0]) if len(matches)==1 else None
                            ghost=node(access,ghosts[0][0]) if len(ghosts)==1 else None
                            rect=observed_rect(target["ref"]) if target else None
                            inside=(rect is not None and fully_inside(rect,viewport)
                                    and rect[0]>=viewport[0]+margin and rect[1]>=viewport[1]+margin
                                    and rect[0]+rect[2]<=viewport[0]+viewport[2]-margin
                                    and rect[1]+rect[3]<=viewport[1]+viewport[3]-margin)
                            semantic=(target is not None and target["id"]==key and target["name"]==expected_name
                                      and target["role"]==43 and ENABLED in target["states"]
                                      and target.get("actions")==["click"])
                            staged=(ghost is not None and ghost["id"]=="map-edit-ghost"
                                    and ghost["name"]=="Change pin links · not committed")
                            witness=dict(viewport=viewport,targetRect=rect,targetMatches=len(matches),
                                         target=target,ghostMatches=len(ghosts),ghost=ghost,
                                         interior=inside,semantic=semantic,staged=staged,
                                         sourceTab=tab,wireCount=len(wire))
                        except (GLib.Error,IndexError,KeyError,OSError):
                            previous=None
                            record("transient-read-remount")
                            time.sleep(.12);continue
                        # No scrolling during a busy/in-flight or changed wire
                        # observation. Two consecutive exact observations must
                        # describe the same fresh refs, bounds and closed prefix.
                        after=settled_wire()
                        if after is None or after!=wire:
                            previous=None
                            record("wire-changed-during-observation",**witness)
                            time.sleep(.12);continue
                        wire_guard(after)
                        if inside and semantic and staged:
                            signature=(tuple(target["ref"]),tuple(ghost["ref"]),tuple(tab["ref"]),
                                       target["name"],tuple(target["actions"]),tuple(target["states"]),
                                       rect,viewport,len(wire))
                            record("ready-observation",**witness)
                            if signature==previous:
                                persist("placement-stably-admitted")
                                return target
                            previous=signature
                            time.sleep(.25);continue
                        previous=None
                        # The tail controls occasionally disappear while the
                        # pane settles. Read-only directional scroll can expose
                        # those controls again, but cannot click or restage.
                        if not inside and moves<max_scrolls:
                            direction=("up" if rect is not None and rect[1]<viewport[1]+margin
                                       else "down")
                            record("bounded-reexpose-before-dispatch",direction=direction,**witness)
                            if len(matches)>1 or len(ghosts)>1:
                                raise AssertionError(("ambiguous placement control or ghost",key,witness))
                            workspace_scroll_once(direction)
                            moves+=1
                            time.sleep(.25)
                        else:
                            record("waiting-for-current-enabled-staged-control",**witness)
                            time.sleep(.12)
                    raise AssertionError(("placement control never stably admitted before dispatch",key,
                                          "inspect scroll-observations.json"))
                except Exception:
                    persist("placement-not-admitted-no-dispatch")
                    raise
            def admit_stage_control(key,expected_name):
                # Stage pin edit is local, but its enabled AT-SPI object can
                # remount at an elapsed checkpoint boundary. Admit only the
                # current exact source, dirty pin form, and new adopted
                # heartbeat with stable visible geometry. No semantic replay.
                assert key=="map-edit-relink" and expected_name=="Stage pin edit"
                scroll_control_into_view(key)
                original=wait(settled_wire,"closed prefix before staged pin admission")
                original_dispatch_count=len(dispatches)
                allowed={"presentation.heartbeat","presentation.status","presentation.live","recovery.autoCheckpoint"}
                bracket=checkpoints.get("cancel_end",checkpoints["attachment_discard_end"])
                floor={r["requestId"] for r in original[::2] if r["method"]=="presentation.heartbeat"}
                deadline=time.monotonic()+50
                witness=dict(target=key,result="stage-not-admitted-no-dispatch",scope=dict(campaignId=cid,
                    layoutId=active_layout,paneId=focused_pane,sourceTabKey=source_tab_key,mapId=ids["map"],
                    pinId=ids["pin"],locationId=ids["locLate"],destinationMapId=ids["destLate"]),
                    initialSemanticDispatchCount=original_dispatch_count,initialWireCount=len(original),
                    attempts=[],scrollCount=0)
                def persist():
                    if witness not in scroll_observations:scroll_observations.append(witness)
                    save_scroll_observations()
                def guard(wire):
                    assert len(dispatches)==original_dispatch_count and wire[:len(original)]==original
                    tail=wire[bracket:]
                    assert closed_prefix(tail) and all(r["method"] in allowed for r in tail[::2])
                    for r in tail[1::2]:
                        if r["method"]=="presentation.status":
                            assert r["result"]["status"]=="paused" and r["result"]["live"]==live_before and r["result"]["next"]==next_before
                    ws=current_workspace()
                    assert ws and ws["campaignId"]==cid and ws["workspaceRevision"]==accepted_workspace["workspaceRevision"]
                    assert ws["state"]==accepted_workspace["state"]
                def heartbeat():
                    wire=settled_wire()
                    if not wire:return None
                    guard(wire)
                    found=[(q,r) for q,r in zip(wire[::2],wire[1::2]) if q["method"]=="presentation.heartbeat" and q["requestId"] not in floor]
                    return (found[-1],wire) if found else None
                def hit_inside(point,ref):
                    root=current_gm()
                    if root is None:return None
                    hit=call(access,root,COMPONENT,"GetAccessibleAtPoint",GLib.Variant("(iiu)",(*point,0)))[0]
                    if not isinstance(hit,(tuple,list)) or len(hit)!=2 or not all(hit):return None
                    current=tuple(hit)
                    for _ in range(40):
                        if current==tuple(ref):return tuple(hit)
                        parent=props(access,current).get("Parent")
                        if not isinstance(parent,(tuple,list)) or len(parent)!=2 or not all(parent):return None
                        current=tuple(parent)
                    return None
                try:
                    for _ in range(4):
                        remaining=deadline-time.monotonic()
                        if remaining<=0:break
                        (q,ack),wire=wait(heartbeat,"fresh elapsed heartbeat before exact Stage",seconds=min(12,remaining))
                        floor.update(r["requestId"] for r in wire[::2] if r["method"]=="presentation.heartbeat")
                        result=ack["result"];observed=time.monotonic()
                        assert q["params"]["campaignId"]==cid==result["campaignId"]
                        assert q["params"]["expectedPresentationRevision"]==paused["presentationRevision"]==result["presentationRevision"]
                        caption=f"Checkpoint elapsed: {result['elapsedMs']//1000} s"
                        attempt=dict(request=q,ack=ack,expectedElapsed=caption,observations=[],admitted=False)
                        witness["attempts"].append(attempt);persist()
                        limit=min(deadline,observed+2.5)
                        previous=None
                        while time.monotonic()<limit:
                            current=settled_wire()
                            if not current:break
                            guard(current)
                            if any(r["method"]=="presentation.heartbeat" and r["requestId"]>q["requestId"] for r in current[::2]):break
                            try:
                                rows=light_rows()
                                required=(key,source_tab_key,viewport_key,"presenter-elapsed","presenter-status","map-edit-pin-label")
                                if any(len(rows.get(k,[]))!=1 for k in required):
                                    previous=None;time.sleep(.05);continue
                                ref=rows[key][0][0];target=node(access,ref);tab=node(access,rows[source_tab_key][0][0])
                                elapsed=node(access,rows["presenter-elapsed"][0][0]);status=node(access,rows["presenter-status"][0][0])
                                form=node(access,rows["map-edit-pin-label"][0][0])
                                assert tab["name"]==source["name"] and SELECTED in tab["states"]
                                if elapsed["name"]!=caption or status["name"]!="Paused • Live held":
                                    previous=None;continue
                                if not (form["name"]=="Private pin label" and form.get("text")==PRIVATE_PIN):
                                    previous=None;continue
                                if rows.get("map-edit-ghost",[]):
                                    raise AssertionError("unexpected already-staged ghost; never replay Stage")
                                # Both exact choices were individually selected and their
                                # page identities proven before this admission. Any
                                # mounted binding remains on those exact page captions.
                                for prefix,total,choice_id,name in (
                                    ("map-edit-pin-location",LOC_COUNT,ids["locLate"],PRIVATE_LOCATION),
                                    ("map-edit-destination",MAP_COUNT,ids["destLate"],PRIVATE_MAP)):
                                    page_rows=rows.get(prefix+"-page-status",[])
                                    if page_rows:
                                        assert len(page_rows)==1 and page_rows[0][1]==f"Page 9 of 9 · {total} choices"
                                    choice_rows=rows.get(prefix+"-256",[])
                                    if choice_rows:
                                        assert len(choice_rows)==1 and choice_rows[0][1]==name+" · "+choice_id
                                    assert not rows.get(prefix+"-off-page",[])
                                confirms=rows.get("map-edit-confirm-placement",[])
                                if confirms and (len(confirms)!=1 or ENABLED in node(access,confirms[0][0])["states"]):
                                    previous=None;continue
                                viewport=component_rect(rows[viewport_key][0][0])
                                bounds=observed_rect(ref)
                                semantic=(target["id"]==key and target["name"]==expected_name and target["role"]==43
                                          and ENABLED in target["states"] and target.get("actions")==["click"])
                                if int(subprocess.run([xdotool,"getwindowfocus"],env=env,text=True,capture_output=True,
                                        check=True).stdout.strip(),0)!=int(gm_xid,0) or settled_wire()!=current:
                                    previous=None;continue
                                if bounds is None or not fully_inside(bounds,viewport):
                                    previous=None
                                    if witness["scrollCount"]>=8:break
                                    direction="up" if bounds is not None and bounds[1]<viewport[1] else "down"
                                    attempt["observations"].append(dict(result="bounded-reexpose-before-stage",direction=direction,
                                                                        targetRect=bounds,viewport=viewport))
                                    workspace_scroll_once(direction);witness["scrollCount"]+=1
                                    time.sleep(.15);continue
                                x,y,w,h=bounds;point=(round(x+w/2),round(y+h/2))
                                if not semantic or not (x+4<=point[0]<x+w-4 and y+4<=point[1]<y+h-4):
                                    previous=None;continue
                                hit=hit_inside(point,ref)
                                if hit is None or settled_wire()!=current:
                                    previous=None;continue
                                signature=(ref,tuple(target["states"]),bounds,viewport,hit,tab["ref"],
                                           form["ref"],form.get("text"),elapsed["name"],len(current))
                                observation=dict(result="ready-observation",target=target,targetRect=bounds,viewport=viewport,
                                                 sourceTab=tab,pinLabel=form,elapsed=elapsed,point=point,hit=hit,
                                                 wireCount=len(current),ageSeconds=time.monotonic()-observed)
                                attempt["observations"].append(observation)
                                if signature!=previous:
                                    previous=signature;time.sleep(.08);continue
                                if time.monotonic()>=limit or settled_wire()!=current:break
                                attempt["admitted"]=True;witness["result"]="stage-stably-admitted"
                                persist();return target
                            except (GLib.Error,IndexError,KeyError,OSError):
                                previous=None
                            time.sleep(.05)
                        persist()
                    raise AssertionError("no sufficiently fresh Stage control admitted; no dispatch")
                except Exception:
                    persist();raise
            def admit_page_control(key,expected_name,prefix,page,total):
                # Page captions and controls have a common cursor-scoped
                # parent. A same-named Next may survive only briefly during a
                # presenter heartbeat/remount; never dispatch based on its
                # logical key alone. Re-establish the selected source scope,
                # exact current page, cursor mount, and closed wire before
                # the sole action. Do not replay if its transition is missed.
                assert key in (prefix+"-page-next",prefix+"-page-prev")
                assert expected_name==("Next" if key.endswith("-next") else "Previous")
                caption=f"Page {page} of {(total+31)//32} · {total} choices"
                status_key=prefix+"-page-status"
                original_wire=wait(settled_wire,"closed prefix before exact page admission")
                original_dispatch_count=len(dispatches)
                allowed={"presentation.heartbeat","presentation.status","presentation.live",
                         "recovery.autoCheckpoint"}
                margin=4.
                deadline=time.monotonic()+40
                moves=0
                previous=None
                trace=[]
                def persist(result):
                    scroll_observations.append(dict(target=key,result=result,page=page,total=total,
                        scope=dict(campaignId=cid,layoutId=active_layout,paneId=focused_pane,
                                   sourceTabKey=source_tab_key,mapId=ids["map"]),
                        initialWireCount=len(original_wire),initialSemanticDispatchCount=original_dispatch_count,
                        interiorMargin=margin,scrollCount=moves,steps=trace))
                    save_scroll_observations()
                def guard(wire):
                    assert len(dispatches)==original_dispatch_count
                    assert wire[:len(original_wire)]==original_wire
                    tail=wire[len(original_wire):]
                    assert closed_prefix(tail) and all(r["method"] in allowed for r in tail[::2]),tail
                    for r in tail[1::2]:
                        if r["method"]=="presentation.status":
                            assert r["result"]["status"]=="paused" and r["result"]["live"]==live_before and r["result"]["next"]==next_before
                    ws=current_workspace()
                    assert ws and ws["campaignId"]==cid
                    assert ws["workspaceRevision"]==accepted_workspace["workspaceRevision"]
                    assert ws["state"]==accepted_workspace["state"]
                def interior(rect,viewport):
                    return rect is not None and fully_inside(rect,viewport) and (
                        rect[0]>=viewport[0]+margin and rect[1]>=viewport[1]+margin
                        and rect[0]+rect[2]<=viewport[0]+viewport[2]-margin
                        and rect[1]+rect[3]<=viewport[1]+viewport[3]-margin)
                try:
                    while time.monotonic()<deadline:
                        wire=settled_wire()
                        if wire is None:
                            previous=None;time.sleep(.12);continue
                        guard(wire)
                        try:
                            rows=light_rows()
                            tabs=rows.get(source_tab_key,[]);views=rows.get(viewport_key,[])
                            controls=rows.get(key,[]);statuses=rows.get(status_key,[])
                            if len(tabs)!=1 or len(views)!=1:
                                previous=None;time.sleep(.12);continue
                            tab=node(access,tabs[0][0]);viewport=component_rect(views[0][0])
                            assert tab["id"]==source_tab_key and tab["name"]==source["name"] and SELECTED in tab["states"],tab
                            assert len(controls)<=1 and len(statuses)<=1,(key,controls,statuses)
                            if int(subprocess.run([xdotool,"getwindowfocus"],env=env,text=True,
                                    capture_output=True,check=True).stdout.strip(),0)!=int(gm_xid,0):
                                previous=None;time.sleep(.12);continue
                            control=node(access,controls[0][0]) if controls else None
                            status_row=node(access,statuses[0][0]) if statuses else None
                            rect=observed_rect(control["ref"]) if control else None
                            caption_rect=observed_rect(status_row["ref"]) if status_row else None
                            scope_ref=tuple(props(access,control["ref"]).get("Parent",())) if control else ()
                            status_parent=tuple(props(access,status_row["ref"]).get("Parent",())) if status_row else ()
                            scope_key=props(access,scope_ref).get("AccessibleId","") if len(scope_ref)==2 and all(scope_ref) else ""
                            scope_tail=scope_key.removeprefix(prefix+"-scope-").removesuffix("-pager").split("-")
                            scoped=(len(scope_tail)==4 and scope_tail[0].isdigit() and scope_tail[1]==str(page-1)
                                and scope_tail[2].isdigit() and len(scope_tail[3])==16
                                and all(ch in "0123456789abcdef" for ch in scope_tail[3])
                                and scope_key==prefix+"-scope-"+"-".join(scope_tail)+"-pager"
                                and scope_ref==status_parent
                                and rows.get(scope_key,[]) and len(rows[scope_key])==1 and rows[scope_key][0][0]==scope_ref)
                            semantic=bool(control and control["id"]==key and control["name"]==expected_name
                                and control["role"]==43 and ENABLED in control["states"] and control.get("actions")==["click"])
                            page_exact=bool(status_row and status_row["id"]==status_key and status_row["name"]==caption)
                            witness=dict(viewport=viewport,targetRect=rect,captionRect=caption_rect,
                                target=control,caption=status_row,sourceTab=tab,scopeRef=scope_ref,scopeKey=scope_key,
                                exactPage=page_exact,exactScope=bool(scoped),semantic=semantic,wireCount=len(wire))
                        except (GLib.Error,IndexError,KeyError,OSError):
                            previous=None;time.sleep(.12);continue
                        after=settled_wire()
                        if after is None or after!=wire:
                            previous=None;time.sleep(.12);continue
                        guard(after)
                        if scoped and semantic and page_exact and interior(rect,viewport) and interior(caption_rect,viewport):
                            signature=(tuple(control["ref"]),tuple(status_row["ref"]),scope_ref,scope_key,tuple(tab["ref"]),
                                       tuple(control["states"]),rect,caption_rect,viewport,len(wire))
                            trace.append(dict(result="ready-observation",**witness))
                            if signature==previous:
                                persist("page-stably-admitted")
                                return control
                            previous=signature;time.sleep(.25);continue
                        previous=None
                        # The page caption can be at a clipped viewport edge.
                        # Only a known exact prior caption or its missing
                        # registration may trigger bounded local wheel input.
                        if moves<12 and (page_exact or status_row is None) and (
                                not interior(rect,viewport) or not interior(caption_rect,viewport)):
                            anchor=rect or caption_rect
                            direction="up" if anchor is not None and anchor[1]<viewport[1]+margin else "down"
                            trace.append(dict(result="bounded-reexpose-before-page-dispatch",direction=direction,**witness))
                            workspace_scroll_once(direction)
                            moves+=1;time.sleep(.25)
                        else:
                            trace.append(dict(result="waiting-current-page-scope",**witness))
                            time.sleep(.12)
                    raise AssertionError(("page control never stably admitted before dispatch",key,page,
                                          "inspect scroll-observations.json"))
                except Exception:
                    persist("page-not-admitted-no-dispatch")
                    raise
            def status(page_prefix,page,total):
                key=page_prefix+"-page-status"
                scroll_control_into_view(key)
                return state_caption(key,f"Page {page} of {(total+31)//32} · {total} choices")
            def page_to(prefix,total,start,target):
                status(prefix,start,total)
                step=1 if target>start else -1
                for page in range(start+step,target+step,step):
                    control=prefix+("-page-next" if step==1 else "-page-prev")
                    scroll_control_into_view(control)
                    click(control,"Next" if step==1 else "Previous",page_context=(prefix,page-step,total))
                    status(prefix,page,total)
            def item_key(prefix,index,ordered_ids,unavailable_ids=()):
                if prefix.endswith("-selected"):
                    record_id=ordered_ids[index]
                    base=prefix.removesuffix("-attach-selected")
                    suffix="detach-unavailable" if record_id in unavailable_ids else "attach-selected"
                    return base+"-"+suffix+"-"+record_id
                return prefix+"-"+str(index)
            def list_geometry(prefix,total,ordered_ids,unavailable_ids=()):
                rows=light_rows()
                view_matches=rows.get(viewport_key,[])
                assert len(view_matches)==1,("exact pane viewport",viewport_key,len(view_matches))
                viewport=component_rect(view_matches[0][0])
                key_to_index={item_key(prefix,index,ordered_ids,unavailable_ids):index
                              for index in range(total)}
                observed=[]
                for key,index in key_to_index.items():
                    matches=rows.get(key,[])
                    if len(matches)!=1:continue
                    rect=observed_rect(matches[0][0])
                    if rect is None or intersection_area(rect,viewport)<=0:continue
                    observed.append((index,tuple(rect),fully_inside(rect,viewport)))
                observed.sort()
                visible={index for index,_rect,fully in observed if fully}
                packed=json.dumps(dict(viewport=viewport,rows=observed),separators=(",",":"))
                return dict(viewport=viewport,rows=observed,visible=visible,
                            signature=hashlib.sha256(packed.encode()).hexdigest())
            def mounted_indices(prefix,page,total,ordered_ids,unavailable_ids=()):
                first=(page-1)*32
                last=min(page*32,total)
                expected=set(range(first,last))
                visible=list_geometry(prefix,total,ordered_ids,unavailable_ids)["visible"]
                return visible & expected
            def reexpose_list_rows(prefix,page,total,ordered_ids,unavailable_ids=()):
                # The exact page caption can be fully visible at the lower
                # viewport edge while every choice lies just below the fold.
                # Re-expose only the same list via bounded local wheel input;
                # never replay a page/choice/placement semantic action.
                first=(page-1)*32
                expected=set(range(first,min(page*32,total)))
                key=prefix+"-page-status"
                caption=f"Page {page} of {(total+31)//32} · {total} choices"
                original_wire=wait(settled_wire,"closed prefix before exact list re-exposure")
                original_dispatch_count=len(dispatches)
                allowed={"presentation.heartbeat","presentation.status","presentation.live",
                         "recovery.autoCheckpoint"}
                deadline=time.monotonic()+35
                moves=0
                previous=None
                trace=[]
                def persist(result):
                    scroll_observations.append(dict(target=prefix,result=result,page=page,
                        scope=dict(campaignId=cid,layoutId=active_layout,paneId=focused_pane,
                                   sourceTabKey=source_tab_key,mapId=ids["map"]),
                        initialWireCount=len(original_wire),initialSemanticDispatchCount=original_dispatch_count,
                        scrollCount=moves,steps=trace))
                    save_scroll_observations()
                def wire_guard(current):
                    assert len(dispatches)==original_dispatch_count
                    assert current[:len(original_wire)]==original_wire
                    tail=current[len(original_wire):]
                    assert closed_prefix(tail) and all(x["method"] in allowed for x in tail[::2]),tail
                    for row in tail[1::2]:
                        if row["method"]=="presentation.status":
                            assert row["result"]["status"]=="paused"
                            assert row["result"]["live"]==live_before and row["result"]["next"]==next_before
                    current_ws=current_workspace()
                    assert current_ws and current_ws["campaignId"]==cid
                    assert current_ws["workspaceRevision"]==accepted_workspace["workspaceRevision"]
                    assert current_ws["state"]==accepted_workspace["state"]
                def hit_inside(hit,target):
                    current=tuple(hit)
                    for _ in range(40):
                        if current==tuple(target):return True
                        parent=props(access,current).get("Parent")
                        if not isinstance(parent,(tuple,list)) or len(parent)!=2 or not all(parent):return False
                        current=tuple(parent)
                    return False
                try:
                    while time.monotonic()<deadline:
                        wire=settled_wire()
                        if wire is None:
                            previous=None;time.sleep(.12);continue
                        wire_guard(wire)
                        try:
                            rows=light_rows()
                            tabs=rows.get(source_tab_key,[]); views=rows.get(viewport_key,[])
                            statuses=rows.get(key,[])
                            if len(tabs)!=1 or len(views)!=1 or len(statuses)!=1:
                                previous=None;time.sleep(.12);continue
                            tab=node(access,tabs[0][0])
                            page_row=node(access,statuses[0][0])
                            assert tab["id"]==source_tab_key and tab["name"]==source["name"] and SELECTED in tab["states"],tab
                            assert page_row["id"]==key and page_row["name"]==caption,page_row
                            viewport=component_rect(views[0][0])
                            geometry=list_geometry(prefix,total,ordered_ids,unavailable_ids)
                            assert geometry["visible"]<=expected,geometry
                            if geometry["viewport"]!=viewport or int(subprocess.run(
                                    [xdotool,"getwindowfocus"],env=env,text=True,capture_output=True,
                                    check=True).stdout.strip(),0)!=int(gm_xid,0):
                                previous=None;time.sleep(.12);continue
                            status_rect=observed_rect(page_row["ref"])
                            if status_rect is None:
                                previous=None;time.sleep(.12);continue
                            visible=sorted(geometry["visible"])
                            row_refs=[]
                            for index in visible:
                                matches=rows.get(item_key(prefix,index,ordered_ids,unavailable_ids),[])
                                if len(matches)!=1:break
                                ref=matches[0][0]
                                rect=observed_rect(ref)
                                if rect is None or not fully_inside(rect,viewport):break
                                row_refs.append((index,ref,rect))
                            if len(row_refs)!=len(visible):
                                previous=None;time.sleep(.12);continue
                            witness=dict(viewport=viewport,statusRect=status_rect,pageRef=page_row["ref"],
                                         visibleRows=row_refs,wireCount=len(wire))
                            if settled_wire()!=wire:
                                previous=None;time.sleep(.12);continue
                            signature=(tuple(tab["ref"]),tuple(page_row["ref"]),tuple(views[0][0]),
                                       viewport,status_rect,tuple(row_refs),geometry["signature"],len(wire))
                            if signature!=previous:
                                previous=signature;time.sleep(.2);continue
                            if row_refs:
                                trace.append(dict(result="stable-exact-list-rows",**witness))
                                persist("exact-list-reexposed")
                                return
                            if moves>=12:break
                            # The page caption precedes choices. If visible at
                            # the bottom, the only missing rows lie below it.
                            # Prefer an actual clipped row's direction when
                            # known; otherwise use the caption's own geometry.
                            vx,vy,vw,vh=viewport
                            direction="up" if status_rect[1]+status_rect[3]<vy else "down"
                            for _index,rect,fully in geometry["rows"]:
                                if not fully:
                                    direction="up" if rect[1]<vy else "down"
                                    break
                            sx,sy,sw,sh=status_rect
                            point_options=[]
                            if fully_inside(status_rect,viewport):
                                point_options.append((round(sx+sw/2),round(sy+sh/2)))
                            point_options.append((round(vx+vw-32),round(vy+vh-32)))
                            point=None
                            canvases=[ref for ref,_ in rows.get("gm-map-canvas",[])]
                            for candidate in point_options:
                                x,y=candidate
                                if not (vx+8<=x<vx+vw-8 and vy+8<=y<vy+vh-8):continue
                                canvas_rects=[observed_rect(ref) for ref in canvases]
                                if any(r is not None and r[0]<=x<r[0]+r[2] and r[1]<=y<r[1]+r[3]
                                       for r in canvas_rects):continue
                                current_root=current_gm()
                                if current_root is None:continue
                                reply=call(access,current_root,COMPONENT,"GetAccessibleAtPoint",
                                           GLib.Variant("(iiu)",(x,y,0)))
                                if not isinstance(reply,tuple) or len(reply)!=1:continue
                                hit=reply[0]
                                if (not isinstance(hit,(tuple,list)) or len(hit)!=2 or not all(hit)
                                        or not hit_inside(hit,views[0][0])
                                        or any(hit_inside(hit,ref) for ref in canvases)):continue
                                point=candidate;break
                            if point is None:
                                previous=None;time.sleep(.12);continue
                            if settled_wire()!=wire:
                                previous=None;time.sleep(.12);continue
                        except (GLib.Error,IndexError,KeyError,OSError):
                            previous=None;time.sleep(.12);continue
                        trace.append(dict(result="wheel-only-before-list-admission",direction=direction,
                                          point=point,hit=list(hit),**witness))
                        subprocess.run([xdotool,"mousemove",str(point[0]),str(point[1]),"click",
                                        "4" if direction=="up" else "5"],env=env,check=True)
                        moves+=1
                        previous=None
                        time.sleep(.25)
                    raise AssertionError((prefix,page,"exact list could not be re-exposed without semantic dispatch"))
                except Exception:
                    persist("exact-list-not-reexposed")
                    raise
            def scroll_list_view(prefix,direction,total,page,ordered_ids,unavailable_ids=()):
                # Wheel over the center of an actually fully visible exact
                # list row, inside the exact pane viewport and outside the
                # map canvas. This is local list navigation, not a semantic
                # choice action and is never retried as a button dispatch.
                geometry=list_geometry(prefix,total,ordered_ids,unavailable_ids)
                first=(page-1)*32
                last=min(page*32,total)
                candidates=[(index,rect) for index,rect,fully in geometry["rows"]
                            if fully and first<=index<last]
                if not candidates:
                    reexpose_list_rows(prefix,page,total,ordered_ids,unavailable_ids)
                    # Let the caller collect the newly visible rows before
                    # its original directional loop advances the viewport.
                    return
                index,rect=candidates[len(candidates)//2]
                x,y,w,h=rect
                point=(round(x+w/2),round(y+h/2))
                vx,vy,vw,vh=geometry["viewport"]
                assert vx<=point[0]<vx+vw and vy<=point[1]<vy+vh,(point,geometry["viewport"])
                canvases=light_rows().get("gm-map-canvas",[])
                for canvas_ref,_canvas_name in canvases:
                    cx,cy,cw,ch=call(access,canvas_ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                    assert not (cx<=point[0]<cx+cw and cy<=point[1]<cy+ch),("list scroll anchor overlaps map canvas",point,(cx,cy,cw,ch))
                subprocess.run([xdotool,"mousemove",str(point[0]),str(point[1]),"click", "4" if direction=="up" else "5"],env=env,check=True)
                time.sleep(.15)
            def verify_visible_captions(prefix,page,ordered_ids,display_names,unavailable_ids,visible):
                for index in visible:
                    key=item_key(prefix,index,ordered_ids,unavailable_ids)
                    row=keyed(key)
                    identity=ordered_ids[index]
                    caption=display_names[index] if display_names is not None else identity
                    assert caption in row["name"],(prefix,page,index,row["name"],identity,caption)
            def assert_page_rows(prefix,page,total,ordered_ids,display_names=None,unavailable_ids=()):
                # Form the page union from rows whose exact extents are fully
                # inside the pane viewport. Mounted keys alone do not prove
                # that wheel scrolling exposed new rows.
                status(prefix,page,total)
                first=(page-1)*32
                expected=set(range(first,min(page*32,total)))
                collected=set()
                geometry=list_geometry(prefix,total,ordered_ids,unavailable_ids)
                stalls=0
                for _ in range(80):
                    got=geometry["visible"]
                    assert got <= expected,(prefix,page,got,expected)
                    verify_visible_captions(prefix,page,ordered_ids,display_names,unavailable_ids,got)
                    collected |= got
                    if collected==expected:break
                    before=geometry["signature"]
                    scroll_list_view(prefix,"down",total,page,ordered_ids,unavailable_ids)
                    geometry=list_geometry(prefix,total,ordered_ids,unavailable_ids)
                    stalls=stalls+1 if geometry["signature"]==before else 0
                    if stalls>=3:
                        raise AssertionError((prefix,page,"list geometry stalled before complete page union",collected,expected,geometry))
                assert collected==expected,(prefix,page,collected,expected)
                # Restore until the first logical row is fully visible, using
                # geometry progress and a bounded repeated-stall limit.
                stalls=0
                for _ in range(80):
                    geometry=list_geometry(prefix,total,ordered_ids,unavailable_ids)
                    if first in geometry["visible"]:break
                    before=geometry["signature"]
                    scroll_list_view(prefix,"up",total,page,ordered_ids,unavailable_ids)
                    after=list_geometry(prefix,total,ordered_ids,unavailable_ids)
                    stalls=stalls+1 if after["signature"]==before else 0
                    if stalls>=3:
                        raise AssertionError((prefix,page,"list geometry stalled restoring first row",first,after))
                else:
                    raise AssertionError((prefix,page,"bounded restore did not fully expose first row",first))
                status(prefix,page,total)
                assert first in list_geometry(prefix,total,ordered_ids,unavailable_ids)["visible"],(prefix,page,"first row not fully visible after restore")
                return collected
            def scroll_to_item(prefix,page,total,ordered_ids,index,unavailable_ids=()):
                key=item_key(prefix,index,ordered_ids,unavailable_ids)
                expected=set(range((page-1)*32,min(page*32,total)))
                stalls=0
                for _ in range(80):
                    geometry=list_geometry(prefix,total,ordered_ids,unavailable_ids)
                    assert geometry["visible"] <= expected,(prefix,page,geometry["visible"],expected)
                    if index in geometry["visible"]:return key
                    before=geometry["signature"]
                    scroll_list_view(prefix,"down",total,page,ordered_ids,unavailable_ids)
                    after=list_geometry(prefix,total,ordered_ids,unavailable_ids)
                    stalls=stalls+1 if after["signature"]==before else 0
                    if stalls>=3:
                        raise AssertionError(("list geometry stalled before exact row became fully visible",prefix,page,index,key,after))
                raise AssertionError(("exact page item never became fully visible",prefix,page,index,key))
            def restore_list_top(prefix,page,total,ordered_ids,unavailable_ids=()):
                first=(page-1)*32
                stalls=0
                for _ in range(80):
                    geometry=list_geometry(prefix,total,ordered_ids,unavailable_ids)
                    if first in geometry["visible"]:break
                    before=geometry["signature"]
                    scroll_list_view(prefix,"up",total,page,ordered_ids,unavailable_ids)
                    after=list_geometry(prefix,total,ordered_ids,unavailable_ids)
                    stalls=stalls+1 if after["signature"]==before else 0
                    if stalls>=3:
                        raise AssertionError((prefix,page,"list geometry stalled restoring first row",first,after))
                else:
                    raise AssertionError((prefix,page,"bounded restore did not fully expose first row",first))
                status(prefix,page,total)
            passive={"presentation.heartbeat","presentation.status","presentation.live","recovery.autoCheckpoint"}
            clean_passive=passive-{"recovery.autoCheckpoint"}
            def assert_local(start,end,allowed):
                r=wire_rows()[checkpoints[start]:checkpoints[end]]
                assert closed_prefix(r) and all(x["method"] in allowed for x in r[::2]),(start,end,r)
                for row in r[1::2]:
                    if row["method"]=="presentation.status":
                        assert row["result"]["status"]=="paused" and row["result"]["live"]==live_before and row["result"]["next"]==next_before
            checkpoint("browse_start")
            # Distinct exact IDs behind identical names. Paging has no authoring
            # request or recovery checkpoint when the draft stays clean.
            state_caption("map-edit-attach-1",PRIVATE_LOCATION+" · "+ids["locEarly"])
            location_ids=[r["id"] for r in baseline["locations"] if r["id"]!=ids["locUnavailable"]]
            location_names=[r["name"] for r in baseline["locations"] if r["id"]!=ids["locUnavailable"]]
            assert_page_rows("map-edit-attach",1,LOC_COUNT,location_ids,location_names)
            page_to("map-edit-attach",LOC_COUNT,1,9)
            state_caption("map-edit-attach-256",PRIVATE_LOCATION+" · "+ids["locLate"])
            assert_page_rows("map-edit-attach",9,LOC_COUNT,location_ids,location_names)
            capture_gm("attachment-page-nine")
            page_to("map-edit-attach-selected",LOC_COUNT+1,1,9)
            selected_names={r["id"]:r["name"] for r in baseline["locations"]}
            selected_names[ids["locUnavailable"]]="Remove unavailable attachment · "+ids["locUnavailable"]
            assert_page_rows("map-edit-attach-selected",9,LOC_COUNT+1,source["locationIds"],
                             [selected_names[rid] for rid in source["locationIds"]],{ids["locUnavailable"]})
            late_key="map-edit-attach-selected-"+ids["selectedLate"]
            unavailable_key="map-edit-detach-unavailable-"+ids["locUnavailable"]
            scroll_to_item("map-edit-attach-selected",9,LOC_COUNT+1,source["locationIds"],257,{ids["locUnavailable"]})
            state_caption(late_key,"Remove attached · PRIVATE_LOC_257")
            scroll_to_item("map-edit-attach-selected",9,LOC_COUNT+1,source["locationIds"],270,{ids["locUnavailable"]})
            state_caption(unavailable_key,"Remove unavailable attachment · "+ids["locUnavailable"])
            capture_gm("selected-review-nine")
            checkpoint("browse_end")
            assert_local("browse_start","browse_end",clean_passive)
            # Remove two exact late selected IDs locally, then discard. No map
            # update or Save can occur in this bracket. Recovery may checkpoint.
            click(late_key,"Remove attached · PRIVATE_LOC_257")
            status("map-edit-attach-selected",9,LOC_COUNT)
            click(unavailable_key,"Remove unavailable attachment · "+ids["locUnavailable"])
            remaining_selected=[rid for rid in source["locationIds"] if rid not in (ids["selectedLate"],ids["locUnavailable"])]
            restore_list_top("map-edit-attach-selected",9,LOC_COUNT-1,remaining_selected)
            status("map-edit-attach-selected",9,LOC_COUNT-1)
            capture_gm("attachment-removal-draft")
            click("map-edit-discard","Discard draft")
            state_caption("toggle-map-authoring","Edit map")
            click("toggle-map-authoring","Edit map")
            state_caption("toggle-map-authoring","Close map editing")
            status("map-edit-attach",1,LOC_COUNT)
            status("map-edit-attach-selected",1,LOC_COUNT+1)
            checkpoint("attachment_discard_end")
            assert_local("browse_end","attachment_discard_end",passive)
            capture_player("held-after-attachment-discard")
            # Select existing pin; page through the two independent catalogs.
            # Stage and cancel once. Explicitly repeat the intent only after
            # observing cancellation and reselecting the accepted pin.
            def stage_edit(attempt,start_location,start_destination):
                click("map-edit-pin-0",PRIVATE_PIN)
                page_to("map-edit-pin-location",LOC_COUNT,start_location,9)
                assert_page_rows("map-edit-pin-location",9,LOC_COUNT,location_ids,location_names)
                scroll_to_item("map-edit-pin-location",9,LOC_COUNT,location_ids,256)
                state_caption("map-edit-pin-location-256",PRIVATE_LOCATION+" · "+ids["locLate"])
                click("map-edit-pin-location-256",PRIVATE_LOCATION+" · "+ids["locLate"])
                page_to("map-edit-destination",MAP_COUNT,start_destination,9)
                map_ids=[r["id"] for r in baseline["maps"] if r["id"]!=ids["map"]]
                map_names=[r["name"] for r in baseline["maps"] if r["id"]!=ids["map"]]
                assert_page_rows("map-edit-destination",9,MAP_COUNT,map_ids,map_names)
                scroll_to_item("map-edit-destination",9,MAP_COUNT,map_ids,256)
                state_caption("map-edit-destination-256",PRIVATE_MAP+" · "+ids["destLate"])
                click("map-edit-destination-256",PRIVATE_MAP+" · "+ids["destLate"])
                capture_gm(attempt+"-late-links")
                click("map-edit-relink","Stage pin edit")
                scroll_control_into_view("map-edit-ghost")
                wait(lambda:keyed("map-edit-ghost")["name"].startswith("Change pin links"),"staged ghost")
                capture_gm(attempt+"-ghost")
            scroll_control_into_view("map-edit-confirm-placement")
            scroll_control_into_view("map-edit-cancel-placement")
            assert pending_absent()
            stage_edit("first",1,1)
            click("map-edit-cancel-placement","Cancel placement")
            wait(lambda:pending_absent("Placement canceled"),"explicit canceled ghost gone")
            checkpoint("cancel_end")
            assert_local("attachment_discard_end","cancel_end",passive)
            capture_player("held-after-cancel")
            # Cancellation clears selected pin and retires draft epoch, but
            # deliberately preserves page position as local browsing state.
            status("map-edit-pin-location",9,LOC_COUNT)
            status("map-edit-destination",9,MAP_COUNT)
            stage_edit("confirmed",9,9)
            checkpoint("before_confirm")
            assert_local("cancel_end","before_confirm",passive)
            click("map-edit-confirm-placement","Confirm placement")
            update_ack=wait(lambda:next((r for r in wire_rows() if r["phase"]=="ack" and r["method"]=="map.update"),None),"one map.update acknowledged")
            assert update_ack["ok"]
            scroll_context.update(mapUpdateRequestId=update_ack["requestId"],
                                  acceptedRevision=update_ack["result"]["revision"])
            require_exact_editor_after_ack()
            wait_confirmed_absent()
            expected_source=json.loads(json.dumps(source))
            expected_source["pins"][0]["locationId"]=ids["locLate"]
            expected_source["pins"][0]["destinationMapId"]=ids["destLate"]
            expected_campaign=json.loads(json.dumps(baseline))
            expected_campaign["maps"]=[expected_source if m["id"]==ids["map"] else m for m in baseline["maps"]]
            assert update_ack["result"]["map"]==expected_source
            capture_gm("confirmed-links")
            click("save-campaign")
            save_ack=wait(lambda:next((r for r in wire_rows() if r["phase"]=="ack" and r["method"]=="campaign.save"),None),"one explicit campaign.save acknowledged")
            assert save_ack["ok"] and not save_ack["result"]["dirty"]
            saved_campaign=exact_result(save_ack)["campaign"]
            updated_at=saved_campaign["updatedAt"]
            assert datetime.fromisoformat(updated_at)>=datetime.fromisoformat(baseline["updatedAt"])
            expected_campaign["updatedAt"]=updated_at
            assert saved_campaign==expected_campaign
            capture_player("held-after-save")
            end=checkpoint("save_end")
            preview_end=len(end)
            assert current_workspace()["state"]==accepted_workspace["state"]
            held_before=OUT/"held-before.png"
            (OUT/"paused-checkpoint.json").write_text(json.dumps(dict(before=paused,
                heldRasterSha256=hashlib.sha256(held_before.read_bytes()).hexdigest()),indent=2)+"\n")
            # Teardown is explicitly outside the selection-only bracket.
            click("stop")
            stop=wait(lambda:next((r["result"] for r in reversed(wire_rows()) if r["phase"]=="ack"
                and r["method"]=="presentation.stop" and r["ok"]),None),"Stop acknowledgement")
            wait(lambda:window_ref("Player preview") is None,"Player closed")
            assert stop["status"]=="stopped" and stop["live"]==live_before
            # Close native normally and wait for the one-to-one relay/host.
            subprocess.run([xdotool,"windowactivate","--sync",gm_xid],env=env,check=True)
            subprocess.run([xdotool,"key","alt+F4"],env=env,check=True)
            assert native.wait(timeout=30)==0
            wait(lambda:closed_marker.is_file(),"host proxy closed wire")
            closed=json.loads(closed_marker.read_text());assert closed==dict(childExitCode=0,closed=True),closed
            wire_text=WIRE.read_text()
            assert wire_text.endswith("\n")
            wire=[json.loads(x) for x in wire_text.splitlines()]
            assert closed_prefix(wire),"wire must be ordered unique successful request/ACK pairs"
            assert wire[:preview_end]==end
            final_size=WIRE.stat().st_size;time.sleep(.15);assert WIRE.stat().st_size==final_size

            # Full CLI readback after writer termination only. Workspace revision
            # is connection-local; persisted tree and all accepted record fields exact.
            requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("campaign.inspect",{}),
                      ("map.get",dict(mapId=ids["map"])),("workspace.status",{}),("presentation.status",{}),
                      ("presentation.live",{}),("system.describe",{})]
            readback="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)
            replies=[json.loads(x) for x in subprocess.check_output([str(HOST),"run"],input=readback,text=True).splitlines()]
            assert len(replies)==len(requests) and all("result" in r for r in replies),replies
            opened_cli,raw,map_reply,ws,status_reply,live,desc=[r["result"] for r in replies]
            assert raw==opened_cli and not raw["dirty"] and raw["path"]==str(PACKAGE)
            assert raw["campaign"]==expected_campaign
            assert map_reply["map"]==expected_source
            assert ws["state"]==accepted_workspace["state"]
            assert status_reply["status"]=="stopped" and live is None
            assert status_reply["live"]==live_before and status_reply["next"]==next_before
            after=OUT/"campaign-after-close.json"
            after.write_text(json.dumps(raw["campaign"],indent=2,ensure_ascii=False)+"\n")
            (OUT/"independent-readback.json").write_text(json.dumps([r["result"] for r in replies[:-1]],indent=2,ensure_ascii=False)+"\n")
            mutations=set(desc["mutations"])
            methods=[r["method"] for r in wire[::2]]
            selected=[m for m in methods if m in mutations and m not in ("presentation.heartbeat","recovery.autoCheckpoint")]
            assert selected==["campaign.open","presentation.stage","presentation.play","presentation.pause","map.update","campaign.save","presentation.stop"],selected
            update=next(r["params"] for r in wire[::2] if r["method"]=="map.update")
            expected_fields={k:expected_source[k] for k in ("id","name","kind","image","width","height","locationIds","pins","party")}
            assert update["map"]==expected_fields and update["expectedRevision"]==opened["revision"],update
            # No stale or failed update dispatch; exact acknowledged map
            # separately observed from independent full durable CLI reopen.
            assert methods.count("map.update")==methods.count("campaign.save")==1
            save=next(r["params"] for r in wire[::2] if r["method"]=="campaign.save")
            assert save["expectedRevision"]==update_ack["result"]["revision"],save
            assert save.get("path",str(PACKAGE))==str(PACKAGE),save
            assert wire.index(next(r for r in wire if r["phase"]=="sent" and r["method"]=="map.update"))>=checkpoints["before_confirm"]
            for row in wire[1::2]:
                if row["method"]=="presentation.status" and row["result"]["status"]=="paused":
                    assert row["result"]["live"]==live_before and row["result"]["next"]==next_before
                if row["method"]=="presentation.live" and row["result"] is not None:
                    assert_public(row["result"])
            hashes_after=dict(host=hashlib.sha256(HOST.read_bytes()).hexdigest(),
                              native=hashlib.sha256(NATIVE.read_bytes()).hexdigest())
            assert hashes_after==hashes
            final_result=dict(result="PASS",ids=ids,hashes=hashes,hashesAfter=hashes_after,sibling=sibling,
                scriptSha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),dispatches=dispatches,
                wirePairs=len(wire)//2,wireSha256=hashlib.sha256(wire_text.encode()).hexdigest(),closedWire=closed,
                campaignRawSha256=hashlib.sha256(after.read_bytes()).hexdigest(),
                heldRasterSha256=hashlib.sha256(held_before.read_bytes()).hexdigest(),checkpoints=checkpoints,evidence=str(OUT))
            (OUT/"final-result.json").write_text(json.dumps(final_result,indent=2)+"\n")
            print(json.dumps(final_result,indent=2))
        except Exception as error:
            failed=dict(result="FAIL",error=repr(error),evidence=str(OUT))
            try:
                if "gm_rows" in locals():
                    failure_rows=gm_rows()
                    (OUT/"failure-atspi.json").write_text(json.dumps(failure_rows,indent=2,ensure_ascii=False)+"\n")
                    subprocess.run(["import","-window",gm_xid,str(OUT/"failure-gm.png")],env=env,check=False)
                if WIRE.exists(): failed["wireTail"]=WIRE.read_text()[-20000:]
            except Exception as capture_error:
                failed["failureCaptureError"]=repr(capture_error)
            (OUT/"final-result.json").write_text(json.dumps(failed,indent=2)+"\n")
            raise
        finally:
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()

try:
    main()
except Exception as error:
    try:
        if not (OUT/"final-result.json").exists():
            (OUT/"final-result.json").write_text(json.dumps(dict(result="FAIL",error=repr(error),evidence=str(OUT)),indent=2)+"\n")
    except Exception:
        pass
    raise
