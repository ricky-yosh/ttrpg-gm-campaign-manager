#!/usr/bin/env python3
"""Real Rune Close/recovery lifecycle with a real host and synthetic packages only."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

app=Path(__file__).resolve().parent.parent
host=Path(os.environ.get("CAMPAIGN_REAL_HOST",os.environ.get("CAMPAIGN_HOST",app.parent.parent/"target/debug/campaign"))).resolve()
binary=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",app/"target/debug/campaign-native")).resolve()

def proxy():
    """Synthetic-only exact-once relay; optional valid snapshot replacement or lost/bad response."""
    mode=os.environ["CAMPAIGN_RECOVERY_PROXY"]
    child=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    try:
        with open(os.environ["CAMPAIGN_RECOVERY_WIRE"],"w",buffering=1) as log:
            for line in sys.stdin:
                request=json.loads(line);method=request["method"]
                entry=dict(method=method,phase="sent")
                if method.startswith("recovery.") or method=="campaign.close":entry["params"]=request["params"]
                log.write(json.dumps(entry)+"\n")
                if mode=="replace-before-restore" and method=="recovery.restore":
                    shutil.copyfile(os.environ["CAMPAIGN_RECOVERY_ALTERNATE"],request["params"]["path"])
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                result=json.loads(response);ok="result" in result
                if ok and ((mode=="drop-checkpoint" and method=="recovery.checkpoint") or (mode=="drop-restore" and method=="recovery.restore")):
                    log.write(json.dumps(dict(method=method,phase="dropped"))+"\n");break
                if ok and ((mode=="bad-checkpoint" and method=="recovery.checkpoint") or (mode=="bad-close" and method=="campaign.close") or (mode=="bad-restore" and method=="recovery.restore")):
                    result["result"]={"unsupportedSyntheticAck":True};response=json.dumps(result)+"\n"
                if ok and mode=="bad-restore-body" and method=="recovery.restore":
                    result["result"]["campaign"]["npcs"][0]["name"]="SYNTHETIC ALTERED ACK"
                    response=json.dumps(result)+"\n"
                sys.stdout.write(response);sys.stdout.flush()
                entry=dict(method=method,phase="ack",ok=ok)
                if ok and method=="campaign.close":
                    # Check writer lock release while this original host is
                    # still alive, before the manager issues another command.
                    probe=json.dumps(dict(method="campaign.open",params=dict(path=os.environ["CAMPAIGN_RECOVERY_SOURCE"],expectedRevision=0)))+"\n"
                    opened=json.loads(subprocess.check_output([host,"run"],input=probe,text=True))
                    entry["lockReleased"]="result" in opened
                if method.startswith("recovery.") or method=="campaign.close":
                    if ok:entry["result"]=result["result"]
                    else:entry["error"]=result["error"]
                log.write(json.dumps(entry)+"\n")
    except BrokenPipeError:pass
    finally:
        child.stdin.close()
        try:child.wait(timeout=3)
        except subprocess.TimeoutExpired:child.kill();child.wait()

if os.environ.get("CAMPAIGN_RECOVERY_PROXY"):
    proxy();sys.exit()

out=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="native-recovery-proof-"))
out.mkdir(parents=True,exist_ok=True)
work=Path(tempfile.mkdtemp(prefix="synthetic-",dir=out))
source=work/"source.campaign"
snapshot=work/"  Meadow é.campaign-recovery.json"
restored=work/"detached.campaign"
ids=json.loads(subprocess.check_output([sys.executable,str(app/"scripts/map-fixture.py"),str(source)],env=dict(os.environ,CAMPAIGN_HOST=str(host))))
description="RECOVERED_ACCEPTED_AUTHORING"

def requests(pairs):
    raw="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in pairs)
    rows=[json.loads(x) for x in subprocess.check_output([host,"run"],input=raw,text=True).splitlines()]
    assert all("result" in r for r in rows),rows
    return [r["result"] for r in rows]

def readback(package):
    return requests([("campaign.open",dict(path=str(package),expectedRevision=0)),("workspace.status",{}),("presentation.status",{}),("presentation.live",{}),("history.status",{}),("map.get",dict(mapId=ids["map"]))])

before=readback(source)
def tap(e,t,key):e.append(dict(t=t,type="tap",key=key,hold=.04,window="gm"))
def answer(e,t,path=None):
    event=dict(t=t,type="file-dialog" if path is not None else "file-dialog-cancel",window="gm")
    if path is not None:event["path"]=str(path)
    e.append(event)
def type_at(e,t,text):e.append(dict(t=t,type="type",text=text,every=.01,window="gm"))
def opening(package=source):
    e=[];tap(e,.4,"browse-open");answer(e,.85,package);tap(e,1.4,"open-campaign");return e
def run(name,events,at,checkpoints="",mode="normal",alternate=None):
    script=work/(name+"-journey.json");script.write_text(json.dumps(dict(events=events)))
    wire=out/(name+"-wire.jsonl")
    env=dict(os.environ,CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_REAL_HOST=str(host),CAMPAIGN_RECOVERY_PROXY=mode,CAMPAIGN_RECOVERY_WIRE=str(wire),CAMPAIGN_RECOVERY_SOURCE=str(source))
    env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    if alternate is not None:env["CAMPAIGN_RECOVERY_ALTERNATE"]=str(alternate)
    args=[binary,"--realtime","--window","gm","--size","1600x1400","--scale","1","--fps","30","--script",script,"--at",str(at),"--tree",out/f"{name}.json","--snap",out/f"{name}.png"]
    if checkpoints:args+=["--tree-at",checkpoints]
    with (out/f"{name}.log").open("w") as log:subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
    return json.loads((out/f"{name}.json").read_text()),[json.loads(l) for l in wire.read_text().splitlines()]
def at(name,index):return json.loads((out/f"{name}.{index}.json").read_text())
def visible(tree,key):return " ".join(e.get("text") or "" for e in tree["elements"] if e.get("key")==key and not e.get("exiting",False))
def has(tree,text):return any(text in (e.get("text") or "") and not e.get("exiting",False) for e in tree["elements"])
def sent(wire,m):return [x for x in wire if x["phase"]=="sent"and x["method"]==m]
def ack(wire,m):return [x for x in wire if x["phase"]=="ack"and x["method"]==m]

# Active Presenter Close guard, local draft rejection, exact dialog path and
# immutable accepted checkpoint, dirty Close Cancel/Discard, detached restore.
e=opening()
tap(e,3.2,"npc-0");tap(e,4.5,"stage-npc");tap(e,5.8,"play")
tap(e,7.2,"close-campaign");tap(e,8.0,"stop")
tap(e,9.05,"npc-edit");tap(e,9.5,"description-field");type_at(e,9.7,description)
tap(e,10.5,"toggle-recovery");tap(e,11.1,"recovery-choose-checkpoint");answer(e,11.6)
tap(e,12.2,"recovery-choose-checkpoint");answer(e,12.7,snapshot)
tap(e,13.2,"recovery-checkpoint") # disabled: local draft not accepted
tap(e,13.8,"toggle-recovery");tap(e,14.4,"apply")
tap(e,15.6,"toggle-recovery");tap(e,16.2,"recovery-checkpoint")
tap(e,18.0,"recovery-checkpoint") # no overwrite
tap(e,19.2,"close-campaign");tap(e,20.2,"pending-cancel")
tap(e,21.0,"close-campaign");tap(e,21.9,"pending-discard")
tap(e,23.4,"toggle-recovery");tap(e,24.0,"recovery-choose-inspect");answer(e,24.5,snapshot)
tap(e,25.0,"recovery-inspect");tap(e,26.4,"recovery-arm");tap(e,27.1,"recovery-cancel")
tap(e,28.0,"recovery-arm");tap(e,28.8,"recovery-confirm")
tap(e,31.0,"browse-save");answer(e,31.6,restored);tap(e,32.2,"save-campaign")
tree,wire=run("recovery",e,35.2,"7.7,12.0,13.6,17.7,18.8,20.6,23.0,24.3,26.0,26.8,27.7,30.5")
assert "Stop the presentation" in visible(at("recovery",0),"status")
assert at("recovery",7)["fileDialog"]["kind"]=="open"
assert "Canceled" in visible(at("recovery",5),"status")
assert "Recovery restored as a fresh unsaved detached draft" in visible(at("recovery",11),"status"),visible(at("recovery",11),"status")
assert len(sent(wire,"npc.update"))==1 and len(sent(wire,"campaign.save"))==1
writes=ack(wire,"recovery.checkpoint");assert len(writes)==2 and writes[0]["ok"] and not writes[1]["ok"],writes
digest=writes[0]["result"]["integritySha256"]
assert writes[0]["result"]["path"]==str(snapshot)
assert len(ack(wire,"campaign.close"))==1 and ack(wire,"campaign.close")[0]["ok"] and ack(wire,"campaign.close")[0]["lockReleased"]
assert len(sent(wire,"recovery.restore"))==1
assert sent(wire,"recovery.restore")[0]["params"]["expectedIntegritySha256"]==digest
assert sent(wire,"recovery.restore")[0]["params"]["discardChanges"] is False
assert json.loads(snapshot.read_text())["integritySha256"]==digest
file_hash=hashlib.sha256(snapshot.read_bytes()).hexdigest()
source_after=readback(source);detached=readback(restored)
assert source_after[0]["campaign"]["id"]==before[0]["campaign"]["id"]
assert source_after[0]["campaign"]["npcs"]==before[0]["campaign"]["npcs"]
assert detached[0]["campaign"]["id"]!=before[0]["campaign"]["id"]
assert detached[0]["campaign"]["npcs"][0]["presentation"]["playerDescription"]==description
assert detached[0]["campaign"]["npcs"][0]["id"]==before[0]["campaign"]["npcs"][0]["id"]
assert detached[2]["status"]=="stopped" and detached[3] is None
assert detached[4]["history"]["length"]==0
# Independent map readback verifies recovered artwork remains valid without opening the source.
assert detached[5]["map"]==before[5]["map"]
assert hashlib.sha256(snapshot.read_bytes()).hexdigest()==file_hash
# Inspect is a read-only explicit operation; capture actual confirmation UI
# before any Restore, with the exact digest visible.
def inspection(path):
    e=[];tap(e,.8,"toggle-recovery");tap(e,1.5,"recovery-choose-inspect");answer(e,2.0,path)
    tap(e,2.6,"recovery-inspect");tap(e,4.2,"recovery-arm")
    return e
e=inspection(snapshot)
tree,w=run("confirm-recovery",e,4.8)
assert has(tree,digest) and has(tree,"Confirm detached restoration?")
assert len(sent(w,"recovery.inspect"))==1 and not sent(w,"recovery.restore")

# Replace only a disposable copy with another valid, independently captured
# snapshot between Inspect and Restore. The digest-bound host action rejects.
swap=work/"replaced.campaign-recovery.json";shutil.copyfile(snapshot,swap)
alternate=work/"alternate.campaign-recovery.json"
requests([("campaign.open",dict(path=str(source),expectedRevision=0)),
          ("npc.create",dict(name="Different synthetic draft",expectedRevision=1)),
          ("recovery.checkpoint",dict(path=str(alternate),expectedRevision=2))])
assert json.loads(alternate.read_text())["integritySha256"]!=digest
e=inspection(swap);tap(e,5.1,"recovery-confirm")
tree,w=run("digest-replacement",e,6.8,mode="replace-before-restore",alternate=alternate)
assert "recovery_changed" in visible(tree,"status"),visible(tree,"status")
assert visible(tree,"campaign-title")=="No campaign open"
assert len(sent(w,"recovery.restore"))==1 and not ack(w,"recovery.restore")[0]["ok"]
assert sent(w,"recovery.restore")[0]["params"]["expectedIntegritySha256"]==digest

# Accepted mutations followed by unsupported/dropped acknowledgements never
# replay, never overwrite the source, and require explicit read-only refresh
# where the session is still available.
for mode in ("bad-checkpoint","drop-checkpoint"):
    target=work/(mode+".campaign-recovery.json")
    e=opening();tap(e,3.2,"npc-0");tap(e,4.0,"npc-edit");tap(e,4.4,"description-field");type_at(e,4.6,"Working synthetic")
    tap(e,5.4,"apply");tap(e,6.7,"toggle-recovery");tap(e,7.4,"recovery-choose-checkpoint");answer(e,7.9,target)
    tap(e,8.5,"recovery-checkpoint")
    tree,w=run(mode,e,10.5,mode=mode)
    status=visible(tree,"status")
    assert "no automatic retry" in status and str(target) in status,status
    assert len(sent(w,"recovery.checkpoint"))==1 and target.is_file()
    inspected=requests([("recovery.inspect",dict(path=str(target)))])[0]
    assert inspected["path"]==str(target)

e=opening();tap(e,3.2,"close-campaign");tap(e,5.0,"refresh-host")
tree,w=run("bad-close",e,6.8,mode="bad-close",checkpoints="4.6")
assert len(sent(w,"campaign.close"))==1
assert "no automatic retry" in visible(at("bad-close",0),"status")
assert visible(tree,"campaign-title")=="No campaign open"

for mode in ("bad-restore","bad-restore-body"):
    e=inspection(snapshot);tap(e,5.1,"recovery-confirm");tap(e,6.8,"refresh-host")
    tree,w=run(mode,e,8.7,mode=mode,checkpoints="6.3")
    assert len(sent(w,"recovery.restore"))==1
    assert "no automatic retry" in visible(at(mode,0),"status")
    if mode=="bad-restore-body":
        assert "readback differs" in visible(at(mode,0),"status")
        assert not has(tree,"SYNTHETIC ALTERED ACK")
    assert visible(tree,"dirty-indicator")=="UNSAVED CHANGES" and "Not saved" in visible(tree,"active-path"),tree
assert hashlib.sha256(snapshot.read_bytes()).hexdigest()==file_hash
assert readback(source)[0]["campaign"]["npcs"]==before[0]["campaign"]["npcs"]
print(f"Native recovery/Close, immutable exact checkpoint, digest-confirm detached restore, uncertainty/reconciliation and independent package readback verified: {out}")
