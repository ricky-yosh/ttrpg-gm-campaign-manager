#!/usr/bin/env python3
"""Actual native selected-beat private images on fresh synthetic packages only."""
import base64
import copy
import hashlib
import io
import json
import os
import shutil
import stat
import subprocess
import sys
import tempfile
from pathlib import Path
from PIL import Image
from workspace_scroll_audit import audit_session_scrolls

# Test-only proxy: real host receives each synthetic request exactly once;
# the recovery mode replaces only the already-accepted session.update result.
if os.environ.get("CAMPAIGN_BEAT_IMAGE_WIRE"):
    child = subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"], "serve"],
                             stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    try:
        with open(os.environ["CAMPAIGN_BEAT_IMAGE_WIRE"], "w", buffering=1) as log:
            for line in sys.stdin:
                request = json.loads(line)
                method = request["method"]
                log.write(json.dumps(dict(method=method, phase="sent",
                                          params=request["params"] if method in {"session.update","workspace.status","workspace.apply"} else None))+"\n")
                child.stdin.write(line); child.stdin.flush()
                response = child.stdout.readline()
                if not response: break
                reply = json.loads(response)
                if method=="session.update" and "result" in reply and os.environ.get("CAMPAIGN_BEAT_IMAGE_BAD_ACK"):
                    reply["result"] = {"unsupportedSyntheticAck": True}
                    response = json.dumps(reply)+"\n"
                sys.stdout.write(response); sys.stdout.flush()
                log.write(json.dumps(dict(method=method, phase="ack", ok="result" in reply, **({"result":reply.get("result")} if method in {"workspace.status","workspace.apply"} else {})))+"\n")
    finally:
        child.stdin.close()
        try: child.wait(timeout=5)
        except subprocess.TimeoutExpired: child.kill(); child.wait()
    sys.exit()

RECOVERY = "--recovery" in sys.argv
AUDIT_ONLY = "--audit-only" in sys.argv
APP = Path(__file__).resolve().parent.parent
HOST = Path(os.environ.get("CAMPAIGN_HOST", APP.parent.parent / "target/debug/campaign")).resolve()
BIN = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(tempfile.mkdtemp(prefix="beat-images-"))
if AUDIT_ONLY:
    # Retrospective audits must not mutate a completed historical run. In
    # particular, opening a package may checkpoint workspace preferences,
    # and source-image removal must concern disposable fixture copies only.
    recorded_out=OUT
    assert recorded_out.is_dir() and not any(part.endswith(".campaign") for part in recorded_out.parts)
    workdirs=[p for p in recorded_out.glob("synthetic-beat-images-*") if p.is_dir() and not p.is_symlink()]
    assert len(workdirs)==1
    recorded_work=workdirs[0]
    recorded_new_path=recorded_work/"new.png"
    source_package=recorded_work/"Synthetic beats.campaign"

    def regular_file(path):
        assert stat.S_ISREG(path.lstat().st_mode),path
        return path

    def regular_tree(path):
        assert stat.S_ISDIR(path.lstat().st_mode),path
        for entry in path.rglob("*"):
            mode=entry.lstat().st_mode
            assert stat.S_ISDIR(mode) or stat.S_ISREG(mode),entry
        return path

    recorded_seed=json.loads(regular_file(recorded_out/"seed.json").read_text())
    assert recorded_seed["campaign"]["name"]=="Synthetic private beat images"
    assert recorded_seed["presenter"]["campaignId"]==recorded_seed["campaign"]["id"]
    regular_file(recorded_out/"edit-wire.jsonl")
    regular_tree(source_package)
    regular_tree(recorded_out/"edit-frames")

    # A separate temporary directory is outside the historical case tree
    # (and therefore cannot duplicate its logs in case-level audits).
    # No source package is ever opened.
    OUT=Path(tempfile.mkdtemp(prefix="beat-images-retrospective-"))
    WORK=OUT/recorded_work.name
    WORK.mkdir(mode=0o700)
    shutil.copytree(source_package,WORK/source_package.name)
    for source_name in ("old.png","new.png","other.png"):
        source=recorded_work/source_name
        assert not source.is_symlink(),source
        if not source.exists():
            # An earlier historical audit may have already moved its input
            # images into the preserved originals folder. Read/copy only.
            preserved=recorded_out/"audited-source-originals"
            assert stat.S_ISDIR(preserved.lstat().st_mode),preserved
            source=preserved/source_name
        shutil.copy2(regular_file(source),WORK/source_name)
    for name in ("seed.json","edit-wire.jsonl"):
        shutil.copy2(regular_file(recorded_out/name),OUT/name)
    for index in range(9 if RECOVERY else 8):
        name=f"edit.{index}.json"
        shutil.copy2(regular_file(recorded_out/name),OUT/name)
    shutil.copytree(recorded_out/"edit-frames",OUT/"edit-frames")
    manifest={str(p.relative_to(OUT)):hashlib.file_digest(p.open("rb"),"sha256").hexdigest()
              for p in sorted(OUT.rglob("*")) if p.is_file()}
    (OUT/"audit-input-digests.json").write_text(json.dumps(dict(
        mode="retrospective historical edit evidence plus fresh clone reopen",
        recordedRoot=str(recorded_out),recordedWork=str(recorded_work),
        reopenHostSha256=hashlib.file_digest(HOST.open("rb"),"sha256").hexdigest(),
        reopenNativeSha256=hashlib.file_digest(BIN.open("rb"),"sha256").hexdigest(),
        verifierSha256=hashlib.file_digest(Path(__file__).open("rb"),"sha256").hexdigest(),
        copiedInputSha256=manifest),indent=2))
else:
    OUT.mkdir(parents=True, exist_ok=True)
    WORK = Path(tempfile.mkdtemp(prefix="synthetic-beat-images-", dir=OUT))
    recorded_new_path=WORK/"new.png"
PACKAGE = WORK / "Synthetic beats.campaign"
OLD = (23, 175, 241, 255)
NEW = (229, 47, 151, 255)
OTHER = (44, 206, 100, 255)
BEAT = " exact beat "
OTHER_BEAT = " different beat "
PREFIX = "session-beats-notes"
FPS = 15


def rpc(*requests):
    data = "".join(json.dumps(dict(method=m, params=p)) + "\n" for m, p in requests)
    rows = list(map(json.loads, subprocess.check_output([HOST, "run"], input=data, text=True).splitlines()))
    assert len(rows) == len(requests) and all("result" in row for row in rows), rows
    return [row["result"] for row in rows]


def image_file(name, color):
    path = WORK / name
    if AUDIT_ONLY:
        assert not path.is_symlink() and path.is_file()
        with Image.open(path) as im:
            assert im.size==(96,48) and im.convert("RGBA").getpixel((48,24))==color
    else:
        Image.new("RGBA", (96, 48), color).save(path, format="PNG")
    return path, path.read_bytes()


def inline(raw):
    return "data:image/png;base64," + base64.b64encode(raw).decode()


_, old_bytes = image_file("old.png", OLD)
new_path, new_bytes = image_file("new.png", NEW)
_, other_bytes = image_file("other.png", OTHER)
old_url, other_url = inline(old_bytes), inline(other_bytes)
prepared, = rpc(("asset.prepareImage", {"base64": base64.b64encode(new_bytes).decode()}))
new_url = prepared["dataUrl"]
assert (prepared["width"], prepared["height"]) == (96, 48)
asset_bytes = base64.b64decode(new_url.split(",", 1)[1])
asset_name = hashlib.sha256(asset_bytes).hexdigest() + ".webp"
asset_color = Image.open(io.BytesIO(asset_bytes)).convert("RGBA").getpixel((48, 24))


def note(value):
    return [{"type": "p", "children": [{"text": value}]}]


def image(url, caption):
    return {"type": "img", "url": url, "id": "keep-image", "width": 180,
            "alt": "PRIVATE_ALT", "caption": [{"text": caption, "italic": True}],
            "children": [{"text": ""}], "unknown": {"keep": [True, None]}}


def beat(i, title, notes):
    return {"id": i, "title": title, "status": "planned", "notes": notes}


if not AUDIT_ONLY:
    with subprocess.Popen([HOST, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as p:
        revision = serial = 0
        def call(method, **params):
            global revision, serial
            serial += 1
            p.stdin.write(json.dumps(dict(jsonrpc="2.0", id=serial, method=method, params=params)) + "\n")
            p.stdin.flush()
            row = json.loads(p.stdout.readline())
            assert "result" in row, row
            result = row["result"]
            if isinstance(result, dict):
                revision = result.get("revision", revision)
            return result
        def edit(method, **params):
            return call(method, expectedRevision=revision, **params)
        edit("campaign.new", name="Synthetic private beat images")
        npc = edit("npc.create", name="Public scribe")["npc"]
        npc["presentation"]["playerDescription"] = "A quiet scribe."
        edit("npc.update", npcId=npc["id"], presentation=npc["presentation"])
        loc = edit("location.create", name="Harbor")["location"]
        session = edit("session.create", title="Private session", whereLeftOff=note("PRIVATE_TOP"),
                       prep=note("PRIVATE_PREP"), happened=note("PRIVATE_HAPPENED"), summary=note("PRIVATE_SUMMARY"),
                       beats=[beat(BEAT, "Retained beat", [image(old_url, "PRIVATE_OLD_CAPTION"), *note("PRIVATE_RETAINED"),
                                                           {"type":"customWidget","children":[{"text":"PRIVATE_OPAQUE"}],"future":{"keep":True}}]),
                              beat(OTHER_BEAT, "Different beat", [image(other_url,"PRIVATE_OTHER_CAPTION")])],
                       links=[{"kind":"npc","targetId":npc["id"],"label":"PRIVATE_LINK"}])["session"]
        other = edit("session.create", title="Other session", beats=[beat(BEAT, "Same ID other session", [image(other_url,"PRIVATE_COMPOSITE")])])["session"]
        place = {"kind": "location", "locationId": loc["id"]}
        edit("session.beat.setPlace",sessionId=session["id"],beatId=BEAT,place=place)
        edit("session.visit.record",sessionId=session["id"],place=place,note="PRIVATE_VISIT")
        thread = edit("thread.create",title="Historical origin")["thread"]
        thread["originRef"] = {"kind":"beat","sessionId":session["id"],"beatId":BEAT}
        thread = edit("thread.update",thread=thread)["thread"]
        edit("record.archive",target={"kind":"thread","id":thread["id"]})
        edit("campaign.save",path=str(PACKAGE))
        def presenter(method, **params):
            status = call("presentation.status")
            return call(method,campaignId=status["campaignId"],expectedPresentationRevision=status["presentationRevision"],**params)
        presenter("presentation.stage",selection={"kind":"npc","npcId":npc["id"]})
        presenter("presentation.play")
        presenter("presentation.pause")
        ws=call("workspace.status")
        call("workspace.apply",campaignId=ws["campaignId"],expectedWorkspaceRevision=ws["workspaceRevision"],action={"kind":"open","destination":{"kind":"record","recordKind":"session","recordId":session["id"]}})
        p.stdin.close()
        assert p.wait(timeout=10)==0

    OPEN = ("campaign.open", {"path":str(PACKAGE),"expectedRevision":0})
    _, initial, selected, held, live = rpc(OPEN, ("campaign.inspect",{}), ("session.get",{"sessionId":session["id"]}), ("presentation.status",{}), ("presentation.live",{}))
    baseline = initial["campaign"]
    session = selected["session"]
    assert held["status"]=="stopped" and held["checkpointPaused"] is True and live is None
    (OUT/"seed.json").write_text(json.dumps(dict(campaign=baseline,presenter=held),indent=2))

else:
    seed=json.loads((OUT/"seed.json").read_text())
    baseline,held=seed["campaign"],seed["presenter"]
    npc=next(n for n in baseline["npcs"] if n["name"]=="Public scribe")
    session=next(x for x in baseline["sessions"] if x["title"]=="Private session")
    OPEN=("campaign.open",{"path":str(PACKAGE),"expectedRevision":0})
    assert held["status"]=="stopped" and held["checkpointPaused"] is True


def element(tree,key):
    matches=[e for e in tree["elements"] if e.get("key")==key]
    assert len(matches)==1,(key,matches)
    return matches[0]


def exists(tree,key):
    return any(e.get("key")==key for e in tree["elements"])


def pixels(tree, screen, key, color):
    x,y,w,h=element(tree,key)["rect"]
    raster=Image.open(screen).convert("RGBA")
    box=(max(0,int(x+2)),max(0,int(y+2)),min(raster.width,int(x+w-2)),min(raster.height,int(y+h-2)))
    assert box[2]>box[0] and box[3]>box[1],(key,box)
    sample=raster.crop(box)
    matched=sum(all(abs(a-b)<=4 for a,b in zip(pixel,color)) for pixel in (sample.get_flattened_data() if hasattr(sample, "get_flattened_data") else sample.getdata()))
    assert matched>=max(20,int(sample.width*sample.height*.6)),(key,color,box,matched)


class Journey:
    def __init__(self):
        self.events=[]
        self.t=.4
    def tap(self,key,wait=.9):
        self.events.append(dict(t=round(self.t,2),type="tap",key=key,hold=.09,window="gm"));self.t+=wait
    def typ(self,value):
        self.events.append(dict(t=round(self.t,2),type="type",text=value,every=0,window="gm"));self.t+=max(.8,len(value)*.025+.4)
    def replace(self,key,value):
        self.tap(key,.3)
        self.events.append(dict(t=round(self.t,2),type="key",name="a",cmd=True,window="gm"));self.t+=.3
        self.typ(value)
    def scroll(self,dy):
        self.events.append(dict(t=round(self.t,2),type="scroll",key="pane-2-viewport",dy=dy,dur=.6,window="gm"));self.t+=1
    def open(self):
        self.tap("open-path",.2);self.typ(str(PACKAGE));self.tap("open-campaign",2.3)
        self.tap("session-edit",1.2);self.tap("session-beats-row-0",1.7)
        self.scroll(-900)
    def time(self):
        return round(self.t-.3,2)
    def run(self,name,samples,proxy=False):
        script=WORK/f"{name}-events.json";script.write_text(json.dumps(dict(events=self.events)))
        args=[BIN,"--realtime","--window","gm","--size","1600x2100","--fps",str(FPS),"--scale","1",
              "--script",script,"--at",str(self.t),"--tree",OUT/f"{name}.json","--snap",OUT/f"{name}.png"]
        if samples:
            args.extend(["--tree-at",",".join(map(str,samples)),"--out",OUT/f"{name}-frames","--every","8"])
        env=dict(os.environ,CAMPAIGN_HOST=str(HOST))
        env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
        if proxy:
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_REAL_HOST=str(HOST),
                       CAMPAIGN_BEAT_IMAGE_WIRE=str(OUT/f"{name}-wire.jsonl"))
            env.pop("CAMPAIGN_BEAT_IMAGE_BAD_ACK",None)
            if RECOVERY:
                env["CAMPAIGN_BEAT_IMAGE_BAD_ACK"]="1"
        with (OUT/f"{name}.log").open("w") as log:
            subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True,timeout=220)
        return [json.loads((OUT/f"{name}.{i}.json").read_text()) for i in range(len(samples))]

j=Journey();j.open()
# Select the exact beat's existing image, then explicitly prepare a replacement.
j.tap(PREFIX+"-structure-toggle");j.tap(PREFIX+"-select-block-0")
j.scroll(-650);j.tap(PREFIX+"-image-replace-0");j.tap(PREFIX+"-image-path",.2);j.typ(str(new_path))
j.tap(PREFIX+"-image-prepare",2.3);prepared_at=j.time()
# A pending image draft prevents selecting/removing a different beat or saving the owner.
j.scroll(1000);j.tap("session-beats-row-1");j.tap("session-apply");held_at=j.time()
j.scroll(-1000);j.tap(PREFIX+"-image-apply",2.3);applied_at=j.time()
j.tap(PREFIX+"-structure-undo",2.1);undo_at=j.time()
j.tap(PREFIX+"-structure-redo",2.1);redo_at=j.time()
j.replace(PREFIX+"-leaf-0-p0","PRIVATE_REPLACED_CAPTION")
# Insert a second image after the original block, and edit its caption.
j.tap(PREFIX+"-select-block-0");j.tap(PREFIX+"-image-after-0");j.tap(PREFIX+"-image-path",.2);j.typ(str(new_path));j.tap(PREFIX+"-image-prepare",2.2);j.tap(PREFIX+"-image-apply",2.2)
j.replace(PREFIX+"-leaf-1-p0","PRIVATE_INSERTED_CAPTION")
j.tap(PREFIX+"-structure-toggle");inserted_at=j.time()
# Change selected beat only after the image draft is committed locally.
j.scroll(1000);j.tap("session-beats-row-1",2.1);j.scroll(-900);other_at=j.time()
j.scroll(1000);j.tap("session-beats-row-0",2.1);j.scroll(-900);back_at=j.time()
j.scroll(1600);j.tap("session-apply",2.0)
samples=[prepared_at,held_at,applied_at,undo_at,redo_at,inserted_at,other_at,back_at]
if RECOVERY:
    j.tap("refresh-host",2.5)
    retained_at=j.time()
    samples.append(retained_at)
    j.tap("discard-record-recovery",1.5)
else:
    j.tap("story-history-undo",1.5);j.tap("story-history-redo",1.5)
j.tap("save-campaign",2.8)
trees=[json.loads((OUT/f"edit.{i}.json").read_text()) for i in range(len(samples))] if AUDIT_ONLY else j.run("edit",samples,True)


def frame_at(second):
    files=sorted((OUT/"edit-frames").glob("frame_*.png"))
    target=round(second*FPS)
    frame=min(files,key=lambda p:abs(int(p.stem.split("_")[1])-target))
    assert abs(int(frame.stem.split("_")[1])-target)<=4
    return frame

before,pending,changed,undone,redone,inserted,other_tree,back=trees[:8]
assert exists(before,PREFIX+"-image-panel") and exists(before,PREFIX+"-image-apply")
assert element(before,PREFIX+"-image-path")["text"]==str(recorded_new_path)
assert exists(pending,PREFIX+"-image-panel") and element(pending,"session-beats-title")["text"]=="Retained beat"
assert "Insert or discard the selected beat image draft" in json.dumps(pending)
for tree,time,color in [(before,prepared_at,OLD),(changed,applied_at,asset_color),(undone,undo_at,OLD),(redone,redo_at,asset_color),(inserted,inserted_at,asset_color),(other_tree,other_at,OTHER),(back,back_at,asset_color)]:
    pixels(tree,frame_at(time),PREFIX+"-image-0",color)
assert element(inserted,PREFIX+"-leaf-0-p0")["text"]=="PRIVATE_REPLACED_CAPTION"
assert element(inserted,PREFIX+"-leaf-1-p0")["text"]=="PRIVATE_INSERTED_CAPTION"
assert element(other_tree,PREFIX+"-leaf-0-p0")["text"]=="PRIVATE_OTHER_CAPTION"
assert not exists(other_tree,PREFIX+"-image-1")
assert exists(back,PREFIX+"-image-1")
assert not exists(changed,PREFIX+"-image-panel")
if RECOVERY:
    retained=trees[8]
    assert "Retained ordered private beats" in json.dumps(retained)
    assert "PRIVATE_REPLACED_CAPTION" in json.dumps(retained) and "PRIVATE_INSERTED_CAPTION" in json.dumps(retained)
    assert json.dumps(retained).count("Embedded raster") >= 2
    assert not any(e.get("key","").startswith("retained-session-") and e.get("key","").endswith(("-image-0","-image-1"))
                   for e in retained["elements"]), "recovery must not mount retained private rasters"


wire=list(map(json.loads,(OUT/"edit-wire.jsonl").read_text().splitlines()))
assert all(r["ok"] for r in wire if r["phase"]=="ack"),wire
sent=[r["method"] for r in wire if r["phase"]=="sent"]
assert sent.count("session.update")==1 and sent.count("campaign.save")==1
assert sent.count("history.undo")==int(not RECOVERY) and sent.count("history.redo")==int(not RECOVERY)
methods,=rpc(("system.describe",{}))
scrolls=audit_session_scrolls(wire,baseline["id"],session["id"])
assert set(sent)<=set(methods["queries"])|{"campaign.open","session.update","campaign.save","history.undo","history.redo","workspace.apply","recovery.autoCheckpoint"},sent
assert not any(m.startswith("asset.") for m in sent)
expected=copy.deepcopy(session)
expected["beats"][0]["notes"][0]["url"]=new_url
expected["beats"][0]["notes"][0]["caption"][0]["text"]="PRIVATE_REPLACED_CAPTION"
expected["beats"][0]["notes"].insert(1,{"type":"img","url":new_url,"caption":[{"text":"PRIVATE_INSERTED_CAPTION"}],"children":[{"text":""}]})
submitted=next(r["params"]["session"] for r in wire if r["phase"]=="sent" and r["method"]=="session.update")
assert submitted==expected
_, after, actual, checkpoint, live, public = rpc(OPEN,("campaign.inspect",{}),("session.get",{"sessionId":session["id"]}),("presentation.status",{}),("presentation.live",{}),("presentation.npc",{"npcId":npc["id"]}))
assert actual["session"]==expected,(actual,expected)
whole=copy.deepcopy(baseline);whole["updatedAt"]=after["campaign"]["updatedAt"]
whole["sessions"]=[expected if s["id"]==session["id"] else s for s in whole["sessions"]]
assert whole==after["campaign"]
assert (PACKAGE/"assets"/asset_name).read_bytes()==asset_bytes
for field in ("campaignId","checkpointPaused","live","liveSelection","next","nextSelection"):
    assert checkpoint[field]==held[field],field
assert checkpoint["status"]=="stopped" and live is None
assert "PRIVATE_" not in json.dumps(public) and "PRIVATE_" not in json.dumps(checkpoint)
assert new_url not in json.dumps(public) and new_url not in json.dumps(checkpoint)
(OUT/"readback.json").write_text(json.dumps(dict(campaign=after["campaign"],checkpoint=checkpoint,live=live),indent=2))
# Remove only the generated synthetic source PNGs, never package assets.
for source_name in ("old.png", "new.png", "other.png"):
    (WORK/source_name).unlink()
# Fresh process decodes the saved managed bytes; the selected beat is authored only in Edit mode.
r=Journey();r.open();r.run("reopen",[],False)
reopened=json.loads((OUT/"reopen.json").read_text())
pixels(reopened,OUT/"reopen.png",PREFIX+"-image-0",asset_color)
pixels(reopened,OUT/"reopen.png",PREFIX+"-image-1",asset_color)
assert element(reopened,PREFIX+"-leaf-0-p0")["text"]=="PRIVATE_REPLACED_CAPTION"
assert element(reopened,PREFIX+"-leaf-1-p0")["text"]=="PRIVATE_INSERTED_CAPTION"
if AUDIT_ONLY:
    print(f"PASS retrospective recorded beat-image edit evidence + fresh disposable clone raster reopen (not a fresh complete edit journey), {scrolls} exact position-only checkpoints: {OUT}")
else:
    print(f"PASS selected private beat image replacement/insertion/Undo/Redo, exact saved composite owner and fresh raster ({'recovery' if RECOVERY else 'normal'}), {scrolls} exact position-only checkpoints: {OUT}")
