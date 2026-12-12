#!/usr/bin/env python3
"""Actual Rune private note images: synthetic input, history, pixels, and CLI persistence."""
import base64
import hashlib
import io
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path
from PIL import Image

app = Path(__file__).resolve().parent.parent
host = Path(os.environ.get("CAMPAIGN_HOST", app.parent.parent / "target/debug/campaign")).resolve()
binary = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", app / "target/debug/campaign-native")).resolve()
out = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(tempfile.mkdtemp(prefix="note-images-"))
out.mkdir(parents=True, exist_ok=True)
work = Path(tempfile.mkdtemp(prefix="synthetic-note-images-", dir=out))
proxy = app / "scripts/worker-host-proxy.py"
OLD = (23, 175, 241, 255)
NEW = (229, 47, 151, 255)


def rpc(*requests):
    data = "".join(json.dumps(dict(method=m, params=p)) + "\n" for m, p in requests)
    rows = list(map(json.loads, subprocess.check_output([host, "run"], input=data, text=True).splitlines()))
    assert len(rows) == len(requests) and all("result" in row for row in rows), rows
    return [row["result"] for row in rows]


def png(path, color):
    Image.new("RGBA", (96, 48), color).save(path, format="PNG")
    return path.read_bytes()


old_bytes = png(work / "old.png", OLD)
new_path = work / "new.png"
new_bytes = png(new_path, NEW)
old_url = "data:image/png;base64," + base64.b64encode(old_bytes).decode()
prepared, = rpc(("asset.prepareImage", {"base64": base64.b64encode(new_bytes).decode()}))
new_url = prepared["dataUrl"]
assert (prepared["width"], prepared["height"]) == (96, 48)
asset_bytes = base64.b64decode(new_url.split(",", 1)[1])
asset_name = hashlib.sha256(asset_bytes).hexdigest() + ".webp"
asset_color = Image.open(io.BytesIO(asset_bytes)).convert("RGBA").getpixel((48, 24))


def note(value):
    return [{"type": "p", "children": [{"text": value}]}]


def seed(name):
    path = work / f"{name}.campaign"
    with subprocess.Popen([host, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as p:
        revision = serial = 0
        def edit(method, **params):
            nonlocal revision, serial
            serial += 1
            p.stdin.write(json.dumps(dict(jsonrpc="2.0", id=serial, method=method,
                                         params=dict(expectedRevision=revision, **params))) + "\n")
            p.stdin.flush()
            row = json.loads(p.stdout.readline())
            assert "result" in row, row
            result = row["result"]
            revision = result["revision"]
            return result
        edit("campaign.new", name="Private note images synthetic")
        npc = edit("npc.create", name="Paper scribe")["npc"]
        npc["notes"] = [
            {"type":"img", "url":old_url, "id":"keep-image", "width":180,
             "alt":"PRIVATE_ALT", "caption":[{"text":"PRIVATE_OLD_CAPTION","italic":True}],
             "children":[{"text":""}], "unknown":{"keep":[True,None]}},
            *note("PRIVATE NPC text"),
        ]
        npc["presentation"]["playerDescription"] = "A quiet scribe."
        npc = edit("npc.update", npcId=npc["id"], notes=npc["notes"], presentation=npc["presentation"])["npc"]
        session = edit("session.create", title="Private session", whereLeftOff=note("PRIVATE_SESSION"),
                       prep=note("PRIVATE_PREP_KEEP"), happened=note("PRIVATE_HISTORY_KEEP"),
                       summary=note("PRIVATE_SUMMARY_KEEP"))["session"]
        thread = edit("thread.create", title="Private thread")["thread"]
        thread["currentSituation"] = note("PRIVATE_THREAD")
        thread["gmPossibilities"] = note("PRIVATE_OTHER_KEEP")
        thread = edit("thread.update", thread=thread)["thread"]
        edit("campaign.save", path=str(path))
        p.stdin.close()
        assert p.wait(timeout=10) == 0
    return path, npc, session, thread


def readback(path, npc, session, thread):
    rows = rpc(("campaign.open", {"path":str(path),"expectedRevision":0}),
               ("npc.get", {"npcId":npc["id"]}), ("session.get", {"sessionId":session["id"]}),
               ("thread.get", {"threadId":thread["id"]}), ("presentation.npc", {"npcId":npc["id"]}),
               ("presentation.live", {}))
    public = json.dumps(rows[4])
    assert "PRIVATE_" not in public and old_url not in public and new_url not in public
    assert rows[5] is None
    return rows[1]["npc"], rows[2]["session"], rows[3]["thread"]


def element(tree,key):
    matches = [e for e in tree["elements"] if e.get("key") == key]
    assert len(matches) == 1, (key, matches)
    return matches[0]


def exists(tree,key):
    return any(e.get("key") == key for e in tree["elements"])


def pixels(tree, screen, key, color):
    rect = element(tree,key)["rect"]
    image = Image.open(screen).convert("RGBA")
    x,y,w,h = rect
    box = (max(0,int(x+2)),max(0,int(y+2)),min(image.width,int(x+w-2)),min(image.height,int(y+h-2)))
    assert box[2]>box[0] and box[3]>box[1], (key, rect)
    sampled = image.crop(box)
    data = sampled.get_flattened_data() if hasattr(sampled, "get_flattened_data") else sampled.getdata()
    matched = sum(all(abs(a-b)<=4 for a,b in zip(pixel,color)) for pixel in data)
    assert matched >= max(20, int(sampled.width*sampled.height*.6)), (key, color, rect, matched)


def run(name, owner):
    path,npc,session,thread = seed(name)
    assert readback(path,npc,session,thread) == (npc,session,thread)
    events=[]
    t=.35
    def tap(key,wait=.9):
        nonlocal t
        events.append(dict(t=t,type="tap",key=key,hold=.03,window="gm"))
        t+=wait
    def type_text(value):
        nonlocal t
        events.append(dict(t=t,type="type",text=value,every=0,window="gm"))
        t+=max(.7,len(value)*.025+.4)
    def select_all():
        nonlocal t
        events.append(dict(t=t,type="key",name="a",cmd=True,window="gm"))
        t+=.2
    def scroll(amount):
        nonlocal t
        events.append(dict(t=t,type="scroll",key="pane-2-viewport",dy=amount,dur=.35,window="gm"))
        t+=.7
    tap("open-path",.2); type_text(str(path)); tap("open-campaign",1.6)
    if owner=="npc":
        prefix="npc-notes"
        tap("npc-0",1.8); tap("npc-edit")
    elif owner=="session":
        prefix="session-whereLeftOff"
        tap("workspace-sessions"); tap("directory-2-story-0",1.4); tap("session-edit",1.1)
    else:
        prefix="thread-current"
        tap("workspace-threads"); tap("directory-2-story-0",1.4); tap("thread-edit",1.1); scroll(-420)
    tap(prefix+"-structure-toggle"); tap(prefix+"-select-block-0")
    if owner=="thread":
        scroll(-260)
    is_replace=owner=="npc"
    tap(prefix+("-image-replace-0" if is_replace else "-image-after-0"))
    dialog_at=None
    if is_replace:
        tap(prefix+"-image-browse",.8)
        dialog_at=round(t-.35,2)
        events.append(dict(t=t,type="file-dialog",path=str(new_path),window="gm"))
        t+=.9
        tap(prefix+"-image-browse",.7)
        events.append(dict(t=t,type="file-dialog-cancel",window="gm"))
        t+=.8
    else:
        tap(prefix+"-image-path",.2); type_text(str(new_path))
    tap(prefix+"-image-prepare",2.3)
    prepared_at=round(t-.3,2)
    # File preparation alone has not changed the document or enabled navigation.
    tap("workspace-sessions" if owner!="session" else "workspace-threads")
    held_at=round(t-.3,2)
    tap("draft-nav-cancel")
    tap(prefix+"-image-apply",2.3)
    inserted_at=round(t-.3,2)
    tap(prefix+"-structure-undo",1.9)
    undone_at=round(t-.3,2)
    tap(prefix+"-structure-redo",1.9)
    redone_at=round(t-.3,2)
    index=0 if is_replace else 1
    tap(f"{prefix}-leaf-{index}-p0",.2)
    select_all(); type_text(f"PRIVATE_{owner.upper()}_NEW_CAPTION")
    tap(prefix+"-structure-toggle")
    if owner=="thread":
        scroll(1600)
        tap("thread-apply",1.4)
    tap("save-campaign",2.8)
    if owner=="thread":
        tap("thread-edit",1.2)
        scroll(-420)
    script=work/f"{name}-events.json"
    script.write_text(json.dumps(dict(events=events)))
    samples=[prepared_at,held_at,inserted_at,undone_at,redone_at]
    if dialog_at is not None:
        samples.insert(0,dialog_at)
    frames=out/f"{name}-frames"
    args=[binary,"--realtime","--window","gm","--size","1800x2400","--fps","30","--scale","1",
          "--script",script,"--at",str(t),"--tree",out/f"{name}.json","--snap",out/f"{name}.png",
          "--tree-at",",".join(map(str,samples))]
    if is_replace:
        args.extend(["--out",frames,"--every","15"])
    env=dict(os.environ,CAMPAIGN_HOST=str(proxy),CAMPAIGN_REAL_HOST=str(host),
             CAMPAIGN_WORKER_TEST_MODE="pass-through",CAMPAIGN_WORKER_TEST_LOG=str(out/f"{name}-wire.jsonl"))
    env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    with (out/f"{name}.log").open("w") as log:
        subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True,timeout=450)
    trees=[json.loads((out/f"{name}.{i}.json").read_text()) for i in range(len(samples))]
    if is_replace:
        dialog=trees.pop(0)
        assert dialog["fileDialog"]["kind"]=="open" and dialog["fileDialog"]["filters"], dialog.get("fileDialog")
    prepared_tree,held_tree,changed_tree,undo_tree,redo_tree=trees
    tree=json.loads((out/f"{name}.json").read_text())
    assert exists(prepared_tree,prefix+"-image-panel") and exists(prepared_tree,prefix+"-image-apply"), "prepare not ready"
    assert element(prepared_tree,prefix+"-image-path")["text"]==str(new_path)
    assert exists(held_tree,prefix+"-image-panel") and exists(held_tree,prefix+"-image-apply"), "navigation escaped private draft"
    if not is_replace:
        assert not examples(prepared_tree,prefix,index)
    assert not exists(changed_tree,prefix+"-image-panel") and examples(changed_tree,prefix,index), "insert/replace not applied"
    assert (examples(undo_tree,prefix,0) if is_replace else not examples(undo_tree,prefix,index)), "undo did not restore"
    assert examples(redo_tree,prefix,index), "redo did not restore"
    if is_replace:
        def frame_at(second):
            available=sorted(frames.glob("frame_*.png"))
            target=round(second*30)
            frame=min(available,key=lambda p:abs(int(p.stem.split("_")[1])-target))
            assert abs(int(frame.stem.split("_")[1])-target)<=8
            return frame
        for tree_, time, expected_color in [(prepared_tree,prepared_at,OLD),(changed_tree,inserted_at,asset_color),
                                            (undo_tree,undone_at,OLD),(redo_tree,redone_at,asset_color)]:
            pixels(tree_,frame_at(time),f"{prefix}-image-{index}",expected_color)
    assert element(tree,f"{prefix}-leaf-{index}-p0").get("text") == f"PRIVATE_{owner.upper()}_NEW_CAPTION"
    assert not exists(tree,prefix+"-structure-error"), tree
    expected=[npc,session,thread]
    if is_replace:
        npc["notes"][0]["url"]=new_url
        npc["notes"][0]["caption"][0]["text"]="PRIVATE_NPC_NEW_CAPTION"
    else:
        target= session["whereLeftOff"] if owner=="session" else thread["currentSituation"]
        target.insert(1,{"type":"img","url":new_url,"caption":[{"text":f"PRIVATE_{owner.upper()}_NEW_CAPTION"}],"children":[{"text":""}]})
    assert readback(path,npc,session,thread) == tuple(expected)
    assert (path/"assets"/asset_name).read_bytes() == asset_bytes
    wire=list(map(json.loads,(out/f"{name}-wire.jsonl").read_text().splitlines()))
    assert all(r["ok"] for r in wire if r["phase"]=="ack"), wire
    sent=[r["method"] for r in wire if r["phase"]=="sent"]
    assert [m for m in sent if m in {"npc.update","session.update","thread.update"}]==[owner+".update"],sent
    assert sent.count("campaign.save")==1, sent
    description,=rpc(("system.describe",{}))
    assert set(sent) <= set(description["queries"]) | {"campaign.open","workspace.apply","campaign.save",owner+".update","recovery.autoCheckpoint"},sent
    assert not any(m.startswith("asset.") for m in sent),sent
    pixels(tree,out/f"{name}.png",f"{prefix}-image-{index}",asset_color)
    # Fresh native process: only saved verified package hydration, never the original filename.
    events=[]
    t=.35
    tap("open-path",.2); type_text(str(path));tap("open-campaign",2.1)
    if owner=="session":
        # Session defaults to read mode after a fresh open.
        pass
    elif owner=="thread":
        scroll(-420)
    script=work/f"{name}-reopen.json"
    script.write_text(json.dumps(dict(events=events)))
    environment=dict(os.environ,CAMPAIGN_HOST=str(host))
    environment.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    with (out/f"{name}-reopen.log").open("w") as log:
        subprocess.run([binary,"--realtime","--window","gm","--size","1800x2400","--fps","30","--scale","1",
                        "--script",script,"--at",str(t),"--tree",out/f"{name}-reopen.json","--snap",out/f"{name}-reopen.png"],
                       stdout=log,stderr=subprocess.STDOUT,env=environment,check=True,timeout=100)
    reopened=json.loads((out/f"{name}-reopen.json").read_text())
    # Both Session and Thread reopen as accepted, read-only notes.
    reopened_prefix={"session":"session-read-whereLeftOff","thread":"thread-read-current"}.get(owner,prefix)
    pixels(reopened,out/f"{name}-reopen.png",f"{reopened_prefix}-image-{index}",asset_color)
    assert "PRIVATE_"+owner.upper()+"_NEW_CAPTION" in json.dumps(reopened)
    print(f"{owner} private note image: exact history, one owner write, saved asset and fresh raster verified")


def examples(tree,prefix,index):
    return exists(tree,f"{prefix}-image-{index}") and exists(tree,f"{prefix}-leaf-{index}-p0")


for owner in ("npc","session","thread"):
    if len(sys.argv)>2 and owner != sys.argv[2]:
        continue
    run(owner,owner)
print(f"Private note imagery input, exact raw records, private rendering and saved readback verified: {out}")
