#!/usr/bin/env python3
"""Dynamic private-X11 map display tools acceptance on the original synthetic fixture.

Usage: verify-map-display-tools-x11-dynamic.py /exact/sibling/campaign-native /new/evidence
The original map fixture is seeded with a saved map workspace and an exact
integer-pixel private camera. Stage, Play, Pause, map tools and Resume are
admitted through live AT-SPI/X11 controls, with no semantic input replay.
"""
import argparse
import base64
import copy
import hashlib
import io
import json
import math
import os
from pathlib import Path
import select
import subprocess
import sys
import tempfile
import time
import uuid

from PIL import Image, ImageChops

# Native launches this file as its host in proxy mode. Each product request is
# forwarded once with its original JSON-RPC id; readback observations use a
# disjoint id range and are logged separately.
if os.environ.get("CAMPAIGN_MAP_DISPLAY_PROXY") == "1":
    real = os.environ["CAMPAIGN_MAP_DISPLAY_REAL_HOST"]
    wire_path = Path(os.environ["CAMPAIGN_MAP_DISPLAY_WIRE"])
    observations_path = Path(os.environ["CAMPAIGN_MAP_DISPLAY_OBSERVATIONS"])
    child = subprocess.Popen([real, "serve"], stdin=subprocess.PIPE,
        stdout=subprocess.PIPE, text=True, bufsize=1)
    internal_id = 8_000_000_000_000_000_000
    def internal(method, params):
        global internal_id
        internal_id += 1
        request = dict(jsonrpc="2.0", id=internal_id, method=method, params=params)
        wire.write(json.dumps(dict(phase="observe-sent", request=request), sort_keys=True)+"\n")
        child.stdin.write(json.dumps(request, separators=(",", ":"))+"\n")
        child.stdin.flush()
        line = child.stdout.readline()
        assert line, ("host closed during readback", method)
        response = json.loads(line)
        assert response.get("id") == internal_id and "result" in response, (request, response)
        wire.write(json.dumps(dict(phase="observe-ack", response=response), sort_keys=True)+"\n")
        return response["result"]
    try:
        with wire_path.open("w", buffering=1) as wire, observations_path.open("w", buffering=1) as observations:
            for line in sys.stdin:
                request = json.loads(line)
                wire.write(json.dumps(dict(phase="sent", request=request), sort_keys=True)+"\n")
                child.stdin.write(line); child.stdin.flush()
                reply_line = child.stdout.readline()
                assert reply_line, ("host exited before ACK", request)
                reply = json.loads(reply_line)
                assert reply.get("jsonrpc") == "2.0" and reply.get("id") == request.get("id"), (request, reply)
                wire.write(json.dumps(dict(phase="ack", response=reply), sort_keys=True)+"\n")
                sys.stdout.write(reply_line); sys.stdout.flush()
                if "result" in reply and request.get("method") in {
                    "presentation.play", "presentation.pause", "map.configure", "map.calibrate", "map.measure", "map.fog.paint", "campaign.save", "presentation.resume"
                }:
                    params = request.get("params", {})
                    campaign = internal("campaign.inspect", {})
                    map_result = internal("map.get", {"mapId": params.get("mapId") or os.environ["CAMPAIGN_MAP_DISPLAY_MAP_ID"]})
                    presenter = internal("presentation.status", {})
                    live = internal("presentation.live", {})
                    observations.write(json.dumps(dict(trigger=request, triggerAck=reply,
                        campaign=campaign, map=map_result, presentation=presenter, live=live),
                        ensure_ascii=False, sort_keys=True)+"\n")
    finally:
        try: child.stdin.close(); child.wait(timeout=8)
        except (BrokenPipeError, subprocess.TimeoutExpired): child.terminate(); child.wait(timeout=4)
    raise SystemExit(0)

script_parent=Path(__file__).resolve().parent
scripts_env=os.environ.get("CAMPAIGN_NATIVE_SCRIPTS")
if scripts_env:
    SCRIPTS=Path(scripts_env).resolve()
else:
    candidates=(script_parent,script_parent/"apps"/"campaign-native"/"scripts",
                Path.cwd()/"apps"/"campaign-native"/"scripts")
    SCRIPTS=next((candidate.resolve() for candidate in candidates
                  if (candidate/"verify-optimized-candidate-x11.py").is_file()),script_parent)
if not (SCRIPTS/"verify-optimized-candidate-x11.py").is_file():
    raise SystemExit("Could not find the script-parent native X11 helper registry")
sys.path.insert(0, str(SCRIPTS))
from gi.repository import Gio, GLib
from importlib.util import spec_from_file_location, module_from_spec
spec = spec_from_file_location("map_display_common", SCRIPTS / "verify-optimized-candidate-x11.py")
common = module_from_spec(spec); spec.loader.exec_module(common)
A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
ENABLED, EDITABLE, FOCUSED = common.ENABLED, common.EDITABLE, common.FOCUSED
EDITABLE_TEXT = "org.a11y.atspi.EditableText"

def digest(path):
    with Path(path).open("rb") as stream: return hashlib.file_digest(stream, "sha256").hexdigest()

def canonical(value): return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)

def frame_digest(frame):
    url=frame.get("imageUrl") if isinstance(frame,dict) else None
    assert isinstance(url,str) and url.startswith("data:image/"),(type(frame),frame)
    return hashlib.sha256(base64.b64decode(url.split(",",1)[1],validate=True)).hexdigest()

def direct_rpc(host, env, requests):
    receipts=[]
    with subprocess.Popen([str(host),"serve"],env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1) as child:
        for serial,(method,params) in enumerate(requests,1):
            request=dict(jsonrpc="2.0",id=serial,method=method,params=params)
            child.stdin.write(json.dumps(request,separators=(",", ":"))+"\n");child.stdin.flush()
            assert select.select([child.stdout],[],[],45)[0],(method,params)
            response=json.loads(child.stdout.readline())
            assert response.get("id")==serial and "result" in response and "error" not in response,(request,response)
            receipts.append(dict(request=request,response=response))
        child.stdin.close();assert child.wait(timeout=20)==0
    return receipts

def locate(rows, key):
    matches = [row for row in rows if row.get("id") == key]
    assert len(matches) <= 1, (key, matches)
    return matches[0] if matches else None

def row_text(row): return (row.get("text") or row.get("name") or "") if row else ""

def has_text(rows,key,text):
    row=locate(rows,key)
    return row is not None and text in row_text(row)

def image_point(rect, x, y):
    assert 0 <= x <= 1 and 0 <= y <= 1
    left, top, width, height = rect
    return left + x * width, top + y * height

def stable_frame(frame):
    return {key:value for key,value in frame.items() if key not in {"elapsedMs"}}

def seed(host, env, package, map_id):
    """Seed the exact fixture with saved map focus and private integer-pixel camera only."""
    receipts=[]
    with subprocess.Popen([str(host), "serve"], env=env, stdin=subprocess.PIPE,
            stdout=subprocess.PIPE, text=True, bufsize=1) as child:
        serial=0
        def call(method, **params):
            nonlocal serial
            serial+=1
            req=dict(jsonrpc="2.0",id=serial,method=method,params=params)
            child.stdin.write(json.dumps(req,separators=(",", ":"))+"\n"); child.stdin.flush()
            assert select.select([child.stdout],[],[],40)[0], ("seed host timeout",method)
            response=json.loads(child.stdout.readline())
            assert response.get("id")==serial and "result" in response and "error" not in response,(req,response)
            receipts.append(dict(request=req,response=response["result"]))
            return response["result"]
        opened=call("campaign.open",path=str(package),expectedRevision=0)
        cid=opened["campaign"]["id"]
        ws=call("workspace.status")
        for dest in (dict(kind="directory",directory="maps"),
                     dict(kind="record",recordKind="map",recordId=map_id)):
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],
                    action=dict(kind="open",destination=dest))
        # At ordinary Fit the 270px viewport gives 360×270 artwork: the
        # requested .25*y and 150×75 source segment require a half pixel.
        # A saved private camera of .8 yields 288×216 artwork so *all*
        # original calibration/ruler/fog source fractions are exact X11
        # integer coordinates and remain within the full viewport.
        def focused_tab(status):
            working=status["state"]["working"]
            def find(node):
                if node["kind"]=="pane":
                    return node if node["id"]==working["focusedPane"] else None
                return find(node["first"]) or find(node["second"])
            pane=find(working["tree"]);assert pane,pane
            return next(t for t in pane["tabs"] if t["id"]==pane["activeTab"])
        tab=focused_tab(ws)
        assert tab["destination"]==dict(kind="record",recordKind="map",recordId=map_id),tab
        position=copy.deepcopy(tab["position"])
        position["camera"]=dict(x=.5,y=.5,zoom=.8)
        ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],
                action=dict(kind="setPosition",tabId=tab["id"],position=position))
        assert focused_tab(ws)["position"]==position,ws
        ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],
                action=dict(kind="saveLayout"))
        assert focused_tab(ws)["position"]==position,ws
        save=call("campaign.save",path=str(package),expectedRevision=opened["revision"])
        baseline=call("campaign.inspect")
        map_state=call("map.get",mapId=map_id)
        staged=call("presentation.status"); live=call("presentation.live")
        child.stdin.close(); assert child.wait(timeout=20)==0
    assert opened["path"]==str(package) and baseline["campaign"]["id"]==cid
    assert staged["status"]=="stopped" and live is None,staged
    assert staged.get("nextSelection")!=dict(kind="map",mapId=map_id),"fixture must not pre-stage the map"
    return cid, baseline["campaign"], map_state["map"], staged, receipts

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("native",type=Path); parser.add_argument("evidence",type=Path)
    args=parser.parse_args(); native=args.native.absolute(); host=native.with_name("campaign")
    assert native.name=="campaign-native" and native.is_file() and host.is_file()
    assert not native.is_symlink() and not host.is_symlink() and os.access(native,os.X_OK) and os.access(host,os.X_OK)
    out=args.evidence.absolute(); out.mkdir(parents=True,exist_ok=False)
    fixture_script=SCRIPTS/"map-fixture.py"
    report=dict(passed=False,scope="private Xvfb/AT-SPI; original synthetic map fixture; saved known map workspace; no physical monitor qualification",
        candidate=dict(native=digest(native),host=digest(host)),verifier=digest(Path(__file__)),
        helpers={"atspi":digest(SCRIPTS/"verify-optimized-candidate-x11.py"),"fixture":digest(fixture_script)})
    processes=[]; logs=[]; access=None; app_process=None
    def log(name):
        stream=(out/name).open("w"); logs.append(stream); return stream
    def launch(argv, env, **kw):
        p=subprocess.Popen([str(x) for x in argv],env=env,**kw);processes.append(p);return p
    def firstline(p):
        assert select.select([p.stdout],[],[],15)[0],p.args
        line=p.stdout.readline().strip();assert line,p.args;return line
    def run(env,*argv,required=True):
        return subprocess.run([str(x) for x in argv],env=env,text=True,capture_output=True,
            check=required,timeout=30).stdout.strip()
    def load_wire(path,strict=False):
        # A line can be in progress during a read-only poll. Ignore only an
        # unfinished final line, never a complete malformed record.
        raw=path.read_text()
        if raw and not raw.endswith("\n"):
            if strict: raise AssertionError(("incomplete final wire line",path))
            raw=raw.rsplit("\n",1)[0] if "\n" in raw else ""
        return [json.loads(line) for line in raw.splitlines() if line.strip()]
    def app_pairs(path,strict=True):
        rows=load_wire(path,strict=strict);sent=[r["request"] for r in rows if r["phase"]=="sent"]
        ack=[r["response"] for r in rows if r["phase"]=="ack"]
        sent_by_id={};ack_by_id={}
        for q in sent:
            rid=q.get("id");assert rid is not None and rid not in sent_by_id,("missing/duplicate sent id",q)
            sent_by_id[rid]=q
        for r in ack:
            rid=r.get("id");assert rid is not None and rid not in ack_by_id,("missing/duplicate ACK id",r)
            assert rid in sent_by_id,("ACK without request",r)
            q=sent_by_id[rid]
            assert r.get("jsonrpc")=="2.0" and q.get("jsonrpc")=="2.0",(q,r)
            assert "result" in r and "error" not in r,(q,r)
            ack_by_id[rid]=r
        if strict:
            assert len(sent_by_id)==len(ack_by_id),("wire is not closed",set(sent_by_id)-set(ack_by_id))
        paired=[(q,ack_by_id[q["id"]]) for q in sent if q["id"] in ack_by_id]
        return sent,[r for _,r in paired]
    def closed_wire():
        sent,acks=app_pairs(wire_path,strict=False)
        if len(sent)!=len(acks):return None
        background={"presentation.heartbeat","presentation.status","presentation.live","workspace.status","presentation.tabs.navigation","recovery.autoCheckpoint"}
        return tuple((q.get("id"),q.get("method")) for q in sent if q.get("method") not in background)
    def wait_ack(wire_path,method,expected_count=1):
        def found():
            sent,acks=app_pairs(wire_path,strict=False)
            qs=[q for q in sent if q.get("method")==method]
            if len(qs)>expected_count:raise AssertionError((method,"duplicate semantic request",qs))
            ack_by_id={r.get("id"):r for r in acks}
            if len(qs)!=expected_count or any(q.get("id") not in ack_by_id for q in qs):return None
            pairs=[(q,ack_by_id[q["id"]]) for q in qs]
            return pairs[-1]
        return common.wait(found,method+" exact correlated ACK",45)
    def assert_public_map_frame(frame,hidden):
        # PublicFrame::Map is an independent allowlist DTO, not a GM
        # CampaignMap or NPC card. Its wire heading is title, not name;
        # no private source/token/pin identifiers are allowed.
        assert isinstance(frame,dict) and set(frame)=={"kind","title","width","height","imageUrl","markers"},(type(frame),list(frame) if isinstance(frame,dict) else None)
        assert frame["kind"]=="map" and frame["title"]=="Lantern Road"
        assert (frame["width"],frame["height"])==(400,300)
        frame_digest(frame)  # exact typed data URL, valid base64 raster bytes
        expected=[dict(kind="token",label="Scout",x=.25,y=.35)]
        if hidden:expected.append(dict(kind="token",label="FOG_HIDDEN_CANARY",x=.75,y=.35))
        assert frame["markers"]==expected,(frame["markers"],expected)
        encoded=json.dumps(frame,ensure_ascii=False)
        for secret in ("PRIVATE_MAP_TITLE_CANARY","PRIVATE_MAP_TOKEN","PRIVATE_PIN_CANARY","PRIVATE_LOCATION_CANARY","PRIVATE_PIN_ID"):
            assert secret not in encoded,secret
        assert ("FOG_HIDDEN_CANARY" in encoded)==hidden
    def public_status(status, live_hidden, next_hidden=True):
        encoded=json.dumps(status,ensure_ascii=False)
        for secret in ("PRIVATE_MAP_TITLE_CANARY","PRIVATE_MAP_TOKEN","PRIVATE_PIN_CANARY","PRIVATE_LOCATION_CANARY","PRIVATE_PIN_ID"):
            assert secret not in encoded,secret
        assert status["status"] in {"paused","live"}
        assert status.get("live") and status.get("next")
        assert ("FOG_HIDDEN_CANARY" in json.dumps(status["next"],ensure_ascii=False)) == next_hidden
        assert ("FOG_HIDDEN_CANARY" in json.dumps(status.get("live"),ensure_ascii=False)) == live_hidden
        assert_public_map_frame(status["live"],live_hidden)
        assert_public_map_frame(status["next"],next_hidden)
    def save_frames(status,prefix):
        for name in ("live","next"):
            data=base64.b64decode(status[name]["imageUrl"].split(",",1)[1],validate=True)
            with Image.open(io.BytesIO(data)) as image:image.save(out/f"{prefix}-{name}.png")
    def frame_pixel(frame,x,y):
        data=base64.b64decode(frame["imageUrl"].split(",",1)[1],validate=True)
        with Image.open(io.BytesIO(data)) as im: return im.convert("RGB").getpixel((x,y))

    private=Path(tempfile.mkdtemp(prefix="map-display-dynamic-private-"))
    for name in ("runtime","cache","config","data","state","home","caller"):
        (private/name).mkdir(mode=0o700)
    env={k:v for k,v in os.environ.items() if not k.startswith("CAMPAIGN_")}
    for key in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","AT_SPI_BUS_ADDRESS","DBUS_SESSION_BUS_ADDRESS","DBUS_STARTER_ADDRESS","DBUS_STARTER_BUS_TYPE","DESKTOP_STARTUP_ID","XDG_ACTIVATION_TOKEN"):
        env.pop(key,None)
    env.update(HOME=str(private/"home"),XDG_RUNTIME_DIR=str(private/"runtime"),XDG_CACHE_HOME=str(private/"cache"),
        XDG_CONFIG_HOME=str(private/"config"),XDG_DATA_HOME=str(private/"data"),XDG_STATE_HOME=str(private/"state"),
        GSETTINGS_BACKEND="memory",NO_AT_BRIDGE="0")
    xdotool=os.environ.get("CAMPAIGN_XDOTOOL","xdotool"); xvfb=os.environ.get("CAMPAIGN_XVFB","Xvfb"); wm=os.environ.get("CAMPAIGN_X11_WM","xfwm4")
    wire_path=out/"wire.jsonl"; observations_path=out/"mutation-readbacks.jsonl"
    try:
        display=launch([xvfb,"-displayfd","1","-screen","0","3200x2300x24","-nolisten","tcp","-ac"],env,stdout=subprocess.PIPE,stderr=log("xvfb.log"),text=True)
        num=firstline(display);assert num.isdigit(),num;env["DISPLAY"]=":"+num
        bus=launch(["dbus-daemon","--session","--nofork","--print-address=1"],env,stdout=subprocess.PIPE,stderr=log("dbus.log"),text=True)
        env["DBUS_SESSION_BUS_ADDRESS"]=firstline(bus)
        session=common.connect(env["DBUS_SESSION_BUS_ADDRESS"]); bus_ref=("org.a11y.Bus","/org/a11y/bus")
        common.call(session,bus_ref,PROPERTIES,"Set",GLib.Variant("(ssv)",("org.a11y.Status","IsEnabled",GLib.Variant("b",True))))
        env["AT_SPI_BUS_ADDRESS"]=common.call(session,bus_ref,"org.a11y.Bus","GetAddress")[0]
        access=common.connect(env["AT_SPI_BUS_ADDRESS"]);common.children(access,REGISTRY)
        launch([wm,"--compositor=off","--replace"],env,stdout=log("wm.log"),stderr=subprocess.STDOUT)
        common.wait(lambda:"# 0x" in run(env,"xprop","-root","_NET_SUPPORTING_WM_CHECK",required=False),"private WM")
        package=out/"Fixture.campaign"
        fixture=json.loads(subprocess.check_output([sys.executable,str(fixture_script),str(package)],env=dict(env,CAMPAIGN_HOST=str(host)),text=True,timeout=90))
        env["CAMPAIGN_MAP_DISPLAY_MAP_ID"]=fixture["map"]
        cid,baseline,map_baseline,held_seed,seed_receipts=seed(host,env,package,fixture["map"])
        seed_methods=[r["request"]["method"] for r in seed_receipts]
        assert not ({"presentation.stage","presentation.play","presentation.pause","presentation.resume"} & set(seed_methods)),seed_methods
        (out/"seed-receipts.json").write_text(json.dumps(seed_receipts,indent=2,ensure_ascii=False)+"\n")
        (out/"seeded-baseline.json").write_text(json.dumps(dict(campaign=baseline,map=map_baseline,presentation=held_seed),indent=2,ensure_ascii=False)+"\n")
        report["fixture"]=dict(package=str(package),campaignId=cid,ids=fixture,setup="seeded saved map workspace and private zoom=.8 only; GUI performs Stage, Play and Pause; no directory navigation")

        native_env=dict(env,CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_MAP_DISPLAY_PROXY="1",
            CAMPAIGN_MAP_DISPLAY_REAL_HOST=str(host),CAMPAIGN_MAP_DISPLAY_WIRE=str(wire_path),
            CAMPAIGN_MAP_DISPLAY_OBSERVATIONS=str(observations_path),CAMPAIGN_MAP_DISPLAY_MAP_ID=fixture["map"])
        app_process=launch([native,package],native_env,cwd=private/"caller",stdout=log("native.log"),stderr=subprocess.STDOUT)
        assert os.path.samefile(f"/proc/{app_process.pid}/exe",native)
        def real_host_child():
            for raw_pid in run(env,"ps","-o","pid=","--ppid",str(app_process.pid),required=False).split():
                pid=int(raw_pid)
                try:
                    argv=Path(f"/proc/{pid}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                    if os.fsencode(str(Path(__file__).resolve())) not in argv or b"serve" not in argv:
                        continue
                    for raw_child in run(env,"ps","-o","pid=","--ppid",str(pid),required=False).split():
                        child_pid=int(raw_child)
                        try:
                            if os.path.samefile(f"/proc/{child_pid}/exe",host):
                                child_argv=Path(f"/proc/{child_pid}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                                if child_argv==[os.fsencode(str(host)),b"serve"]:
                                    status=Path(f"/proc/{child_pid}/status").read_text()
                                    if f"PPid:\t{pid}" in status:
                                        return dict(proxyPid=pid,hostPid=child_pid,proxyArgv=[os.fsdecode(x) for x in argv],
                                            hostArgv=[os.fsdecode(x) for x in child_argv])
                        except FileNotFoundError: pass
                except FileNotFoundError: pass
            return None
        proxy_lineage=common.wait(real_host_child,"exact verifier proxy and sibling host process lineage",30)
        report["proxyProcessLineage"]=proxy_lineage
        def window(title):
            found=run(env,xdotool,"search","--onlyvisible","--name",f"^{title}$",required=False).splitlines()
            assert len(found)<=1,(title,found);return found[0] if found else None
        wid=common.wait(lambda:window("Campaign Manager"),"Campaign Manager window")
        run(env,xdotool,"windowsize",wid,"1900","2100");run(env,xdotool,"windowmove",wid,"10","10");run(env,xdotool,"windowactivate","--sync",wid)
        app_ref=common.wait(lambda:next((ref for ref in common.children(access,REGISTRY)
            if common.call(access,(DBUS,"/org/freedesktop/DBus"),DBUS,"GetConnectionUnixProcessID",GLib.Variant("(s)",(ref[0],)))[0]==app_process.pid),None),"exact native AT-SPI owner")
        gm=common.wait(lambda:next((tuple(ch) for ch in common.children(access,app_ref)
            if common.props(access,tuple(ch)).get("Name")=="Campaign Manager"),None),"GM accessibility tree")
        tree_read_events=[]
        def complete_tree(root_ref,window_name):
            # Remounts can invalidate a child after GetChildren but before
            # GetAll. Retry only that exact observed transient D-Bus error,
            # from the same validated complete root; never return a partial
            # tree or replay an input. Root identity/name stays strict.
            deadline=time.monotonic()+8
            last_error=None
            for attempt in range(1,9):
                try:
                    result=common.tree(access,root_ref,True)
                    assert result and result[0]["ref"]==list(root_ref) and result[0]["name"]==window_name,(window_name,root_ref,result[:1])
                    return result
                except GLib.Error as error:
                    if "org.freedesktop.DBus.Error.UnknownObject" not in str(error):
                        raise RuntimeError(("non-remount AT-SPI tree error",window_name,str(error))) from error
                    last_error=error
                    event={"window":window_name,"attempt":attempt,"rootRef":list(root_ref),
                           "error":str(error),"time":time.time()}
                    tree_read_events.append(event)
                    (out/"tree-read-retries.json").write_text(json.dumps(tree_read_events,indent=2,ensure_ascii=False)+"\n")
                    if attempt<8 and time.monotonic()<deadline:time.sleep(.15)
                    else:break
            raise AssertionError(f"Could not read a complete current {window_name} AT-SPI tree after bounded UnknownObject retries: {last_error!r}") from last_error
        def rows(): return complete_tree(gm,"Campaign Manager")
        def keyed(key): return locate(rows(),key)
        def enabled(key):
            row=keyed(key)
            return row if row and ENABLED in row["states"] and ACTION in row["interfaces"] else None
        def action_names(ref):
            count=common.props(access,ref,ACTION)["NActions"]
            return [common.call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0] for i in range(count)]
        def live_extent(ref):
            value=common.call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
            assert isinstance(value,(tuple,list)) and len(value)==4,(ref,value)
            return tuple(int(v) for v in value)
        def closed_snapshot():
            return common.wait(closed_wire,"closed application request/ACK wire",12)
        def exact_click(key,physical=False):
            # Re-read, never re-dispatch. A passive worker checkpoint can
            # remount the tree; require two consecutive exact enabled rows,
            # same ordered action names, bounds, focus and closed wire.
            previous=None
            def stable_admission():
                nonlocal previous
                row=enabled(key)
                if not row:
                    previous=None;return None
                ref=tuple(row["ref"]);acts=action_names(ref);bounds=live_extent(ref)
                closed=closed_wire()
                if acts.count("click")!=1 or closed is None or int(run(env,xdotool,"getwindowfocus"),0)!=int(wid,0):
                    previous=None;return None
                signature=(ref,row["id"],row["name"],tuple(acts),bounds,closed)
                if signature!=previous:
                    previous=signature;return None
                return row,acts.index("click"),bounds
            now,index,bounds=common.wait(stable_admission,key+" exact stable enabled click with closed wire",45)
            if physical:
                x,y,w,h=bounds
                assert w>0 and h>0,(key,bounds)
                cx,cy=x+w//2,y+h//2
                gx,gy,gw,gh=live_extent(gm)
                assert gx<=cx<gx+gw and gy<=cy<gy+gh,(key,bounds)
                run(env,xdotool,"mousemove","--sync",str(cx),str(cy))
                # The physical Save refusal must hit the actual live button
                # or a descendant, not a stale/offscreen proxy.
                hit=common.call(access,gm,COMPONENT,"GetAccessibleAtPoint",GLib.Variant("(iiu)",(cx,cy,0)))[0]
                candidate=tuple(hit);target=tuple(now["ref"])
                for _ in range(24):
                    if candidate==target:break
                    parent=common.props(access,candidate).get("Parent")
                    assert isinstance(parent,(tuple,list)) and len(parent)==2 and parent[0] and parent[1],(key,candidate,parent)
                    candidate=tuple(parent)
                assert candidate==target,(key,hit,target)
                assert int(run(env,xdotool,"getwindowfocus"),0)==int(wid,0)
                run(env,xdotool,"mousedown","1");time.sleep(.09);run(env,xdotool,"mouseup","1")
            else:
                assert common.call(access,tuple(now["ref"]),ACTION,"DoAction",GLib.Variant("(i)",(index,)))[0],key
            return now
        def rect_for():
            row=keyed("gm-map-canvas-image");assert row,("missing selected map canvas",)
            bounds=common.call(access,tuple(row["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
            x,y,w,h=bounds;assert w>0 and h>0,bounds
            return tuple(bounds)
        def stable_rect():
            one=rect_for();time.sleep(.15);two=rect_for()
            return one if one==two else None
        def screen_point(rect,x,y):
            now=common.wait(stable_rect,"stable current map artwork rectangle")
            assert now==rect,(now,rect)
            assert closed_snapshot() is not None
            assert int(run(env,xdotool,"getwindowfocus"),0)==int(wid,0),"exact GM window focus"
            px,py=image_point(rect,x,y);actual=(round(px),round(py))
            assert abs(actual[0]-px)<1e-8 and abs(actual[1]-py)<1e-8,("nonintegral original source point",rect,x,y)
            canvas=keyed("gm-map-canvas")
            canvas_bounds=live_extent(tuple(canvas["ref"]))
            assert canvas_bounds[0]<=actual[0]<canvas_bounds[0]+canvas_bounds[2] and canvas_bounds[1]<=actual[1]<canvas_bounds[1]+canvas_bounds[3],(actual,canvas_bounds)
            return actual
        def click_point(rect,x,y):
            actual=screen_point(rect,x,y)
            run(env,xdotool,"mousemove","--sync",str(actual[0]),str(actual[1]))
            run(env,xdotool,"mousedown","1");time.sleep(.09);run(env,xdotool,"mouseup","1")
            return actual
        def fog_stroke(rect):
            start=screen_point(rect,260/360,95/270);end=screen_point(rect,280/360,95/270)
            run(env,xdotool,"mousemove","--sync",str(start[0]),str(start[1]))
            run(env,xdotool,"mousedown","1");time.sleep(.09)
            # Distinct samples bounded to the original straight drag, no
            # synthetic geometry mutation or repeated semantic gesture.
            for x in range(start[0]+4,end[0]+1,4):
                run(env,xdotool,"mousemove","--sync",str(x),str(start[1]))
                time.sleep(.065)
            run(env,xdotool,"mouseup","1")
            return start,end
        def text_field(key,value,label,known_value):
            # Empty Rune entry exposes editable/component state before its
            # Text interface appears. Require exact label/role and known
            # empty value; one focus and one literal, never semantic retry.
            def exact_field():
                row=keyed(key)
                if not row or row["name"]!=label or COMPONENT not in row["interfaces"] or EDITABLE not in row["states"] or ENABLED not in row["states"]:
                    return None
                ref=tuple(row["ref"])
                if common.call(access,ref,A,"GetRole")[0]!=79:return None
                interfaces=set(row["interfaces"])
                if interfaces & {TEXT,EDITABLE_TEXT}:
                    if not {TEXT,EDITABLE_TEXT} <= interfaces or row.get("text")!=known_value:return None
                elif known_value!="" or row.get("text") not in (None,""):
                    return None
                return row
            wire_before=closed_snapshot()
            row=common.wait(exact_field,key+" exact labelled known-value editable field",45)
            assert int(run(env,xdotool,"getwindowfocus"),0)==int(wid,0),(key,"GM window is not focused")
            assert common.call(access,tuple(row["ref"]),COMPONENT,"GrabFocus")[0]
            common.wait(lambda:(r:=exact_field()) and FOCUSED in r["states"]
                       and int(run(env,xdotool,"getwindowfocus"),0)==int(wid,0),key+" exact focused field",45)
            if known_value!="":run(env,xdotool,"key","ctrl+a")
            run(env,xdotool,"type","--clearmodifiers","--delay","35",value)
            common.wait(lambda:(r:=keyed(key)) and r.get("name")==label and EDITABLE in r["states"]
                       and {TEXT,EDITABLE_TEXT} <= set(r["interfaces"]) and r.get("text")==value,key+" exact typed value",45)
            assert closed_snapshot()==wire_before,(key,"typing a local field caused an authoring/workspace request")
        def await_text(fragment,description):
            return common.wait(lambda:next((r for r in rows() if fragment in row_text(r)),None),description,45)
        def wire_count(method): return sum(1 for r in load_wire(wire_path) if r["phase"]=="sent" and r["request"].get("method")==method)
        def latest_result(method):
            closed_snapshot()
            sent,acks=app_pairs(wire_path,strict=False)
            acknowledged={r["id"] for r in acks}
            q=next(q for q in reversed(sent) if q.get("method")==method and q["id"] in acknowledged)
            return next(r["result"] for r in acks if r.get("id")==q["id"])
        def dispatch_and_ack(key,method):
            before=wire_count(method);exact_click(key)
            return wait_ack(wire_path,method,before+1)
        def snapshot(name,accepted_rows=None):
            tree={"elements":rows() if accepted_rows is None else accepted_rows}
            (out/(name+".json")).write_text(json.dumps(tree,indent=2,ensure_ascii=False)+"\n")
            run(env,"import","-window",wid,str(out/(name+".png")));return tree

        def player_rows(): return complete_tree(player_ref,"Player preview")
        def player_snapshot(name):
            tree=player_rows();(out/(name+"-tree.json")).write_text(json.dumps(tree,indent=2,ensure_ascii=False)+"\n")
            shot=out/(name+".png");run(env,"import","-window",player_wid,str(shot));return tree,shot
        def assert_public_player(tree,hidden):
            raw=json.dumps(tree,ensure_ascii=False)
            assert "PRIVATE_" not in raw,raw
            assert all(EDITABLE not in row["states"] for row in tree),"Player output exposes editable controls"
            assert has_text(tree,"public-name","Lantern Road") and locate(tree,"public-map-raster")
            assert has_text(tree,"public-marker-label-0","Scout")
            if hidden: assert has_text(tree,"public-marker-label-1","FOG_HIDDEN_CANARY")
            else: assert not locate(tree,"public-marker-label-1")
        def normalized_player_tree(tree):
            # Only root-level window activation/focus is local WM state.
            # Preserve the exact root identity/name and all child state,
            # labels, content, object identity and order.
            result=copy.deepcopy(tree)
            assert result and result[0]["name"]=="Player preview" and result[0]["ref"]==list(player_ref),result[0]
            result[0]["states"]=[state for state in result[0]["states"] if state not in {1,12}]
            return result
        def assert_player_held(when):
            current,shot=player_snapshot("held-player-"+when)
            assert_public_player(current,False)
            assert normalized_player_tree(current)==normalized_player_tree(player_before_tree),(when,"held Player AT-SPI tree changed")
            with Image.open(player_before_png) as a, Image.open(shot) as b:
                assert a.size==b.size and ImageChops.difference(a.convert("RGB"),b.convert("RGB")).getbbox() is None,when
            return current

        # Passing a package path only selects the launch folder. Explicit
        # Open is still required; prove the one authoritative open and exact
        # seeded identity before any map-control admission.
        common.wait(lambda: (r:=keyed("open-path")) and r.get("name")=="Package folder path"
                    and r.get("text")==str(package), "exact synthetic launch package")
        open_q,open_ack=dispatch_and_ack("open-campaign","campaign.open")
        assert open_q["params"]=={"responseView":"overview","path":str(package),
                                  "expectedRevision":0,"discardChanges":False},open_q
        opened=open_ack["result"]
        assert opened["campaign"]["id"]==cid and opened["path"]==str(package)
        assert opened["dirty"] is False
        initial_rows=rows()
        presenter_mode=locate(initial_rows,"shell-mode-presenter")
        gm_mode=locate(initial_rows,"shell-mode-gm")
        if presenter_mode and 20 in presenter_mode["states"]:
            assert gm_mode and ENABLED in gm_mode["states"]
            exact_click("shell-mode-gm")
            common.wait(lambda:next((r for r in rows() if r.get("id")=="shell-mode-gm" and 20 in r["states"]),None),"GM shell mode")

        # Saved workspace focus is the map. Fail if it is not mounted; do not
        # silently substitute GUI directory navigation.
        common.wait(lambda:keyed("gm-map-canvas-image"),"seeded selected map canvas",45)
        # Independently witness the actual native Open reloaded the same
        # saved focus, exact private camera and raw original map. No Stage
        # or other semantic action until the mounted artwork admits the
        # expected integer-pixel size.
        def opened_map_scope():
            sent,acks=app_pairs(wire_path,strict=False)
            by_id={r["id"]:r["result"] for r in acks}
            work=[by_id[q["id"]] for q in sent if q["method"]=="workspace.status" and q["id"] in by_id and q["id"]>open_q["id"]]
            maps=[by_id[q["id"]] for q in sent if q["method"]=="map.get" and q["id"] in by_id and q["id"]>open_q["id"]
                  and q["params"].get("mapId")==fixture["map"]]
            if not work or not maps:return None
            workspace=work[-1]
            working=workspace["state"]["working"]
            def find(node):
                if node["kind"]=="pane":return node if node["id"]==working["focusedPane"] else None
                return find(node["first"]) or find(node["second"])
            pane=find(working["tree"]);assert pane,pane
            tab=next(t for t in pane["tabs"] if t["id"]==pane["activeTab"])
            assert workspace["campaignId"]==cid and tab["destination"]==dict(kind="record",recordKind="map",recordId=fixture["map"]),workspace
            assert tab["position"]["camera"]==dict(x=.5,y=.5,zoom=.8),tab
            assert maps[-1]["map"]==map_baseline,"native Open changed the seeded raw map"
            return dict(workspaceRevision=workspace["workspaceRevision"],layoutId=workspace["state"]["activeLayout"],paneId=pane["id"],
                        mapId=fixture["map"],tab=tab,mapRevision=maps[-1]["revision"])
        opened_scope=common.wait(opened_map_scope,"exact reloaded original map and private camera",45)
        initial_artwork_rect=common.wait(stable_rect,"mounted original integer-pixel artwork before Stage",45)
        assert initial_artwork_rect[2:]==(288,216),("original source-point integer camera not mounted",initial_artwork_rect)
        report["openedMapScope"]=opened_scope
        report["initialArtworkRect"]=initial_artwork_rect

        # Stage through the actual GM map control, then Play and Pause.
        selection=dict(kind="map",mapId=fixture["map"])
        prestage_status=latest_result("presentation.status")
        assert prestage_status["status"]=="stopped" and prestage_status.get("nextSelection")!=selection,prestage_status
        stage_q,stage_ack=dispatch_and_ack("stage-map","presentation.stage")
        assert stage_q["params"]==dict(campaignId=cid,expectedPresentationRevision=prestage_status["presentationRevision"],selection=selection),stage_q
        preplay_status=stage_ack["result"]
        assert preplay_status["status"]=="stopped" and preplay_status["nextSelection"]==selection
        assert preplay_status["presentationRevision"]==prestage_status["presentationRevision"]+1
        assert_public_map_frame(preplay_status["next"],False)
        play_before=wire_count("presentation.play");exact_click("play")
        play_q,play_ack=wait_ack(wire_path,"presentation.play",play_before+1)
        assert set(play_q["params"])=={"campaignId","expectedPresentationRevision"}
        assert play_q["params"]["campaignId"]==cid and play_q["params"]["expectedPresentationRevision"]==preplay_status["presentationRevision"]
        assert play_ack["result"]["status"]=="live" and play_ack["result"]["presentationRevision"]==preplay_status["presentationRevision"]+1,play_ack
        player_wid=common.wait(lambda:window("Player preview"),"actual independent Player window",45)
        player_ref=common.wait(lambda:next((tuple(ch) for ch in common.children(access,app_ref)
            if common.props(access,tuple(ch)).get("Name")=="Player preview"),None),"actual Player AT-SPI owner",45)
        run(env,xdotool,"windowmove",player_wid,"2000","30");run(env,xdotool,"windowactivate","--sync",wid)
        common.wait(lambda:next((r for r in rows() if r.get("id")=="shell-mode-presenter" and 20 in r["states"]),None),"automatic Presenter mode after Play")
        pause_before=wire_count("presentation.pause");exact_click("pause")
        pause_q,pause_ack=wait_ack(wire_path,"presentation.pause",pause_before+1)
        assert set(pause_q["params"])=={"campaignId","expectedPresentationRevision"}
        assert pause_q["params"]["campaignId"]==cid and pause_q["params"]["expectedPresentationRevision"]==play_ack["result"]["presentationRevision"]
        assert pause_ack["result"]["status"]=="paused" and pause_ack["result"]["presentationRevision"]==play_ack["result"]["presentationRevision"]+1,pause_ack
        pause_obs=common.wait(lambda:next((o for o in [json.loads(x) for x in observations_path.read_text().splitlines()]
            if o["trigger"]["id"]==pause_q["id"]),None),"paused Player authoritative readback")
        public_status(pause_obs["presentation"],False,False)
        save_frames(pause_obs["presentation"],"paused-player")
        common.wait(lambda:has_text(player_rows(),"public-marker-label-0","Scout"),"actual held Player rendered",45)
        exact_click("shell-mode-gm")
        common.wait(lambda:next((r for r in rows() if r.get("id")=="shell-mode-gm" and 20 in r["states"]),None),"GM mode restored after Pause")
        if not keyed("map-tools-tools"):
            exact_click("toggle-map-tools")
        common.wait(lambda:keyed("map-tools-tools"),"map display tool panel")
        rect=common.wait(stable_rect,"stable accepted integer-pixel artwork geometry",45)
        assert rect[2:]==(288,216),("original source-point integer camera not mounted",rect)
        player_before_tree,player_before_png=player_snapshot("held-player-before")
        assert_public_player(player_before_tree,False)

        # Every authoring ACK must match the exact expected raw map and an
        # independent same-revision whole campaign/map observation. A
        # harmless focus callback may change aggregate editor generation
        # and therefore the footer, but never excuses retained drafts,
        # wrong scope/geometry, absent overlay or readback disagreement.
        accepted_authoring=[]
        def observe_exact(q,ack,description):
            def found():
                if not observations_path.exists():return None
                matches=[o for o in load_wire(observations_path) if o["trigger"]["id"]==q["id"]]
                assert len(matches)<=1,(description,"duplicate independent observation",q["id"])
                if not matches:return None
                result=matches[0]
                assert result["trigger"]==q and result["triggerAck"]==ack,(description,"independent receipt identity changed")
                return result
            return common.wait(found,description+" exact independent host readback",45)
        def native_map_readback(q,expected_revision,expected_map):
            def found():
                sent,acks=app_pairs(wire_path,strict=False)
                by_id={r["id"]:r for r in acks}
                matches=[(request,by_id[request["id"]]) for request in sent
                    if request["method"]=="map.get" and request["id"]>q["id"]
                       and request["params"].get("mapId")==fixture["map"] and request["id"] in by_id]
                if not matches:return None
                request,reply=matches[-1]
                assert reply["result"]=={"revision":expected_revision,"map":expected_map},("native map refresh disagreed",request,reply)
                return request["id"]
            return common.wait(found,"exact same-revision native map readback",45)
        def map_scope_ui(tree,revision,require_idle,expected_map,require_fog=False):
            # Bind the accepted view to the exact reopened private workspace
            # layout/pane/tab/map rather than a coincidentally equal label.
            tab_id=opened_scope["tab"]["id"];pane_id=opened_scope["paneId"];layout_id=opened_scope["layoutId"]
            def exact_label(key,want):
                return (row:=locate(tree,key)) is not None and row_text(row)==want
            if not (exact_label("campaign-title","Map demonstration (synthetic)")
                    and exact_label("active-path",str(package))
                    and exact_label("dirty-indicator","UNSAVED CHANGES")
                    and exact_label("presenter-status","Paused • Live held")):return False
            mode=locate(tree,"shell-mode-gm");tab=locate(tree,f"t-tab-{tab_id}")
            if not (mode and 20 in mode["states"] and tab and 23 in tab["states"]
                    and row_text(tab)==expected_map["name"]
                    and exact_label(f"pane-{pane_id}-focus-state","Focused pane")):return False
            scope_prefix=f"gm-map-scope-{layout_id}-{tab_id}-{fixture['map']}-"
            scopes=[row for row in tree if row["id"].startswith(scope_prefix)]
            if len(scopes)!=1:return False
            if sum(row_text(row)==f"Campaign revision {revision}" for row in tree)!=1:return False
            if not all(locate(tree,key) for key in ("gm-map-canvas-image","gm-map-canvas-display-overlay","map-tools-panel","map-tools-tools")):return False
            if require_fog and not locate(tree,"gm-map-canvas-gm-fog"):return False
            if not exact_label("toggle-map-tools","Close display tools"):return False
            # A dirty accepted campaign is expected; a retained local draft,
            # editor conflict, reconciliation or pending modal is not.
            forbidden={"campaign-settings","command-palette","recovery-panel","draft-navigation-confirmation",
                       "retired-host-texts","retired-host-notice","discard-record-recovery","discard-retained-atlas",
                       "discard-detached-creature-input","discard-detached-notes","host-restart-controls",
                       "pending-save","pending-discard","pending-cancel"}
            if any(row["id"] in forbidden or row["id"].startswith(("retained-","discard-retained-","restore-","pending-","detached-"))
                   for row in tree):return False
            if require_idle:
                if any(locate(tree,key) for key in ("map-tools-confirm","map-tools-discard","map-tools-measure",
                      "map-tools-grid-size","map-tools-reference-distance","map-tools-ruler-result")):return False
                for key in ("map-tools-configure","map-tools-calibrate","map-tools-ruler","map-tools-reveal","map-tools-conceal","save-campaign"):
                    row=locate(tree,key)
                    if not row or ENABLED not in row["states"] or ACTION not in row["interfaces"]:return False
            calibration=expected_map.get("calibration")
            scale=(f"Accepted scale: {calibration['pixelsPerUnit']:.4f} artwork pixels per {calibration['units']}"
                   if calibration else "Artwork not calibrated; ruler uses image pixels.")
            if sum(row_text(row)==scale for row in tree)!=1:return False
            return True
        def accepted_map_edit(name,q,ack,previous_revision,previous_campaign,expected_map,require_fog=False):
            assert q["params"]["mapId"]==fixture["map"] and q["params"]["expectedRevision"]==previous_revision,q
            revision=previous_revision+1
            assert ack["result"]=={"revision":revision,"map":expected_map},(name,ack["result"]["revision"])
            observation=observe_exact(q,ack,name)
            assert observation["map"]=={"revision":revision,"map":expected_map},(name,"independent map differs")
            raw=observation["campaign"]
            assert raw["revision"]==revision and raw["dirty"] is True and raw["path"]==str(package),name
            expected_campaign=copy.deepcopy(previous_campaign)
            targets=[index for index,record in enumerate(expected_campaign["maps"]) if record["id"]==fixture["map"]]
            assert len(targets)==1,targets
            expected_campaign["maps"][targets[0]]=copy.deepcopy(expected_map)
            assert isinstance(expected_campaign["updatedAt"],str) and isinstance(raw["campaign"]["updatedAt"],str)
            assert raw["campaign"]["updatedAt"]>=expected_campaign["updatedAt"]
            expected_campaign["updatedAt"]=raw["campaign"]["updatedAt"]
            assert raw["campaign"]==expected_campaign,(name,"unrelated raw campaign change")
            native_get_id=native_map_readback(q,revision,expected_map)
            allowed_footers={"Record applied to working campaign; save before publishing changes.",
                             "Host result adopted with a local edit; review before continuing."}
            def accepted_ui():
                tree=rows();footer=locate(tree,"status")
                if not footer or row_text(footer) not in allowed_footers:return None
                if not map_scope_ui(tree,revision,True,expected_map,require_fog):return None
                if closed_wire() is None:return None
                if rect_for()!=rect:return None
                return tree
            tree=common.wait(accepted_ui,name+" exact accepted current scope/overlay, dirty campaign, no retained draft or modal",45)
            accepted_authoring.append(dict(name=name,requestId=q["id"],nativeReadbackId=native_get_id,
                                           acceptedRevision=revision,footer=row_text(locate(tree,"status")),dirty=True,
                                           exactIndependentReadback=True,exactCurrentMapScope=True,noRetainedDraftOrModal=True))
            (out/"accepted-map-edits.json").write_text(json.dumps(accepted_authoring,indent=2,ensure_ascii=False)+"\n")
            return observation,tree

        # Configure via one admitted action per control, then exact ACK.
        exact_click("map-tools-configure");exact_click("map-tools-grid-Square");exact_click("map-tools-show-grid")
        grid_size=float(map_baseline["grid"]["size"])
        known_grid_size=format(grid_size,"g")
        text_field("map-tools-grid-size","50","Grid size (image pixels)",known_grid_size);exact_click("map-tools-snap")
        q,ack=dispatch_and_ack("map-tools-confirm","map.configure")
        assert q["params"]["mapId"]==fixture["map"] and q["params"]["grid"]==dict(mode="square",visible=True,size=50.0,offsetX=0.0,offsetY=0.0,orientation="pointy") and q["params"]["snap"] is True,q
        expected_config=copy.deepcopy(map_baseline)
        expected_config["grid"]=copy.deepcopy(q["params"]["grid"])
        expected_config["snap"]=True
        config_obs,config_rows=accepted_map_edit("configure",q,ack,opened_scope["mapRevision"],baseline,expected_config)
        assert rect_for()==rect
        configure_tree=snapshot("configured",config_rows)
        assert any("grid" in row_text(r).lower() for r in configure_tree["elements"])
        assert any(r.get("id")=="gm-map-canvas-display-overlay" for r in configure_tree["elements"])
        assert_player_held("configured")

        # Calibration points are exact normalized artwork fractions. Wait for
        # each local count before the next single click; never retry input.
        exact_click("map-tools-calibrate")
        p1=click_point(rect,.25,.25);await_text("Choose two reference points on artwork: 1 / 2","calibration point one admitted")
        p2=click_point(rect,.625,.5);await_text("Choose two reference points on artwork: 2 / 2","calibration point two admitted")
        text_field("map-tools-reference-distance","13.25","Known reference distance","");exact_click("map-tools-units-metres")
        common.wait(lambda:enabled("map-tools-confirm"),"calibration Confirm enabled")
        before_cal=wire_count("map.calibrate");exact_click("map-tools-confirm")
        cal_q,cal_ack=wait_ack(wire_path,"map.calibrate",before_cal+1)
        assert cal_q["params"]["mapId"]==fixture["map"] and cal_q["params"]["knownDistance"]==13.25 and cal_q["params"]["units"]=="metres",cal_q
        # Physical X11 positions are exact integer offsets over the original
        # source fractions; extents are i32, so allow only the one subpixel
        # origin quantization in absolute coordinates. The source delta (and
        # hence physical calibration) must be the original exact 150×75.
        a,b=cal_q["params"]["pointA"],cal_q["params"]["pointB"]
        for got_point,want in ((a,(.25,.25)),(b,(.625,.5))):
            assert abs(got_point["x"]-want[0])<1/288+1e-8 and abs(got_point["y"]-want[1])<1/216+1e-8,(got_point,want)
        assert abs((b["x"]-a["x"])*400-150)<1e-6 and abs((b["y"]-a["y"])*300-75)<1e-6,cal_q
        calibration=cal_ack["result"]["map"]["calibration"]
        expected_ppu=math.hypot(150,75)/13.25
        assert set(calibration)=={"pixelsPerUnit","units"} and abs(calibration["pixelsPerUnit"]-expected_ppu)<.005 and calibration["units"]=="metres",calibration
        expected_calibration=copy.deepcopy(expected_config)
        expected_calibration["calibration"]=copy.deepcopy(calibration)
        cal_obs,cal_rows=accepted_map_edit("calibrate",cal_q,cal_ack,config_obs["map"]["revision"],
                                         config_obs["campaign"]["campaign"],expected_calibration)
        assert rect_for()==rect
        calibration_tree=snapshot("calibrated",cal_rows)
        assert_player_held("calibrated")

        # Read-only ruler uses the same exact two source points. Prove count,
        # control admission, unchanged geometry, one request ID and its ACK.
        exact_click("map-tools-ruler")
        r1=click_point(rect,.25,.25);await_text("Choose ordered artwork points: 1 / 256","ruler point one admitted")
        r2=click_point(rect,.625,.5);await_text("Choose ordered artwork points: 2 / 256","ruler point two admitted")
        measure_before=wire_count("map.measure")
        measure_row=common.wait(lambda:enabled("map-tools-measure"),"Measure enabled after two ruler points")
        assert rect_for()==rect
        exact_click("map-tools-measure");measure_q,measure_ack=wait_ack(wire_path,"map.measure",measure_before+1)
        assert measure_q["params"]["mapId"]==fixture["map"] and measure_q["params"]["metric"]=="straight" and measure_q["params"]["snap"] is False,measure_q
        got=measure_q["params"]["points"];assert len(got)==2 and got==[a,b],(got,a,b)
        measure_result=measure_ack["result"]
        assert measure_result["revision"]==cal_obs["map"]["revision"] and measure_result["mapId"]==fixture["map"]
        assert measure_result["metric"]=="straight" and measure_result["units"]=="metres"
        assert measure_result["snapRequested"] is False and measure_result["snapped"] is False and measure_result["points"]==[a,b]
        assert abs(measure_result["total"]-13.25)<.005 and abs(measure_result["imageTotal"]-math.hypot(150,75))<.005
        measure_obs=observe_exact(measure_q,measure_ack,"read-only ruler")
        assert measure_obs["map"]==cal_obs["map"],"map.measure changed map data"
        assert measure_obs["campaign"]==cal_obs["campaign"],"map.measure changed raw campaign or dirty state"
        def ruler_ui():
            tree=rows();result=locate(tree,"map-tools-ruler-result");status=locate(tree,"status")
            if not result or row_text(result)!="Ruler result: straight · 13.250 metres · snapped: false":return None
            if not status or row_text(status) not in {"Read-only artwork ruler measured by the host; no campaign or Presenter change.",
                                                       "Host result adopted with a local edit; review before continuing."}:return None
            if not map_scope_ui(tree,measure_result["revision"],False,expected_calibration):return None
            return tree if closed_wire() is not None and rect_for()==rect else None
        ruler_rows=common.wait(ruler_ui,"exact accepted read-only ruler result and unchanged current map scope",45)
        assert rect_for()==rect;snapshot("ruler-measured",ruler_rows)
        assert_player_held("measured")

        # First fog gesture is intentionally canceled; no map.fog.paint is
        # allowed until the later explicit Confirm.
        exact_click("map-toggle-gm-fog");exact_click("map-tools-reveal")
        fog_start,fog_end=fog_stroke(rect)
        await_text("fog rectangles staged locally","first fog stroke staged")
        assert wire_count("map.fog.paint")==0
        fog_cancel_tree=snapshot("fog-before-cancel")
        assert rect_for()==rect and any(r.get("id")=="gm-map-canvas-gm-fog" for r in fog_cancel_tree["elements"])
        assert_player_held("fog-draft")
        assert wire_count("campaign.save")==0,"unconfirmed local fog draft caused an early save"
        # Local tool review leaves Save enabled when the worker is settled;
        # actual press must reach the explicit Save refusal guard, not merely
        # click an inert control while the worker is busy.
        before_save_refusal=closed_snapshot()
        exact_click("save-campaign",physical=True)
        common.wait(lambda:has_text(rows(),"status","Confirm or cancel the display-tool draft explicitly before Save."),"actual Save refusal for unconfirmed fog",45)
        assert wire_count("campaign.save")==0 and closed_snapshot()==before_save_refusal,"refused Save reached authoritative worker"
        assert_player_held("fog-save-refused")
        exact_click("map-tools-discard")
        await_text("Display-tool draft discarded","fog Cancel acknowledged locally")
        cancel_tree=snapshot("fog-cancelled")
        assert wire_count("map.fog.paint")==0 and "Display-tool draft discarded" in " ".join(row_text(r) for r in cancel_tree["elements"])
        assert rect_for()==rect
        assert_player_held("fog-cancelled")
        # Recreate the same exact single reveal brush and Confirm once.
        exact_click("map-tools-reveal")
        assert fog_stroke(rect)==(fog_start,fog_end)
        await_text("fog rectangles staged locally","confirmed fog stroke staged")
        before_fog=wire_count("map.fog.paint");exact_click("map-tools-confirm")
        fog_q,fog_ack=wait_ack(wire_path,"map.fog.paint",before_fog+1)
        fog_params=fog_q["params"];assert fog_params["mapId"]==fixture["map"] and fog_params["mode"]=="reveal",fog_q
        assert 2<=len(fog_params["rects"])<=16,fog_params
        for rect_part in fog_params["rects"]:
            assert 0<=rect_part["min"]["x"]<rect_part["max"]["x"]<=1
            assert 0<=rect_part["min"]["y"]<rect_part["max"]["y"]<=1
        for sample,point in ((fog_params["rects"][0],(260/360,95/270)),
                             (fog_params["rects"][-1],(280/360,95/270))):
            assert abs(sample["min"]["x"]-(point[0]-.035))<1/288+1e-8 and abs(sample["max"]["x"]-(point[0]+.035))<1/288+1e-8,sample
            assert abs(sample["min"]["y"]-(point[1]-.035))<1/216+1e-8 and abs(sample["max"]["y"]-(point[1]+.035))<1/216+1e-8,sample
        # Exact source-defined 256² row-major mask: reveals only fully
        # contained tiles, preserving every preexisting revealed tile.
        expected_fog=copy.deepcopy(expected_calibration)
        mask=bytearray(base64.b64decode(expected_fog["visibility"]["fog"]["revealed"],validate=True))
        assert len(mask)==256*256//8
        previous_mask=bytes(mask)
        for part in fog_params["rects"]:
            for y in range(math.ceil(part["min"]["y"]*256),math.floor(part["max"]["y"]*256)):
                for x in range(math.ceil(part["min"]["x"]*256),math.floor(part["max"]["x"]*256)):
                    bit=y*256+x;mask[bit//8]|=1<<(bit%8)
        assert bytes(mask)!=previous_mask,"confirmed reveal did not change expected terrain"
        expected_fog["visibility"]["fog"]["revealed"]=base64.b64encode(mask).decode("ascii")
        fog_obs,fog_rows=accepted_map_edit("fog",fog_q,fog_ack,cal_obs["map"]["revision"],
                                         cal_obs["campaign"]["campaign"],expected_fog,True)
        fog_tree=snapshot("fog-confirmed",fog_rows)
        assert rect_for()==rect
        assert_player_held("fog-confirmed")

        # Dedicated Presenter shell supplies actual paused Next before and
        # after Save; Resume is one enabled live action with an exact ACK.
        exact_click("shell-mode-presenter")
        presenter_rows=common.wait(lambda:rows() if locate(rows(),"preview-mode") else None,"Presenter preview mounted")
        def public_preview_text(tree):
            # GM source selectors may intentionally show private map titles.
            # Inspect only the actual public preview surface, not GM chrome.
            return " ".join(row_text(r) for r in tree if r["id"].startswith("gm-preview-"))
        presenter_text=public_preview_text(presenter_rows)
        assert has_text(presenter_rows,"preview-mode","NEXT") and has_text(presenter_rows,"gm-preview-marker-label-0","Scout")
        assert not locate(presenter_rows,"gm-preview-marker-label-1") and "PRIVATE_" not in presenter_text,presenter_text
        paused_live_hash=frame_digest(pause_obs["presentation"]["live"])
        for record in [json.loads(x) for x in observations_path.read_text().splitlines()]:
            if record["trigger"]["method"] in {"map.configure","map.calibrate","map.measure","map.fog.paint","campaign.save"}:
                assert frame_digest(record["presentation"]["live"])==paused_live_hash,record["trigger"]
        assert wire_count("presentation.stage")==1 and wire_count("presentation.resume")==0
        exact_click("save-campaign");save2_q,save2_ack=wait_ack(wire_path,"campaign.save",1)
        save2_obs=common.wait(lambda:next((o for o in [json.loads(x) for x in observations_path.read_text().splitlines()]
            if o["trigger"]["id"]==save2_q["id"]),None),"final map save authoritative readback")
        saved_status=save2_obs["presentation"]
        public_status(saved_status,False,True)
        assert frame_digest(saved_status["live"])==paused_live_hash
        assert_player_held("after-save")
        presenter_rows=rows();presenter_text=public_preview_text(presenter_rows)
        assert has_text(presenter_rows,"preview-mode","NEXT") and has_text(presenter_rows,"gm-preview-marker-label-0","Scout")
        assert has_text(presenter_rows,"gm-preview-marker-label-1","FOG_HIDDEN_CANARY") and "PRIVATE_" not in presenter_text
        resume_before=wire_count("presentation.resume");exact_click("resume")
        resume_q,resume_ack=wait_ack(wire_path,"presentation.resume",resume_before+1)
        assert resume_q["params"]["campaignId"]==cid,resume_q
        assert resume_q["params"].get("expectedPresentationRevision")==saved_status["presentationRevision"],(resume_q,saved_status)
        assert resume_ack["result"]["status"]=="live" and resume_ack["result"]["presentationRevision"]==saved_status["presentationRevision"]+1,resume_ack
        resumed_obs=common.wait(lambda:next((o for o in [json.loads(x) for x in observations_path.read_text().splitlines()]
            if o["trigger"]["id"]==resume_q["id"]),None),"Resume authoritative readback")
        public_status(resumed_obs["presentation"],True,True)
        common.wait(lambda:tree if (tree:=player_rows()) and has_text(tree,"public-marker-label-1","FOG_HIDDEN_CANARY") else None,
            "resumed marker published to independent Player",45)
        time.sleep(.2)
        resumed_player_tree,resumed_player_png=player_snapshot("resumed-player")
        assert_public_player(resumed_player_tree,True)
        with Image.open(player_before_png) as a, Image.open(resumed_player_png) as b:
            assert a.size==b.size and ImageChops.difference(a.convert("RGB"),b.convert("RGB")).getbbox() is not None
        save_frames(saved_status,"held-player-after-save")
        save_frames(resumed_obs["presentation"],"resumed-player")
        assert frame_digest(resumed_obs["presentation"]["live"])!=paused_live_hash
        assert frame_digest(resumed_obs["presentation"]["live"])==frame_digest(resumed_obs["presentation"]["next"])
        presenter_rows=rows();presenter_text=public_preview_text(presenter_rows)
        assert has_text(presenter_rows,"preview-mode","LIVE") and has_text(presenter_rows,"gm-preview-marker-label-1","FOG_HIDDEN_CANARY")
        assert "PRIVATE_" not in presenter_text,presenter_text
        screenshot=snapshot("presenter-resumed")

        # Explicitly Stop after resumed output, then normal close. Audit the
        # now complete wire, including the final lifecycle requests.
        stop_q,stop_ack=dispatch_and_ack("stop","presentation.stop")
        assert stop_q["params"]==dict(campaignId=cid,expectedPresentationRevision=resume_ack["result"]["presentationRevision"])
        assert stop_ack["result"]["status"]=="stopped" and stop_ack["result"]["presentationRevision"]==resume_ack["result"]["presentationRevision"]+1
        common.wait(lambda:not window("Player preview"),"independent Player cleared by Stop")
        run(env,xdotool,"windowactivate","--sync",wid);run(env,xdotool,"key","alt+F4")
        assert app_process.wait(timeout=35)==0
        # Final complete correlated GUI request/ACK wire.
        sent,acks=app_pairs(wire_path)
        methods=[q["method"] for q in sent]
        expected_counts={"presentation.play":1,"presentation.pause":1,"map.configure":1,"map.calibrate":1,"map.measure":1,"map.fog.paint":1,
            "campaign.save":1,"presentation.resume":1,"presentation.stage":1,"presentation.stop":1,"asset.import":0}
        for method,want in expected_counts.items():assert methods.count(method)==want,(method,methods.count(method),want)
        mutation_catalog=set(common.rpc(host,env,[("system.describe",{})])[0]["mutations"])
        app_mutations=[m for m in methods if m in mutation_catalog]
        allowed={"campaign.open","campaign.close","workspace.apply","presentation.stage","presentation.play","presentation.pause","map.configure","map.calibrate","map.fog.paint","campaign.save","presentation.resume","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
        assert set(app_mutations)<=allowed,app_mutations
        assert all(q.get("id") is not None and len([r for r in acks if r.get("id")==q["id"]])==1 for q in sent)
        assert len({q["id"] for q in sent})==len(sent),"duplicate GUI JSON-RPC request id"

        # Automatic crash recovery is not Save or a Presenter mutation.
        # Validate each actual passive checkpoint against the independent
        # authoring observation at its exact dirty revision, not only its name.
        accepted_by_revision={o["campaign"]["revision"]:o["campaign"]["campaign"]
                              for o in (config_obs,cal_obs,fog_obs)}
        def saved_authoring_images(value):
            if isinstance(value,dict):
                if value.get("type")=="img":
                    # The synthetic fixture's typed artwork is a hydrated WebP.
                    # Mirror the host's saved-authoring content-addressed form.
                    url=value["url"]
                    assert url.startswith("data:image/webp;base64,"),url[:80]
                    data=base64.b64decode(url.split(",",1)[1],validate=True)
                    value["url"]="assets/"+hashlib.sha256(data).hexdigest()+".webp"
                for child in value.values():saved_authoring_images(child)
            elif isinstance(value,list):
                for child in value:saved_authoring_images(child)
        authoring=copy.deepcopy(baseline);saved_authoring_images(authoring)
        source=dict(packagePath=str(package.resolve()),
                    savedAuthoringSha256=hashlib.sha256(canonical(authoring).encode()).hexdigest())
        recovery_root=private/"state"/"ttrpg-gm-campaign-manager-recovery-v1"
        by_id={a["id"]:a["result"] for a in acks}
        revision=opened_scope["mapRevision"];dirty=False;workspace=None
        checkpoints=[];captured_revisions=set();captured_paths=set()
        for request in sent:
            method=request["method"];result=by_id[request["id"]]
            if method in ("workspace.status","workspace.apply"):
                if result.get("campaignId")==cid:
                    workspace=copy.deepcopy(result["state"])
                    workspace.pop("presenterSidebar",None)
            elif method in ("map.configure","map.calibrate","map.fog.paint"):
                assert request["params"]["expectedRevision"]==revision
                revision=result["revision"];dirty=True
                assert revision in accepted_by_revision
            elif method=="campaign.save":
                assert dirty and request["params"]["expectedRevision"]==revision
                assert result["revision"]==revision+1 and not result["dirty"]
                revision=result["revision"];dirty=False
            elif method=="recovery.autoCheckpoint":
                assert dirty and revision in accepted_by_revision and revision not in captured_revisions
                assert request["params"]==dict(draftFields=[],expectedRevision=revision),request
                assert set(result)=={"bytes","campaignId","campaignName","campaignNameTruncated",
                    "capturedAt","capturedRevision","integritySha256","path","source"}
                assert result["campaignId"]==cid and result["capturedRevision"]==revision
                assert result["campaignName"]==baseline["name"] and result["campaignNameTruncated"] is False
                assert isinstance(result["capturedAt"],str) and result["capturedAt"]
                assert result["source"]==source,result["source"]
                path=Path(result["path"])
                assert path.is_absolute() and path.parent==recovery_root and path not in captured_paths
                suffix=".campaign-recovery.json"
                assert path.name.startswith("auto-") and path.name.endswith(suffix)
                identifier=path.name[5:-len(suffix)]
                assert str(uuid.UUID(identifier))==identifier
                assert not recovery_root.is_symlink() and not path.is_symlink()
                assert recovery_root.resolve()==recovery_root and path.resolve()==path
                assert recovery_root.is_dir() and recovery_root.stat().st_mode & 0o777==0o700
                assert path.is_file() and path.stat().st_mode & 0o777==0o600
                assert type(result["bytes"]) is int and 0<result["bytes"]<=112*1024*1024
                assert path.stat().st_size==result["bytes"]
                envelope=json.loads(path.read_text())
                assert set(envelope)=={"data","integritySha256"}
                data=envelope["data"]
                assert set(data)=={"campaign","capturedAt","capturedRevision","format","source","version","workspace"}
                assert data["format"]=="ttrpg-campaign-recovery" and data["version"]==1
                assert data["capturedAt"]==result["capturedAt"] and data["capturedRevision"]==revision
                assert data["source"]==source and data["campaign"]==accepted_by_revision[revision]
                assert workspace is not None and data["workspace"]==workspace
                assert envelope["integritySha256"]==result["integritySha256"]==hashlib.sha256(canonical(data).encode()).hexdigest()
                captured_revisions.add(revision);captured_paths.add(path)
                checkpoints.append(dict(requestId=request["id"],revision=revision,summary=result,
                                        fileSha256=digest(path)))
        assert len(checkpoints)<=len(accepted_by_revision)
        checkpoint_audit=out/"private-checkpoint-audit.json"
        checkpoint_audit.write_text(json.dumps(checkpoints,indent=2,ensure_ascii=False)+"\n")
        report["privateCheckpointAudit"]={"count":len(checkpoints),"sha256":digest(checkpoint_audit)}

        # Independently read the persisted synthetic package after Stop/close.
        # Map raw and saved public visibility persist.
        final_requests=[("campaign.open",dict(path=str(package),expectedRevision=0)),("campaign.inspect",{}),
            ("map.get",dict(mapId=fixture["map"])),("presentation.status",{}),("presentation.live",{})]
        final_receipts=direct_rpc(host,env,final_requests)
        (out/"final-readback-wire.json").write_text(json.dumps(final_receipts,indent=2,ensure_ascii=False)+"\n")
        final=[r["response"]["result"] for r in final_receipts]
        opened,campaign_final,map_final,status_final,live_final=final
        assert opened["path"]==str(package) and campaign_final["campaign"]["id"]==cid and not campaign_final["dirty"]
        record=map_final["map"]
        assert record==save2_obs["map"]["map"],"saved map changed after UI close"
        assert record["grid"]==dict(mode="square",visible=True,size=50.0,offsetX=0.0,offsetY=0.0,orientation="pointy") and record["snap"] is True
        assert record["calibration"]["units"]=="metres" and abs(record["calibration"]["pixelsPerUnit"]-expected_ppu)<.005
        mask=base64.b64decode(record["visibility"]["fog"]["revealed"])
        def revealed(x,y):
            bit=y*256+x;return bool(mask[bit//8]&(1<<(bit%8)))
        assert revealed(64,64) and revealed(192,89) and not revealed(240,200)
        assert record["name"]=="PRIVATE_MAP_TITLE_CANARY" and len(record["pins"])==1 and len(record["tokens"])==2
        expected_campaign=copy.deepcopy(baseline)
        saved_map=next(m for m in expected_campaign["maps"] if m["id"]==fixture["map"])
        saved_map["grid"]=record["grid"];saved_map["snap"]=record["snap"]
        saved_map["calibration"]=record["calibration"]
        saved_map["visibility"]["fog"]=record["visibility"]["fog"]
        # Every accepted authoring change advances updatedAt. Preserve all
        # other top-level and nested campaign fields exactly; normalize only
        # that monotonic timestamp, with no blanket raw-field omission.
        assert isinstance(expected_campaign["updatedAt"],str) and isinstance(campaign_final["campaign"]["updatedAt"],str)
        assert campaign_final["campaign"]["updatedAt"]>=expected_campaign["updatedAt"]
        expected_campaign["updatedAt"]=campaign_final["campaign"]["updatedAt"]
        assert expected_campaign==campaign_final["campaign"],"GUI changed unrelated synthetic campaign data"
        assert status_final["status"]=="stopped" and live_final is None
        assert_public_map_frame(status_final["live"],True)
        assert_public_map_frame(status_final["next"],True)
        frames=saved_status
        assert frame_pixel(frames["live"],300,105)!=frame_pixel(frames["next"],300,105)
        assert frame_pixel(frames["live"],380,250)==frame_pixel(frames["next"],380,250)
        report.update(passed=True,seedReceiptsSha256=digest(out/"seed-receipts.json"),artworkRect=rect,
            pointEvents={"calibration":[p1,p2],"ruler":[r1,r2],"fog":[fog_start,fog_end]},
            methods=methods,actionCounts={m:methods.count(m) for m in expected_counts},
            seededPresenterMethods=seed_methods,
            aggregatePresenterMethods={m:seed_methods.count(m)+methods.count(m) for m in ("presentation.stage","presentation.play","presentation.pause","presentation.resume")},
            heldFrameSha256=paused_live_hash,
            readback=record,heldStatus=saved_status,resumedStatus=resumed_obs["presentation"],
            workspaceWasSeeded=True,guiDirectoryNavigationCount=0,acceptedMapEdits=accepted_authoring)
        (out/"final-readback.json").write_text(json.dumps(dict(campaign=campaign_final,map=map_final,presentation=status_final,live=live_final),indent=2,ensure_ascii=False)+"\n")
        retry_path=out/"tree-read-retries.json"
        retry_path.write_text(json.dumps(tree_read_events,indent=2,ensure_ascii=False)+"\n")
        report["treeReadRetries"]={"count":len(tree_read_events),"sha256":digest(retry_path)}
        report["candidateAfter"]={"native":digest(native),"host":digest(host)}
        assert report["candidateAfter"]==report["candidate"],report["candidateAfter"]
        (out/"report.json").write_text(json.dumps(report,indent=2,ensure_ascii=False)+"\n")
    except Exception as error:
        report.update(passed=False,error=repr(error))
        try:
            if access is not None and app_process is not None and app_process.poll() is None:
                tree=rows();(out/"failed-tree.json").write_text(json.dumps(tree,indent=2,ensure_ascii=False)+"\n")
                run(env,"import","-window",wid,str(out/"failed-window.png"),required=False)
        except Exception: pass
        if "tree_read_events" in locals():
            retry_path=out/"tree-read-retries.json"
            retry_path.write_text(json.dumps(tree_read_events,indent=2,ensure_ascii=False)+"\n")
            report["treeReadRetries"]={"count":len(tree_read_events),"sha256":digest(retry_path)}
        (out/"report.json").write_text(json.dumps(report,indent=2,ensure_ascii=False)+"\n");raise
    finally:
        for p in reversed(processes):
            if p.poll() is None:p.terminate()
        for p in reversed(processes):
            try:p.wait(timeout=8)
            except subprocess.TimeoutExpired:p.kill();p.wait()
        for stream in logs:stream.close()
    print(f"PASS dynamic X11 map display tools and held/resumed Presenter: {out}")

if __name__=="__main__":main()
