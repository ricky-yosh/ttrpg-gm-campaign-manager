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
PROXY_MODE = bool(os.environ.get("CAMPAIGN_MAP_LIFECYCLE_V2_PROXY"))
if PROXY_MODE:
    WIRE = Path(os.environ["CAMPAIGN_MAP_LIFECYCLE_V2_WIRE"]).resolve()
    CLOSED = Path(os.environ["CAMPAIGN_MAP_LIFECYCLE_V2_CLOSED"]).resolve()
else:
    assert len(sys.argv)==2, "Pass a fresh evidence directory"
    OUT = Path(sys.argv[1]).resolve()
    OUT.mkdir(parents=True, exist_ok=False)
    WORK = Path(tempfile.mkdtemp(prefix="synthetic-map-record-lifecycle-", dir=OUT))
    PACKAGE = WORK / "Synthetic map record lifecycle.campaign"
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
EDITABLE = "org.a11y.atspi.EditableText"
TEXT = "org.a11y.atspi.Text"
EDITABLE_STATE = 7
TEXT_ROLE = 79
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


PRIVATE_LOCATION = "PRIVATE_ATTACHED_LOCATION_CANARY"
PRIVATE_MAP = "PRIVATE_TARGET_MAP_CANARY"
PRIVATE_SOURCE = "PRIVATE_SOURCE_MAP_CANARY"
PRIVATE_PIN = "PRIVATE_INCOMING_SHORTCUT_CANARY"
PUBLIC_TITLE = "Public synthetic atlas"
PUBLIC_ALIAS = "Public synthetic marker"
PIN_ID = "synthetic-incoming-shortcut"


def host_seed():
    image=Image.new("RGB",(64,48),"#52776a")
    raster=io.BytesIO(); image.save(raster,format="PNG")
    with subprocess.Popen([str(HOST),"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1
            p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            assert select.select([p.stdout],[],[],120)[0],method
            row=json.loads(p.stdout.readline());assert row.get("id")==serial and "result" in row,(method,row)
            result=row["result"]
            if isinstance(result,dict):rev=result.get("revision",rev)
            return result
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name="Synthetic map lifecycle")["campaign"]["id"]
        location=edit("location.create",name=PRIVATE_LOCATION)["location"]
        prepared=call("asset.prepareImage",base64=base64.b64encode(raster.getvalue()).decode())
        base=dict(kind="Region",image=dict(type="img",url=prepared["dataUrl"]),width=64,height=48,
                  locationIds=[location["id"]],pins=[],party=None)
        target=edit("map.create",name=PRIVATE_MAP,**base)["map"]
        source=edit("map.create",name=PRIVATE_SOURCE,**base)["map"]
        survivor=edit("map.create",name="PRIVATE_SURVIVOR_MAP",**base)["map"]
        pin=dict(id=PIN_ID,x=.35,y=.45,locationId=location["id"],label=PRIVATE_PIN,
                 destinationMapId=target["id"])
        raw=call("map.get",mapId=source["id"])["map"]
        # Exact whole writable DTO derived from host raw record, changing only pins.
        update={k:raw[k] for k in ("id","name","kind","image","width","height","locationIds","pins","party")}
        update["pins"]=[pin]
        source=edit("map.update",map=update)["map"]
        edit("map.visibility.setTitle",mapId=source["id"],publicTitle=PUBLIC_TITLE)
        edit("map.visibility.set",mapId=source["id"],target=dict(kind="pin",pinId=PIN_ID),visible=True,publicLabel=PUBLIC_ALIAS)
        edit("map.fog.paint",mapId=source["id"],mode="reveal",rects=[dict(min=dict(x=0,y=0),max=dict(x=1,y=1))])
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],
                action=dict(kind="open",destination=dict(kind="record",recordKind="map",recordId=source["id"])))
        ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        history=call("history.status")
        p.stdin.close();assert p.wait(timeout=30)==0
    ids=dict(target=target["id"],source=source["id"],survivor=survivor["id"],location=location["id"],pin=PIN_ID)
    target_raw=next(m for m in baseline["maps"] if m["id"]==ids["target"])
    source_raw=next(m for m in baseline["maps"] if m["id"]==ids["source"])
    survivor_raw=next(m for m in baseline["maps"] if m["id"]==ids["survivor"])
    assert source_raw["pins"]==[pin] and source_raw["locationIds"]==[ids["location"]]
    assert target_raw["locationIds"]==[ids["location"]]
    assert source_raw["visibility"]["publicTitle"]==PUBLIC_TITLE
    (OUT/"seed-index.json").write_text(json.dumps(dict(ids=ids,source=source_raw,target=target_raw),indent=2)+"\n")
    return cid,ids,baseline,ws,source_raw,target_raw,survivor_raw,history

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
    cid,ids,baseline,workspace_before,source,target_raw,survivor_raw,history_before=host_seed()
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
                       CAMPAIGN_MAP_LIFECYCLE_V2_PROXY="1",CAMPAIGN_MAP_LIFECYCLE_V2_WIRE=str(WIRE),
                       CAMPAIGN_MAP_LIFECYCLE_V2_CLOSED=str(closed_marker))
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
            def capture_player(label):
                # Reacquire the read-only Player root on each bounded poll;
                # no semantic action is retried while its accessibility tree settles.
                def player_tree():
                    player_root=window_ref("Player preview")
                    return tree(access,player_root) if player_root else None
                rows=wait(player_tree,"fresh Player tree")
                key={r["id"]:r for r in rows}
                assert key["public-name"]["name"]==PUBLIC_TITLE
                labels=[r["name"] for r in rows if r["id"].startswith("public-marker-label-")]
                assert labels==[PUBLIC_ALIAS]
                content=json.dumps(rows,ensure_ascii=False)
                for secret in ("PRIVATE_",*ids.values()): assert secret not in content,secret
                assert not any(r["id"].startswith("map-edit-") or ENABLED in r["states"] and "edit" in r["name"].lower() for r in rows)
                (OUT/(label+"-tree.json")).write_text(json.dumps(rows,indent=2,ensure_ascii=False)+"\n")
                subprocess.run(["import","-window",player_id,str(OUT/(label+".png"))],env=env,check=True)
                if label!="held-before":
                    with Image.open(OUT/"held-before.png") as a,Image.open(OUT/(label+".png")) as b:
                        assert a.size==b.size and ImageChops.difference(a.convert("RGB"),b.convert("RGB")).getbbox() is None
            def wire_rows():return [json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")] if WIRE.exists() else []
            def latest(method, occurrence=-1):
                found=[r for r in wire_rows() if r["phase"]=="ack" and r["method"]==method]
                return found[occurrence] if len(found) >= (abs(occurrence) if occurrence < 0 else occurrence+1) else None
            operation_receipts=[]
            def click_rpc(key, method):
                """One admitted UI click; correlate only its newly sent ID and ACK."""
                before=wire_rows()
                old_ids={r["requestId"] for r in before if r["phase"]=="sent"}
                old_sent=sum(r["phase"]=="sent" and r["method"]==method for r in before)
                old_ack=sum(r["phase"]=="ack" and r["method"]==method for r in before)
                click(key)
                sent=wait(lambda: next((r for r in wire_rows() if r["phase"]=="sent"
                    and r["method"]==method and r["requestId"] not in old_ids),None),
                    key+" newly sent "+method)
                assert sum(r["phase"]=="sent" and r["method"]==method for r in wire_rows())==old_sent+1
                rid=sent["requestId"]
                ack=wait(lambda: next((r for r in wire_rows() if r["phase"]=="ack"
                    and r["requestId"]==rid),None),key+" matching ACK "+method)
                assert ack["ok"] and ack["method"]==method and ack["requestId"]==rid
                assert sum(r["phase"]=="ack" and r["method"]==method for r in wire_rows())==old_ack+1
                operation_receipts.append(dict(key=key,method=method,requestId=rid,
                    sentCountBefore=old_sent,ackCountBefore=old_ack))
                return ack
            revision_chain=[]
            def accepted_mutation_revision(ack,method,prior_revision):
                request_id=ack.get("requestId")
                sent_matches=[r for r in wire_rows() if r["phase"]=="sent"
                              and r["method"]==method and r["requestId"]==request_id]
                assert request_id is not None and len(sent_matches)==1,(method,request_id,sent_matches)
                params=sent_matches[0]["params"]
                assert params.get("expectedRevision")==prior_revision,(method,params,prior_revision)
                result=ack["result"]
                assert result.get("revision")==prior_revision+1,(method,result,prior_revision)
                revision_chain.append(dict(method=method,requestId=request_id,
                    expectedRevision=prior_revision,resultRevision=result["revision"]))
                return result["revision"]
            def accepted_save_revision(ack,prior_revision):
                revision=accepted_mutation_revision(ack,"campaign.save",prior_revision)
                full=exact_result(ack)
                assert full["revision"]==revision and full["dirty"] is False and full["path"]==str(PACKAGE),full
                return revision,full
            def unchanged_preview(ack,prior_revision):
                request_id=ack.get("requestId")
                sent_matches=[r for r in wire_rows() if r["phase"]=="sent"
                              and r["method"]=="record.deletePreview" and r["requestId"]==request_id]
                assert request_id is not None and len(sent_matches)==1,(request_id,sent_matches)
                assert sent_matches[0]["params"]=={"target":dict(kind="map",id=ids["target"])},sent_matches[0]
                result=ack["result"]
                assert result.get("revision")==prior_revision,(result,prior_revision)
                return result
            def focused_window():
                value=subprocess.run([xdotool,"getwindowfocus"],env=env,text=True,
                                     capture_output=True,check=True).stdout.strip()
                try:return int(value,0)
                except ValueError:return int(value,10)
            last_search_query=[None]
            all_scope_selected=[False]
            def scope_row(key,expected_name):
                current=gm_rows()
                matches=[r for r in current if r["id"]==key]
                if len(matches)!=1:return None
                row=matches[0]
                if row["name"]!=expected_name or row["role"] not in (43,62):return None
                return row
            def search(name,expected_status):
                assert expected_status in ("active","archived"),expected_status
                click("workspace-search")
                subprocess.run([xdotool,"windowactivate","--sync",gm_xid],env=env,check=True)
                wait(lambda:focused_window()==int(gm_xid,0),"Campaign Manager X input focus")
                def exact_query_field():
                    current=gm_rows()
                    found=[r for r in current if r["id"]=="record-search-query"]
                    if len(found)!=1:return None
                    row=found[0]
                    interfaces=set(row["interfaces"])
                    text_interfaces={TEXT,EDITABLE}&interfaces
                    expected_current=last_search_query[0]
                    if (row["name"]!="Search query" or row["role"]!=TEXT_ROLE
                            or not {EDITABLE_STATE,ENABLED}.issubset(row["states"])
                            or not (expected_current is None
                                    and (not text_interfaces and row.get("text") in (None,"")
                                         or text_interfaces=={TEXT,EDITABLE} and row.get("text")=="")
                                    or expected_current is not None
                                    and text_interfaces=={TEXT,EDITABLE}
                                    and row.get("text")==expected_current)):
                        return None
                    return row
                field=wait(exact_query_field,"exact known-empty enabled search query field")
                assert call(access,tuple(field["ref"]),COMPONENT,"GrabFocus")[0],field
                wait(lambda:(row:=exact_query_field()) and FOCUSED in row["states"]
                     and focused_window()==int(gm_xid,0),"search query AT-SPI and GM X focus")
                # This synthetic field may not expose EditableText/Text until
                # it contains a literal. Use X keyboard input, then require
                # both interfaces and an exact Text readback before Submit.
                subprocess.run([xdotool,"key","--clearmodifiers","ctrl+a"],env=env,check=True)
                subprocess.run([xdotool,"type","--clearmodifiers","--delay","40",name],env=env,check=True)
                def exact_typed_query():
                    current=gm_rows()
                    found=[r for r in current if r["id"]=="record-search-query"]
                    if len(found)!=1:return None
                    row=found[0]
                    if (row["name"]!="Search query" or row["role"]!=TEXT_ROLE
                            or not {EDITABLE_STATE,ENABLED,FOCUSED}.issubset(row["states"])
                            or not {TEXT,EDITABLE}.issubset(row["interfaces"])
                            or row.get("text")!=name
                            or focused_window()!=int(gm_xid,0)):
                        return None
                    return row
                wait(exact_typed_query,"exact literal search query with Text/EditableText readback")
                last_search_query[0]=name
                if not all_scope_selected[0]:
                    active=scope_row("record-search-scope-active","Active")
                    all_scope=scope_row("record-search-scope-all","All")
                    assert active and ENABLED not in active["states"] and ACTION not in active["interfaces"],active
                    assert (all_scope and ENABLED in all_scope["states"]
                            and ACTION in all_scope["interfaces"]
                            and all_scope.get("actions")==["click"]),all_scope
                    click("record-search-scope-all","All")
                    def selected_all_scope():
                        active_now=scope_row("record-search-scope-active","Active")
                        all_now=scope_row("record-search-scope-all","All")
                        return (active_now and all_now
                                and ENABLED in active_now["states"]
                                and ACTION in active_now["interfaces"]
                                and active_now.get("actions")==["click"]
                                and ENABLED not in all_now["states"]
                                and ACTION not in all_now["interfaces"])
                    wait(selected_all_scope,"exact selected All search scope")
                    all_scope_selected[0]=True
                else:
                    all_scope=scope_row("record-search-scope-all","All")
                    active=scope_row("record-search-scope-active","Active")
                    assert (all_scope and ENABLED not in all_scope["states"]
                            and ACTION not in all_scope["interfaces"]),all_scope
                    assert (active and ENABLED in active["states"]
                            and ACTION in active["interfaces"]
                            and active.get("actions")==["click"]),active

                target_id=ids["target"] if name==PRIVATE_MAP else ids["source"] if name==PRIVATE_SOURCE else None
                assert target_id is not None,(name,target_id)
                before=wire_rows()
                old_ids={r["requestId"] for r in before if r["phase"]=="sent"}
                old_sent=sum(r["phase"]=="sent" and r["method"]=="record.search" for r in before)
                old_ack=sum(r["phase"]=="ack" and r["method"]=="record.search" for r in before)
                click("record-search-submit","Search")
                sent=wait(lambda:next((r for r in wire_rows() if r["phase"]=="sent"
                    and r["method"]=="record.search" and r["requestId"] not in old_ids),None),
                    "new exact record.search request")
                assert sum(r["phase"]=="sent" and r["method"]=="record.search" for r in wire_rows())==old_sent+1
                rid=sent["requestId"]
                params=sent["params"]
                assert params.get("query")==name and params.get("kind") is None
                assert params.get("scope")=="all" and params.get("offset")==0 and params.get("limit")==100,params
                ack=wait(lambda:next((r for r in wire_rows() if r["phase"]=="ack"
                    and r["requestId"]==rid),None),"matching record.search ACK")
                assert ack["ok"] and ack["method"]=="record.search" and ack["requestId"]==rid,ack
                assert sum(r["phase"]=="ack" and r["method"]=="record.search" for r in wire_rows())==old_ack+1
                hits=ack["result"]["records"]
                assert len(hits)==1 and hits[0]["target"]==dict(kind="map",id=target_id)
                assert hits[0]["name"]==name and hits[0]["status"]==expected_status,hits
                expected_open_name="Open read-only" if expected_status=="archived" else "Open"
                expected_status_label=f"Map · {expected_status.capitalize()}"
                def exact_search_result():
                    current=gm_rows()
                    result_roots=[r for r in current if r["id"]=="record-search-results"]
                    if len(result_roots)!=1 or result_roots[0]["role"]!=39:return None
                    root_ref=tuple(result_roots[0]["ref"])
                    result_rows=[node(access,child) for child in children(access,root_ref)]
                    matching_rows=[r for r in result_rows
                        if r["id"].startswith("record-search-result-row-") and r["id"].endswith("-0")]
                    if len(matching_rows)!=1 or matching_rows[0]["role"]!=39:return None
                    row_ref=tuple(matching_rows[0]["ref"])
                    subtree=tree(access,row_ref)
                    target_names=[r for r in subtree if r["name"]==name]
                    status_labels=[r for r in subtree if r["name"]==expected_status_label]
                    result_buttons=[r for r in subtree if r["id"]=="record-search-result-0"]
                    if len(target_names)!=1 or len(status_labels)!=1 or len(result_buttons)!=1:return None
                    button=result_buttons[0]
                    if (button["name"]!=expected_open_name or button["role"] not in (43,62)
                            or ENABLED not in button["states"] or "click" not in button.get("actions",[])):
                        return None
                    return button
                wait(exact_search_result,"exact result-zero control and matching target name before open")
                click("record-search-result-0",expected_open_name)
            # Stage and pause a positive public source frame; its held image
            # remains live while GM-only target lifecycle operations proceed.
            click_rpc("stage-map","presentation.stage")
            click_rpc("play","presentation.play")
            player=wait(lambda:window_ref("Player preview"),"actual Player window")
            player_id=xid("Player preview")
            subprocess.run([xdotool,"windowmove",player_id,"1700","30"],env=env,check=True)
            subprocess.run([xdotool,"windowactivate","--sync",gm_xid],env=env,check=True)
            return_gm_after_play(access,wait(current_gm,"current GM"))
            paused_ack=click_rpc("pause","presentation.pause")
            paused=paused_ack["result"]
            live_before=paused["live"]
            assert live_before==paused["next"] and live_before["kind"]=="map"
            assert live_before["title"]==PUBLIC_TITLE and live_before["markers"]==[dict(kind="pin",x=.35,y=.45,label=PUBLIC_ALIAS)]
            assert live_before["imageUrl"].startswith("data:image/webp;base64,")
            capture_player("held-before")

            # Archive, persist, then restore the exact same map and persist.
            search(PRIVATE_MAP,"active")
            accepted_revision=opened["revision"]
            archived_ack=click_rpc("record-archive","record.archive")
            archived=archived_ack["result"]
            assert archived["record"]["target"]==dict(kind="map",id=ids["target"])
            accepted_revision=accepted_mutation_revision(archived_ack,"record.archive",accepted_revision)
            assert archived["record"]["status"]=="archived" and archived["revision"]==accepted_revision
            capture_player("held-after-archive")
            save1_row=click_rpc("save-campaign","campaign.save")
            accepted_revision,save1_full=accepted_save_revision(save1_row,accepted_revision)
            assert save1_full["campaign"]["maps"]==baseline["maps"]
            assert save1_full["campaign"]["recordLifecycle"]["archived"]==[dict(kind="map",id=ids["target"])]
            search(PRIVATE_MAP,"archived")
            restored_ack=click_rpc("record-restore","record.restore")
            restored=restored_ack["result"]
            assert restored["record"]["target"]==dict(kind="map",id=ids["target"])
            accepted_revision=accepted_mutation_revision(restored_ack,"record.restore",accepted_revision)
            assert restored["record"]["status"]=="active" and restored["revision"]==accepted_revision
            capture_player("held-after-restore")
            save2_row=click_rpc("save-campaign","campaign.save")
            accepted_revision,save2_full=accepted_save_revision(save2_row,accepted_revision)
            assert save2_full["campaign"]["maps"]==baseline["maps"]
            assert save2_full["campaign"]["recordLifecycle"]["archived"]==baseline["recordLifecycle"]["archived"]

            # A fresh preview is required twice; Cancel must have no delete RPC.
            search(PRIVATE_MAP,"active")
            preview1_ack=click_rpc("record-review-delete","record.deletePreview")
            preview1=unchanged_preview(preview1_ack,accepted_revision)
            assert preview1["record"]["target"]==dict(kind="map",id=ids["target"])
            impact=preview1["impact"]
            assert impact["incomingMapShortcutsCleared"]==1 and impact["mapAttachmentsRemoved"]==1
            assert impact["mapPinsRemoved"]==impact["mapTokensRemoved"]==0
            click("record-cancel-delete")
            assert sum(r["phase"]=="sent" and r["method"]=="record.deletePermanent" for r in wire_rows())==0
            capture_player("held-after-preview-cancel")
            preview2_ack=click_rpc("record-review-delete","record.deletePreview")
            preview2=unchanged_preview(preview2_ack,accepted_revision)
            assert preview2["record"]==preview1["record"] and preview2["impact"]==impact
            deleted_ack=click_rpc("record-confirm-delete","record.deletePermanent")
            deleted=deleted_ack["result"]
            accepted_revision=accepted_mutation_revision(deleted_ack,"record.deletePermanent",accepted_revision)
            assert deleted["deleted"] and deleted["impact"]==impact and deleted["revision"]==accepted_revision
            capture_player("held-after-delete")

            # Source map's campaign history controls undo and redo the single
            # authoritative Delete map change; finish with deletion reapplied.
            search(PRIVATE_SOURCE,"active")
            click("toggle-map-authoring")
            undo_ack=click_rpc("map-undo","history.undo")
            undo=undo_ack["result"]
            accepted_revision=accepted_mutation_revision(undo_ack,"history.undo",accepted_revision)
            assert undo["label"]=="Delete map" and undo["revision"]==accepted_revision
            capture_player("held-after-undo")
            redo_ack=click_rpc("map-redo","history.redo")
            redo=redo_ack["result"]
            accepted_revision=accepted_mutation_revision(redo_ack,"history.redo",accepted_revision)
            assert redo["label"]=="Delete map" and redo["revision"]==accepted_revision
            capture_player("held-after-redo")
            save3_row=click_rpc("save-campaign","campaign.save")
            save3=save3_row["result"]
            accepted_revision,save3_full=accepted_save_revision(save3_row,accepted_revision)

            # Stop Player only after all comparisons; held public output must not
            # have changed through archive/restore/delete/undo/redo/save.
            stop_ack=click_rpc("stop","presentation.stop")
            stop=stop_ack["result"]
            assert stop["status"]=="stopped" and stop["live"]==live_before
            wait(lambda:window_ref("Player preview") is None,"Player closed")
            subprocess.run([xdotool,"windowactivate","--sync",gm_xid],env=env,check=True)
            subprocess.run([xdotool,"key","alt+F4"],env=env,check=True)
            assert native.wait(timeout=30)==0
            wait(lambda:closed_marker.is_file(),"closed relay")
            assert json.loads(closed_marker.read_text())==dict(childExitCode=0,closed=True)
            wire_text=WIRE.read_text(); rows=[json.loads(x) for x in wire_text.splitlines()]
            assert len(rows)%2==0 and wire_text.endswith("\n")
            request_ids=[r["requestId"] for r in rows[::2]]
            assert None not in request_ids and len(request_ids)==len(set(request_ids)),"request IDs must be globally unique"
            for sent,ack in zip(rows[::2],rows[1::2],strict=True):
                assert sent["phase"]=="sent" and ack["phase"]=="ack" and sent["requestId"]==ack["requestId"]
                assert sent["jsonrpc"]==ack["jsonrpc"]=="2.0" and sent["method"]==ack["method"] and ack["ok"]
            methods=[r["method"] for r in rows[::2]]
            assert methods.count("record.archive")==1 and methods.count("record.restore")==1
            assert methods.count("record.deletePreview")==2 and methods.count("record.deletePermanent")==1
            assert methods.count("history.undo")==1 and methods.count("history.redo")==1
            assert methods.count("campaign.save")==3
            describe_request={"method":"system.describe","params":{}}
            describe_lines=subprocess.check_output([str(HOST),"run"],input=json.dumps(describe_request)+"\n",
                text=True).splitlines()
            assert len(describe_lines)==1,describe_lines
            describe_response=json.loads(describe_lines[0])
            assert set(describe_response)=={"jsonrpc","id","result"}
            assert describe_response["jsonrpc"]=="2.0" and describe_response["id"]==1,describe_response
            mutation_set=set(describe_response["result"]["mutations"])
            assert "workspace.apply" in mutation_set
            actual=[m for m in methods if m in mutation_set and m not in ("presentation.heartbeat","recovery.autoCheckpoint")]
            expected_mutations={"campaign.open","presentation.stage","presentation.play","presentation.pause",
                "workspace.apply","record.archive","campaign.save","record.restore","record.deletePermanent",
                "history.undo","history.redo","presentation.stop"}
            assert set(actual)==expected_mutations,actual
            assert actual==["campaign.open","presentation.stage","presentation.play","presentation.pause",
                "workspace.apply","workspace.apply","record.archive","campaign.save","workspace.apply","workspace.apply",
                "record.restore","campaign.save","workspace.apply","workspace.apply","record.deletePermanent",
                "workspace.apply","workspace.apply","history.undo","history.redo","campaign.save",
                "presentation.stop"],actual
            search_open={"kind":"open","destination":{"kind":"directory","directory":"search"},"paneId":None}
            target_open={"kind":"open","destination":{"kind":"record","recordKind":"map","recordId":ids["target"]},"paneId":2}
            source_open={"kind":"open","destination":{"kind":"record","recordKind":"map","recordId":ids["source"]},"paneId":2}
            workspace_applies=[r for r in rows[::2] if r["method"]=="workspace.apply"]
            assert len(workspace_applies)==8,workspace_applies
            assert all(r["params"].get("campaignId")==cid for r in workspace_applies)
            assert [r["params"].get("action") for r in workspace_applies]==[
                search_open,target_open,search_open,target_open,search_open,target_open,search_open,source_open]
            workspace_revisions=[r["params"].get("expectedWorkspaceRevision") for r in workspace_applies]
            assert all(isinstance(value,int) for value in workspace_revisions),workspace_revisions
            assert workspace_revisions==list(range(workspace_revisions[0],workspace_revisions[0]+8)),workspace_revisions
            assert undo["history"]["cursor"]==2 and undo["history"]["length"]==3
            assert redo["history"]["cursor"]==3 and redo["history"]["length"]==3
            assert [x["method"] for x in operation_receipts]==[
                "presentation.stage","presentation.play","presentation.pause","record.archive","campaign.save",
                "record.restore","campaign.save","record.deletePreview","record.deletePreview",
                "record.deletePermanent","history.undo","history.redo","campaign.save","presentation.stop"]

            reqs=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)), ("campaign.inspect",{}),
                  ("map.get",dict(mapId=ids["source"])), ("map.get",dict(mapId=ids["survivor"])),
                  ("record.search",dict(query="",scope="all")), ("history.status",{}),
                  ("presentation.status",{}), ("presentation.live",{})]
            text="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in reqs)
            replies=[json.loads(x) for x in subprocess.check_output([str(HOST),"run"],input=text,text=True).splitlines()]
            assert len(replies)==len(reqs) and all("result" in r for r in replies)
            opened_cli,inspect,srcmap,survivor,search_result,history_final,pstatus,plive=[r["result"] for r in replies]
            assert opened_cli["campaign"]==inspect["campaign"] and opened_cli["path"]==str(PACKAGE) and not opened_cli["dirty"]
            assert opened_cli["revision"]==inspect["revision"]==1
            assert not any(m["id"]==ids["target"] for m in inspect["campaign"]["maps"])
            expected_source=json.loads(json.dumps(source))
            expected_source["pins"][0]["destinationMapId"]=None
            expected_source["visibility"]["pins"].pop(ids["pin"],None)
            assert srcmap["map"]==expected_source
            assert survivor["map"]==survivor_raw
            expected_maps=[m for m in baseline["maps"] if m["id"]!=ids["target"]]
            expected_maps=[expected_source if m["id"]==ids["source"] else m for m in expected_maps]
            assert inspect["campaign"]["maps"]==expected_maps
            assert not any(x.get("target")==dict(kind="map",id=ids["target"]) for x in search_result["records"])
            assert history_final["history"]["cursor"]==0 and history_final["history"]["length"]==0
            assert not history_final["history"]["canUndo"] and not history_final["history"]["canRedo"]
            assert pstatus["status"]=="stopped" and pstatus["live"]==live_before and plive is None
            assert pstatus["next"]==stop["next"],"reopened stopped Next frame matches the acknowledged Stop checkpoint"
            final_saved=save3_full["campaign"]
            # Compare the persisted campaign bytes' semantic raw DTO exactly;
            # the accepted in-memory revision (9) intentionally resets to 1 in
            # the fresh host session that reopens the package.
            assert final_saved==inspect["campaign"] and save3_full["revision"]==accepted_revision
            assert save3_full["dirty"] is False and save3_full["path"]==str(PACKAGE)
            raw_campaign=inspect["campaign"]
            (OUT/"campaign-after.json").write_text(json.dumps(raw_campaign,indent=2,ensure_ascii=False)+"\n")
            (OUT/"final-result.json").write_text(json.dumps(dict(result="PASS",ids=ids,
                scriptSha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
                dispatches=dispatches,operationReceipts=operation_receipts,revisionChain=revision_chain,
                wirePairs=len(rows)//2,wireSha256=hashlib.sha256(wire_text.encode()).hexdigest(),
                systemDescribeRequest=describe_request,systemDescribeResponse=describe_response,
                heldFrameSha256=hashlib.sha256((OUT/"held-before.png").read_bytes()).hexdigest(),
                finalCampaignSha256=hashlib.sha256((OUT/"campaign-after.json").read_bytes()).hexdigest()),indent=2)+"\n")
            print(json.dumps(dict(result="PASS",ids=ids,evidence=str(OUT)),indent=2))
        except Exception as error:
            failed=dict(result="FAIL",error=repr(error),evidence=str(OUT))
            try:
                if "gm_rows" in locals():
                    failure_rows=gm_rows();(OUT/"failure-atspi.json").write_text(json.dumps(failure_rows,indent=2,ensure_ascii=False)+"\n")
                    subprocess.run(["import","-window",gm_xid,str(OUT/"failure-gm.png")],env=env,check=False)
                if WIRE.exists():failed["wireTail"]=WIRE.read_text()[-20000:]
            except Exception as capture_error:failed["captureError"]=repr(capture_error)
            (OUT/"final-result.json").write_text(json.dumps(failed,indent=2)+"\n")
            raise
        finally:
            for process in reversed(PROCESSES):
                if process.poll() is None:process.terminate()
            for process in reversed(PROCESSES):
                try:process.wait(timeout=3)
                except subprocess.TimeoutExpired:process.kill();process.wait()
            for f in LOGS:
                try:f.close()
                except Exception:pass

if __name__=="__main__": main()
