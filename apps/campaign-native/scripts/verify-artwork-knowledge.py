#!/usr/bin/env python3
"""Synthetic real native record artwork/classification journey (no private source projection)."""
from PIL import Image
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(__file__).resolve().parent.parent
host = Path(os.environ.get("CAMPAIGN_HOST", app.parent.parent / "target/debug/campaign")).resolve()
binary = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", app / "target/debug/campaign-native")).resolve()
out = Path(sys.argv[1]).resolve()
out.mkdir(parents=True, exist_ok=True)
work = Path(tempfile.mkdtemp(prefix="artwork-knowledge-", dir=out))
package = work / "synthetic.campaign"
images = {}
for slot_name, color in zip(["NpcBanner","NpcPortrait","NpcToken","LocationBanner","LocationImage","FactionImage","ItemImage"],
                             ["red","blue","green","yellow","purple","orange","pink"]):
    image=work/(slot_name+".png")
    Image.new("RGB",(16,16),color).save(image)
    images[slot_name]=image
with subprocess.Popen([host, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as p:
    serial = rev = 0
    def call(method, **params):
        global serial, rev
        serial += 1
        p.stdin.write(json.dumps(dict(jsonrpc="2.0", id=serial, method=method, params=params)) + "\n")
        p.stdin.flush()
        row = json.loads(p.stdout.readline())
        assert "result" in row, row
        r = row["result"]
        if isinstance(r, dict):
            rev = r.get("revision", rev)
        return r
    def edit(method, **params):
        return call(method, expectedRevision=rev, **params)
    edit("campaign.new", name="Synthetic artwork and knowledge")
    npc = edit("npc.create", name="Guide")["npc"]
    npc["notes"] = [{"type":"p","children":[{"text":"PRIVATE_NPC_ARTWORK_CANARY"}]}]
    npc["presentation"]["playerDescription"] = "A patient guide."
    npc = edit("npc.update", npcId=npc["id"], presentation=npc["presentation"], notes=npc["notes"])["npc"]
    loc = edit("location.create", name="Quay")["location"]
    loc["gmNotes"] = "PRIVATE_LOCATION_ARTWORK_CANARY"
    loc = edit("location.update", location=loc)["location"]
    fac = edit("faction.create", name="Guild")["faction"]
    fac["gmNotes"] = "PRIVATE_FACTION_ARTWORK_CANARY"
    fac = edit("faction.update", faction=fac)["faction"]
    item = edit("item.create", name="PRIVATE_ITEM_ARTWORK_CANARY")["item"]
    edit("campaign.save", path=str(package))
    p.stdin.close()
    assert p.wait() == 0

events = []
t = .4
def tap(key, wait=.8):
    global t
    events.append(dict(t=t, type="tap", key=key, hold=.04, window="gm"))
    t += wait
def pick(path):
    global t
    events.append(dict(t=t, type="file-dialog", path=str(path), window="gm"))
    t += .8
def checkpoint():
    return round(t-.1, 2)
def slot(name):
    tap("artwork-slot-"+name)
    tap("record-artwork-browse")
    pick(images[name])
    tap("record-artwork-prepare", 1.1)
    prepared = checkpoint()
    tap("save-campaign")  # dirty guard: no implicit mutation
    tap("record-artwork-apply", 1.2)
    return prepared
tap("browse-open")
pick(package)
tap("open-campaign",1.4)
tap("npc-0",1.3)
npc_point = checkpoint()
tap("npc-edit",1.0)
npc_prepared = slot("NpcBanner")
slot("NpcPortrait")
slot("NpcToken")
tap("save-campaign")  # whole NPC page still local
tap("apply",1.2)
tap("knowledge-refresh",1.2)
tap("party-knowledge-known",1.2)
npc_knowledge = checkpoint()
tap("workspace-locations",1.2)
tap("directory-2-dossier-0",1.2)
tap("dossier-edit",1.)
slot("LocationBanner")
slot("LocationImage")
tap("save-campaign")
tap("dossier-apply",1.2)
tap("knowledge-refresh",1.2)
tap("party-knowledge-visited",1.2)
loc_knowledge=checkpoint()
tap("workspace-factions",1.2)
tap("directory-2-dossier-0",1.2)
tap("dossier-edit",1.)
slot("FactionImage")
tap("save-campaign")
tap("dossier-apply",1.2)
tap("knowledge-refresh",1.2)
tap("party-knowledge-known",1.2)
tap("workspace-items",1.2)
tap("directory-2-item-0",1.2)
slot("ItemImage")
tap("save-campaign",2.)
script=work/"journey.json"
script.write_text(json.dumps(dict(events=events)))
proxy=app/"scripts/worker-host-proxy.py"
wire=out/"artwork-knowledge.jsonl"
env=dict(os.environ,CAMPAIGN_HOST=str(proxy),CAMPAIGN_REAL_HOST=str(host),CAMPAIGN_WORKER_TEST_MODE="pass-through",CAMPAIGN_WORKER_TEST_LOG=str(wire))
env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
with (out/"native.log").open("w") as log:
    subprocess.run([binary,"--realtime","--window","gm","--size","1600x1700","--fps","30","--scale","1","--script",script,"--at",str(t),
                    "--tree-at",",".join(map(str,[npc_point,npc_prepared,npc_knowledge,loc_knowledge])),
                    "--snap",out/"saved.png","--tree",out/"saved.json"],env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
rows=[json.loads(line) for line in wire.read_text().splitlines()]
sent=lambda method:sum(r["method"]==method and r["phase"]=="sent" for r in rows)
for method,count in [("npc.update",1),("location.update",1),("faction.update",1),("item.update",1),("knowledge.set",3),("campaign.save",1)]:
    assert sent(method)==count,(method,sent(method),count)
for method in ["presentation.stage","presentation.play","presentation.tabs.apply","presentation.layers.apply"]:
    assert sent(method)==0
requests=[("campaign.open",{"path":str(package),"expectedRevision":0}), ("npc.get",{"npcId":npc["id"]}),
 ("location.get",{"locationId":loc["id"]}),("faction.get",{"factionId":fac["id"]}),("item.get",{"itemId":item["id"]}),
 *[("knowledge.get",{"target":{"kind":k,"id":r["id"]}}) for k,r in [("npc",npc),("location",loc),("faction",fac)]],("presentation.live",{}),("presentation.npc",{"npcId":npc["id"]}),("presentation.location",{"locationId":loc["id"]}),("presentation.faction",{"factionId":fac["id"]})]
result=[json.loads(x)["result"] for x in subprocess.check_output([host,"run"], text=True,input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)).splitlines()]
actual_npc=result[1]["npc"]
actual_loc=result[2]["location"]
actual_fac=result[3]["faction"]
actual_item=result[4]["item"]
slots=[actual_npc["presentation"]["banner"],actual_npc["presentation"]["portrait"],actual_npc["presentation"]["statblock"]["tokenImage"],actual_loc["banner"],actual_loc["image"],actual_fac["image"],actual_item["image"]]
for a in slots:
    assert a["url"].startswith("data:image/webp;base64,"),a
assert len({a["url"] for a in slots})==7
npc["presentation"]["banner"],npc["presentation"]["portrait"],npc["presentation"]["statblock"]["tokenImage"]=slots[:3]
loc["banner"],loc["image"],fac["image"],item["image"]=slots[3:]
loc["partyKnowledge"]="visited"
assert (actual_npc,actual_loc,actual_fac,actual_item)==(npc,loc,fac,item)
assert result[9]["portraitUrl"]==slots[1]["url"]
assert result[10]["imageUrl"]==slots[4]["url"]
assert result[11]["imageUrl"]==slots[5]["url"]
public=json.dumps(result[9:])
assert "PRIVATE_" not in public and all(slots[i]["url"] not in public for i in [0,2,3,6])
assert [r["state"] for r in result[5:8]]==["known","visited","known"],result[5:8]
assert result[8] is None
print("Verified seven prepared artwork slots, three explicit classifications, single save and no public mutation:", package)
