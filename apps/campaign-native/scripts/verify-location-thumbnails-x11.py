#!/usr/bin/python3
"""Actual focused private Location map thumbnails, bounded page/scope and held pixels."""
import base64
import hashlib
import io
import json
import os
from pathlib import Path
import random
import select
import subprocess
import sys
import tempfile
import time
from importlib.util import spec_from_file_location, module_from_spec

# Synthetic envelope recorder only: forward each native request exactly once.
# No reply replacement, additional authoring, or inferred receipt.
if os.environ.get("CAMPAIGN_THUMBNAIL_TEST_PROXY") == "1":
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"], "serve"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True) as child, open(
                          os.environ["CAMPAIGN_THUMBNAIL_WIRE"], "w", buffering=1) as log:
        try:
            for line in sys.stdin:
                request = json.loads(line)
                log.write(json.dumps(dict(phase="sent", method=request["method"], params=request["params"]))+"\n")
                child.stdin.write(line)
                child.stdin.flush()
                response = child.stdout.readline()
                if not response:
                    break
                reply = json.loads(response)
                log.write(json.dumps(dict(phase="ack", method=request["method"], ok="result" in reply,
                                          result=reply.get("result"), bytes=len(response.encode())))+"\n")
                sys.stdout.write(response)
                sys.stdout.flush()
        finally:
            child.stdin.close()
    sys.exit()

from gi.repository import GLib
from PIL import Image, ImageDraw
from presenter_mode_proof import return_gm_after_play

spec = spec_from_file_location("sibling_proof", Path(__file__).with_name("verify-optimized-candidate-x11.py"))
common = module_from_spec(spec)
spec.loader.exec_module(common)
A, COMPONENT, ACTION = common.A, common.COMPONENT, common.ACTION
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY

COLORS = [(220,35,45), (30,205,80), (30,120,220), (210,120,30), (180,35,220),
          (30,210,220), (220,190,35), (95,160,45), (220,80,150), (70,80,90), (20,150,180)]


def seed(host, env, package):
    with subprocess.Popen([host,"serve"], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as child:
        rev = serial = 0
        def request(method, **params):
            nonlocal rev, serial
            serial += 1
            child.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n")
            child.stdin.flush()
            assert select.select([child.stdout],[],[],30)[0], method
            reply = json.loads(child.stdout.readline())
            assert reply["id"] == serial and "result" in reply, (method,reply.get("error"))
            body = reply["result"]
            if isinstance(body,dict): rev=body.get("revision",rev)
            return body
        def edit(method, **params):return request(method, expectedRevision=rev, **params)
        cid = edit("campaign.new",name="Synthetic private atlas thumbnails")["campaign"]["id"]
        npc = edit("npc.create",name="Synthetic held guide")["npc"]
        npc["presentation"]["playerDescription"] = "A public greeting."
        edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],
             notes=[{"type":"p","children":[{"text":"PRIVATE atlas canary"}]}])
        owner = edit("location.create",name="Twin location")["location"]
        other = edit("location.create",name="Twin location")["location"]
        maps=[]
        for i,color in enumerate(COLORS):
            # Neutral synthetic raster, no real map or geographic coordinates.
            pixels=random.Random(9000+i).randbytes(400*300*3)
            art=Image.frombytes("RGB",(400,300),pixels)
            ImageDraw.Draw(art).rectangle((120,90,280,210),fill=color)
            output=io.BytesIO();art.save(output,format="PNG")
            asset=output.getvalue()
            data="data:image/png;base64,"+base64.b64encode(asset).decode()
            if i==0:
                pins=[dict(id="first",x=.25,y=.25,locationId=owner["id"],label="Twin gate",destinationMapId=None),
                      dict(id="second",x=.75,y=.75,locationId=owner["id"],label="Twin gate",destinationMapId=None)]
            elif i==10:
                pins=[dict(id="other-pin",x=.4,y=.6,locationId=other["id"],label="Twin gate",destinationMapId=None)]
            else:
                pins=[]
            row=edit("map.create",name="Twin artwork",kind="City",width=400,height=300,
                     image=dict(type="img",url=data),locationIds=[other["id"] if i==10 else owner["id"]],
                     pins=pins)["map"]
            maps.append(dict(id=row["id"],sha=hashlib.sha256(asset).hexdigest(),bytes=len(asset),color=color))
        edit("record.archive",target=dict(kind="map",id=maps[9]["id"]))
        edit("campaign.save",path=str(package),responseView="overview")
        ws=request("workspace.status")
        tabs={}
        for label,kind,record in [("npc","npc",npc),("owner","location",owner),("other","location",other)]:
            ws=request("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],
                       action=dict(kind="open",destination=dict(kind="record",recordKind=kind,recordId=record["id"])))
            tabs[label]=ws["state"]["working"]["tree"]["activeTab"]
        for action in [dict(kind="focus",tabId=tabs["npc"]),dict(kind="saveLayout")]:
            ws=request("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action)
        baseline=request("campaign.inspect")["campaign"]
        child.stdin.close()
        assert child.wait(timeout=30)==0
    return cid,npc,owner,other,maps,tabs,baseline


def main():
    assert __debug__
    app=Path(__file__).resolve().parent.parent
    host=Path(os.environ.get("CAMPAIGN_HOST",app.parent.parent/"target/debug/campaign")).resolve(strict=True)
    native=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",app/"target/debug/campaign-native")).resolve(strict=True)
    out=Path(sys.argv[1]).resolve()
    assert not any(p.suffix.lower()==".campaign" or (p/"campaign.sqlite").exists() for p in (out,*out.parents))
    # The regression runner may allocate the case directory before launch.
    out.mkdir(parents=True,exist_ok=True)
    assert not any(out.iterdir()), "Use a new evidence directory."
    package=out/"synthetic.campaign"; wire_path=out/"wire.jsonl"
    hashes={str(p):common.digest(p) for p in (host,native)}
    env={k:v for k,v in os.environ.items() if not k.startswith("CAMPAIGN_")}
    for key in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","AT_SPI_BUS_ADDRESS","DBUS_SESSION_BUS_ADDRESS"):
        env.pop(key,None)
    xvfb=os.environ.get("CAMPAIGN_XVFB","Xvfb")
    xdotool=os.environ.get("CAMPAIGN_XDOTOOL","xdotool")
    wm=os.environ.get("CAMPAIGN_X11_WM","xfwm4")
    processes=[];logs=[]
    def log(name):
        file=(out/name).open("w");logs.append(file);return file
    def launch(argv, child_env=None, **kwargs):
        p=subprocess.Popen(argv,env=child_env or env,**kwargs);processes.append(p);return p
    def run(*argv,required=True):
        return subprocess.run([str(x) for x in argv],env=env,text=True,capture_output=True,check=required,timeout=20).stdout.strip()
    def xdo(*argv,required=True):return run(xdotool,*argv,required=required)
    def firstline(p):
        assert select.select([p.stdout],[],[],15)[0]
        line=p.stdout.readline().strip();assert line;return line
    def window(title):
        return next(iter(xdo("search","--onlyvisible","--name",f"^{title}$",required=False).splitlines()),None)
    def capture(wid,name):
        path=out/(name+".png");run("import","-window",wid,path);return path
    def wire():
        if not wire_path.exists():return []
        return [json.loads(line) for line in wire_path.read_text().splitlines() if line.endswith("}")]
    def receipts(method):
        return [row for row in wire() if row["phase"]=="ack" and row["method"]==method and row["ok"]]
    def active():
        for row in reversed(wire()):
            if row["phase"]=="ack" and row["ok"] and row["method"] in ("workspace.status","workspace.apply"):
                tree=row["result"]["state"]["working"]["tree"]
                assert tree["kind"]=="pane"
                return next(t for t in tree["tabs"] if t["id"]==tree["activeTab"])
    with tempfile.TemporaryDirectory(prefix="native-thumb-proof-") as private:
        private=Path(private)
        for name in ("runtime","cache","config","data","state","home","caller"):
            (private/name).mkdir(mode=0o700)
        env.update(XDG_RUNTIME_DIR=str(private/"runtime"),XDG_CACHE_HOME=str(private/"cache"),XDG_CONFIG_HOME=str(private/"config"),
                   XDG_DATA_HOME=str(private/"data"),XDG_STATE_HOME=str(private/"state"),HOME=str(private/"home"),
                   GSETTINGS_BACKEND="memory",NO_AT_BRIDGE="0")
        try:
            cid,npc,owner,other,maps,tabs,baseline=seed(host,env,package)
            display=launch([xvfb,"-displayfd","1","-screen","0","3400x2600x24","-nolisten","tcp","-ac"],stdout=subprocess.PIPE,stderr=log("xvfb.log"),text=True)
            env["DISPLAY"]=":"+firstline(display)
            bus=launch(["dbus-daemon","--session","--nofork","--print-address=1"],stdout=subprocess.PIPE,stderr=log("dbus.log"),text=True)
            env["DBUS_SESSION_BUS_ADDRESS"]=firstline(bus)
            session=common.connect(env["DBUS_SESSION_BUS_ADDRESS"])
            bus_ref=("org.a11y.Bus","/org/a11y/bus")
            common.call(session,bus_ref,PROPERTIES,"Set",GLib.Variant("(ssv)",("org.a11y.Status","IsEnabled",GLib.Variant("b",True))))
            access=common.connect(common.call(session,bus_ref,"org.a11y.Bus","GetAddress")[0]);common.children(access,REGISTRY)
            launch([wm,"--compositor=off","--replace"],stdout=log("wm.log"),stderr=subprocess.STDOUT)
            common.wait(lambda:"# 0x" in run("xprop","-root","_NET_SUPPORTING_WM_CHECK",required=False),"private window manager")
            native_env=dict(env,CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_THUMBNAIL_TEST_PROXY="1",
                            CAMPAIGN_REAL_HOST=str(host),CAMPAIGN_THUMBNAIL_WIRE=str(wire_path))
            app_process=launch([str(native),str(package)],child_env=native_env,cwd=private/"caller",stdout=log("native.log"),stderr=subprocess.STDOUT)
            wid=common.wait(lambda:window("Campaign Manager"),"GM window")
            xdo("windowsize",wid,2000,2300);xdo("windowmove",wid,10,10);xdo("windowactivate","--sync",wid)
            def registered():
                for ref in common.children(access,REGISTRY):
                    pid=common.call(access,(DBUS,"/org/freedesktop/DBus"),DBUS,"GetConnectionUnixProcessID",GLib.Variant("(s)",(ref[0],)))[0]
                    if pid==app_process.pid:return ref
            app_ref=common.wait(registered,"actual native app")
            gm=common.wait(lambda:next((r for r in common.children(access,app_ref) if common.props(access,r).get("Name")=="Campaign Manager"),None),"GM accessibility tree")
            def keyed(key):
                found=[r for r in common.tree(access,gm) if r["id"]==key]
                assert len(found)<=1
                return tuple(found[0]["ref"]) if found else None
            def settled_mount(required, absent, description):
                # A workspace acknowledgement can precede the native AT-SPI
                # remount. Read a complete current tree, requiring both the
                # new visible context and absence of old thumbnail keys.
                # Only read-only observation is retried, never an action.
                def observed():
                    rows=common.tree(access,gm)
                    ids={r["id"] for r in rows}
                    return all(key in ids for key in required) and all(key not in ids for key in absent)
                common.wait(observed,description)
            def enabled(key):
                return (ref:=keyed(key)) and common.ENABLED in common.states(access,ref)
            def click(key):
                def ready():
                    ref=keyed(key)
                    if not ref or common.ENABLED not in common.states(access,ref):return None
                    actions=[common.call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                             for i in range(common.props(access,ref,ACTION)["NActions"])]
                    return (ref,actions.index("click")) if "click" in actions else None
                ref,index=common.wait(ready,key+" enabled click")
                assert common.call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(index,)))[0],key
            def focus_other_location_once(target_tab,target_id):
                # Start only from a fully settled host stream and the exact
                # currently acknowledged owner record. This action is never
                # replayed; we keep the raw dispatch and exact wire receipt.
                def wire_settled():
                    rows=wire()
                    return len(rows)%2==0 and all(
                        a.get("phase")=="sent" and b.get("phase")=="ack"
                        and a.get("method")==b.get("method") and b.get("ok")
                        for a,b in zip(rows[::2],rows[1::2]))
                common.wait(wire_settled,"all current host requests acknowledged")
                assert active() and active()["destination"].get("recordId")==owner["id"]
                before_wire=wire()
                last_ws=next(b["result"] for a,b in reversed(list(zip(before_wire[::2],before_wire[1::2])))
                             if a["method"] in ("workspace.status","workspace.apply") and b["ok"])
                expected_ws_revision=last_ws["workspaceRevision"]
                def control():
                    rows=common.tree(access,gm,True)
                    matches=[r for r in rows if r["id"]==f"t-tab-{target_tab}"]
                    assert len(matches)==1,("unique target tab",target_tab,matches)
                    row=matches[0]
                    ref=tuple(row["ref"])
                    assert common.props(access,ref).get("Name")=="Twin location",row
                    assert common.ENABLED in row["states"] and ACTION in row["interfaces"],row
                    action_names=[common.call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                                  for i in range(common.props(access,ref,ACTION)["NActions"])]
                    assert action_names.count("click")==1,(row,action_names)
                    return row,action_names
                target_row,action_names=control()
                ref=tuple(target_row["ref"])
                geometry={"controlRef":list(ref),"name":target_row["name"],"states":target_row["states"],
                          "interfaces":target_row["interfaces"],"actionNames":action_names}
                physical_ready=False
                try:
                    bounds=tuple(map(int,common.call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]))
                    x,y,w,h=bounds
                    gm_geometry=dict((k,int(v)) for k,v in
                        (line.split("=",1) for line in xdo("getwindowgeometry","--shell",wid).splitlines() if "=" in line))
                    width,height=map(int,xdo("getdisplaygeometry").split())
                    player_window=window("Player preview")
                    player_geometry=None;overlap=False
                    if player_window:
                        player_geometry=dict((k,int(v)) for k,v in
                            (line.split("=",1) for line in xdo("getwindowgeometry","--shell",player_window).splitlines() if "=" in line))
                        overlap=(x<player_geometry.get("X",0)+player_geometry.get("WIDTH",0)
                                 and x+w>player_geometry.get("X",0)
                                 and y<player_geometry.get("Y",0)+player_geometry.get("HEIGHT",0)
                                 and y+h>player_geometry.get("Y",0))
                    visible=(w>0 and h>0 and x>=gm_geometry["X"] and y>=gm_geometry["Y"]
                             and x+w<=gm_geometry["X"]+gm_geometry["WIDTH"]
                             and y+h<=gm_geometry["Y"]+gm_geometry["HEIGHT"]
                             and x>=0 and y>=0 and x+w<=width and y+h<=height)
                    geometry.update(bounds=bounds,gmWindow=gm_geometry,display=[width,height],
                                    playerWindow=player_window,playerGeometry=player_geometry,
                                    overlapsPlayer=overlap,fullyVisibleInsideGm=visible)
                    if visible and not overlap:
                        xdo("windowactivate","--sync",wid)
                        focus=xdo("getwindowfocus");geometry["focusedWindow"]=focus
                        if int(focus,0)==int(wid,0):
                            current,actions=control()
                            assert tuple(current["ref"])==ref and current["name"]==target_row["name"]
                            px,py=x+w//2,y+h//2
                            xdo("mousemove","--sync",str(px),str(py))
                            pointer=dict((k,int(v)) for k,v in
                                (line.split("=",1) for line in xdo("getmouselocation","--shell").splitlines() if "=" in line))
                            geometry["pointer"]=pointer
                            assert pointer.get("X")==px and pointer.get("Y")==py
                            assert x<=px<x+w and y<=py<y+h
                            positioned,actions=control()
                            assert tuple(positioned["ref"])==ref
                            focus=xdo("getwindowfocus");geometry["focusedWindowImmediatelyBeforeDispatch"]=focus
                            if int(focus,0)==int(wid,0):physical_ready=True
                except (GLib.Error,OSError,KeyError,ValueError) as error:
                    geometry["physicalGuardError"]=str(error)
                diag={"targetTab":target_tab,"targetLocation":target_id,"ownerLocation":owner["id"],
                      "wireOffset":len(before_wire),"beforeActive":active(),"geometry":geometry,
                      "dispatch":"not yet dispatched","dispatchResult":None}
                (out/"other-location-focus-diagnostic.json").write_text(json.dumps(diag,indent=2)+"\n")
                if physical_ready:
                    # No AT-SPI fallback after an uncertain physical click.
                    xdo("click","1")
                    diag["dispatch"]="single physical X click"
                    diag["dispatchResult"]=True
                else:
                    # Geometry is not safe/known: retain the same fresh ref,
                    # exact action, and use one AT-SPI DoAction only.
                    current,actions=control()
                    assert tuple(current["ref"])==ref
                    result=common.call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(actions.index("click"),)))[0]
                    diag["dispatch"]="single AT-SPI DoAction"
                    diag["dispatchResult"]=bool(result)
                (out/"other-location-focus-diagnostic.json").write_text(json.dumps(diag,indent=2)+"\n")
                def exact_focus_ack():
                    rows=wire()
                    if not wire_settled():return None
                    tail=rows[len(before_wire):]
                    matches=[]
                    for i in range(0,len(tail),2):
                        request,reply=tail[i:i+2]
                        if request["method"]!="workspace.apply":continue
                        action=request["params"].get("action",{})
                        if action==dict(kind="focus",tabId=target_tab):matches.append((request,reply))
                    if len(matches)!=1:return None
                    request,reply=matches[0]
                    assert request["params"].get("campaignId")==cid
                    assert request["params"].get("expectedWorkspaceRevision")==expected_ws_revision
                    assert reply["ok"] is True
                    tree=reply["result"]["state"]["working"]["tree"]
                    assert tree["activeTab"]==target_tab
                    focused=next(t for t in tree["tabs"] if t["id"]==target_tab)
                    assert focused["destination"]==dict(kind="record",recordKind="location",recordId=target_id)
                    return dict(request=request,reply=reply,active=focused)
                try:
                    receipt=common.wait(exact_focus_ack,"exact target workspace.apply request and acknowledgement")
                except Exception as error:
                    diag["focusWaitError"]=repr(error)
                    diag["wireTail"]=wire()[-16:]
                    diag["activeAtTimeout"]=active()
                    try:diag["treeAtTimeout"]=[r for r in common.tree(access,gm,True)
                        if r["id"]==f"t-tab-{target_tab}" or r["id"] in ("selected-location","location-title")]
                    except Exception as tree_error:diag["treeAtTimeoutError"]=repr(tree_error)
                    (out/"other-location-focus-diagnostic.json").write_text(json.dumps(diag,indent=2)+"\n")
                    raise
                settled_rows=wire()
                focus_index=next(i for i,(a,b) in enumerate(zip(settled_rows[::2],settled_rows[1::2]))
                                 if a==receipt["request"] and b==receipt["reply"])
                def exact_detail_ack():
                    rows=wire()
                    if not wire_settled():return None
                    pairs=list(zip(rows[::2],rows[1::2]))
                    matches=[(i,a,b) for i,(a,b) in enumerate(pairs)
                             if i>focus_index and a["method"]=="location.get"
                             and a["params"]==dict(locationId=target_id)
                             and b["ok"] and b["result"].get("location",{}).get("id")==target_id]
                    assert len(matches)<=1,("unique exact Location detail read",matches)
                    if not matches:return None
                    i,a,b=matches[0]
                    return dict(wirePairIndex=i,request=a,reply=b)
                try:
                    detail=common.wait(exact_detail_ack,"exact target location.get acknowledgement")
                except Exception as error:
                    diag["locationDetailWaitError"]=repr(error)
                    diag["wireTail"]=wire()[-16:]
                    (out/"other-location-focus-diagnostic.json").write_text(json.dumps(diag,indent=2)+"\n")
                    raise
                diag["focusReceipt"]=receipt;diag["locationDetailReceipt"]=detail
                (out/"other-location-focus-diagnostic.json").write_text(json.dumps(diag,indent=2)+"\n")
                return receipt,detail
            def image_ready(key):
                ref=keyed(key)
                return ref if ref and common.props(access,ref).get("Name")=="Private GM map artwork preview" else None
            def check_pixels(key,color,label):
                # A current accessibility mount can precede settled geometry
                # or its root raster. Observe only, never replay navigation.
                observations=[]
                previous=None
                def observe():
                    nonlocal previous
                    last=previous
                    previous=None
                    ref=image_ready(key)
                    if not ref:
                        previous=None
                        return None
                    bounds=tuple(common.call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0])
                    x,y,w,h=bounds
                    if not (w>=60 and h>=40 and 0<x<2000 and 0<y<2300):
                        previous=None
                        return None
                    pixels=capture("root",f"{label}-observation-{len(observations)+1}")
                    with Image.open(pixels) as image:
                        actual=image.convert("RGB").getpixel((int(x+w/2),int(y+h/2)))
                    after=image_ready(key)
                    stable=after==ref and tuple(common.call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0])==bounds
                    observation=dict(key=key,ref=list(ref),bounds=bounds,pixel=actual,expected=color,
                                     stableBounds=stable,capture=pixels.name)
                    observations.append(observation)
                    (out/(label+"-observations.json")).write_text(json.dumps(observations,indent=2)+"\n")
                    valid=stable and max(abs(a-b) for a,b in zip(actual,color))<=6
                    current=(ref,bounds,actual) if valid else None
                    if current and current==last:
                        (out/(label+".png")).write_bytes(pixels.read_bytes())
                        return dict(key=key,bounds=bounds,pixel=actual,expected=color,
                                    settledObservations=len(observations),observationEvidence=label+"-observations.json")
                    previous=current
                    return None
                return common.wait(observe,key+" two exact stable center-pixel observations",30)
            click("open-campaign");common.wait(lambda:receipts("campaign.open") and enabled("stage-npc"),"saved NPC ready")
            click("stage-npc");common.wait(lambda:receipts("presentation.stage"),"NPC staged")
            click("play");common.wait(lambda:receipts("presentation.play"),"play")
            player=common.wait(lambda:window("Player preview"),"separate Player window")
            xdo("windowmove",player,2100,30);xdo("windowactivate","--sync",wid)
            return_gm_after_play(access,gm)
            click("pause");common.wait(lambda:receipts("presentation.pause"),"paused")
            held_before=capture(player,"held-before")
            click(f"t-tab-{tabs['owner']}")
            common.wait(lambda:active() and active()["destination"].get("recordId")==owner["id"],"exact owner Location")
            common.wait(lambda:len(receipts("map.thumbnail"))==8 and all(image_ready(f"location-maps-of-{i}-thumbnail") for i in range(8)),"bounded first preview page",90)
            assert image_ready("location-appears-on-0-thumbnail") and image_ready("location-appears-on-1-thumbnail")
            settled_mount(["location-maps-of-0-thumbnail"],["location-maps-of-8-thumbnail","location-maps-of-9-thumbnail"],"first page exact mount")
            samples=[check_pixels("location-maps-of-0-thumbnail",maps[0]["color"],"first-preview"),
                     check_pixels("location-maps-of-1-thumbnail",maps[1]["color"],"second-preview")]
            time.sleep(.4);assert len(receipts("map.thumbnail"))==8
            click("location-map-thumbnails-next")
            common.wait(lambda:len(receipts("map.thumbnail"))==9 and image_ready("location-maps-of-8-thumbnail"),"ninth preview page")
            settled_mount(["location-maps-of-8-thumbnail"],["location-maps-of-0-thumbnail","location-maps-of-9-thumbnail"],"next page exact mount")
            samples.append(check_pixels("location-maps-of-8-thumbnail",maps[8]["color"],"next-preview"))
            focus_other_location_once(tabs["other"],other["id"])
            common.wait(lambda:active() and active()["destination"].get("recordId")==other["id"],"exact other Location")
            common.wait(lambda:len(receipts("map.thumbnail"))==10 and image_ready("location-maps-of-0-thumbnail"),"new scope preview")
            settled_mount(["location-maps-of-0-thumbnail"],["location-maps-of-1-thumbnail"],"other Location exact mount")
            samples.append(check_pixels("location-maps-of-0-thumbnail",maps[10]["color"],"other-preview"))
            assert image_ready("location-appears-on-0-thumbnail")
            click("location-appears-on-0")
            common.wait(lambda:active() and active()["destination"].get("recordId")==maps[10]["id"]
                        and active()["position"]["selectedPinId"]=="other-pin","exact Locate preserved")
            settled_mount(["gm-map-canvas"],["location-maps-of-0-thumbnail"],"located map mount with no old private thumbnail")
            held_after=capture(player,"held-after")
            assert common.same_pixels(held_before,held_after)
            click("stop");common.wait(lambda:receipts("presentation.stop") and not window("Player preview"),"confirmed Stop")
            xdo("key","alt+F4")
            assert app_process.wait(timeout=30)==0
            fresh,whole,status,live=common.rpc(host,env,[
                ("campaign.open",dict(path=str(package),expectedRevision=0)),("campaign.inspect",{}),
                ("presentation.status",{}),("presentation.live",{})])
            assert fresh==whole and whole["campaign"]==baseline
            assert status["status"]=="stopped" and live is None
            rows=wire();assert len(rows)%2==0
            pairs=list(zip(rows[::2],rows[1::2],strict=True))
            assert all(a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"] for a,b in pairs)
            observed=[(a,b) for a,b in pairs if a["method"]=="map.thumbnail"]
            assert len(observed)==10
            expected_maps=maps[:9]+maps[10:]
            for (request,reply),source in zip(observed,expected_maps,strict=True):
                assert request["params"]==dict(campaignId=cid,expectedRevision=1,mapId=source["id"])
                result=reply["result"]
                assert result["kind"]=="gmMapThumbnail" and result["campaignId"]==cid and result["revision"]==1
                assert result["mapId"]==source["id"] and result["sourceSha256"]==source["sha"]
                assert (result["sourceWidth"],result["sourceHeight"])==(400,300)
                assert reply["bytes"]<132000 and reply["bytes"]<source["bytes"]
                assert set(result["image"])=={"dataUrl","width","height"} and (result["image"]["width"],result["image"]["height"])==(149,112)
            desc=common.rpc(host,env,[("system.describe",{})])[0]
            mutations=[a["method"] for a,_ in pairs if a["method"] in desc["mutations"]]
            assert set(mutations)<={"campaign.open","workspace.apply","presentation.stage","presentation.play",
                                    "presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
            assert all(common.digest(Path(binary))==digest for binary,digest in hashes.items())
            report=dict(candidate=hashes,thumbRequests=[a["params"] for a,_ in observed],
                        thumbReplyBytes=[b["bytes"] for _,b in observed],samples=samples,
                        heldEqual=True,rawUnchanged=True,passed=True,scope="isolated synthetic X11, exact transparent forwarding relay; not physical output qualification")
            (out/"report.json").write_text(json.dumps(report,indent=2)+"\n")
            print("PASS actual bounded Location previews, duplicate identities, page/scope, Locate and held player pixels",out)
        finally:
            for p in reversed(processes):
                if p.poll() is None:p.terminate()
            for p in reversed(processes):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for file in logs:file.close()


if __name__=="__main__":
    main()
