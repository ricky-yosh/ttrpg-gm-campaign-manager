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

def artwork_rect(tree):
    matches=[e["rect"] for e in tree["elements"] if e.get("key")=="gm-map-canvas-image" and not e.get("exiting")]
    assert len(matches)==1 and matches[0][2]>0 and matches[0][3]>0,matches
    return matches[0]

def image_point(rect,x,y):
    assert 0<=x<=1 and 0<=y<=1
    left,top,width,height=rect
    return left+x*width,top+y*height

def capture(name,window,at,tree_at=None,rect=None):
    work=Path(tempfile.mkdtemp(prefix="display-tools-",dir=out));package=work/"Fixture.campaign"
    ids=json.loads(subprocess.check_output([sys.executable,str(app/"scripts/map-fixture.py"),str(package)],env=dict(os.environ,CAMPAIGN_HOST=str(host))))
    private=work/"private-environment"
    private.mkdir(mode=0o700)
    for d in ("runtime","cache","config","data","state","home"):(private/d).mkdir(mode=0o700)
    env=dict(os.environ,CAMPAIGN_HOST=str(proxy),CAMPAIGN_REAL_HOST=str(host),CAMPAIGN_WORKER_TEST_MODE="normal",
             CAMPAIGN_WORKER_TEST_LOG=str(out/f"{name}-wire.jsonl"),HOME=str(private/"home"),
             XDG_RUNTIME_DIR=str(private/"runtime"),XDG_CACHE_HOME=str(private/"cache"),XDG_CONFIG_HOME=str(private/"config"),
             XDG_DATA_HOME=str(private/"data"),XDG_STATE_HOME=str(private/"state"),GSETTINGS_BACKEND="memory")
    env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    e=[]
    def tap(t,key):e.append(dict(t=t,window="gm",type="tap",key=key,hold=.04))
    def point(t,x,y):e.append(dict(t=t,window="gm",type="tap",x=x,y=y,hold=.04))
    def replace(t,key,value):
        tap(t,key);e.append(dict(t=t+.12,window="gm",type="key",name="a",cmd=True));e.append(dict(t=t+.24,window="gm",type="type",text=value,every=.02))
    if window=="player":
        # The selected player window gets --size below; resize the separate
        # default 1200x760 GM window to the same measured 1440x1700 layout.
        e.append(dict(t=.1,type="resize",dw=240,dh=940,dur=.2,window="gm"))
    tap(.5,"browse-open");e.append(dict(t=.9,type="file-dialog",path=str(package),window="gm"));tap(1.4,"open-campaign")
    tap(3.0,"workspace-maps");tap(4.5,"directory-2-map-0")
    tap(6.5,"stage-map");tap(10.0,"play");tap(13.0,"pause")
    tap(14.0,"shell-mode-gm")  # return to the private map tools after Play
    tap(15.0,"toggle-map-tools");tap(15.7,"map-tools-configure");tap(16.2,"map-tools-grid-Square");tap(16.7,"map-tools-show-grid")
    replace(17.2,"map-tools-grid-size","50");tap(18.0,"map-tools-snap");tap(18.6,"map-tools-confirm")
    # An independent disposable prefix run measures the actual artwork.
    # Keep the original 150-by-75 source-pixel calibration segment and the
    # exact original normalized fog stroke on the synthetic map.
    if rect is not None:
        start=image_point(rect,.25,.25)
        end=image_point(rect,.625,.5)
        fog_start=image_point(rect,260/360,95/270)
        fog_end=image_point(rect,280/360,95/270)
        def stroke(t):
            e.append(dict(t=t,window="gm",type="drag",x=fog_start[0],y=fog_start[1],
                          dx=fog_end[0]-fog_start[0],dy=fog_end[1]-fog_start[1],dur=.4))
        tap(20.0,"map-tools-calibrate");point(20.6,*start);point(21.1,*end)
        replace(21.6,"map-tools-reference-distance","13.25");tap(22.4,"map-tools-units-metres");tap(23.0,"map-tools-confirm")
        tap(24.4,"map-tools-ruler");point(24.9,*start);point(25.3,*end)
        # The accepted calibration/recovery and two local points can
        # overlap a busy host frame; give them a full observation interval
        # and check actual Measure readiness at 31.5. Single real tap and
        # original exact fractional artwork coordinates, no action retry.
        tap(31.8,"map-tools-measure")
        tap(34.0,"map-toggle-gm-fog");tap(34.7,"map-tools-reveal");stroke(35.3)
        # Leave a complete post-gesture observation interval before the
        # existing Save/Cancel sequence.
        tap(39.0,"save-campaign");tap(40.0,"map-tools-discard")
        tap(41.0,"map-tools-reveal");stroke(41.7);tap(43.0,"map-tools-confirm")
        # The dedicated Presenter workspace now owns the Preview. Switching
        # locally must not stage or resume; inspect saved-only Next before
        # and after Save, then explicitly Resume.
        tap(45.0,"shell-mode-presenter")
        tap(48.0,"save-campaign");tap(53.0,"resume")
    script=work/"journey.json";script.write_text(json.dumps(dict(events=e)))
    args=[binary,"--realtime","--window",window,"--size","1440x1700" if window=="gm" else "720x520","--scale","1","--fps","30","--script",script,"--at",str(at),
          "--tree",out/f"{name}.json","--snap",out/f"{name}.png"]
    if tree_at:args+=["--tree-at",tree_at]
    with (out/f"{name}.log").open("w") as log:subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
    tree=json.loads((out/f"{name}.json").read_text())
    wire=[json.loads(x) for x in (out/f"{name}-wire.jsonl").read_text().splitlines()]
    assert len(wire)%2==0 and all(a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"] for a,b in zip(wire[::2],wire[1::2],strict=True)),name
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

_,_,geometry_tree,_=capture("display-geometry","gm",19.8)
rect=artwork_rect(geometry_tree)
assert "Record applied" in status(geometry_tree),status(geometry_tree)
package,ids,tree,wire=capture("display-gm","gm",55.8,"19.8,23.9,31.5,33.0,38.6,39.5,40.5,42.5,43.8,46.6,51.2",rect)
observations=[json.loads((out/f"display-gm.{i}.json").read_text()) for i in range(11)]
ready=observations[2]
measure=[e for e in ready["elements"] if e.get("key")=="map-tools-measure" and not e.get("exiting")]
assert len(measure)==1 and measure[0]["focusable"] and not measure[0]["inert"] and measure[0]["layerOpacity"]==1.0,measure
assert artwork_rect(ready)==rect and "Artwork reference point selected locally" in status(ready),status(ready)
# Keep all original snapshot assertions on the original milestones.
snapshots=observations[:2]+observations[3:]
assert all(artwork_rect(t)==rect for t in snapshots[:8])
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
assert has(snapshots[8],"preview-mode","NEXT") and has(snapshots[8],"gm-preview-marker-label-0","Scout")
assert not has(snapshots[8],"gm-preview-marker-label-1","FOG_HIDDEN_CANARY")
assert has(snapshots[9],"preview-mode","NEXT") and has(snapshots[9],"gm-preview-marker-label-1","FOG_HIDDEN_CANARY")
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
held,held_ids,held_tree,held_wire=capture("display-held","player",51.2,rect=rect)
public(held_tree,True)
_,held_map,held_checkpoint,held_live=readback(held,held_ids)
assert held_map["map"]["calibration"]==record["calibration"]
assert held_map["map"]["visibility"]["fog"]==record["visibility"]["fog"]
assert held_live is None and held_checkpoint["checkpointPaused"]
assert [m["label"] for m in held_checkpoint["live"]["markers"]]==["Scout"]
assert [m["label"] for m in held_checkpoint["next"]["markers"]]==["Scout","FOG_HIDDEN_CANARY"]
assert pixel(held_checkpoint["live"],300,105)!=pixel(held_checkpoint["next"],300,105)
assert pixel(held_checkpoint["live"],380,250)==pixel(held_checkpoint["next"],380,250)
resumed,resumed_ids,resumed_tree,resumed_wire=capture("display-resumed","player",55.8,rect=rect)
public(resumed_tree,False)
_,resumed_map,_,_=readback(resumed,resumed_ids)
assert resumed_map["map"]["calibration"]==record["calibration"]
assert resumed_map["map"]["visibility"]["fog"]==record["visibility"]["fog"]
print(f"Native generic display tools: exact calibration/grid, read-only ruler, confirmed fog brush, held public raster and independent readback verified: {out}")
