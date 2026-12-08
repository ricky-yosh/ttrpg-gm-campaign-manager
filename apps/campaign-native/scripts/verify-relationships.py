#!/usr/bin/env python3
"""Real native GM directed relationship workflow; fresh synthetic packages only."""
import json,os,subprocess,sys,tempfile
from pathlib import Path
app=Path(__file__).resolve().parent.parent
host=Path(os.environ.get("CAMPAIGN_RELATIONSHIP_REAL_HOST",os.environ.get("CAMPAIGN_HOST",app.parent.parent/"target/debug/campaign"))).resolve()
binary=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",app/"target/debug/campaign-native")).resolve()
def proxy():
    mode=os.environ["CAMPAIGN_RELATIONSHIP_PROXY"]
    p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    mutation=False
    try:
        with open(os.environ["CAMPAIGN_RELATIONSHIP_WIRE"],"w",buffering=1) as log:
            for line in sys.stdin:
                request=json.loads(line);method=request["method"]
                entry=dict(method=method,phase="sent")
                if method in ("npc.update","location.update","thread.update","session.update","presentation.live","campaign.open"):entry["params"]=request["params"]
                log.write(json.dumps(entry)+"\n")
                p.stdin.write(line);p.stdin.flush();response=p.stdout.readline()
                if not response:break
                r=json.loads(response);ok="result" in r
                if ok and method=="npc.update":
                    mutation=True
                    if mode=="bad-ack":
                        r["result"]["npc"]["name"]="SYNTHETIC WRONG ACK";response=json.dumps(r)+"\n"
                    if mode=="drop-ack":
                        log.write(json.dumps(dict(method=method,phase="dropped"))+"\n");break
                if mode=="bad-readback" and mutation and ok and method=="npc.get":
                    r["result"]["npc"]["name"]="SYNTHETIC WRONG READBACK";response=json.dumps(r)+"\n";mutation=False
                sys.stdout.write(response);sys.stdout.flush()
                entry=dict(method=method,phase="ack",ok=ok)
                if method in ("npc.update","location.update","thread.update","session.update","presentation.live","campaign.open"):entry["result" if ok else "error"]=r["result" if ok else "error"]
                log.write(json.dumps(entry)+"\n")
    except BrokenPipeError:pass
    finally:
        p.stdin.close()
        try:p.wait(timeout=3)
        except subprocess.TimeoutExpired:p.kill();p.wait()
if os.environ.get("CAMPAIGN_RELATIONSHIP_PROXY"):
    proxy();sys.exit()
out=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="native-relationship-"))
out.mkdir(parents=True,exist_ok=True)
def seed(name):
    work=Path(tempfile.mkdtemp(prefix=name+"-",dir=out));package=work/"synthetic.campaign"
    p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    serial=rev=0
    def call(method,**params):
        nonlocal serial,rev
        serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
        row=json.loads(p.stdout.readline());assert "result" in row,row
        r=row["result"];rev=r.get("revision",rev) if isinstance(r,dict) else rev;return r
    def edit(method,**params):return call(method,expectedRevision=rev,**params)
    edit("campaign.new",name="Private relationships (synthetic)")
    guide=edit("npc.create",name="A Guide")["npc"];friend=edit("npc.create",name="B Witness")["npc"]
    old=edit("npc.create",name="C Archived")["npc"];missing=edit("npc.create",name="D Missing")["npc"]
    loc=edit("location.create",name="Harbor")["location"]
    fac=edit("faction.create",name="Guild")["faction"]
    thread=edit("thread.create",title="Thread")["thread"]
    session=edit("session.create",title="Session")["session"]
    plain=edit("item.create",name="Plain relic")["item"];padded=edit("item.create",name="Padded relic")["item"]
    guide=edit("faction.affiliation.set",npcId=guide["id"],factionId=fac["id"],affiliation={"label":"Member","classification":{"kind":"member","role":"PRIVATE_ROLE"}})["npc"]
    guide["presentation"]["playerDescription"]="A patient guide."
    guide["presentation"]["relationships"]=[{"targetId":old["id"],"label":"Historical archived"},{"targetId":missing["id"],"label":"Historical missing"}]
    edit("npc.update",npcId=guide["id"],presentation=guide["presentation"])
    session["links"]=[{"kind":"npc","targetId":old["id"],"label":"Archived session link"},{"kind":"npc","targetId":missing["id"],"label":"Missing session link"},{"kind":"item","targetId":plain["id"],"label":"Plain item link"}]
    edit("session.update",session=session)
    edit("record.archive",target={"kind":"npc","id":old["id"]})
    target={"kind":"npc","id":missing["id"]}
    edit("record.deletePermanent",target=target,confirmation={"target":target,"confirmed":True})
    edit("campaign.save",path=str(package));p.stdin.close();assert p.wait()==0
    # Only our freshly created synthetic package, never a user campaign.
    import sqlite3
    with sqlite3.connect(package/"campaign.sqlite") as db:
        items=json.loads(db.execute("SELECT items_json FROM item_catalog").fetchone()[0])
        for item in items:item["id"]="same" if item["id"]==plain["id"] else " same "
        db.execute("UPDATE item_catalog SET items_json=?",(json.dumps(items),))
        session=json.loads(db.execute("SELECT record_json FROM session_record WHERE id=?",(session["id"],)).fetchone()[0])
        session["links"][2]["targetId"]="same"
        db.execute("UPDATE session_record SET record_json=? WHERE id=?",(json.dumps(session),session["id"]))
    db.close()
    return work,package,dict(guide=guide["id"],friend=friend["id"],old=old["id"],missing=missing["id"],loc=loc["id"],fac=fac["id"],thread=thread["id"],session=session["id"])
def tap(e,t,key):e.append(dict(t=t,type="tap",key=key,hold=.04,window="gm"))
def typ(e,t,text):e.append(dict(t=t,type="type",text=text,every=.02,window="gm"))
def replace(e,t,key,text):
    tap(e,t,key);e.append(dict(t=t+.15,type="key",name="a",cmd=True,window="gm"));typ(e,t+.3,text)
def opening(package):
    e=[];tap(e,.4,"browse-open");e.append(dict(t=.85,type="file-dialog",path=str(package),window="gm"));tap(e,1.4,"open-campaign");tap(e,3.1,"npc-0");return e
def run(name,work,e,at,checkpoints="",mode="normal",window="gm"):
    script=work/(name+"-journey.json");script.write_text(json.dumps(dict(events=e)))
    wire=out/(name+"-wire.jsonl")
    env=dict(os.environ,CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_RELATIONSHIP_REAL_HOST=str(host),CAMPAIGN_RELATIONSHIP_PROXY=mode,CAMPAIGN_RELATIONSHIP_WIRE=str(wire))
    env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    args=[binary,"--realtime","--window",window,"--size","1800x2400","--scale","1","--fps","30","--script",script,"--at",str(at),"--tree",out/f"{name}.json","--snap",out/f"{name}.png"]
    if checkpoints:args+=["--tree-at",checkpoints]
    with (out/f"{name}.log").open("w")as log:subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
    return json.loads((out/f"{name}.json").read_text()),[json.loads(l) for l in wire.read_text().splitlines()]
def at(name,i):return json.loads((out/f"{name}.{i}.json").read_text())
def visible(t,key):return " ".join(x.get("text")or""for x in t["elements"]if x.get("key")==key and not x.get("exiting",False))
def has(t,string):return any(string in (x.get("text")or"")and not x.get("exiting",False)for x in t["elements"])
def sent(w,m):return [x for x in w if x["phase"]=="sent"and x["method"]==m]
def ack(w,m):return [x for x in w if x["phase"]=="ack"and x["method"]==m]

def readback(pkg,ids):
    calls=[("campaign.open",dict(path=str(pkg),expectedRevision=0)),("npc.get",dict(npcId=ids["guide"])),("npc.get",dict(npcId=ids["friend"])),("location.get",dict(locationId=ids["loc"])),("thread.get",dict(threadId=ids["thread"])),("session.get",dict(sessionId=ids["session"])),("presentation.status",{}),("presentation.live",{})]
    raw="".join(json.dumps(dict(method=m,params=p))+"\n"for m,p in calls)
    r=[json.loads(l)for l in subprocess.check_output([host,"run"],input=raw,text=True).splitlines()]
    assert all("result"in x for x in r),r;return [x["result"]for x in r]
def journey(package):
    e=opening(package);tap(e,4.3,"stage-npc");tap(e,5.6,"play");tap(e,7.0,"pause");tap(e,7.7,"shell-mode-gm")
    tap(e,8.3,"relationship-open");replace(e,9.3,"relationship-label-1","  PRIVATE_MISSING_NPC é  ")
    tap(e,11.0,"relationship-remove-0");tap(e,12.1,"relationship-add-0")
    replace(e,13.2,"relationship-label-1","  PRIVATE_WITNESS é  ")
    tap(e,15.0,"relationship-field-1");tap(e,16.0,"relationship-add-0")
    replace(e,17.0,"relationship-label-0","  PRIVATE_HARBOR é  ")
    tap(e,19.0,"save-campaign");tap(e,20.0,"workspace-locations");tap(e,20.5,"draft-nav-cancel")
    tap(e,21.0,"relationship-apply");tap(e,23.0,"relationship-back")
    tap(e,24.0,"workspace-locations");tap(e,25.5,"directory-2-dossier-0")
    tap(e,27.0,"relationship-open");tap(e,28.0,"relationship-add-1")
    replace(e,29.0,"relationship-label-0","  PRIVATE_ASSOC_NPC  ")
    tap(e,31.0,"relationship-field-1");tap(e,32.0,"relationship-add-0")
    replace(e,33.0,"relationship-label-0","  PRIVATE_ASSOC_FACTION  ")
    tap(e,35.0,"relationship-apply");tap(e,37.0,"relationship-back")
    tap(e,38.0,"workspace-threads");tap(e,39.5,"directory-2-story-0")
    tap(e,41.0,"relationship-open");tap(e,42.0,"relationship-add-0")
    replace(e,43.0,"relationship-label-0","  PRIVATE_THREAD_PERSON  ")
    tap(e,45.0,"relationship-field-1");tap(e,46.0,"relationship-add-0")
    replace(e,47.0,"relationship-label-0","  PRIVATE_THREAD_PLACE  ")
    tap(e,49.0,"relationship-field-2");tap(e,50.0,"relationship-add-0")
    replace(e,51.0,"relationship-label-0","  PRIVATE_THREAD_FACTION  ")
    tap(e,53.0,"relationship-apply");tap(e,55.0,"relationship-back")
    tap(e,56.0,"workspace-sessions");tap(e,57.5,"directory-2-story-0")
    tap(e,59.0,"relationship-open");tap(e,60.0,"relationship-kind-item");tap(e,61.0,"relationship-add-0")
    replace(e,62.0,"relationship-label-3","  PRIVATE_PADDED_ITEM é  ")
    replace(e,64.0,"relationship-label-1","  PRIVATE_SESSION_MISSING  ")
    tap(e,66.0,"relationship-apply");tap(e,68.0,"relationship-back");tap(e,69.0,"save-campaign");tap(e,71.0,"relationship-open")
    # Allow the acknowledged directory navigation to render before attempting
    # the exact row; additional captures below independently require readiness.
    for event in e:
        original=event["t"]
        event["t"] += sum(2.5 for boundary in (25.5,39.5,57.5) if original >= boundary)
    return e
work,pkg,ids=seed("full")
tree,wire=run("full",work,journey(pkg),80.5,"10.8,18.8,20.8,22.8,26.8,37.3,39.3,43.3,57.8,59.8,63.8,73.3,75.3")
assert has(at("full",0),"Archived · historical link")
assert has(at("full",0),"Unavailable · historical link retained")
assert "draft" in visible(at("full",2),"status").lower()
for checkpoint,key in ((4,"directory-2-dossier-0"),(7,"directory-2-story-0"),(10,"directory-2-story-0")):
    assert any(x.get("key")==key and not x.get("exiting",False) for x in at("full",checkpoint)["elements"]),at("full",checkpoint)
for checkpoint in (3,6,9,12):
    assert "Private relationship links applied" in visible(at("full",checkpoint),"status")
assert has(tree,"Archived · historical link") and has(tree,"Unavailable · historical link retained")
for method in ("npc.update","location.update","thread.update","session.update","campaign.save"):
    assert len(sent(wire,method))==1 and all(x["ok"] for x in ack(wire,method)),method
assert not sent(wire,"faction.affiliation.set")
assert len(sent(wire,"presentation.stage"))==1
# Exactly one explicit published frame; changing private edges while paused
# must neither change it nor cause another publication.
live=[x["result"] for x in ack(wire,"presentation.live") if x["ok"] and x["result"] is not None]
assert live and all(x==live[0] for x in live),live
assert not any("PRIVATE_" in json.dumps(x)for x in live)
r=readback(pkg,ids);guide=r[1]["npc"];friend=r[2]["npc"];loc=r[3]["location"];thread=r[4]["thread"];session=r[5]["session"]
def link(target,label):return {"targetId":target,"label":label}
assert guide["presentation"]["relationships"]==[link(ids["missing"],"  PRIVATE_MISSING_NPC é  "),link(ids["friend"],"  PRIVATE_WITNESS é  ")]
assert guide["presentation"]["locations"]==[link(ids["loc"],"  PRIVATE_HARBOR é  ")]
assert guide["presentation"]["factions"]==[dict(link(ids["fac"],"Member"),classification={"kind":"member","role":"PRIVATE_ROLE"})]
assert friend["presentation"]["relationships"]==[] and friend["presentation"]["locations"]==[]
assert loc["associatedNpcs"]==[link(ids["friend"],"  PRIVATE_ASSOC_NPC  ")]
assert loc["associatedFactions"]==[link(ids["fac"],"  PRIVATE_ASSOC_FACTION  ")]
assert thread["people"]==[link(ids["guide"],"  PRIVATE_THREAD_PERSON  ")]
assert thread["locations"]==[link(ids["loc"],"  PRIVATE_THREAD_PLACE  ")]
assert thread["factions"]==[link(ids["fac"],"  PRIVATE_THREAD_FACTION  ")]
assert session["links"]==[dict(link(ids["old"],"Archived session link"),kind="npc"),dict(link(ids["missing"],"  PRIVATE_SESSION_MISSING  "),kind="npc"),dict(link("same","Plain item link"),kind="item"),dict(link(" same ","  PRIVATE_PADDED_ITEM é  "),kind="item")],session["links"]
assert r[-1] is None
assert "PRIVATE_" not in json.dumps(r[-2:])
# Fresh player renderer never receives private links, labels or role.
e=opening(pkg);tap(e,4.5,"play")
player,pwire=run("player",work,e,6.7,window="player")
assert visible(player,"public-name")=="A Guide" and visible(player,"public-description")=="A patient guide.",player
assert "PRIVATE_" not in json.dumps(player)
assert not sent(pwire,"npc.update") and not sent(pwire,"campaign.save")
for mode in ("bad-ack","drop-ack","bad-readback"):
    failwork,failpkg,failids=seed(mode)
    e=opening(failpkg);tap(e,4.5,"relationship-open");replace(e,5.4,"relationship-label-1","  PRIVATE_RECOVERY  ");tap(e,7.0,"relationship-apply")
    t,w=run(mode,failwork,e,10.0,mode=mode)
    assert len(sent(w,"npc.update"))==1 and not sent(w,"campaign.save")
    assert "reconcile" in visible(t,"status").lower() or "no automatic retry" in visible(t,"status").lower(),visible(t,"status")
    assert "PRIVATE_RECOVERY" in json.dumps(t),t
    assert readback(failpkg,failids)[1]["npc"]["presentation"]["relationships"][1]["label"]=="Historical missing"
print(f"Native four-owner exact directed historical relationships, independent readback, player isolation and uncertainty verified: {out}")
