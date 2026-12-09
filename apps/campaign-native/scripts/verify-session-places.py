#!/usr/bin/env python3
"""Real native private planned-place / recorded-visit verification, synthetic only."""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

app=Path(__file__).resolve().parent.parent
host=os.environ.get("CAMPAIGN_HOST",str(app.parent.parent/"target/debug/campaign"))
binary=os.environ.get("CAMPAIGN_NATIVE_BIN",str(app/"target/debug/campaign-native"))
out=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True,exist_ok=True)
work=Path(tempfile.mkdtemp(prefix="places-packages-",dir=out))
package=work/"places.campaign"
p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
serial=rev=0
def call(method,fail=False,**params):
    global serial,rev
    serial+=1
    p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
    row=json.loads(p.stdout.readline())
    if fail:
        assert "error" in row,row
        return row["error"]
    assert "result" in row,row
    r=row["result"]
    if isinstance(r,dict):rev=r.get("revision",rev)
    return r
def edit(method,**params):return call(method,expectedRevision=rev,**params)
def note(t):return [{"type":"p","children":[{"text":t}]}]
def loc(id):return {"kind":"location","locationId":id}
def pin(map_id):return {"kind":"pin","mapId":map_id,"pinId":"same pin"}
edit("campaign.new",name="Synthetic historical session places")
npc=edit("npc.create",name="Lantern Scout")["npc"]
npc["presentation"]["playerDescription"]="A patient scout."
edit("npc.update",npcId=npc["id"],presentation=npc["presentation"])
old=edit("location.create",name="Old quay")["location"]
now=edit("location.create",name="Current quay")["location"]
archived=edit("location.create",name="Archived secret location")["location"]
def map_create(name,location):
    return edit("map.create",name=name,kind="Dungeon",image={"type":"img","url":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg=="},width=4,height=4,
        pins=[{"id":"same pin","label":"Dock marker","locationId":location["id"],"x":.5,"y":.5,"destinationMapId":None}],party={"x":.25,"y":.75})["map"]
a=map_create("Map A",old);b=map_create("Map B",old);c=map_create("Archived secret map",archived)
session=edit("session.create",title="Market day",prep=note("PRIVATE_PREP_CANARY"),
    happened=[{"type":"p","children":[{"text":"PRIVATE_HISTORY","bold":True}]},{"type":"futureWidget","opaque":{"keep":True},"children":[{"text":"PRIVATE_OPAQUE"}]}],
    whereLeftOff=note("Prior events"),summary=note("Private GM recap"),
    beats=[{"id":"beat","title":"Meet the courier","status":"planned","notes":note("PRIVATE_BEAT_CANARY")}],
    links=[{"kind":"npc","targetId":npc["id"],"label":"PRIVATE_LINK"}])["session"]
sid=session["id"]
edit("session.beat.setPlace",sessionId=sid,beatId="beat",place=pin(a["id"]))
first=edit("session.visit.record",sessionId=sid,place=pin(a["id"]),note="PRIVATE_OLD_HISTORICAL")["session"]["visits"][0]
second=edit("session.visit.record",sessionId=sid,place=loc(now["id"]),note="Temporary removable visit")["session"]["visits"][1]
a["pins"][0]["locationId"]=now["id"];a=edit("map.update",map=a)["map"]
edit("record.archive",target={"kind":"location","id":archived["id"]})
edit("record.archive",target={"kind":"map","id":c["id"]})
archived_session=edit("session.create",title="Archived session")["session"]
edit("record.archive",target={"kind":"session","id":archived_session["id"]})
before=call("campaign.inspect");history=call("history.status")
call("session.visit.record",fail=True,sessionId=archived_session["id"],place=loc(old["id"]),expectedRevision=rev)
call("session.visit.record",fail=True,sessionId=sid,place=loc(archived["id"]),expectedRevision=rev)
call("session.beat.setPlace",fail=True,sessionId=sid,beatId="beat",place=pin(c["id"]),expectedRevision=rev)
call("session.visit.record",fail=True,sessionId=sid,place=pin(a["id"]),expectedRevision=rev-1)
assert call("campaign.inspect")==before and call("history.status")==history
edit("campaign.save",path=str(package))
baseline=call("campaign.inspect")["campaign"]
session=call("session.get",sessionId=sid)["session"]
def presenter(method,**extra):
    status=call("presentation.status")
    return call(method,campaignId=status["campaignId"],expectedPresentationRevision=status["presentationRevision"],**extra)
presenter("presentation.stage",selection={"kind":"npc","npcId":npc["id"]});presenter("presentation.play");presenter("presentation.pause")
ws=call("workspace.status")
call("workspace.apply",campaignId=ws["campaignId"],expectedWorkspaceRevision=ws["workspaceRevision"],
    action={"kind":"open","destination":{"kind":"record","recordKind":"session","recordId":sid}})
p.stdin.close();assert p.wait()==0
literal="  PRIVATE_NEW_VISIT <img> literal  "
corrected="  PRIVATE_NOTE_ONLY literal  "
def opening():
    return [dict(t=.4,type="tap",key="browse-open",hold=.04,window="gm"),dict(t=.85,type="file-dialog",path=str(package),window="gm"),
            dict(t=1.4,type="tap",key="open-campaign",hold=.04,window="gm")]
def tap(e,t,key):e.append(dict(t=t,type="tap",key=key,hold=.04,window="gm"))
def typ(e,t,value):e.append(dict(t=t,type="type",text=value,every=0,window="gm"))
def select_all(e,t):e.append(dict(t=t,type="key",name="a",cmd=True,window="gm"))
def run(name,events,at,checkpoints=None,window="gm"):
    script=work/(name+".json");script.write_text(json.dumps(dict(events=events)))
    wire=out/(name+"-wire.jsonl")
    env=dict(os.environ,CAMPAIGN_HOST=str(app/"scripts/worker-host-proxy.py"),CAMPAIGN_REAL_HOST=host,
        CAMPAIGN_WORKER_TEST_MODE="pass-through",CAMPAIGN_WORKER_TEST_LOG=str(wire))
    args=[binary,"--realtime","--window",window,"--size","1600x1500","--fps","30","--scale","1","--script",str(script),"--at",str(at),
          "--snap",str(out/(name+".png")),"--tree",str(out/(name+".json"))]
    if checkpoints:args.extend(["--tree-at",checkpoints])
    with (out/(name+".log")).open("w") as log:subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
    tree=json.loads((out/(name+".json")).read_text())
    return tree,[json.loads(x) for x in wire.read_text().splitlines()]
def has(tree,text):return any(text in (x.get("text") or "") for x in tree["elements"])
def sent(wire,m):return sum(r["phase"]=="sent" and r["method"]==m for r in wire)
def frame(i):return json.loads((out/f"places.{i}.json").read_text())
def readback():
    req=[("campaign.open",dict(path=str(package),expectedRevision=0)),("session.get",dict(sessionId=sid)),
         ("session.places",dict(sessionId=sid)),("presentation.status",{}),("presentation.live",{})]
    rows=[json.loads(x) for x in subprocess.check_output([host,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in req),text=True).splitlines()]
    assert all("result" in r for r in rows),rows
    return [r["result"] for r in rows]
e=opening()
tap(e,3,"session-places-open")
tap(e,4.2,"session-places-new-visit");tap(e,5,"session-places-note");typ(e,5.15,literal)
tap(e,7.6,"session-places-choice-3");tap(e,9.5,"session-places-review")
tap(e,10.5,"workspace-threads");tap(e,11,"draft-nav-cancel");tap(e,11.5,"save-campaign");tap(e,13,"session-places-confirm")
tap(e,15.2,"session-places-visit-0-edit");tap(e,16,"session-places-note");select_all(e,16.1);typ(e,16.25,corrected)
tap(e,17.1,"session-places-review");tap(e,18.2,"session-places-confirm")
tap(e,20.4,"session-places-visit-0-edit");tap(e,21.5,"session-places-choice-2")
tap(e,22.5,"session-places-review");tap(e,23.5,"session-places-confirm")
tap(e,25.7,"session-places-beat-0");tap(e,26.7,"session-places-clear-beat")
tap(e,27.7,"session-places-review");tap(e,28.7,"session-places-confirm")
tap(e,30.9,"session-places-beat-0");tap(e,32,"session-places-choice-3")
tap(e,33,"session-places-review");tap(e,34,"session-places-confirm")
tap(e,36.2,"session-places-visit-2-up");tap(e,37.2,"session-places-confirm")
tap(e,39.4,"session-places-visit-2-remove");tap(e,40.4,"session-places-confirm")
tap(e,42.6,"story-history-undo");tap(e,44.8,"story-history-redo");tap(e,47,"save-campaign")
tree,wire=run("places",e,48.8,"8.4,8.8,12.6,14.8,19.9,25.2,30.4,36,39,42,46.7")
assert sent(wire,"session.visit.record")==1 and sent(wire,"session.visit.update")==2
assert sent(wire,"session.beat.setPlace")==2 and sent(wire,"session.visit.reorder")==1 and sent(wire,"session.visit.remove")==1
assert sent(wire,"history.undo")==1 and sent(wire,"history.redo")==1 and sent(wire,"campaign.save")==1
assert sent(wire,"session.update")==0 and sent(wire,"session.capture")==0
frame0=frame(0)
choice3=next(x for x in frame0["elements"] if x.get("key")=="session-places-choice-3")
review0=next(x for x in frame0["elements"] if x.get("key")=="session-places-review")
assert choice3.get("fill")=="#eff0f2ff" and "Map B" in choice3.get("label","") and "same pin" in choice3.get("label","")
assert review0.get("focusable") is True,"exact selected choice did not enable Review"
assert next(x for x in frame0["elements"] if x.get("key")=="session-places-note").get("text")==literal
choices=[x.get("label","") for x in frame0["elements"] if str(x.get("key")).startswith("session-places-choice-")]
assert len(choices)==4 and all("Archived secret" not in label for label in choices)
assert any("Map A" in label and "same pin" in label for label in choices)
assert any("Map B" in label and "same pin" in label for label in choices)
# Timed scripts cannot gate the next event on an observed tree. This exact
# same-run checkpoint at 8.8s precedes Review at 9.5s; fail closed if the
# selected composite choice did not enable the exact form action.
choice_before_review=next(x for x in frame(1)["elements"] if x.get("key")=="session-places-choice-3")
review_before_review=next(x for x in frame(1)["elements"] if x.get("key")=="session-places-review")
assert choice_before_review.get("fill")=="#eff0f2ff" and review_before_review.get("focusable") is True
assert has(frame(2),"Confirm or cancel the session place draft explicitly before Save, Apply or switching.")
assert has(frame(4),"Source unavailable or relinked; historical location retained.") and has(frame(4),"PRIVATE_NOTE_ONLY literal")
assert has(frame(5),"Source still resolves to recorded location.")
assert has(frame(6),"No planned place")
opened,actual,places,present,live=readback()
expected=json.loads(json.dumps(session))
expected["visits"][0]["note"]=corrected
expected["visits"][0]["locationId"]=now["id"]
new_visit=actual["session"]["visits"][1]
assert new_visit["id"] not in [first["id"],second["id"]]
assert new_visit=={"id":new_visit["id"],"locationId":old["id"],"pin":{"mapId":b["id"],"pinId":"same pin"},"note":literal},new_visit
expected["visits"]=[expected["visits"][0],new_visit]
expected["beats"][0]["place"]=pin(b["id"])
assert actual["session"]==expected,(actual,expected)
campaign=opened["campaign"];compare=json.loads(json.dumps(campaign))
compare["sessions"]=baseline["sessions"];compare["updatedAt"]=baseline["updatedAt"]
assert compare==baseline
assert present["checkpointPaused"] is True and present["live"]["kind"]=="npc" and present["live"]["description"]=="A patient scout."
assert live is None and "PRIVATE_" not in json.dumps(present)
assert places["visits"][0]["pin"]["matchesRecordedLocation"] is True
assert places["planned"][0]["place"]["place"]==pin(b["id"])
# Fresh GUI package reopen restores the focused session, not the local mode;
# explicitly enter accepted places again, preserving paused checkpoint.
e=opening();tap(e,3,"session-places-open")
tree,wire=run("places-reopen",e,4.5)
assert has(tree,"Source still resolves to recorded location.") and has(tree,literal) and has(tree,corrected)
assert sent(wire,"session.visit.record")==0 and sent(wire,"session.visit.update")==0
print(f"Native session places: exact composite references, explicit edits, historical correction, undo/redo, reopen and privacy verified: {out}")
