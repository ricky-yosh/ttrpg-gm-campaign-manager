#!/usr/bin/env python3
"""Synthetic native NPC private narrative/reference + combined owner draft proof."""
import base64
import hashlib
import io
import json
import os
import subprocess
from shutil import copy2
import sys
import tempfile
from pathlib import Path

# Owned, passive synthetic host proxy. Fault mode changes only one received
# acknowledgement after the real host commits; never retries or writes itself.
if os.environ.get("CAMPAIGN_NPC_REFERENCE_PROXY"):
    mode = os.environ["CAMPAIGN_NPC_REFERENCE_PROXY"]
    assert mode in {"pass", "bad-ack"}
    child = subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"], "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    try:
        with open(os.environ["CAMPAIGN_NPC_REFERENCE_WIRE"], "w", buffering=1) as log:
            for line in sys.stdin:
                req = json.loads(line)
                log.write(json.dumps({"phase":"sent","method":req["method"],"params":req.get("params")})+"\n")
                child.stdin.write(line); child.stdin.flush()
                response = child.stdout.readline()
                if not response:
                    break
                row = json.loads(response)
                log.write(json.dumps({"phase":"ack","method":req["method"],"ok":"result" in row,"result":row.get("result")})+"\n")
                if mode == "bad-ack" and req["method"] == "npc.update" and "result" in row:
                    row["result"]["npc"]["presentation"]["gmReference"]["voice"] = "SYNTHETIC_WRONG_ACK"
                    response = json.dumps(row)+"\n"
                    log.write(json.dumps({"phase":"malformed","method":"npc.update"})+"\n")
                sys.stdout.write(response); sys.stdout.flush()
    except BrokenPipeError:
        pass
    finally:
        child.stdin.close()
        try:
            child.wait(timeout=5)
        except subprocess.TimeoutExpired:
            child.kill(); child.wait()
    sys.exit(0)

from PIL import Image

APP = Path(__file__).resolve().parent.parent
HOST = Path(os.environ.get("CAMPAIGN_HOST",APP.parent.parent/"target/debug/campaign")).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN",APP/"target/debug/campaign-native")).resolve()
OUT = Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="private-reference-"))
OUT.mkdir(parents=True,exist_ok=True)
WORK = Path(tempfile.mkdtemp(prefix="synthetic-reference-",dir=OUT))
CASE = sys.argv[2] if len(sys.argv)>2 else "all"
assert CASE in {"all","combined","unknown","recovery"}


def rpc(*requests):
    rows=list(map(json.loads,subprocess.check_output([HOST,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests),text=True).splitlines()))
    assert len(rows)==len(requests) and all("result" in row for row in rows),rows
    return [r["result"] for r in rows]


def png(name,color):
    path=WORK/name
    Image.new("RGBA",(64,32),color).save(path,format="PNG")
    return path,"data:image/png;base64,"+base64.b64encode(path.read_bytes()).decode()


note_path,note_url=png("private-art.png",(228,47,152,255))
_,banner_url=png("banner.png",(50,155,72,255))
_,portrait_url=png("portrait.png",(25,95,204,255))
_,token_url=png("token.png",(181,112,58,255))
prepared,=rpc(("asset.prepareImage",{"base64":base64.b64encode(note_path.read_bytes()).decode()}))
prepared_url=prepared["dataUrl"]
asset_bytes=base64.b64decode(prepared_url.split(",",1)[1])
asset_name=hashlib.sha256(asset_bytes).hexdigest()+".webp"
asset_color=Image.open(io.BytesIO(asset_bytes)).convert("RGBA").getpixel((32,16))


def seed(name):
    path=WORK/f"{name}.campaign"
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child:
        serial=revision=0
        def edit(method,**params):
            nonlocal serial,revision
            serial+=1
            child.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=dict(expectedRevision=revision,**params)))+"\n")
            child.stdin.flush()
            row=json.loads(child.stdout.readline())
            assert "result" in row,row
            revision=row["result"]["revision"]
            return row["result"]
        edit("campaign.new",name="Synthetic NPC reference")
        known=edit("npc.create",name="A Archivist")["npc"]
        unknown=edit("npc.create",name="B Historian")["npc"]
        known["notes"]=[{"type":"p","children":[{"text":"PRIVATE_NOTE_ORIGINAL","futureMark":{"keep":True}}]},
                        {"type":"customWidget","children":[{"text":"PRIVATE_OPAQUE_NOTE"}],"future":{"keep":[0,False,None]}}]
        p=known["presentation"]
        p["playerDescription"]="Original public sentence"
        p["gmReference"]["background"]="Original private story"
        p["gmReference"]["secrets"]="PRIVATE_SECRET_ORIGINAL"
        p["gmReference"]["allies"]="Private free text"
        p["relationships"]=[{"targetId":unknown["id"],"label":"PRIVATE_LINK_KEEP"}]
        p["banner"]={"type":"img","url":banner_url}
        p["portrait"]={"type":"img","url":portrait_url}
        p["statblock"]["tokenImage"]={"type":"img","url":token_url}
        p["statblock"]["data"]={"name":"Archivist reference","alignment":"Original alignment","languages":"Old tongue",
                                  "futureData":{"keep":[0,False,None,"PRIVATE_OPAQUE_REFERENCE"]},
                                  "legacyNumber":17,"legacyGroup":[{"description":"Retained historical text"}]}
        known=edit("npc.update",npcId=known["id"],presentation=p,notes=known["notes"])["npc"]
        unknown["presentation"]["gmReference"]["background"]="PRIVATE_FUTURE_ORIGINAL"
        unknown["presentation"]["statblock"]["fieldSetId"]="future-fiction"
        unknown["presentation"]["statblock"]["fieldSetVersion"]=2
        unknown["presentation"]["statblock"]["data"]={"name":"Unknown field-set value","custom":{"keep":[None,False,0,"PRIVATE_FUTURE_DATA"]}}
        unknown=edit("npc.update",npcId=unknown["id"],presentation=unknown["presentation"],notes=unknown["notes"])["npc"]
        edit("campaign.save",path=str(path))
        child.stdin.close(); assert child.wait(timeout=10)==0
    return path,known,unknown


def readback(path, known, unknown):
    opened,a,b,public,live=rpc(("campaign.open",{"path":str(path),"expectedRevision":0}),
        ("npc.get",{"npcId":known["id"]}),("npc.get",{"npcId":unknown["id"]}),
        ("presentation.npc",{"npcId":known["id"]}),("presentation.live",{}))
    public_text=json.dumps(public)
    assert "PRIVATE_" not in public_text and prepared_url not in public_text and banner_url not in public_text and token_url not in public_text
    assert public["portraitUrl"]==portrait_url and live is None
    assert a["npc"]==known and b["npc"]==unknown,(a,b,known,unknown)
    assert opened["campaign"]["npcs"]==[known,unknown]
    assert public["description"]==known["presentation"]["playerDescription"],public
    return opened


def el(tree,key):
    matches=[e for e in tree["elements"] if e.get("key")==key]
    assert len(matches)==1,(key,matches)
    return matches[0]


def exists(tree,key):
    return any(e.get("key")==key for e in tree["elements"])


def content(tree):
    return json.dumps(tree["elements"],ensure_ascii=False)


def raster(tree,screen,key,color):
    x,y,w,h=el(tree,key)["rect"]
    img=Image.open(screen).convert("RGBA")
    box=(max(0,int(x+2)),max(0,int(y+2)),min(img.width,int(x+w-2)),min(img.height,int(y+h-2)))
    assert box[2]>box[0] and box[3]>box[1]
    crop=img.crop(box)
    pixels=crop.get_flattened_data() if hasattr(crop,"get_flattened_data") else crop.getdata()
    assert sum(all(abs(a-b)<=4 for a,b in zip(pixel,color)) for pixel in pixels)>crop.width*crop.height*.6


def run(case):
    path,known,unknown=seed(case)
    before=readback(path,known,unknown)
    events=[]; samples={}; t=.35
    def tap(key,wait=.8):
        nonlocal t
        events.append(dict(t=t,type="tap",key=key,hold=.03,window="gm"));t+=wait
    def replace(key,value):
        nonlocal t
        tap(key,.2)
        events.append(dict(t=t,type="key",name="a",cmd=True,window="gm"));t+=.2
        events.append(dict(t=t,type="type",text=value,every=0,window="gm"));t+=max(.7,len(value)*.025+.3)
    def enter(key,value):
        nonlocal t
        tap(key,.2);events.append(dict(t=t,type="type",text=value,every=0,window="gm"));t+=max(.7,len(value)*.025+.3)
    def sample(name):
        samples[name]=round(t-.25,2)
    def scroll(amount):
        nonlocal t
        events.append(dict(t=t,type="scroll",key="pane-2-viewport",dy=amount,dur=.35,window="gm"));t+=.7
    enter("open-path",str(path));tap("open-campaign",1.5);tap("npc-1" if case=="unknown" else "npc-0",1.5)
    sample("read")
    if case=="unknown":
        t+=.4;sample("unknown")
    tap("npc-edit")
    if case=="combined":
        replace("description-field","Updated public sentence")
        replace("npc-notes-leaf-0-c0","PRIVATE_NOTE_CHANGED")
        tap("npc-notes-structure-toggle")
        tap("npc-notes-select-block-0")
        tap("npc-notes-image-after-0")
        enter("npc-notes-image-path",str(note_path))
        tap("npc-notes-image-prepare",1.8)
        tap("npc-notes-image-apply",1.8)
        enter("npc-notes-leaf-1-p0","PRIVATE_IMAGE_CAPTION")
        tap("npc-notes-structure-toggle")
    elif case=="recovery":
        replace("description-field","UNSUBMITTED_PUBLIC")
        replace("npc-notes-leaf-0-c0","PRIVATE_RETAINED_NOTE")
    scroll(2500)
    if case=="combined":
        replace("npc-reference-gm-background","PRIVATE_NEW_BACKGROUND")
        replace("npc-reference-gm-secrets","PRIVATE_NEW_SECRET")
        replace("npc-reference-stat-languages","Invented language")
        sample("tagged")
    else:
        tap("npc-reference-narrative-optional")
        replace("npc-reference-gm-voice","PRIVATE_FUTURE_VOICE" if case=="unknown" else "PRIVATE_RETAINED_VOICE")
    t+=4.0  # allow the exact private automatic checkpoint to settle
    tap("workspace-threads")
    sample("dirty")
    tap("draft-nav-cancel")
    # Explicit ordinary Apply and separate Save; recovery faults happen before
    # the Save can run, and the retained draft is inspected without Refresh.
    tap("apply",2.6)
    sample("applied")
    if case!="recovery":
        tap("save-campaign",2.1)
        sample("saved")
        # On a normal accepted owner, read view after Apply; edit then discard
        # through the same ordinary NPC owner control, no host mutation.
        if case=="unknown":
            tap("npc-edit")
            # Voice is now populated from the preceding saved edit.
            replace("npc-reference-gm-voice","PRIVATE_DISCARDED")
            tap("discard",1.0)
    script=WORK/f"{case}-events.json"
    script.write_text(json.dumps(dict(events=events)))
    wire=OUT/f"{case}-wire.jsonl"
    env=dict(os.environ,CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_REAL_HOST=str(HOST),
             CAMPAIGN_NPC_REFERENCE_PROXY="bad-ack" if case=="recovery" else "pass",CAMPAIGN_NPC_REFERENCE_WIRE=str(wire))
    env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    args=[NATIVE,"--realtime","--window","gm","--size","1800x2400","--fps","30","--scale","1",
          "--script",script,"--at",str(t),"--tree",OUT/f"{case}.json","--snap",OUT/f"{case}.png",
          "--tree-at",",".join(map(str,samples.values()))]
    if case in ("combined","unknown"):
        args.extend(["--out",OUT/f"{case}-frames","--every","30"])
    with (OUT/f"{case}.log").open("w") as log:
        subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True,timeout=480)
    trees={k:json.loads((OUT/f"{case}.{i}.json").read_text()) for i,k in enumerate(samples)}
    final=json.loads((OUT/f"{case}.json").read_text())
    if case in ("combined","unknown"):
        sample_name="tagged" if case=="combined" else "unknown"
        frame_target=round(trees[sample_name]["t"]*30)
        frames=(OUT/f"{case}-frames").glob("frame_*.png")
        frame=min(frames,key=lambda p:abs(int(p.stem.split("_")[1])-frame_target))
        assert abs(int(frame.stem.split("_")[1])-frame_target)<=15
        copy2(frame,OUT/f"{case}-tagged.png")
    assert exists(trees["read"],"npc-edit") and not exists(trees["read"],"description-field")
    assert not exists(trees["read"],"npc-notes-structure-toggle")
    assert exists(trees["read"],"npc-reference-private-reference") and not exists(trees["read"],"npc-reference-gm-background")
    assert ("Original private story" if case!="unknown" else "PRIVATE_FUTURE_ORIGINAL") in content(trees["read"])
    dirty=trees["dirty"]
    assert exists(dirty,"npc-reference-private-reference") and exists(dirty,"apply")
    assert "Resolve the current draft before navigating" in content(dirty) and exists(dirty,"draft-nav-cancel")
    if case=="unknown":
        tag=trees["unknown"]
        assert "future-fiction" in content(tag) and "retained read-only" in content(tag)
        assert not exists(tag,"npc-reference-stat-name")
    if case=="combined":
        tag=trees["tagged"]
        assert el(tag,"npc-reference-stat-languages")["text"]=="Invented language"
        assert "futureData" in content(tag) and not exists(tag,"npc-reference-stat-legacyNumber")
    rows=list(map(json.loads,wire.read_text().splitlines()))
    sent=[r for r in rows if r["phase"]=="sent"]
    calls=[r["method"] for r in sent]
    updates=[r for r in sent if r["method"]=="npc.update"]
    assert len(updates)==1 and calls.count("campaign.open")==1,calls
    q,=rpc(("system.describe",{}))
    assert set(calls)<=set(q["queries"])|{"campaign.open","workspace.apply","npc.update","campaign.save","recovery.autoCheckpoint"},calls
    assert not any(m.startswith("asset.") for m in calls)
    expected_known=json.loads(json.dumps(known)); expected_unknown=json.loads(json.dumps(unknown))
    if case=="combined":
        expected_known["presentation"]["playerDescription"]="Updated public sentence"
        expected_known["presentation"]["gmReference"]["background"]="PRIVATE_NEW_BACKGROUND"
        expected_known["presentation"]["gmReference"]["secrets"]="PRIVATE_NEW_SECRET"
        expected_known["presentation"]["statblock"]["data"]["languages"]="Invented language"
        expected_known["notes"][0]["children"][0]["text"]="PRIVATE_NOTE_CHANGED"
        expected_known["notes"].insert(1,{"type":"img","url":prepared_url,"caption":[{"text":"PRIVATE_IMAGE_CAPTION"}],"children":[{"text":""}]})
    elif case=="unknown":
        expected_unknown["presentation"]["gmReference"]["voice"]="PRIVATE_FUTURE_VOICE"
    else:
        expected_known["presentation"]["playerDescription"]="UNSUBMITTED_PUBLIC"
        expected_known["presentation"]["gmReference"]["voice"]="PRIVATE_RETAINED_VOICE"
        expected_known["notes"][0]["children"][0]["text"]="PRIVATE_RETAINED_NOTE"
    owner=expected_unknown if case=="unknown" else expected_known
    params=updates[0]["params"]
    assert params["npcId"]==owner["id"] and params["presentation"]==owner["presentation"] and params["notes"]==owner["notes"],params
    assert params["expectedRevision"]==before["revision"]
    if case=="recovery":
        assert [r["method"] for r in rows if r["phase"]=="malformed"]==["npc.update"]
        assert calls.count("campaign.save")==0,calls
        assert "PRIVATE_RETAINED_NOTE" in content(final) and "PRIVATE_RETAINED_VOICE" in content(final)
        assert "SYNTHETIC_WRONG_ACK" not in content(final)
        assert "Refresh explicitly" in content(final) or "reconcile" in content(final).lower()
        readback(path,known,unknown)
    else:
        assert calls.count("campaign.save")==1,calls
        idx=calls.index("npc.update")
        assert calls[idx-1]=="campaign.inspect" and calls[idx+1:idx+3]==["npc.get","campaign.inspect"],calls
        readback(path,expected_known,expected_unknown)
        if case=="combined":
            assert (path/"assets"/asset_name).read_bytes()==asset_bytes
            raster(final,OUT/f"{case}.png","npc-notes-image-1",asset_color)
        assert not exists(final,"npc-reference-gm-background") and "PRIVATE_DISCARDED" not in content(final)
    print(f"{case} exact combined NPC draft/readback verified",flush=True)


for case in ("combined","unknown","recovery"):
    if CASE in ("all",case):
        run(case)
print(f"Native private NPC reference proof: {OUT}")
