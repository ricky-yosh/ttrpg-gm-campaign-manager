#!/usr/bin/env python3
"""Real synthetic NPC rich-note, session and thread GUI journey.
Uses the pass-through host proxy to verify a combined NPC edit is sent once.
"""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

app = Path(__file__).resolve().parent.parent
host = os.environ.get("CAMPAIGN_HOST", str(app.parent.parent/"target/debug/campaign"))
binary = os.environ.get("CAMPAIGN_NATIVE_BIN", str(app/"target/debug/campaign-native"))
out = Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True,exist_ok=True)
work = Path(tempfile.mkdtemp(prefix="story-packages-",dir=out))
proxy = app/"scripts/worker-host-proxy.py"

def note(text):
    return [{"type":"p","children":[{"text":text}]}]

def seed(name):
    path=work/f"{name}.campaign"
    p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    serial=rev=0
    def call(method,**params):
        nonlocal serial,rev
        serial+=1
        p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n")
        p.stdin.flush()
        row=json.loads(p.stdout.readline());assert "result" in row,row
        result=row["result"]
        if isinstance(result,dict):rev=result.get("revision",rev)
        return result
    def edit(method,**params):return call(method,expectedRevision=rev,**params)
    edit("campaign.new",name="Story editor proof (synthetic)")
    npc=edit("npc.create",name="Lantern Scout")["npc"]
    location=edit("location.create",name="Harbor")["location"]
    npc["presentation"]["playerDescription"]="A patient scout."
    npc["notes"]=[
        {"type":"h2","id":"heading","children":[{"text":"PRIVATE_NPC_CANARY","italic":True,"futureMark":{"keep":True}}]},
        {"type":"customWidget","children":[{"text":"PRIVATE_OPAQUE_CANARY"}],"future":{"keep":[1,True,None]}},
        {"type":"p","children":[{"text":"Unchanged second paragraph","bold":True}]}
    ]
    npc=edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],notes=npc["notes"])["npc"]
    session=edit("session.create",title="Market day",date="2026-12-05",whereLeftOff=note("Reached harbor"),
        prep=note("PRIVATE_PREP_CANARY"),happened=note("Private events"),summary=note("GM-authored recap"),
        beats=[{"id":"beat-a","title":"Meet scout","status":"planned","notes":note("PRIVATE_BEAT_CANARY")}],
        links=[{"kind":"npc","targetId":npc["id"],"label":"PRIVATE_SESSION_LINK"}])["session"]
    place={"kind":"location","locationId":location["id"]}
    edit("session.beat.setPlace",sessionId=session["id"],beatId="beat-a",place=place)
    edit("session.visit.record",sessionId=session["id"],place=place,note="PRIVATE_VISIT_CANARY")
    session=call("session.get",sessionId=session["id"])["session"]
    thread=edit("thread.create",title="The courier")["thread"]
    thread["playerReminder"]="A reminder to paraphrase."
    thread["currentSituation"]=[{"type":"p","children":[{"text":"PRIVATE_THREAD_CANARY","bold":True}]},
                                {"type":"customWidget","children":[{"text":"PRIVATE_THREAD_OPAQUE"}]}]
    thread["gmPossibilities"]=note("Private possibilities")
    thread["people"]=[{"targetId":npc["id"],"label":"PRIVATE_THREAD_LINK"}]
    thread=edit("thread.update",thread=thread)["thread"]
    edit("campaign.save",path=str(path))
    p.stdin.close();assert p.wait()==0
    return path,npc,session,thread

def capture(name,window,checkpoint,full):
    path,npc,session,thread=seed(name)
    events=[]
    if window=="player":
        events.append(dict(t=.02,type="resize",dw=400,dh=640,dur=.2,window="gm"))
    def tap(t,key):events.append(dict(t=t,type="tap",key=key,hold=.03,window="gm"))
    def type_at(t,text):events.append(dict(t=t,type="type",text=text,every=0,window="gm"))
    def select_all(t):events.append(dict(t=t,type="key",name="a",cmd=True,window="gm"))
    tap(.35,"open-path");type_at(.5,str(path));t=len(str(path))*.025+1.1
    tap(t,"open-campaign");tap(t+1,"npc-0")
    tap(t+1.65,"npc-edit");tap(t+2,"description-field");type_at(t+2.2," updated")
    tap(t+3,"npc-notes-leaf-0-c0");select_all(t+3.1);type_at(t+3.2,"PRIVATE_NPC_CANARY revised")
    tap(t+5.5,"workspace-sessions")  # Wait for the automatic recovery worker before this sole navigation attempt.
    tap(t+8,"draft-nav-cancel")
    suffix_start=len(events)
    if full:
        tap(t+5,"apply");tap(t+6,"save-campaign")
        tap(t+8,"stage-npc");tap(t+9,"play")
        tap(t+10,"workspace-sessions");tap(t+11,"directory-2-story-0")
        tap(t+11.6,"session-edit");tap(t+12,"session-title");select_all(t+12.1);type_at(t+12.2,"Market day revised")
        tap(t+13,"session-whereLeftOff-leaf-0-c0");select_all(t+13.1);type_at(t+13.2,"Reached harbor noted")
        tap(t+14.5,"save-campaign")
        tap(t+16,"workspace-sessions")
        tap(t+17,"new-story-title");type_at(t+17.2,"Extra session")
        tap(t+18,"create-story");tap(t+19,"save-campaign")
        tap(t+21,"workspace-threads");tap(t+22,"directory-2-story-0")
        tap(t+22.7,"thread-edit")
        tap(t+23.5,"thread-status-active")
        tap(t+24.3,"thread-title");select_all(t+24.4);type_at(t+24.5,"The courier revised")
        events.append(dict(t=t+25.3,type="scroll",key="pane-2-viewport",dy=-450,dur=.35,window="gm"))
        tap(t+26.3,"thread-current-leaf-0-c0");select_all(t+26.4);type_at(t+26.5,"PRIVATE_THREAD_CANARY revised")
        events.append(dict(t=t+27.5,type="scroll",key="pane-2-viewport",dy=1500,dur=.35,window="gm"))
        tap(t+28.5,"thread-apply");tap(t+30,"save-campaign")
        tap(t+34,"workspace-threads")
        tap(t+35.5,"new-story-title");select_all(t+35.65);type_at(t+35.8,"Extra thread")
        tap(t+37.5,"create-story");tap(t+39.5,"save-campaign")
        tap(t+43,"workspace-threads");tap(t+44,"directory-2-story-0")
        # Move the complete full-journey suffix four seconds, retaining each
        # action/ack interval and leaving one second after the sole Cancel.
        for event in events[suffix_start:]:
            event["t"]+=4.0
        # Reserve the existing 1.5 second mode-transition gap after Play. The
        # shifted original t+10 suffix now begins at t+14.
        for event in events[suffix_start:]:
            if event["t"]>=t+14:
                event["t"]+=1.5
        tap(t+14,"shell-mode-gm")
        checkpoint+=5.5
    # Sort the shifted full-journey suffix and the single mode transition.
    events.sort(key=lambda event:event["t"])
    script=work/f"{name}.json";script.write_text(json.dumps(dict(events=events)))
    environment=dict(os.environ,CAMPAIGN_HOST=str(proxy),CAMPAIGN_REAL_HOST=host,
        CAMPAIGN_WORKER_TEST_MODE="pass-through",CAMPAIGN_WORKER_TEST_LOG=str(out/f"{name}-wire.jsonl"))
    environment.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    with (out/f"{name}.log").open("w") as log:
        subprocess.run([binary,"--realtime","--window",window,"--size","1600x1400","--scale","1","--script",str(script),"--at",str(t+checkpoint),
                        "--snap",str(out/f"{name}.png"),"--tree",str(out/f"{name}.json")],env=environment,stdout=log,stderr=subprocess.STDOUT,check=True)
    tree=json.loads((out/f"{name}.json").read_text())
    wire=[json.loads(line) for line in (out/f"{name}-wire.jsonl").read_text().splitlines()]
    return path,npc,session,thread,tree,wire

def readback(path,npc,session,thread):
    requests=[
        ("campaign.open",dict(path=str(path),expectedRevision=0)),
        ("npc.get",dict(npcId=npc["id"])),
        ("session.get",dict(sessionId=session["id"])),
        ("thread.get",dict(threadId=thread["id"])),
        ("presentation.status",{}),
        ("presentation.live",{})
    ]
    data="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)
    rows=[json.loads(line) for line in subprocess.check_output([host,"run"],input=data,text=True).splitlines()]
    assert all("result" in row for row in rows),rows
    return [row["result"] for row in rows]

def visible(tree,key):
    return " ".join(e.get("text") or "" for e in tree["elements"] if e.get("key")==key)

def sent(wire,method):
    return sum(r["phase"]=="sent" and r["method"]==method for r in wire)

def restore_view(path,name,session_view):
    events=[dict(t=.35,type="tap",key="open-path",hold=.03,window="gm"),
            dict(t=.5,type="type",text=str(path),every=.025,window="gm")]
    t=len(str(path))*.025+1.1
    events.append(dict(t=t,type="tap",key="open-campaign",hold=.03,window="gm"))
    if session_view:
        events.extend([dict(t=t+1.1,type="tap",key="workspace-sessions",hold=.03,window="gm"),
                       dict(t=t+2.1,type="tap",key="directory-2-story-0",hold=.03,window="gm")])
        events.append(dict(t=t+2.8,type="tap",key="session-edit",hold=.03,window="gm"))
        checkpoint=t+3.6
    else:
        # The saved workspace's focused thread restores independently of the
        # stopped Presenter. Reveal its accepted private notes by scrolling.
        events.append(dict(t=t+1.2,type="tap",key="thread-edit",hold=.03,window="gm"))
        events.append(dict(t=t+2.2,type="scroll",key="pane-2-viewport",dy=-450,dur=.35,window="gm"))
        checkpoint=t+3.5
    script=work/f"{name}.json";script.write_text(json.dumps(dict(events=events)))
    environment=dict(os.environ,CAMPAIGN_HOST=host)
    environment.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    with (out/f"{name}.log").open("w") as log:
        subprocess.run([binary,"--realtime","--window","gm","--size","1600x1400","--scale","1","--script",str(script),"--at",str(checkpoint),
                        "--snap",str(out/f"{name}.png"),"--tree",str(out/f"{name}.json")],env=environment,stdout=log,stderr=subprocess.STDOUT,check=True)
    tree=json.loads((out/f"{name}.json").read_text())
    assert "Stopped" in visible(tree,"presenter-status")
    expected_stage=("stage-story-disabled","GM-only session") if session_view else ("stage-card-unavailable","Configure, reveal and Save card")
    assert any(e.get("key")==expected_stage[0] and e.get("label")==expected_stage[1] and not e.get("focusable") for e in tree["elements"])
    if session_view:
        assert visible(tree,"session-title")=="Market day revised"
        assert visible(tree,"session-whereLeftOff-leaf-0-c0")=="Reached harbor noted"
    else:
        assert visible(tree,"thread-title")=="The courier revised"
        assert visible(tree,"thread-current-leaf-0-c0")=="PRIVATE_THREAD_CANARY revised"
    return tree

# 2.5 seconds from one navigation tap to one Cancel tap; retain a further 1.5 seconds before capture.
dirty=capture("npc-draft","gm",9.5,False)
assert "Navigation canceled; working draft retained." in visible(dirty[4],"status"),visible(dirty[4],"status")
assert visible(dirty[4],"description-field")=="A patient scout. updated"
assert visible(dirty[4],"npc-notes-leaf-0-c0")=="PRIVATE_NPC_CANARY revised"
assert sent(dirty[5],"npc.update")==0
_,npc,session,thread,_,live=readback(*dirty[:4])
assert npc["npc"]==dirty[1] and session["session"]==dirty[2] and thread["thread"]==dirty[3] and live is None
done=capture("saved-player","player",46,True)
snapshot,npc,session,thread,presenter,live=readback(*done[:4])
expected=json.loads(json.dumps(done[1]))
expected["presentation"]["playerDescription"]="A patient scout. updated"
expected["notes"][0]["children"][0]["text"]="PRIVATE_NPC_CANARY revised"
assert npc["npc"]==expected,npc
expected=json.loads(json.dumps(done[2]))
expected["title"]="Market day revised";expected["whereLeftOff"][0]["children"][0]["text"]="Reached harbor noted"
assert session["session"]==expected,session
expected=json.loads(json.dumps(done[3]))
expected["title"]="The courier revised";expected["status"]="active";expected["currentSituation"][0]["children"][0]["text"]="PRIVATE_THREAD_CANARY revised"
assert thread["thread"]==expected,thread
assert sorted(r["title"] for r in snapshot["campaign"]["sessions"])==["Extra session","Market day revised"],snapshot["campaign"]["sessions"]
assert sorted(r["title"] for r in snapshot["campaign"]["threads"])==["Extra thread","The courier revised"],snapshot["campaign"]["threads"]
for method in ("npc.update","session.create","session.update","thread.create","thread.update"):
    assert sent(done[5],method)==1,(method,done[5])
assert presenter["live"]["kind"]=="npc" and presenter["live"]["description"]=="A patient scout. updated"
assert live is None
player=json.dumps(done[4])
assert "A patient scout. updated" in player
assert "PRIVATE_" not in player
restore_view(done[0],"restored-thread",False)
restore_view(done[0],"restored-session",True)
print(f"Native NPC combined edit, session and thread create/update, saved reopen, privacy and single-mutation wire evidence verified: {out}")
