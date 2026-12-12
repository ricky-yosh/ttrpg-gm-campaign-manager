#!/usr/bin/env python3
"""Real native GUI script with isolated synthetic packages, CLI and pixel readback.

Requires Pillow to assert observed screenshot and decoded public WebP pixels.
Run with CAMPAIGN_HOST and optional CAMPAIGN_NATIVE_BIN; pass an evidence folder.
"""
import base64
import io
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image

app_dir = Path(__file__).resolve().parent.parent
host = os.environ.get("CAMPAIGN_HOST", str(app_dir.parent.parent / "target/debug/campaign"))
binary = os.environ.get("CAMPAIGN_NATIVE_BIN", str(app_dir / "target/debug/campaign-native"))
os.environ["CAMPAIGN_HOST"] = host
out = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True, exist_ok=True)
work = Path(tempfile.mkdtemp(prefix="map-packages-", dir=out))

def artwork_rect(tree):
    matches = [e["rect"] for e in tree["elements"]
               if e.get("key") == "gm-map-canvas-image" and not e.get("exiting")]
    assert len(matches) == 1 and matches[0][2] > 0 and matches[0][3] > 0, matches
    return matches[0]


def artwork_point(rect, x, y):
    assert 0 <= x <= 1 and 0 <= y <= 1
    left, top, width, height = rect
    return left + x * width, top + y * height


def capture(name, window, checkpoint, rect=None):
    package = work / f"{name}.campaign"
    ids = json.loads(subprocess.check_output([sys.executable, str(app_dir / "scripts/map-fixture.py"), str(package)]))
    events = []
    def tap(t,key): events.append(dict(t=t,type="tap",key=key,hold=.03,window="gm"))
    # The shared native lifecycle controls now take vertical space; use a
    # taller GM viewport so the real fog controls remain visible. Resize the
    # GM window even when capturing the separate Player window.
    events.append(dict(t=.1,type="resize",dw=0,dh=340,dur=.2,window="gm"))
    tap(.5,"browse-open")
    events.append(dict(t=.9,type="file-dialog",path=str(package),window="gm"))
    tap(1.4,"open-campaign")
    tap(3.0,"workspace-maps")
    tap(4.5,"directory-2-map-0")
    tap(6.5,"stage-map")
    tap(10.0,"play")
    tap(13.0,"pause")
    tap(15.0,"shell-mode-gm")  # private GM map authoring, not Presenter preview
    # Measure the actual rendered artwork on an independent disposable
    # package before deriving the original normalized marker gesture.
    # Shell layout is not a map coordinate: preserve exact (.25,.35) to (.4,.5).
    if rect is not None:
        start = artwork_point(rect, .25, .35)
        end = artwork_point(rect, .4, .5)
        events.append(dict(t=17.5,type="drag",x=start[0],y=start[1],
                           dx=end[0]-start[0],dy=end[1]-start[1],dur=.4,window="gm"))
        tap(20.0,"map-commit")
        tap(30.0,"save-campaign")
        tap(42.0,"map-reveal-right")
        if name == "final":
            # A same-run tree checkpoint below observes the accepted fog
            # response before the explicit Save. Keep the later Presenter
            # controls after that Save so this final replay proves the exact
            # mutation → acknowledgement → Save order under frame load.
            tap(58.0,"save-campaign")
            tap(64.0,"shell-mode-presenter")
            tap(69.0,"resume")
            tap(75.0,"shell-mode-gm")
            tap(79.0,"map-zoom-in")
        else:
            tap(58.0,"save-campaign")
            # This local mode transition only exposes the independent Presenter
            # preview. The held player frame must not change until Resume.
            tap(64.0,"shell-mode-presenter")
            tap(69.0,"resume")
            tap(75.0,"shell-mode-gm")
            tap(79.0,"map-zoom-in")
    # Fail closed: no action beyond this capture horizon can be dispatched.
    horizon=float(checkpoint)
    events=[event for event in events if float(event.get("t",0)) <= horizon]
    assert all(float(event.get("t",0)) <= horizon for event in events),(name,horizon,events)
    if name in ("held", "next"):
        assert not any(event.get("key")=="resume" for event in events),(name,events)
    script=work / f"{name}.json"
    script.write_text(json.dumps(dict(events=events)))
    wire=out/f"{name}-wire.jsonl"
    environment=dict(os.environ, CAMPAIGN_HOST=str(app_dir/"scripts/worker-host-proxy.py"),
                     CAMPAIGN_REAL_HOST=host, CAMPAIGN_WORKER_TEST_MODE="pass-through",
                     CAMPAIGN_WORKER_TEST_LOG=str(wire))
    with (out/f"{name}.log").open("w") as log:
        args=[binary,"--realtime","--window",window,"--scale","1","--fps","30","--script",str(script),"--at",str(checkpoint),
              "--snap",str(out/f"{name}.png"),"--tree",str(out/f"{name}.json")]
        if name == "next":
            # All checkpoints stay at or before the paused Next capture.
            args.extend(["--tree-at","27.5,32.5,52.0,60.0"])
        elif name == "final":
            args.extend(["--tree-at","27.5,32.5,52.0,60.0,66.0,72.0,77.0,83.0"])
        subprocess.run(args,env=environment,stdout=log,stderr=subprocess.STDOUT,check=True)
    tree=json.loads((out/f"{name}.json").read_text())
    trace=[json.loads(line) for line in wire.read_text().splitlines()]
    if rect is not None and checkpoint >= 37.5:
        # Require both writes and both explicit Saves in THIS player or GM
        # replay; the separate Next renderer cannot establish held readiness.
        expected=["token.move","campaign.save","map.fog.paint","campaign.save"]
        sent=[row["method"] for row in trace if row["phase"]=="sent" and row["method"] in expected]
        acks=[row["method"] for row in trace if row["phase"]=="ack" and row["ok"] and row["method"] in expected]
        assert sent==acks==expected,(name,sent,acks)
        if name in ("next", "final"):
            first_pre=json.loads((out/f"{name}.0.json").read_text())
            first_post=json.loads((out/f"{name}.1.json").read_text())
            assert has(first_pre,"status","Token move committed; save to refresh player output."),"token move acknowledgement must render before first Save"
            assert has(first_pre,"dirty-indicator","UNSAVED CHANGES"),"token move must be dirty before first Save"
            assert has(first_post,"status","Campaign saved."),"first Save acknowledgement must render"
            assert not has(first_post,"dirty-indicator","UNSAVED CHANGES"),"first Save must clear dirty state"
            fog_pre=json.loads((out/f"{name}.2.json").read_text())
            fog_post=json.loads((out/f"{name}.3.json").read_text())
            assert has(fog_pre,"status","Fog changed in working map; save before publishing."),"fog acknowledgement must render before second Save"
            assert has(fog_pre,"dirty-indicator","UNSAVED CHANGES"),"fog edit must remain unsaved before second Save"
            assert has(fog_post,"status","Campaign saved."),"second Save must settle"
            assert not has(fog_post,"dirty-indicator","UNSAVED CHANGES"),"second Save must clear dirty state"
            assert [row["method"] for row in trace if row["phase"]=="sent" and row["method"] in expected][-2:]==["map.fog.paint","campaign.save"]
        if checkpoint < 69:
            assert not any(row["method"]=="presentation.resume" for row in trace),(name,trace)
    return (package, ids, tree)

def readback(package,ids):
    requests=[
        ("campaign.open",dict(path=str(package),expectedRevision=0)),
        ("token.list",dict(mapId=ids["map"])),
        ("workspace.status",{}),
        ("presentation.status",{}),
        ("presentation.live",{}),
    ]
    wire="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)
    rows=[json.loads(line) for line in subprocess.check_output([host,"run"],input=wire,text=True).splitlines()]
    assert all("result" in row for row in rows),rows
    return [row["result"] for row in rows]

def has(tree,key,text=None):
    return any(e.get("key")==key and (text is None or text in (e.get("text") or "")) for e in tree["elements"])

def point(tokens,token_id):
    t=next(t for t in tokens["tokens"] if t["id"]==token_id)
    return t["x"],t["y"]

def public_tree(tree,hidden):
    text=json.dumps(tree)
    for canary in ("PRIVATE_MAP_TITLE_CANARY","PRIVATE_MAP_TOKEN","PRIVATE_PIN_CANARY","PRIVATE_LOCATION_CANARY","PRIVATE_PIN_ID"):
        assert canary not in text,canary
    assert ("FOG_HIDDEN_CANARY" in text) != hidden
    assert has(tree,"public-name","Lantern Road") and has(tree,"public-map-raster")
    assert has(tree,"public-marker-label-0","Scout")

geometry = capture("geometry", "gm", 16.6)
rect = artwork_rect(geometry[2])
assert has(geometry[2], "presenter-status", "Paused")
preview = capture("preview", "gm", 19.5, rect)
assert artwork_rect(preview[2]) == rect
assert has(preview[2],"gm-map-canvas-image")
assert has(preview[2],"gm-map-canvas-preview-label","Verified preview")
assert has(preview[2],"status","no token moved yet")
_,tokens,_,_,_=readback(*preview[:2])
assert point(tokens,preview[1]["left"])==(.25,.35)
held=capture("held","player",66.5,rect)
public_tree(held[2],True)
nxt=capture("next","gm",66.5,rect)
assert has(nxt[2],"presenter-status","Paused")
assert has(nxt[2],"preview-mode","NEXT") and has(nxt[2],"gm-preview-marker-label-1","FOG_HIDDEN_CANARY")
resumed=capture("resumed","player",72.5,rect)
public_tree(resumed[2],False)
final=capture("final","gm",84.0,rect)
_,tokens,workspace,presenter,live=readback(*final[:2])
x,y=point(tokens,final[1]["left"])
assert abs(x-.4)<.01 and abs(y-.5)<.01,(x,y)
assert point(tokens,final[1]["right"])==(.75,.35)
assert has(final[2],"gm-map-canvas-image")
zoomed_rect=artwork_rect(final[2])
assert abs(zoomed_rect[2]-1.25*rect[2])<.02 and abs(zoomed_rect[3]-1.25*rect[3])<.02
assert workspace["persisted"]
assert workspace["state"]["working"]["tree"]["tabs"][-1]["position"]["camera"]=={"x":.5,"y":.5,"zoom":1.25}
assert live is None and presenter["status"]=="stopped"
assert presenter["live"]["title"]=="Lantern Road"
assert [m["label"] for m in presenter["live"]["markers"]]==["Scout","FOG_HIDDEN_CANARY"]

# A fresh ordinary GUI process must restore the focused map and actual
# zoom geometry from the accepted persisted workspace, without Play.
package=final[0]
events=[dict(t=.1,type="resize",dw=0,dh=340,dur=.2,window="gm"),
        dict(t=.35,type="tap",window="gm",key="open-path",hold=.03),
        dict(t=.5,type="type",window="gm",text=str(package),every=.01)]
t=len(str(package))*.01+1.1
events.append(dict(t=t,type="tap",window="gm",key="open-campaign",hold=.03))
script=work/"restore.json"
script.write_text(json.dumps(dict(events=events)))
with (out/"restore.log").open("w") as log:
    subprocess.run([binary,"--realtime","--window","gm","--scale","1","--script",str(script),"--at",str(t+1.4),
                    "--snap",str(out/"restore.png"),"--tree",str(out/"restore.json")],stdout=log,stderr=subprocess.STDOUT,check=True)
restored=json.loads((out/"restore.json").read_text())
assert has(restored,"gm-map-canvas-image")
assert abs(artwork_rect(restored)[2]-zoomed_rect[2])<.02
assert abs(artwork_rect(restored)[3]-zoomed_rect[3])<.02
assert any("1.25×" in (e.get("text") or "") for e in restored["elements"])
assert has(restored,"presenter-status","Stopped")

# Read back the independently persisted held checkpoint; its exact WebP pixel
# under the hidden region must be dark and its marker absent even after Save.
_,held_tokens,_,checkpoint,live=readback(*held[:2])
assert live is None and checkpoint["checkpointPaused"]
assert [m["label"] for m in checkpoint["live"]["markers"]]==["Scout"]
assert [m["label"] for m in checkpoint["next"]["markers"]]==["Scout","FOG_HIDDEN_CANARY"]
assert point(held_tokens,held[1]["left"])[0]>.39
hx,hy=point(held_tokens,held[1]["left"])
assert abs(hx-.4)<.01 and abs(hy-.5)<.01,(hx,hy)
def rgb(frame):
    url=frame["imageUrl"]
    assert url.startswith("data:image/webp;base64,")
    return Image.open(io.BytesIO(base64.b64decode(url.split(",",1)[1]))).convert("RGB").getpixel((340,190))
assert max(rgb(checkpoint["live"]))<40
assert rgb(checkpoint["next"])[0]>150 and rgb(checkpoint["next"])[2]>100
# Check the actual separately rendered player pixels, not merely DTO metadata.
for name,shown in [("held",False),("resumed",True)]:
    pixel=Image.open(out/f"{name}.png").convert("RGB").getpixel((520,350))
    assert (pixel[0]>150 and pixel[2]>100) == shown,(name,pixel)
print(f"Map UI, timed Save admissions, frozen public raster, marker privacy, movement and camera readback passed: {out}")
