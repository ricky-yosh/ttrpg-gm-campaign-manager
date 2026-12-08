#!/usr/bin/env python3
"""Real private capture and composite historical thread origin, synthetic package only."""
import json, os, subprocess, sys, tempfile
from pathlib import Path
app = Path(__file__).resolve().parent.parent
host = os.environ.get("CAMPAIGN_HOST", str(app.parent.parent/"target/debug/campaign"))
binary = os.environ.get("CAMPAIGN_NATIVE_BIN", str(app/"target/debug/campaign-native"))
out=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True,exist_ok=True)
work=Path(tempfile.mkdtemp(dir=out))
package=work/"story.campaign"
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
edit("campaign.new",name="Synthetic Capture and origin")
npc=edit("npc.create",name="Lantern Scout")["npc"]
npc["presentation"]["playerDescription"]="A patient scout."
edit("npc.update",npcId=npc["id"],presentation=npc["presentation"])
loc=edit("location.create",name="Harbor")["location"]
def session(title,beat):
    return edit("session.create",title=title,whereLeftOff=note("Reached harbor"),prep=note("PRIVATE_PREP_CANARY"),
        happened=[{"type":"p","children":[{"text":"Private events","bold":True}]},{"type":"customWidget","future":{"keep":True},"children":[{"text":"PRIVATE_OPAQUE_CANARY"}]}],
        summary=note("GM-authored recap"),beats=[{"id":"same-beat","title":beat,"status":"planned","notes":note("PRIVATE_BEAT_CANARY")}],
        links=[{"kind":"npc","targetId":npc["id"],"label":"PRIVATE_LINK_CANARY"}])["session"]
a=session("Market day","Meet scout");b=session("Harbor arrival","Courier beat");c=session("Archived session","Old beat")
place={"kind":"location","locationId":loc["id"]}
edit("session.beat.setPlace",sessionId=a["id"],beatId="same-beat",place=place)
edit("session.visit.record",sessionId=a["id"],place=place,note="PRIVATE_VISIT_CANARY")
a=call("session.get",sessionId=a["id"])["session"]
thread=edit("thread.create",title="The courier")["thread"]
thread["originRef"]={"kind":"beat","sessionId":c["id"],"beatId":"same-beat"}
thread["origin"]="Written origin unchanged"
thread["currentSituation"]=[{"type":"p","children":[{"text":"PRIVATE_THREAD_CANARY","italic":True}]},{"type":"customWidget","children":[{"text":"PRIVATE_THREAD_OPAQUE"}]}]
thread=edit("thread.update",thread=thread)["thread"]
edit("record.archive",target={"kind":"session","id":c["id"]})
before=call("campaign.inspect");history=call("history.status")
call("session.capture",fail=True,sessionId=c["id"],text="Archived forbidden",expectedRevision=rev)
call("session.capture",fail=True,sessionId=a["id"],text="Stale forbidden",expectedRevision=rev-1)
assert call("campaign.inspect")==before and call("history.status")==history
edit("campaign.save",path=str(package))
# Persist an explicitly paused saved NPC checkpoint and a focused session.
# Opening the package stops output; only the GUI Play restores paused Live.
def presenter(method,**extra):
    status=call("presentation.status")
    return call(method,campaignId=status["campaignId"],expectedPresentationRevision=status["presentationRevision"],**extra)
presenter("presentation.stage",selection={"kind":"npc","npcId":npc["id"]})
presenter("presentation.play")
assert presenter("presentation.pause")["status"]=="paused"
ws=call("workspace.status")
call("workspace.apply",campaignId=ws["campaignId"],expectedWorkspaceRevision=ws["workspaceRevision"],
     action={"kind":"open","destination":{"kind":"record","recordKind":"session","recordId":a["id"]}})
p.stdin.close();assert p.wait()==0
capture="PRIVATE_CAPTURE_CANARY <img> literal"
def run(name,events,at,window="gm"):
    script=work/(name+".json");script.write_text(json.dumps(dict(events=events)))
    wire=out/(name+"-wire.jsonl")
    env=dict(os.environ,CAMPAIGN_HOST=str(app/"scripts/worker-host-proxy.py"),CAMPAIGN_REAL_HOST=host,
             CAMPAIGN_WORKER_TEST_MODE="delay-second-heartbeat" if name=="quick-capture" else "pass-through",CAMPAIGN_WORKER_TEST_LOG=str(wire))
    checkpoints={
        "quick-capture":["--tree-at",",".join(str(i/4) for i in range(20,81))],
        "thread-origin-set":["--tree-at","7.2,10.5"],
        "thread-origin-clear":["--tree-at","5.3"],
    }.get(name,[])
    with (out/(name+".log")).open("w") as log:
        subprocess.run([binary,"--realtime","--window",window,"--size","1600x1400","--scale","1","--fps","30","--script",str(script),
                        "--at",str(at),"--snap",str(out/(name+".png")),"--tree",str(out/(name+".json")),*checkpoints],env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
    return json.loads((out/(name+".json")).read_text()),[json.loads(l) for l in wire.read_text().splitlines()]
def opening():
    return [dict(t=.4,type="tap",key="browse-open",hold=.04,window="gm"),
            dict(t=.85,type="file-dialog",path=str(package),window="gm"),
            dict(t=1.4,type="tap",key="open-campaign",hold=.04,window="gm")]
def tap(e,t,k):e.append(dict(t=t,type="tap",key=k,hold=.04,window="gm"))
def typ(e,t,x):e.append(dict(t=t,type="type",text=x,every=0,window="gm"))
def scroll(e,t,dy):e.append(dict(t=t,type="scroll",key="pane-2-viewport",dy=dy,dur=.35,window="gm"))
def visible(tree,key):return " ".join(x.get("text","") or "" for x in tree["elements"] if x.get("key")==key)
def sent(wire,m):return sum(r["phase"]=="sent" and r["method"]==m for r in wire)
def readback():
    requests=[("campaign.open",dict(path=str(package),expectedRevision=0)),("session.get",dict(sessionId=a["id"])),
              ("thread.get",dict(threadId=thread["id"])),("presentation.status",{}),("presentation.live",{})]
    rows=[json.loads(x) for x in subprocess.check_output([host,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests),text=True).splitlines()]
    assert all("result" in r for r in rows),rows
    return [r["result"] for r in rows]
e=opening()
tap(e,3.2,"play")
tap(e,4.05,"shell-mode-gm")  # exact same private editor after automatic Presenter entry
tap(e,4.5,"session-capture-text")
# Extend the literal typing interval across the real delayed second
# heartbeat; the original multiple distinct busy-prefix assertion remains.
e.append(dict(t=4.8,type="type",text=capture,every=.42,window="gm"))
tap(e,20.7,"workspace-threads");tap(e,21.25,"draft-nav-cancel");tap(e,22,"save-campaign")
tap(e,23.5,"session-capture-submit");tap(e,25.5,"story-history-undo");tap(e,27.5,"story-history-redo");tap(e,29.5,"save-campaign")
tree,wire=run("quick-capture",e,31)
assert sent(wire,"session.capture")==1,wire
assert any(r["method"]=="presentation.heartbeat" and r["phase"]=="delayed" for r in wire)
# During a genuinely outstanding heartbeat, Save is inert while the exact
# same private editor remains focused and continues accepting text.
frames=[json.loads((out/f"quick-capture.{i}.json").read_text()) for i in range(61)]
def element(frame,key):
    return next(x for x in frame["elements"] if x.get("key")==key)
inputs=[element(f,"session-capture-text") for f in frames]
assert all(capture.startswith(x["text"]) and x["focused"] for x in inputs)
assert len(inputs[-1]["text"])>len(inputs[0]["text"])
busy_prefixes=[x["text"] for f,x in zip(frames,inputs)
               if element(f,"save-campaign")["inert"] and x["focused"] and not x["inert"]]
assert len(set(busy_prefixes))>=2,[(x["text"],element(f,"save-campaign")["inert"]) for f,x in zip(frames,inputs)]
assert sent(wire,"session.update")==0 and sent(wire,"campaign.save")==1
assert sent(wire,"history.undo")==1 and sent(wire,"history.redo")==1
assert capture in json.dumps(tree)
expected=json.loads(json.dumps(a));expected["happened"].extend(note(capture))
_,actual,untouched,presenter,live=readback()
assert actual["session"]==expected,(expected,actual)
assert untouched["thread"]==thread
assert presenter["checkpointPaused"] is True and presenter["live"]["kind"]=="npc" and presenter["live"]["description"]=="A patient scout." and live is None
assert "PRIVATE_" not in json.dumps(presenter)
e=opening()
tap(e,3,"workspace-threads");tap(e,4.2,"directory-2-story-0");tap(e,5.3,"thread-edit")
tap(e,6.4,"thread-title");e.append(dict(t=6.5,type="key",name="a",cmd=True,window="gm"));typ(e,6.65,"The courier revised")
# The historical origin sits below the metadata fields in the scrollable
# pane. Reveal the exact existing controls, then return to Apply at the top.
scroll(e,7.6,-450)
tap(e,8.4,"thread-origin-link-browse-1");scroll(e,9.0,-300)
tap(e,9.9,"thread-origin-link-link-beat-0")
scroll(e,10.8,1400);tap(e,11.8,"thread-apply");tap(e,13.4,"save-campaign")
tree,wire=run("thread-origin-set",e,15.4)
prior=json.loads((out/"thread-origin-set.0.json").read_text())
assert visible(prior,"thread-title")=="The courier revised"
assert any("Accepted: Archived session · archived / Old beat" in (x.get("text")or"") for x in prior["elements"]),prior
draft=json.loads((out/"thread-origin-set.1.json").read_text())
assert any("Draft: Harbor arrival" in (x.get("text")or"") and b["id"] in (x.get("text")or"") and "Courier beat · same-beat (not applied)" in (x.get("text")or"") for x in draft["elements"]),draft
assert sent(wire,"thread.update")==1 and sent(wire,"campaign.save")==1
expected_thread=json.loads(json.dumps(thread));expected_thread["title"]="The courier revised";expected_thread["originRef"]={"kind":"beat","sessionId":b["id"],"beatId":"same-beat"}
_,actual,origin,presenter,live=readback()
assert actual["session"]==expected and origin["thread"]==expected_thread,(expected_thread,origin)
assert live is None and "PRIVATE_" not in json.dumps(presenter)
e=opening();tap(e,3,"thread-edit");scroll(e,4.1,-450);tap(e,4.9,"thread-origin-link-clear")
scroll(e,5.6,1400);tap(e,6.5,"thread-apply");tap(e,8.0,"save-campaign")
tree,wire=run("thread-origin-clear",e,9.5)
draft=json.loads((out/"thread-origin-clear.0.json").read_text())
assert any("Draft: clear origin (not applied)" in (x.get("text")or"") for x in draft["elements"]),draft
assert sent(wire,"thread.update")==1 and sent(wire,"campaign.save")==1
expected_thread.pop("originRef")
_,actual,origin,presenter,live=readback()
assert actual["session"]==expected and origin["thread"]==expected_thread
assert live is None and "PRIVATE_" not in json.dumps(presenter)
print(f"Native capture, exact composite origin, undo/redo, reopen and privacy proof: {out}")
