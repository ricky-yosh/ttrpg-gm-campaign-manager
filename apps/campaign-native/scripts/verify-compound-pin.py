#!/usr/bin/env python3
"""Actual Rune GM provisional new location + pin, synthetic illustration only."""
import base64
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path
from PIL import Image
app=Path(os.environ.get("CAMPAIGN_COMPOUND_APP",Path(__file__).resolve().parent.parent))
host=os.environ.get("CAMPAIGN_REAL_HOST",os.environ.get("CAMPAIGN_HOST",str(app.parent.parent/"target/debug/campaign")))
if os.environ.get("CAMPAIGN_COMPOUND_BAD_ACK"):
    child=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    try:
        with open(os.environ["CAMPAIGN_COMPOUND_WIRE"],"w",buffering=1)as log:
            for line in sys.stdin:
                request=json.loads(line);method=request["method"]
                log.write(json.dumps({"id":request["id"],"method":method,"phase":"sent","params":request["params"]})+"\n")
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                reply=json.loads(response)
                assert reply["id"]==request["id"]
                real_result=reply.get("result")
                if method=="map.pin.createWithLocation"and "result"in reply:
                    reply["result"]={"unsupportedSyntheticAck":True}
                    response=json.dumps(reply)+"\n"
                sys.stdout.write(response);sys.stdout.flush()
                log.write(json.dumps({"id":reply["id"],"method":method,"phase":"ack","ok":"result"in reply,"malformedInjected":method=="map.pin.createWithLocation","hostResult":real_result,"forwardedResult":reply.get("result")})+"\n")
    finally:
        child.stdin.close();child.wait()
    sys.exit()
recovery="--recovery"in sys.argv
binary=os.environ.get("CAMPAIGN_NATIVE_BIN",str(app/"target/debug/campaign-native"))
out=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True,exist_ok=True)
work=Path(tempfile.mkdtemp(prefix="compound-atlas-",dir=out));package=work/"Synthetic atlas.campaign"
art=work/"art.png";Image.new("RGB",(400,300),"#58736a").save(art)
p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
serial=rev=0
def call(m,**params):
    global serial,rev
    serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=m,params=params))+"\n");p.stdin.flush()
    row=json.loads(p.stdout.readline());assert "result"in row,row
    r=row["result"]
    if isinstance(r,dict):rev=r.get("revision",rev)
    return r
def edit(m,**params):return call(m,expectedRevision=rev,**params)
edit("campaign.new",name="Synthetic atlas")
parent=edit("location.create",name="Garden parent")["location"]
archived=edit("location.create",name="ARCHIVED_PARENT_CANARY")["location"]
edit("record.archive",target={"kind":"location","id":archived["id"]})
prepared=call("asset.prepareImage",base64=base64.b64encode(art.read_bytes()).decode())
def make_map(name,**more):return edit("map.create",name=name,kind="City",image={"type":"img","url":prepared["dataUrl"]},width=400,height=300,**more)["map"]
destination=make_map("Detail illustration")
archive_map=make_map("ARCHIVED_MAP_CANARY");edit("record.archive",target={"kind":"map","id":archive_map["id"]})
atlas=make_map("Garden illustration",locationIds=[parent["id"]],pins=[{"id":"old-private-pin","label":"Existing pin","locationId":parent["id"],"destinationMapId":None,"x":.1,"y":.2}],party={"x":.25,"y":.75})
mid=atlas["id"]
edit("map.configure",mapId=mid,grid={"mode":"square","visible":True,"size":73.,"offsetX":0.,"offsetY":0.,"orientation":"pointy"},snap=True)
snapped=call("map.snap",mapId=mid,point={"x":.5,"y":.5})
assert snapped["effective"]!={"x":.5,"y":.5},snapped
edit("map.visibility.setTitle",mapId=mid,publicTitle="Public garden")
edit("map.visibility.set",mapId=mid,target={"kind":"pin","pinId":"old-private-pin"},visible=True,publicLabel="Public marker")
edit("map.fog.paint",mapId=mid,mode="reveal",rects=[{"min":{"x":0.,"y":0.},"max":{"x":1.,"y":1.}}])
edit("campaign.save",path=str(package))
baseline=call("campaign.inspect")["campaign"]
def presenter(m,**extra):
    status=call("presentation.status")
    return call(m,campaignId=status["campaignId"],expectedPresentationRevision=status["presentationRevision"],**extra)
presenter("presentation.stage",selection={"kind":"map","mapId":mid})
presenter("presentation.play");presenter("presentation.pause")
held=call("presentation.status")["live"]
ws=call("workspace.status")
call("workspace.apply",campaignId=ws["campaignId"],expectedWorkspaceRevision=ws["workspaceRevision"],action={"kind":"open","destination":{"kind":"record","recordKind":"map","recordId":mid}})
p.stdin.close();assert p.wait()==0
events=[]
def tap(t,key):events.append(dict(t=t,type="tap",key=key,hold=.04,window="gm"))
def typ(t,text):events.append(dict(t=t,type="type",text=text,every=0,window="gm"))
tap(.4,"browse-open");events.append(dict(t=.85,type="file-dialog",path=str(package),window="gm"));tap(1.4,"open-campaign")
tap(4.,"map-compound");tap(6.,"compound-pin-name");typ(6.2,"CANCELED_CANARY")
tap(8.,"compound-pin-arm");tap(10.5,"gm-map-canvas");tap(12.5,"compound-pin-cancel")
tap(14.5,"map-compound");tap(16.5,"compound-pin-name");typ(16.7,"PRIVATE_NEW_GARDEN")
tap(18.5,"compound-pin-label");typ(18.7,"PRIVATE_PIN_LABEL")
tap(20.5,"compound-pin-parent-0");tap(22.5,"compound-pin-destination-0")
tap(25.,"compound-pin-arm");tap(27.5,"gm-map-canvas");tap(29.5,"save-campaign");tap(31.5,"compound-pin-confirm")
if recovery:
    tap(35.5,"refresh-host");tap(39.5,"discard-retained-atlas")
else:
    tap(35.5,"toggle-map-authoring");tap(37.5,"map-undo");tap(39.5,"map-redo")
tap(43.5,"save-campaign")
script=work/"events.json";script.write_text(json.dumps(dict(events=events)))
wire=out/"wire.jsonl"
env=dict(os.environ,CAMPAIGN_HOST=str(app/"scripts/worker-host-proxy.py"),CAMPAIGN_REAL_HOST=host,CAMPAIGN_WORKER_TEST_MODE="pass-through",CAMPAIGN_WORKER_TEST_LOG=str(wire))
if recovery:
    env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_COMPOUND_BAD_ACK="1",CAMPAIGN_COMPOUND_WIRE=str(wire))
args=[binary,"--realtime","--window","gm","--size","1600x1500","--fps","30","--scale","1","--script",str(script),"--at","47","--snap",str(out/"atlas.png"),"--tree",str(out/"atlas.json"),"--tree-at","5.5,9.8,11.8,13.5,24,26.8,28.8,30.8,34.5,38.5,42.5"]
with (out/"gui.log").open("w")as log:subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
rows=[json.loads(l)for l in wire.read_text().splitlines()]
if recovery:
    assert len(rows)%2==0
    ids=[r["id"] for r in rows[::2]]
    assert len(ids)==len(set(ids))
    for sent,ack in zip(rows[::2],rows[1::2]):
        assert sent["phase"]=="sent" and ack["phase"]=="ack" and sent["id"]==ack["id"] and sent["method"]==ack["method"] and ack["ok"]
    injected=[r for r in rows if r.get("malformedInjected")]
    assert len(injected)==1 and isinstance(injected[0]["hostResult"],dict) and injected[0]["forwardedResult"]=={"unsupportedSyntheticAck":True}
def count(m):return sum(r["phase"]=="sent"and r["method"]==m for r in rows)
assert count("map.pin.createWithLocation")==1 and count("location.create")==0 and count("map.update")==0
assert count("history.undo")==int(not recovery) and count("history.redo")==int(not recovery) and count("campaign.save")==1
assert count("map.snap")==0 and count("map.visibility.set")==0 and count("presentation.stage")==0
def frame(i):return json.loads((out/f"atlas.{i}.json").read_text())
def has(t,key):return any(e.get("key")==key and not e.get("exiting") for e in t["elements"])
def contains(t,str_):return any(str_ in str(e.get("text")or"") for e in t["elements"])
assert has(frame(0),"compound-pin-parent-0") and not has(frame(0),"compound-pin-parent-1")
assert has(frame(0),"compound-pin-destination-0") and not has(frame(0),"compound-pin-destination-1")
# Timed runner doesn't expose a conditional event hook: independently bracket each
# single gesture in the same run; never retry a gesture. These exact checkpoints
# must all pass and the untouched host/raw assertions below remain mandatory.
assert contains(frame(1),"Click the artwork to choose a provisional point."),"first arm was not observed before artwork click"
assert contains(frame(2),"Selected artwork point: 0.500000, 0.500000") and has(frame(2),"compound-pin-confirm"),"first exact point absent"
assert not has(frame(3),"compound-pin-point"),"Cancel did not clear provisional point"
assert contains(frame(4),"PRIVATE_NEW_GARDEN") and contains(frame(4),"PRIVATE_PIN_LABEL")
assert contains(frame(5),"Click the artwork to choose a provisional point."),"second arm was not observed before artwork click"
assert contains(frame(6),"Selected artwork point: 0.500000, 0.500000") and has(frame(6),"compound-pin-confirm"),"second exact point absent"
assert contains(frame(7),"Confirm or discard the compound new location and pin") and has(frame(7),"compound-pin-confirm")
if recovery:
    assert contains(frame(8),"Retained private atlas input") and contains(frame(8),"PRIVATE_NEW_GARDEN")
    assert contains(frame(9),"Accepted record changed while a local draft was retained") and contains(frame(9),"PRIVATE_PIN_LABEL")
    assert not contains(frame(10),"Retained private atlas input")
req=[("campaign.open",{"path":str(package),"expectedRevision":0}),("campaign.inspect",{}),("presentation.status",{}),("presentation.live",{})]
responses=[json.loads(l)for l in subprocess.check_output([host,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n"for m,p in req),text=True).splitlines()]
assert all("result"in r for r in responses),responses
c=responses[1]["result"]["campaign"]
new=c["locations"][-1];m=next(m for m in c["maps"]if m["id"]==mid);pin=m["pins"][-1]
assert len(c["locations"])==len(baseline["locations"])+1
assert new["name"]=="PRIVATE_NEW_GARDEN" and new["parentId"]==parent["id"] and new["partyKnowledge"]=="unknown"
assert pin=={"id":pin["id"],"label":"PRIVATE_PIN_LABEL","locationId":new["id"],"destinationMapId":destination["id"],"x":.5,"y":.5},pin
assert pin["id"] not in m["visibility"]["pins"] and new["id"] not in m["locationIds"]
assert m["party"]==atlas["party"] and m["snap"] is True
compare=json.loads(json.dumps(c));compare["locations"]=baseline["locations"];next(m for m in compare["maps"]if m["id"]==mid)["pins"]=next(m for m in baseline["maps"]if m["id"]==mid)["pins"];compare["updatedAt"]=baseline["updatedAt"]
assert compare==baseline
assert responses[2]["result"]["live"]==held and responses[3]["result"]is None
assert "PRIVATE_NEW_GARDEN" not in json.dumps(responses[2]["result"]) and "PRIVATE_PIN_LABEL" not in json.dumps(responses[2]["result"])
print(f"Native one atomic new location and pin, cancellation, {'malformed acknowledgement recovery' if recovery else 'undo/redo'}, exact privacy and saved readback: {out}")
