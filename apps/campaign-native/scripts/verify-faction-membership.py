#!/usr/bin/env python3
"""Real native GM canonical faction workflow; fresh synthetic packages only."""
import json,os,subprocess,sys,tempfile
from pathlib import Path
app=Path(__file__).resolve().parent.parent
host=Path(os.environ.get("CAMPAIGN_FACTION_REAL_HOST",os.environ.get("CAMPAIGN_HOST",app.parent.parent/"target/debug/campaign"))).resolve()
binary=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",app/"target/debug/campaign-native")).resolve()
def proxy():
    mode=os.environ["CAMPAIGN_FACTION_PROXY"]
    p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    mutation=False
    try:
        with open(os.environ["CAMPAIGN_FACTION_WIRE"],"w",buffering=1) as log:
            for line in sys.stdin:
                request=json.loads(line);method=request["method"]
                entry=dict(method=method,phase="sent")
                if method in ("faction.affiliation.set","faction.structure.set","faction.members"):entry["params"]=request["params"]
                log.write(json.dumps(entry)+"\n")
                p.stdin.write(line);p.stdin.flush();response=p.stdout.readline()
                if not response:break
                r=json.loads(response);ok="result" in r
                if ok and method=="faction.affiliation.set":
                    mutation=True
                    if mode=="bad-ack":
                        r["result"]["npc"]["name"]="SYNTHETIC WRONG ACK";response=json.dumps(r)+"\n"
                    if mode=="drop-ack":
                        log.write(json.dumps(dict(method=method,phase="dropped"))+"\n");break
                if mode=="bad-readback" and mutation and ok and method=="npc.get":
                    r["result"]["npc"]["name"]="SYNTHETIC WRONG READBACK";response=json.dumps(r)+"\n";mutation=False
                sys.stdout.write(response);sys.stdout.flush()
                entry=dict(method=method,phase="ack",ok=ok)
                if method in ("faction.affiliation.set","faction.structure.set","faction.members"):entry["result" if ok else "error"]=r["result" if ok else "error"]
                log.write(json.dumps(entry)+"\n")
    except BrokenPipeError:pass
    finally:
        p.stdin.close()
        try:p.wait(timeout=3)
        except subprocess.TimeoutExpired:p.kill();p.wait()
if os.environ.get("CAMPAIGN_FACTION_PROXY"):
    proxy();sys.exit()
out=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="native-faction-"))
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
    edit("campaign.new",name="Canonical faction demo (synthetic)")
    guide=edit("npc.create",name="Guide")["npc"];friend=edit("npc.create",name="Friendly witness")["npc"];old=edit("npc.create",name="Historic member")["npc"]
    guild=edit("faction.create",name="Guild")["faction"];annex=edit("faction.create",name="Annex")["faction"]
    historic=edit("faction.create",name="Historical A")["faction"];retained=edit("faction.create",name="Historical B")["faction"]
    guild["description"]="Ordinary traders.";guild["gmNotes"]="PRIVATE_FACTION_NOTES_CANARY";edit("faction.update",faction=guild)
    guide["presentation"]["playerDescription"]="A patient guide."
    guide["presentation"]["factions"]=[{"targetId":guild["id"],"label":" mEmBeR "},{"targetId":historic["id"],"label":"Historical ally"},{"targetId":retained["id"],"label":"PRIVATE_RETAINED_LINK"}]
    friend["presentation"]["factions"]=[{"targetId":guild["id"],"label":" Friendly "}]
    old["presentation"]["factions"]=[{"targetId":guild["id"],"label":"Member"}]
    for npc in (guide,friend,old):edit("npc.update",npcId=npc["id"],presentation=npc["presentation"])
    edit("record.archive",target={"kind":"faction","id":historic["id"]})
    edit("record.archive",target={"kind":"faction","id":retained["id"]})
    edit("record.archive",target={"kind":"npc","id":old["id"]})
    edit("campaign.save",path=str(package));p.stdin.close();assert p.wait()==0
    return work,package,dict(guide=guide["id"],friend=friend["id"],old=old["id"],guild=guild["id"],annex=annex["id"],historic=historic["id"],retained=retained["id"])
def tap(e,t,key):
    # The native status-check button is mounted only when the verified
    # host is ready and authoritative controls are not blocked. A scripted
    # wait_s waits for an actual live key with the virtual clock stopped;
    # merely move the pointer there (never click or send a check RPC).
    # This avoids a fixed-time tap racing a short elapsed-only heartbeat.
    e.append(dict(t=t,type="move",key="check-host-state",wait_s=4.,window="gm"))
    e.append(dict(t=t,type="tap",key=key,hold=.04,wait_s=4.,window="gm"))
def typ(e,t,text):e.append(dict(t=t,type="type",text=text,every=.02,window="gm"))
def replace(e,t,key,text):
    tap(e,t,key);e.append(dict(t=t+.15,type="key",name="a",cmd=True,window="gm"));typ(e,t+.3,text)
def opening(package):
    e=[];tap(e,.4,"browse-open");e.append(dict(t=.85,type="file-dialog",path=str(package),window="gm"));tap(e,1.4,"open-campaign");tap(e,3.1,"npc-0");return e
def npc_phase(e,start=4.5):
    tap(e,start,"faction-open")
    # One admitted local selection/classification, before role input.
    tap(e,start+1.15,"faction-affiliation-0")
    tap(e,start+2.2,"faction-class-member")
    tap(e,start+2.9,"faction-member-role");typ(e,start+3.1," PRIVATE_ROLE_NPC ")
def run(name,work,e,at,checkpoints="",mode="normal",window="gm"):
    script=work/(name+"-journey.json");script.write_text(json.dumps(dict(events=e)))
    wire=out/(name+"-wire.jsonl")
    env=dict(os.environ,CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_FACTION_REAL_HOST=str(host),CAMPAIGN_FACTION_PROXY=mode,CAMPAIGN_FACTION_WIRE=str(wire))
    env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    args=[binary,"--realtime","--window",window,"--size","1600x1800" if window=="gm" else "1600x1500","--scale","1","--fps","30","--script",script,"--at",str(at),"--tree",out/f"{name}.json","--snap",out/f"{name}.png"]
    if checkpoints:args+=["--tree-at",checkpoints]
    with (out/f"{name}.log").open("w")as log:subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
    return json.loads((out/f"{name}.json").read_text()),[json.loads(l) for l in wire.read_text().splitlines()]
def readback(package,ids):
    calls=[("campaign.open",dict(path=str(package),expectedRevision=0)),("npc.get",dict(npcId=ids["guide"])),("npc.get",dict(npcId=ids["friend"])),("faction.get",dict(factionId=ids["guild"])),("faction.get",dict(factionId=ids["annex"])),("faction.members",dict(factionId=ids["guild"],scope="active",offset=0,limit=50)),("faction.members",dict(factionId=ids["guild"],scope="all",offset=0,limit=50)),("presentation.faction",dict(factionId=ids["guild"])),("presentation.status",{}),("presentation.live",{})]
    raw="".join(json.dumps(dict(method=m,params=p))+"\n"for m,p in calls)
    r=[json.loads(l)for l in subprocess.check_output([host,"run"],input=raw,text=True).splitlines()]
    assert all("result"in x for x in r),r;return [x["result"]for x in r]
def at(name,i):return json.loads((out/f"{name}.{i}.json").read_text())
def visible(t,key):return " ".join(x.get("text")or""for x in t["elements"]if x.get("key")==key and not x.get("exiting",False))
def has(t,string):return any(string in (x.get("text")or"")and not x.get("exiting",False)for x in t["elements"])
def sent(w,m):return [x for x in w if x["phase"]=="sent"and x["method"]==m]
def ack(w,m):return [x for x in w if x["phase"]=="ack"and x["method"]==m]
def journey(package):
    e=opening(package);tap(e,4.3,"stage-npc");tap(e,5.6,"play");tap(e,7.0,"pause")
    npc_phase(e,8.3)
    tap(e,12.5,"save-campaign");tap(e,13.2,"workspace-factions") # dirty guarded, no implicit apply
    tap(e,14.0,"faction-affiliation-apply")
    tap(e,15.6,"faction-affiliation-1");tap(e,16.4,"faction-affiliation-remove")
    tap(e,18.2,"faction-back");tap(e,19.0,"workspace-factions");tap(e,20.4,"directory-2-dossier-0")
    tap(e,21.7,"faction-open");tap(e,22.5,"faction-members-all")
    tap(e,24.0,"faction-members-active")
    tap(e,25.4,"faction-npc-1") # active Friendly legacy target, not yet member
    tap(e,26.8,"faction-class-member");replace(e,27.5,"faction-affiliation-label","Member")
    tap(e,28.6,"faction-member-role");typ(e,28.8," PRIVATE_ROLE_FACTION ")
    tap(e,29.9,"faction-affiliation-apply")
    tap(e,31.4,"faction-members-active")
    tap(e,32.8,"faction-structure-target-0");tap(e,33.6,"faction-parent-set")
    tap(e,35.2,"faction-structure-target-0");tap(e,36.0,"faction-relation-label");typ(e,36.2,"PRIVATE_TREATY_CANARY")
    tap(e,37.2,"faction-ally-set")
    tap(e,39.2,"save-campaign");tap(e,41.4,"stage-faction");tap(e,42.8,"resume")
    return e
if len(sys.argv)>2 and sys.argv[2]=="probe":
    work,pkg,ids=seed("probe")
    tree,wire=run("probe",work,journey(pkg),10.0,"8.5,8.9,9.3,9.8")
    assert any(x.get("key")=="faction-class-member" and x.get("focusable") for x in tree["elements"]),tree
    assert not sent(wire,"faction.affiliation.set") and not sent(wire,"faction.structure.set") and not sent(wire,"state.events")
    print(f"Local-only faction selection probe: {out}")
    sys.exit()
work,pkg,ids=seed("full")
tree,wire=run("full",work,journey(pkg),45.4,"13.0,13.7,15.3,17.8,23.7,25.0,31.2,32.5,34.9,38.8,41.2")
assert len(sent(wire,"faction.affiliation.set"))==3 and len(sent(wire,"faction.structure.set"))==2 and len(sent(wire,"campaign.save"))==1,wire
assert not sent(wire,"state.events"),wire
assert "canonical faction draft" in visible(at("full",0),"status").lower()
pages=[x["result"] for x in ack(wire,"faction.members") if x["ok"]]
assert [[m["npcId"] for m in p["members"]] for p in pages]==[[ids["guide"],ids["old"]],[ids["guide"]],[ids["guide"],ids["friend"]]],pages
assert has(at("full",4),"Historic member") and not has(at("full",5),"Historic member")
assert has(at("full",7),"PRIVATE_ROLE_FACTION") and has(at("full",7),"PRIVATE_ROLE_NPC")
r=readback(pkg,ids);guide=r[1]["npc"];friend=r[2]["npc"];guild=r[3]["faction"];annex=r[4]["faction"]
links=guide["presentation"]["factions"];assert links==[{"targetId":ids["guild"],"label":" mEmBeR ","classification":{"kind":"member","role":" PRIVATE_ROLE_NPC "}},{"targetId":ids["retained"],"label":"PRIVATE_RETAINED_LINK"}],links
assert friend["presentation"]["factions"]==[{"targetId":ids["guild"],"label":"Member","classification":{"kind":"member","role":" PRIVATE_ROLE_FACTION "}}]
assert guild["structure"]=={"parentId":ids["annex"],"allies":[{"targetId":ids["annex"],"label":"PRIVATE_TREATY_CANARY"}],"rivals":[]}
assert "structure" not in annex
assert r[5]["total"]==2 and r[6]["total"]==3
assert not any(canary in json.dumps(r[7:])for canary in ("PRIVATE_ROLE","PRIVATE_TREATY","PRIVATE_RETAINED","PRIVATE_FACTION_NOTES"))
assert r[-1] is None # reopening merely restores stopped checkpoint
# Reopen the saved package in a fresh GUI process; explicit Play restores
# its saved public faction checkpoint. The independent player window never
# receives canonical membership, historical links, roles or structure.
e=opening(pkg);tap(e,4.5,"play")
player,pwire=run("player",work,e,6.7,window="player")
assert visible(player,"public-name")=="Guild" and visible(player,"public-description")=="Ordinary traders.",player
assert not any(canary in json.dumps(player)for canary in ("PRIVATE_ROLE","PRIVATE_TREATY","PRIVATE_RETAINED","PRIVATE_FACTION_NOTES"))
assert not sent(pwire,"faction.affiliation.set") and not sent(pwire,"faction.structure.set") and not sent(pwire,"campaign.save") and not sent(pwire,"state.events")
# Unsupported accepted acknowledgement, lost result, and same-revision
# altered changed NPC readback are never retried or implicitly saved.
for mode in ("bad-ack","drop-ack","bad-readback"):
    failwork,failpkg,failids=seed(mode)
    e=opening(failpkg);npc_phase(e,4.5);tap(e,8.9,"faction-affiliation-apply")
    t,w=run(mode,failwork,e,11.2,mode=mode)
    assert len(sent(w,"faction.affiliation.set"))==1 and not sent(w,"campaign.save") and not sent(w,"state.events")
    assert "no automatic retry" in visible(t,"status") or "reconcile" in visible(t,"status").lower(),visible(t,"status")
    assert "SYNTHETIC WRONG" not in visible(t,"status")
    saved=readback(failpkg,failids)
    assert saved[1]["npc"]["presentation"]["factions"][0]=={"targetId":failids["guild"],"label":" mEmBeR "}
print(f"Native canonical faction two-page workflow, exact private labels/roles, computed membership, directed structure, actual player redaction and uncertainty verified: {out}")
