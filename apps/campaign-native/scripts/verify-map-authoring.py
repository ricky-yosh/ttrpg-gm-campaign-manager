#!/usr/bin/env python3
"""Native map creation, local fictional marker placement, exact history & saved readback.

Only synthetic disposable campaigns and generated artwork are used.
"""
import base64
import json
import hashlib
import os
import subprocess
import sys
import tempfile
from pathlib import Path
from PIL import Image, ImageDraw

app = Path(__file__).resolve().parent.parent
host = Path(os.environ.get("CAMPAIGN_HOST", app.parent.parent / "target/debug/campaign")).resolve()
binary = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", app / "target/debug/campaign-native")).resolve()
out = Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True,exist_ok=True)
proxy = app / "scripts/worker-host-proxy.py"

def seed(work):
    package=work/"Source.campaign"
    artwork=work/"Fictional artwork.PNG"
    image=Image.new("RGB",(400,300),"#426557")
    d=ImageDraw.Draw(image); d.rectangle((20,25,170,120),fill="#c59d6e")
    d.rectangle((235,160,370,270),fill="#6ba2ca")
    d.line((0,150,400,150),fill="#eeeeaa",width=8)
    image.save(artwork)
    p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    rev=0;serial=0
    def call(method,**params):
        nonlocal rev,serial
        serial+=1
        p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n")
        p.stdin.flush();message=json.loads(p.stdout.readline());assert "result" in message,message
        result=message["result"]
        if isinstance(result,dict):rev=result.get("revision",rev)
        return result
    def edit(method,**params):return call(method,expectedRevision=rev,**params)
    edit("campaign.new",name="Map authoring synthetic")
    loc=edit("location.create",name="Garden")["location"]["id"]
    market=edit("location.create",name="Market")["location"]["id"]
    archive=edit("location.create",name="ARCHIVED_CANARY")["location"]["id"]
    edit("record.archive",target=dict(kind="location",id=archive))
    prepared=call("asset.prepareImage",base64=base64.b64encode(artwork.read_bytes()).decode())
    map_id=edit("map.create",name="Existing shortcut",kind="City",image=dict(type="img",url=prepared["dataUrl"]),
                width=400,height=300,locationIds=[loc],pins=[],party=None)["map"]["id"]
    archived_map=edit("map.create",name="Archived Chart",kind="Region",image=dict(type="img",url=prepared["dataUrl"]),
                      width=400,height=300,locationIds=[],pins=[],party=None)["map"]["id"]
    edit("record.archive",target=dict(kind="map",id=archived_map))
    edit("campaign.save",path=str(package)); p.stdin.close();assert p.wait()==0
    return package,artwork,loc,market,archive,map_id,archived_map

def artwork_rect(tree):
    matches=[e["rect"] for e in tree["elements"] if e.get("key")=="gm-map-canvas-image" and not e.get("exiting")]
    assert len(matches)==1 and matches[0][2]>0 and matches[0][3]>0,matches
    return matches[0]

def image_point(rect,x,y):
    assert 0<=x<=1 and 0<=y<=1
    left,top,width,height=rect
    return left+x*width,top+y*height

def private_env(work,log):
    private=work/"private-environment"
    private.mkdir(mode=0o700)
    for name in ("runtime","cache","config","data","state","home"):
        (private/name).mkdir(mode=0o700)
    env=dict(os.environ,CAMPAIGN_HOST=str(proxy),CAMPAIGN_REAL_HOST=str(host),CAMPAIGN_WORKER_TEST_MODE="normal",
             CAMPAIGN_WORKER_TEST_LOG=str(log),HOME=str(private/"home"),XDG_RUNTIME_DIR=str(private/"runtime"),
             XDG_CACHE_HOME=str(private/"cache"),XDG_CONFIG_HOME=str(private/"config"),
             XDG_DATA_HOME=str(private/"data"),XDG_STATE_HOME=str(private/"state"),GSETTINGS_BACKEND="memory")
    env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    return env

def capture(name,at,tree_at=None,rect=None):
    work=Path(tempfile.mkdtemp(prefix="map-authoring-",dir=out))
    package,artwork,*ids=seed(work)
    env=private_env(work,out/f"{name}-wire.jsonl")
    events=[]
    def tap(t,key):events.append(dict(t=t,type="tap",key=key,hold=.04,window="gm"))
    def type_at(t,text):events.append(dict(t=t,type="type",text=text,every=.02,window="gm"))
    def answer(t,path):events.append(dict(t=t,type="file-dialog",path=str(path),window="gm"))
    def point(t,x,y):events.append(dict(t=t,type="tap",x=x,y=y,hold=.04,window="gm"))
    tap(.5,"browse-open");answer(.9,package);tap(1.4,"open-campaign")
    tap(2.6,"workspace-maps");tap(3.5,"new-map");tap(4.1,"browse-map-image");answer(4.6,artwork)
    tap(5.,"new-map-name");type_at(5.2,"Lantern Gate")
    tap(5.8,"new-map-kind-City");tap(6.2,"new-map-location-0")
    tap(6.7,"new-map-image");tap(8.3,"new-map-create")
    # Probe the actual rendered artwork rect on an independent disposable
    # package, before any placement. Preserve original normalized targets.
    if rect is not None:
        party_x,party_y=image_point(rect,.7,.67)
        tap(10.2,"toggle-map-authoring")
        tap(10.8,"map-edit-attach-1");tap(11.3,"map-edit-name");type_at(11.5," revised")
        tap(12.2,"map-edit-apply-metadata")
        tap(13.5,"map-edit-pin-location-1");tap(13.9,"map-edit-destination-0")
        tap(14.3,"map-edit-pin-label");type_at(14.5,"Tea-house")
        tap(15.2,"map-edit-arm-pin");tap(15.7,"gm-map-canvas")
        tap(16.5,"save-campaign") # Explicit placement confirmation cannot be bypassed by Save.
        tap(17.2,"map-edit-confirm-placement")
        tap(18.6,"map-edit-arm-party");point(19.1,party_x,party_y)
        # Allow the 3s dirty-recovery checkpoint and local paint to
        # quiesce; observe the exact ready Cancel control at 24.6 before
        # this single physical scripted tap. No repeated action.
        tap(24.8,"map-edit-cancel-placement") # local only
        tap(27.,"map-edit-arm-party");point(27.8,party_x,party_y)
        tap(34.,"map-edit-confirm-placement")
        tap(40.,"map-undo");tap(46.,"map-redo")
        tap(52.,"save-campaign")
    script=work/"journey.json";script.write_text(json.dumps(dict(events=events)))
    args=[binary,"--realtime","--window","gm","--size","1440x1700","--scale","1","--fps","30",
          "--script",script,"--at",str(at),"--tree",out/f"{name}.json","--snap",out/f"{name}.png"]
    if tree_at:args+=["--tree-at",tree_at]
    with (out/f"{name}.log").open("w") as log:subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
    tree=json.loads((out/f"{name}.json").read_text())
    wire=[json.loads(x) for x in (out/f"{name}-wire.jsonl").read_text().splitlines()]
    return package,ids,tree,wire

def visible(tree,key):
    return " ".join(e.get("text") or "" for e in tree["elements"] if e.get("key")==key)
def has(tree,key):
    return any(e.get("key")==key and not e.get("exiting") for e in tree["elements"])
def count(wire,method):
    return sum(x["method"]==method and x["phase"]=="sent" for x in wire)

def readback(package):
    requests=[("campaign.open",dict(path=str(package),expectedRevision=0)),("map.list",{}),("presentation.live",{})]
    wire="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)
    rows=[json.loads(x) for x in subprocess.check_output([host,"run"],input=wire,text=True).splitlines()]
    assert all("result"in x for x in rows),rows
    assert rows[-1]["result"] is None
    return rows[0]["result"],rows[1]["result"]

def map_record(package,map_id):
    requests=[("campaign.open",dict(path=str(package),expectedRevision=0)),("map.get",dict(mapId=map_id))]
    wire="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)
    rows=[json.loads(x) for x in subprocess.check_output([host,"run"],input=wire,text=True).splitlines()]
    assert all("result"in x for x in rows),rows
    return rows[1]["result"]["map"]

def status(tree):return visible(tree,"status").strip()

_,_,geometry_tree,_=capture("authoring-geometry",10.0)
rect=artwork_rect(geometry_tree)
package,ids,tree,wire=capture("authoring",55.5,"4.35,7.8,10,16.1,16.9,18.3,24.6,25.6,35.5,41.3,47.4",rect)
snapshots=[json.loads((out/f"authoring.{i}.json").read_text()) for i in range(11)]
assert snapshots[0]["fileDialog"]["kind"]=="open" and snapshots[0]["fileDialog"]["filters"]
assert "Prepared artwork" in status(snapshots[1]),status(snapshots[1])
assert "Map created" in status(snapshots[2]),status(snapshots[2])
assert has(snapshots[3],"map-edit-ghost") and "ghost only" in status(snapshots[3]),status(snapshots[3])
assert "Confirm or cancel" in status(snapshots[4]),status(snapshots[4])
assert "Record applied" in status(snapshots[5]),status(snapshots[5])
assert has(snapshots[6],"map-edit-ghost")
cancel_controls=[e for e in snapshots[6]["elements"] if e.get("key")=="map-edit-cancel-placement" and not e.get("exiting")]
assert len(cancel_controls)==1 and cancel_controls[0]["focusable"] and not cancel_controls[0]["inert"] and cancel_controls[0]["layerOpacity"]==1.0,cancel_controls
assert "ghost only" in status(snapshots[6]),status(snapshots[6])
# Independent same-run render verifies the probe matches the actual layout.
assert all(artwork_rect(snapshots[i])==rect for i in range(2,11))
assert "0.700, 0.670" in visible(snapshots[6],"map-edit-ghost"),visible(snapshots[6],"map-edit-ghost")
assert not has(snapshots[7],"map-edit-ghost") and "Placement canceled" in status(snapshots[7])
assert "Record applied" in status(snapshots[8]),status(snapshots[8])
assert "Undid" in status(snapshots[9]),status(snapshots[9])
assert "Redid" in status(snapshots[10]),status(snapshots[10])
assert "Campaign saved" in status(tree),status(tree)
assert count(wire,"operation.start")==count(wire,"operation.takeResult")==1 and count(wire,"operation.status")>=1 and count(wire,"asset.prepareImage")==0 and count(wire,"map.create")==1 and count(wire,"map.update")==3,wire
assert count(wire,"campaign.save")==1 and count(wire,"history.undo")==1 and count(wire,"history.redo")==1,wire
assert count(wire,"asset.import")==0 and count(wire,"presentation.stage")==0
loc,market,archive,shortcut,archived_map=ids
state,listing=readback(package)
assert all(m["id"]!=archived_map for m in listing["maps"])
created=next(m for m in listing["maps"] if m["id"]!=shortcut)
record=map_record(package,created["id"])
assert record["name"]=="Lantern Gate revised" and record["kind"]=="City",record
assert record["locationIds"]==[loc,market],record
assert len(record["pins"])==1 and record["pins"][0]["id"],record["pins"]
pin=record["pins"][0]
assert pin["label"]=="Tea-house" and pin["locationId"]==market and pin["destinationMapId"]==shortcut,pin
assert abs(pin["x"]-.5)<.01 and abs(pin["y"]-.5)<.01,pin
assert abs(record["party"]["x"]-.7)<.02 and abs(record["party"]["y"]-.67)<.02,record["party"]
assert record["visibility"]["pins"]=={} and record["visibility"]["partyVisible"] is False
assert all(b==0 for b in base64.b64decode(record["visibility"]["fog"]["revealed"]))
assert record["calibration"] is None and record["grid"]["mode"]=="none" and record["snap"] is False
assert record["tokens"]==[] and record["templates"]==[]
# The host hydrates the stored content-addressed asset to a data URL
# on reopen. Verify exact underlying package bytes by content hash.
url=record["image"]["url"]
if url.startswith("data:image/webp;base64,"):
    art=base64.b64decode(url.split(",",1)[1])
    persisted=package/"assets"/(hashlib.sha256(art).hexdigest()+".webp")
    assert persisted.read_bytes()==art
else:
    assert url.startswith("assets/") and (package/url).is_file(),url
assert archive not in record["locationIds"] and "ARCHIVED_CANARY" not in json.dumps(snapshots[1])
# A new process reopens the saved focused map, follows both typed links,
# then opens an archived map for read-only inspection. No mutation or publish.
events=[]
def tap(t,key):events.append(dict(t=t,type="tap",key=key,hold=.04,window="gm"))
tap(.5,"browse-open")
events.append(dict(t=.9,type="file-dialog",path=str(package),window="gm"))
tap(1.4,"open-campaign")
tap(3.,"gm-map-canvas-image") # exact image centre, the accepted pin (.5,.5)
tap(3.8,"map-open-pin-location")
tap(5.3,"workspace-back")
tap(6.8,"gm-map-canvas-image")
tap(7.6,"map-open-pin-map")
tap(9.1,"workspace-search")
tap(10.1,"record-search-query")
events.append(dict(t=10.3,type="type",text="Archived Chart",every=.02,window="gm"))
tap(11.,"record-search-scope-all");tap(11.8,"record-search-submit");tap(12.9,"record-search-result-0")
journey=package.parent/"reopen-links.json";journey.write_text(json.dumps(dict(events=events)))
reopen_work=Path(tempfile.mkdtemp(prefix="map-reopen-private-",dir=out))
env=private_env(reopen_work,out/"reopen-links-wire.jsonl")
args=[binary,"--realtime","--window","gm","--size","1440x1200","--scale","1","--fps","30",
      "--script",journey,"--at","14.5","--tree-at","2.8,4.9,8.9","--tree",out/"reopen-links.json","--snap",out/"reopen-links.png"]
with (out/"reopen-links.log").open("w") as log:subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
reopen,location_tree,shortcut_tree=[json.loads((out/f"reopen-links.{i}.json").read_text()) for i in range(3)]
archived_tree=json.loads((out/"reopen-links.json").read_text())
assert has(reopen,"gm-map-canvas-image"),status(reopen)
assert "Tea-house" in json.dumps(reopen) and "Party" in json.dumps(reopen)
assert has(location_tree,"dossier-public-description-read") and "Market" in json.dumps(location_tree)
assert has(shortcut_tree,"gm-map-canvas-image") and "Existing shortcut" in json.dumps(shortcut_tree)
assert has(archived_tree,"record-restore") and not has(archived_tree,"gm-map-canvas") and not has(archived_tree,"toggle-map-authoring")
wire=[json.loads(x) for x in (out/"reopen-links-wire.jsonl").read_text().splitlines()]
for method in ("map.create","map.update","campaign.save","asset.import","presentation.stage"):
    assert count(wire,method)==0,wire
assert map_record(package,created["id"])==record
print(f"Native map authoring with actual picker/prepare/create, guarded geometry, confirmed/canceled placements, undo/redo, saved links and archived read-only inspection verified: {out}")
