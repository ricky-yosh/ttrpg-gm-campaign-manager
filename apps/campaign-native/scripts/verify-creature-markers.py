#!/usr/bin/env python3
"""Native GM-only fictional creature metadata and decorative marker proof."""
import base64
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
out = Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True,exist_ok=True)
work = Path(tempfile.mkdtemp(prefix="creature-markers-",dir=out))
package = work/"Fictional collection.campaign"
art=work/"art.png"
Image.new("RGB",(400,300),"#59736b").save(art)
p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
serial=rev=0
def call(method,**params):
    global serial,rev
    serial+=1
    p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
    reply=json.loads(p.stdout.readline());assert "result" in reply,reply
    r=reply["result"]
    if isinstance(r,dict):rev=r.get("revision",rev)
    return r
def edit(method,**params):return call(method,expectedRevision=rev,**params)
edit("campaign.new",name="Synthetic fictional registry")
npc=edit("npc.create",name="Paper Guide")["npc"]
opaque={"fieldSetId":"custom-fictional","fieldSetVersion":2,"tokenImage":None,"data":{"future":{"palette":["lavender",None],"private":"PRIVATE_OPAQUE_CANARY"}}}
definition=edit("creature.definition.create",sourceId="paper",sourceVersion="1",name="Paper Fox",statblock=opaque)["definition"]
archived_definition=edit("creature.definition.create",sourceId="paper",sourceVersion="2",name="Archived fox",statblock=opaque)["definition"]
historical=edit("creature.instance.create",definitionId=archived_definition["id"],name="HISTORICAL_PRIVATE")["instance"]
prepared=call("asset.prepareImage",base64=base64.b64encode(art.read_bytes()).decode())
map_record=edit("map.create",name="Illustrated garden",kind="City",image={"type":"img","url":prepared["dataUrl"]},width=400,height=300,locationIds=[],pins=[],party=None)["map"]
mid=map_record["id"]
old_marker=edit("token.create",mapId=mid,sourceKind="creature",sourceId=historical["id"],x=.25,y=.25,snap=False,anchor="center",footprint=1)["token"]
edit("record.archive",target={"kind":"creatureInstance","id":historical["id"]})
edit("record.archive",target={"kind":"creatureDefinition","id":archived_definition["id"]})
edit("campaign.save",path=str(package))
baseline=call("campaign.inspect")["campaign"]
ws=call("workspace.status")
call("workspace.apply",campaignId=ws["campaignId"],expectedWorkspaceRevision=ws["workspaceRevision"],action={"kind":"open","destination":{"kind":"directory","directory":"characters"}})
p.stdin.close();assert p.wait()==0

events=[]
def tap(t,key):events.append(dict(t=t,type="tap",key=key,hold=.04,window="gm"))
def typ(t,value):events.append(dict(t=t,type="type",text=value,every=0,window="gm"))
def select(t):events.append(dict(t=t,type="key",name="a",cmd=True,window="gm"))
tap(.4,"browse-open");events.append(dict(t=.85,type="file-dialog",path=str(package),window="gm"));tap(1.4,"open-campaign")
tap(3,"open-creature-catalog")
tap(4.6,"creature-catalog-new-definition");tap(5.2,"creature-catalog-source");typ(5.35,"paper-ui")
tap(6.,"creature-catalog-version");typ(6.2,"3")
tap(6.8,"creature-catalog-name");typ(7.,"Paper Bird")
tap(7.8,"creature-catalog-review");tap(8.6,"save-campaign");tap(9.5,"creature-catalog-confirm")
tap(11.5,"creature-catalog-definition-0")
tap(12.2,"creature-catalog-name");select(12.35);typ(12.5,"Paper Fox One")
tap(13.2,"creature-catalog-notes");typ(13.35,"PRIVATE_LOCAL_NOTES")
tap(14.1,"creature-catalog-review");tap(15.6,"creature-catalog-confirm")
tap(19.5,"creature-catalog-instance-0");tap(20.4,"creature-catalog-name");select(20.55);typ(20.8,"Paper Fox Revised")
tap(22.2,"creature-catalog-review");tap(26.5,"creature-catalog-confirm")
# Let the owner acknowledgement settle before closing its editor or switching
# directories. The checkpoints below prove the accepted update and Maps state.
tap(29.0,"close-creature-catalog");tap(30.5,"workspace-maps")
# Current map is opened explicitly from the map directory.
tap(33.5,"directory-2-map-0")
tap(36.0,"map-markers")
tap(38.0,"marker-source-1");tap(39.0,"gm-map-canvas")
tap(40.2,"marker-cancel")
tap(42.0,"marker-source-1");tap(43.0,"gm-map-canvas");tap(44.2,"marker-confirm")
tap(47.0,"marker-remove-0");tap(48.2,"marker-confirm")
tap(51.0,"save-campaign")
script=work/"journey.json";script.write_text(json.dumps(dict(events=events)))
wire=out/"wire.jsonl"
env=dict(os.environ,CAMPAIGN_HOST=str(app/"scripts/worker-host-proxy.py"),CAMPAIGN_REAL_HOST=str(host),CAMPAIGN_WORKER_TEST_MODE="pass-through",CAMPAIGN_WORKER_TEST_LOG=str(wire))
args=[binary,"--realtime","--window","gm","--size","1600x1500","--fps","30","--scale","1","--script",script,"--at","53","--snap",out/"final.png","--tree",out/"final.json","--tree-at","4.3,9.0,11.1,16.8,24.8,28.0,32.0,35.0,40.8,45.5,49.0,52.0"]
with (out/"gui.log").open("w") as log:subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
checkpoints=[json.loads((out/f"final.{i}.json").read_text()) for i in range(12)]
def keyed(tree,key):
    return [e for e in tree["elements"] if e.get("key")==key]
review=checkpoints[4]
assert keyed(review,"creature-catalog-confirm"),"instance review must be ready before its confirmation step"
accepted=checkpoints[5]
assert not keyed(accepted,"creature-catalog-confirm") and not keyed(accepted,"creature-catalog-cancel"),"instance update confirmation must finish before directory navigation"
assert any("Paper Fox Revised" in e.get("label","") for e in keyed(accepted,"creature-catalog-instance-0")),"updated instance must appear in the accepted catalog before navigation"
assert keyed(checkpoints[6],"directory-2-map-0"),"current map row must be rendered before its selection step"
rows=[json.loads(l) for l in wire.read_text().splitlines()]
def count(method):return sum(r["phase"]=="sent"and r["method"]==method for r in rows)
assert count("creature.definition.create")==1
assert count("creature.instance.create")==1
assert count("creature.instance.update")==1
assert count("token.create")==1
assert count("token.remove")==1
assert count("campaign.save")==1
assert count("token.move")==0 and count("map.visibility.set")==0 and count("presentation.stage")==0
req=[("campaign.open",{"path":str(package),"expectedRevision":0}),("campaign.inspect",{}),("presentation.live",{})]
results=[json.loads(l) for l in subprocess.check_output([host,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n"for m,p in req),text=True).splitlines()]
assert all("result"in r for r in results),results
campaign=results[1]["result"]["campaign"]
assert results[2]["result"] is None
defs=campaign["creatureDefinitions"];instances=campaign["creatureInstances"]
assert defs[:2]==baseline["creatureDefinitions"] and len(defs)==3
assert defs[2]["sourceId"]=="paper-ui" and defs[2]["sourceVersion"]=="3" and defs[2]["name"]=="Paper Bird"
assert instances[0]==historical and len(instances)==2
new=instances[1]
assert new["definitionId"]==definition["id"] and new["name"]=="Paper Fox Revised" and new["notes"]=="PRIVATE_LOCAL_NOTES" and new["statblock"]==opaque,new
markers=campaign["maps"][0]["tokens"]
assert len(markers)==1 and markers[0]["sourceId"]==new["id"] and markers[0]["sourceKind"]=="creature" and markers[0]["id"]!=old_marker["id"]
assert markers[0]["x"]==.5 and markers[0]["y"]==.5 and markers[0]["anchor"]=="center" and markers[0]["footprint"]==1
compare=json.loads(json.dumps(campaign));compare["creatureDefinitions"]=baseline["creatureDefinitions"];compare["creatureInstances"]=baseline["creatureInstances"];compare["maps"][0]["tokens"]=baseline["maps"][0]["tokens"];compare["updatedAt"]=baseline["updatedAt"]
assert compare==baseline
print(f"Native fictional creature metadata and private marker exact saved readback verified: {out}")
