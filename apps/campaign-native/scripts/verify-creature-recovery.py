#!/usr/bin/env python3
"""Actual Rune input, synthetic acknowledged-unknown creature edit recovery."""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

app=Path(__file__).resolve().parent.parent
host=os.environ.get("CAMPAIGN_REAL_HOST",os.environ.get("CAMPAIGN_HOST",str(app.parent.parent/"target/debug/campaign")))
if os.environ.get("CAMPAIGN_CREATURE_BAD_ACK"):
    p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    try:
        with open(os.environ["CAMPAIGN_CREATURE_WIRE"],"w",buffering=1) as log:
            for line in sys.stdin:
                req=json.loads(line);m=req["method"]
                log.write(json.dumps({"phase":"sent","method":m})+"\n")
                p.stdin.write(line);p.stdin.flush()
                response=p.stdout.readline()
                if not response:break
                reply=json.loads(response)
                if m=="creature.definition.create" and "result"in reply:
                    reply["result"]={"unsupportedSyntheticAck":True}
                    response=json.dumps(reply)+"\n"
                sys.stdout.write(response);sys.stdout.flush()
                log.write(json.dumps({"phase":"ack","method":m,"ok":"result"in reply})+"\n")
    finally:
        p.stdin.close()
        p.wait()
    sys.exit()
binary=os.environ.get("CAMPAIGN_NATIVE_BIN",str(app/"target/debug/campaign-native"))
out=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True,exist_ok=True)
work=Path(tempfile.mkdtemp(prefix="creature-recovery-",dir=out))
package=work/"Synthetic uncertain edit.campaign"
p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
serial=0
def call(m,**params):
    global serial
    serial+=1
    p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=m,params=params))+"\n");p.stdin.flush()
    r=json.loads(p.stdout.readline());assert "result"in r,r
    return r["result"]
new=call("campaign.new",name="Synthetic ambiguous acknowledgement",expectedRevision=0)
call("campaign.save",path=str(package),expectedRevision=new["revision"])
ws=call("workspace.status")
call("workspace.apply",campaignId=ws["campaignId"],expectedWorkspaceRevision=ws["workspaceRevision"],action={"kind":"open","destination":{"kind":"directory","directory":"characters"}})
p.stdin.close();assert p.wait()==0
events=[]
def tap(t,key):events.append(dict(t=t,type="tap",key=key,hold=.04,window="gm"))
def typ(t,text):events.append(dict(t=t,type="type",text=text,every=0,window="gm"))
tap(.4,"browse-open");events.append(dict(t=.85,type="file-dialog",path=str(package),window="gm"));tap(1.4,"open-campaign")
tap(3,"open-creature-catalog");tap(4.5,"creature-catalog-new-definition")
tap(5.2,"creature-catalog-source");typ(5.4,"paper-recovery")
tap(6.2,"creature-catalog-version");typ(6.4,"1")
tap(7.2,"creature-catalog-name");typ(7.4,"PRIVATE_RETAINED_PAPER")
tap(8.2,"creature-catalog-review");tap(9.,"creature-catalog-confirm")
tap(12.,"refresh-host")
tap(15.,"discard-retained-atlas")
tap(17.,"save-campaign")
script=work/"events.json";script.write_text(json.dumps(dict(events=events)))
wire=out/"recovery-wire.jsonl"
env=dict(os.environ,CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_REAL_HOST=host,CAMPAIGN_CREATURE_BAD_ACK="1",CAMPAIGN_CREATURE_WIRE=str(wire))
args=[binary,"--realtime","--window","gm","--size","1600x1500","--fps","30","--scale","1","--script",str(script),"--at","19","--snap",str(out/"recovery.png"),"--tree",str(out/"recovery.json"),"--tree-at","11,14,16"]
with (out/"recovery.log").open("w") as log:subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
rows=[json.loads(l)for l in wire.read_text().splitlines()]
assert sum(r["phase"]=="sent" and r["method"]=="creature.definition.create"for r in rows)==1
assert sum(r["phase"]=="sent" and r["method"]=="campaign.save"for r in rows)==1
def frame(n):return json.loads((out/f"recovery.{n}.json").read_text())
def has(t,v):return any(v in str(e.get("text")or"")for e in t["elements"])
assert has(frame(0),"PRIVATE_RETAINED_PAPER") and has(frame(0),"Retained private atlas input")
assert has(frame(1),"PRIVATE_RETAINED_PAPER") and has(frame(1),"No mutation retried")
assert not has(frame(2),"Retained private atlas input")
raw="".join(json.dumps(dict(method=m,params=params))+"\n"for m,params in [("campaign.open",{"path":str(package),"expectedRevision":0}),("creature.definition.list",{}),("presentation.live",{})])
readback=[json.loads(l)["result"]for l in subprocess.check_output([host,"run"],input=raw,text=True).splitlines()]
assert len(readback[1]["definitions"])==1 and readback[1]["definitions"][0]["name"]=="PRIVATE_RETAINED_PAPER"
assert readback[2]is None
print(f"Malformed acknowledged creature result recovered exactly once, no retry, explicit discard/save: {out}")
