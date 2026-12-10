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
ENABLED, FOCUSED = 8, 12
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
                for pid in subprocess.check_output(["ps","-o","pid=","--ppid",str(native.pid)],text=True).split():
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
            dispatches=[]
            def click(key,expected_name=None):
                if key.startswith("map-edit-"):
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
                # No retry after dispatch; exact current AT-SPI semantics are
                # required even for off-scroll rows (not arbitrary coordinates).
                r=wait(admitted,key+" stable unique enabled exact semantic target",seconds=35)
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
            click("toggle-map-authoring")
            wait(lambda:keyed("map-edit-attach-page-next"),"paged authoring ready")
            checkpoints={}
            def checkpoint(label):
                rows=wait(settled_wire,"closed successful native wire prefix")
                checkpoints[label]=len(rows)
                (OUT/"wire-checkpoints.json").write_text(json.dumps(checkpoints,indent=2)+"\n")
                return rows
            def pending_absent():
                scroll_control_into_view("toggle-map-authoring")
                toggle=keyed("toggle-map-authoring")
                if toggle["name"]!="Close map editing": return False
                scroll_control_into_view("map-edit-confirm-placement")
                confirm=keyed("map-edit-confirm-placement")
                cancel=keyed("map-edit-cancel-placement")
                current=gm_rows()
                # Confirm and Cancel are the editor's stable mode indicators:
                # both are disabled only after the ghost and placement mode
                # have cleared. The authoring toggle proves the editor remains
                # open, so clipping cannot make a missing ghost count as clear.
                return (ENABLED not in confirm["states"] and ENABLED not in cancel["states"]
                        and not any(r["id"]=="map-edit-ghost" for r in current))
            def state_caption(key,expected):
                if key.startswith("map-edit-") or key=="toggle-map-authoring":
                    scroll_control_into_view(key)
                return wait(lambda:(r if (r:=keyed(key))["name"]==expected else None),key+" exact "+expected,seconds=35)
            def workspace_scroll_once(direction):
                # Anchor to the focused pane viewport recorded by workspace
                # state. The bottom inset stays below the map canvas, avoiding
                # map wheel zoom while scrolling the pane's outer content.
                row=keyed(viewport_key)
                x,y,w,h=call(access,row["ref"],COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                assert w>64 and h>64 and x>=0 and y>=0,(viewport_key,x,y,w,h)
                point=(x+w-32,y+h-32)
                canvas=light_rows().get("gm-map-canvas",[])
                if canvas:
                    cx,cy,cw,ch=call(access,canvas[0][0],COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                    assert not (cx<=point[0]<cx+cw and cy<=point[1]<cy+ch),("scroll anchor overlaps map canvas",point,(cx,cy,cw,ch))
                subprocess.run([xdotool,"mousemove",str(point[0]),str(point[1]),"click", "4" if direction=="up" else "5"],env=env,check=True)
                time.sleep(.15)
            def scroll_control_into_view(key):
                if key in light_rows(): return
                # Bounded sweep to the top, then downward through the current
                # focused map pane. Wheel input is anchored to its viewport;
                # no semantic action is retried or dispatched during discovery.
                previous=None
                for _ in range(80):
                    rows=light_rows()
                    if key in rows: return
                    signature=frozenset(rows)
                    if signature==previous: break
                    previous=signature
                    workspace_scroll_once("up")
                previous=None
                for _ in range(80):
                    rows=light_rows()
                    if key in rows: return
                    signature=frozenset(rows)
                    if signature==previous: break
                    previous=signature
                    workspace_scroll_once("down")
                raise AssertionError(("map-authoring control did not enter viewport",key))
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
                    click(control,"Next" if step==1 else "Previous")
                    status(prefix,page,total)
            def item_key(prefix,index,ordered_ids,unavailable_ids=()):
                if prefix.endswith("-selected"):
                    record_id=ordered_ids[index]
                    base=prefix.removesuffix("-attach-selected")
                    suffix="detach-unavailable" if record_id in unavailable_ids else "attach-selected"
                    return base+"-"+suffix+"-"+record_id
                return prefix+"-"+str(index)
            def mounted_indices(prefix,page,total,ordered_ids,unavailable_ids=()):
                rows=light_rows()
                if prefix.endswith("-selected"):
                    index_by_key={item_key(prefix,index,ordered_ids,unavailable_ids):index
                                  for index in range(len(ordered_ids))}
                    return {index_by_key[key] for key in rows if key in index_by_key}
                return {int(k[len(prefix)+1:]) for k in rows if k.startswith(prefix+"-")
                        and k[len(prefix)+1:].isdigit()}
            def scroll_list_view(prefix,direction,total,page,ordered_ids,unavailable_ids=()):
                # Scroll the real map-authoring choice list at a currently
                # exposed row's AT-SPI Component bounds. This local viewport
                # input does not invoke a choice or replay an authoring action.
                visible=mounted_indices(prefix,page,total,ordered_ids,unavailable_ids)
                if not visible:
                    workspace_scroll_once(direction)
                    return
                key=item_key(prefix,min(visible),ordered_ids,unavailable_ids)
                row=keyed(key)
                x,y,w,h=call(access,row["ref"],COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                assert w>0 and h>0,(key,x,y,w,h)
                subprocess.run([xdotool,"mousemove",str(x+w//2),str(y+h//2),"click", "4" if direction=="up" else "5"],env=env,check=True)
                time.sleep(.15)
            def assert_page_rows(prefix,page,total,ordered_ids,display_names=None,unavailable_ids=()):
                # AT-SPI exposes only physical rows intersecting the clipped
                # app viewport. Collect the complete logical page union by
                # scrolling over this exact list; verify its page label before
                # and after, then restore the view to the top.
                status(prefix,page,total)
                expected=set(range((page-1)*32,min(page*32,total)))
                collected=set()
                previous_visible=None
                for _ in range(40):
                    got=mounted_indices(prefix,page,total,ordered_ids,unavailable_ids)
                    assert got <= expected,(prefix,page,got,expected)
                    for index in got:
                        row=keyed(item_key(prefix,index,ordered_ids,unavailable_ids))
                        identity=ordered_ids[index]
                        caption=display_names[index] if display_names is not None else identity
                        assert caption in row["name"],(prefix,page,index,row["name"],identity,caption)
                    collected |= got
                    if collected==expected: break
                    if got==previous_visible: break
                    previous_visible=got
                    scroll_list_view(prefix,"down",total,page,ordered_ids,unavailable_ids)
                assert collected==expected,(prefix,page,collected,expected)
                for _ in range(40):
                    visible=mounted_indices(prefix,page,total,ordered_ids,unavailable_ids)
                    if min(visible,default=999)==min(expected): break
                    scroll_list_view(prefix,"up",total,page,ordered_ids,unavailable_ids)
                status(prefix,page,total)
                assert min(mounted_indices(prefix,page,total,ordered_ids,unavailable_ids),default=999)==min(expected), (prefix,page,"did not restore top")
                return collected
            def scroll_to_item(prefix,page,total,ordered_ids,index,unavailable_ids=()):
                key=item_key(prefix,index,ordered_ids,unavailable_ids)
                for _ in range(40):
                    if key in light_rows(): return key
                    scroll_list_view(prefix,"down",total,page,ordered_ids,unavailable_ids)
                raise AssertionError(("exact page item never entered viewport",prefix,page,index,key))
            def restore_list_top(prefix,page,total,ordered_ids,unavailable_ids=()):
                for _ in range(40):
                    visible=mounted_indices(prefix,page,total,ordered_ids,unavailable_ids)
                    if min(visible,default=999)==(page-1)*32: break
                    scroll_list_view(prefix,"up",total,page,ordered_ids,unavailable_ids)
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
            assert pending_absent()
            stage_edit("first",1,1)
            click("map-edit-cancel-placement","Cancel placement")
            wait(pending_absent,"explicit canceled ghost gone")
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
            wait(pending_absent,"confirmed ghost gone")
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
