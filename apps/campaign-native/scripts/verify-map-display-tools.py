#!/usr/bin/env python3
"""Native generic map display tools on synthetic fictional artwork only.

Exercise actual Rune pointer/keyboard controls, typed real host requests,
and independent saved-only player output. No original packages.
"""
import base64
import io
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from PIL import Image

app=Path(__file__).resolve().parent.parent
host=Path(os.environ.get("CAMPAIGN_HOST",app.parent.parent/"target/debug/campaign")).resolve()
binary=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",app/"target/debug/campaign-native")).resolve()
out=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True,exist_ok=True)
proxy=app/"scripts/worker-host-proxy.py"

def capture(name,window,at,tree_at=None):
    work=Path(tempfile.mkdtemp(prefix="display-tools-",dir=out));package=work/"Fixture.campaign"
    ids=json.loads(subprocess.check_output([sys.executable,str(app/"scripts/map-fixture.py"),str(package)],env=dict(os.environ,CAMPAIGN_HOST=str(host))))
    env=dict(os.environ,CAMPAIGN_HOST=str(proxy),CAMPAIGN_REAL_HOST=str(host),CAMPAIGN_WORKER_TEST_MODE="normal",CAMPAIGN_WORKER_TEST_LOG=str(out/f"{name}-wire.jsonl"))
    env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    e=[]
    def tap(t,key):e.append(dict(t=t,window="gm",type="tap",key=key,hold=.04))
    def point(t,x,y):e.append(dict(t=t,window="gm",type="tap",x=x,y=y,hold=.04))
    def replace(t,key,value):
        tap(t,key);e.append(dict(t=t+.12,window="gm",type="key",name="a",cmd=True));e.append(dict(t=t+.24,window="gm",type="type",text=value,every=.02))
    def stroke(t):e.append(dict(t=t,window="gm",type="drag",x=743,y=654,dx=20,dy=0,dur=.4))
    e.append(dict(t=.1,type="resize",dw=240,dh=540,dur=.2,window="gm"))
    tap(.5,"browse-open");e.append(dict(t=.9,type="file-dialog",path=str(package),window="gm"));tap(1.4,"open-campaign")
    tap(3.0,"workspace-maps");tap(4.5,"directory-2-map-0")
    tap(6.5,"stage-map");tap(10.0,"play");tap(13.0,"pause")
    tap(15.0,"toggle-map-tools");tap(15.7,"map-tools-configure");tap(16.2,"map-tools-grid-Square");tap(16.7,"map-tools-show-grid")
    replace(17.2,"map-tools-grid-size","50");tap(18.0,"map-tools-snap");tap(18.6,"map-tools-confirm")
    tap(20.0,"map-tools-calibrate");point(20.6,573,626.5);point(21.1,708,694)
    replace(21.6,"map-tools-reference-distance","13.25");tap(22.4,"map-tools-units-metres");tap(23.0,"map-tools-confirm")
    tap(24.4,"map-tools-ruler");point(24.9,573,626.5);point(25.3,708,694);tap(26.0,"map-tools-measure")
    tap(27.2,"map-toggle-gm-fog");tap(27.8,"map-tools-reveal");stroke(28.3)
    tap(29.3,"save-campaign");tap(30.0,"map-tools-discard")
    tap(30.8,"map-tools-reveal");stroke(31.4);tap(32.4,"map-tools-confirm")
    tap(34.2,"save-campaign");tap(38.0,"resume")
    script=work/"journey.json";script.write_text(json.dumps(dict(events=e)))
    args=[binary,"--realtime","--window",window,"--scale","1","--fps","30","--script",script,"--at",str(at),
          "--tree",out/f"{name}.json","--snap",out/f"{name}.png"]
    if tree_at:args+=["--tree-at",tree_at]
    with (out/f"{name}.log").open("w") as log:subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
    tree=json.loads((out/f"{name}.json").read_text())
    wire=[json.loads(x) for x in (out/f"{name}-wire.jsonl").read_text().splitlines()]
    return package,ids,tree,wire

def has(tree,key,text=None):
    return any(e.get("key")==key and not e.get("exiting") and (text is None or text in (e.get("text") or "")) for e in tree["elements"])
def status(tree):
    return next((e.get("text") for e in tree["elements"] if e.get("key")=="status" and e.get("text")),"")
def count(wire,method):
    return sum(x["method"]==method and x["phase"]=="sent" for x in wire)
def public(tree,hidden):
    serialized=json.dumps(tree)
    for secret in ("PRIVATE_MAP_TITLE_CANARY","PRIVATE_MAP_TOKEN","PRIVATE_PIN_CANARY","PRIVATE_LOCATION_CANARY","PRIVATE_PIN_ID"):
        assert secret not in serialized,secret
    assert ("FOG_HIDDEN_CANARY" in serialized)!=hidden
    assert has(tree,"public-name","Lantern Road") and has(tree,"public-map-raster")
def readback(package,ids):
    requests=[("campaign.open",dict(path=str(package),expectedRevision=0)),("map.get",dict(mapId=ids["map"])),
              ("presentation.status",{}),("presentation.live",{})]
    wire="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)
    rows=[json.loads(x) for x in subprocess.check_output([host,"run"],input=wire,text=True).splitlines()]
    assert all("result"in x for x in rows),rows
    return [r["result"] for r in rows]
def pixel(frame,x,y):
    image=Image.open(io.BytesIO(base64.b64decode(frame["imageUrl"].split(",",1)[1])))
    return image.convert("RGB").getpixel((x,y))

package,ids,tree,wire=capture("display-gm","gm",41.2,"19.8,23.9,26.9,28.9,29.7,30.5,32.0,33.8,37.5")
snapshots=[json.loads((out/f"display-gm.{i}.json").read_text()) for i in range(9)]
assert "Record applied" in status(snapshots[0]),status(snapshots[0])
assert has(snapshots[0],"gm-map-canvas-display-overlay")
assert "Record applied" in status(snapshots[1]),status(snapshots[1])
assert has(snapshots[2],"map-tools-ruler-result","13.250"),status(snapshots[2])
assert "Read-only artwork ruler" in status(snapshots[2])
assert "fog rectangles staged" in status(snapshots[3]),status(snapshots[3])
assert has(snapshots[3],"gm-map-canvas-gm-fog")
assert "Confirm or cancel" in status(snapshots[4]),status(snapshots[4])
assert "Display-tool draft discarded" in status(snapshots[5]),status(snapshots[5])
assert "fog rectangles staged" in status(snapshots[6]),status(snapshots[6])
assert "Record applied" in status(snapshots[7]),status(snapshots[7])
# Before save, neither paused preview nor output gains private/hidden markers.
assert not has(snapshots[7],"gm-preview-marker-label-1","FOG_HIDDEN_CANARY")
assert has(snapshots[8],"preview-mode","NEXT") and has(snapshots[8],"gm-preview-marker-label-1","FOG_HIDDEN_CANARY")
assert count(wire,"map.configure")==1 and count(wire,"map.calibrate")==1
assert count(wire,"map.measure")==1 and count(wire,"map.fog.paint")==1 and count(wire,"campaign.save")==1
assert count(wire,"presentation.stage")==1 and count(wire,"presentation.resume")==1
assert not any(r["method"]=="asset.import" for r in wire)
_,map_response,presenter,live=readback(package,ids);record=map_response["map"]
assert record["grid"]=={"mode":"square","visible":True,"size":50.0,"offsetX":0.0,"offsetY":0.0,"orientation":"pointy"}
assert record["snap"] is True and record["calibration"]["units"]=="metres"
expected=math.hypot(150,75)/13.25
assert abs(record["calibration"]["pixelsPerUnit"]-expected)<.005,record["calibration"]
assert record["name"]=="PRIVATE_MAP_TITLE_CANARY" and len(record["pins"])==1 and len(record["tokens"])==2
mask=base64.b64decode(record["visibility"]["fog"]["revealed"])
def revealed(x,y):
    i=y*256+x;return bool(mask[i//8]&(1<<(i%8)))
assert revealed(64,64) and revealed(192,89) and not revealed(240,200)
assert live is None and presenter["status"]=="stopped"
assert [m["label"] for m in presenter["live"]["markers"]]==["Scout","FOG_HIDDEN_CANARY"]
# Independent held and resumed actual player captures; no GM overlay/notes.
held,held_ids,held_tree,held_wire=capture("display-held","player",37.5)
public(held_tree,True)
_,_,held_checkpoint,held_live=readback(held,held_ids)
assert held_live is None and held_checkpoint["checkpointPaused"]
assert [m["label"] for m in held_checkpoint["live"]["markers"]]==["Scout"]
assert [m["label"] for m in held_checkpoint["next"]["markers"]]==["Scout","FOG_HIDDEN_CANARY"]
assert pixel(held_checkpoint["live"],300,105)!=pixel(held_checkpoint["next"],300,105)
assert pixel(held_checkpoint["live"],380,250)==pixel(held_checkpoint["next"],380,250)
_,_,resumed_tree,resumed_wire=capture("display-resumed","player",41.2)
public(resumed_tree,False)
print(f"Native generic display tools: exact calibration/grid, read-only ruler, confirmed fog brush, held public raster and independent readback verified: {out}")
