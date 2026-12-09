#!/usr/bin/env python3
"""Synthetic actual native rich-note structural editor/owner persistence journey."""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

app = Path(__file__).resolve().parent.parent
host = os.environ.get("CAMPAIGN_HOST", str(app.parent.parent / "target/debug/campaign"))
binary = os.environ.get("CAMPAIGN_NATIVE_BIN", str(app / "target/debug/campaign-native"))
out = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True, exist_ok=True)
work = Path(tempfile.mkdtemp(prefix="rich-structure-packages-", dir=out))
proxy = app / "scripts/worker-host-proxy.py"


def note(text):
    return [{"type": "p", "children": [{"text": text}]}]


def seed(name):
    path = work / f"{name}.campaign"
    with subprocess.Popen([host, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as p:
        serial = rev = 0

        def call(method, **params):
            nonlocal serial, rev
            serial += 1
            p.stdin.write(json.dumps(dict(jsonrpc="2.0", id=serial, method=method, params=params)) + "\n")
            p.stdin.flush()
            row = json.loads(p.stdout.readline())
            assert "result" in row, row
            result = row["result"]
            if isinstance(result, dict):
                rev = result.get("revision", rev)
            return result

        def edit(method, **params):
            return call(method, expectedRevision=rev, **params)

        edit("campaign.new", name="Rich note structure (synthetic)")
        npc = edit("npc.create", name="Paper scribe")["npc"]
        npc["notes"] = [
            *note("PRIVATE_NPC_ALPHA omega"),
            {"type":"customWidget","children":[{"text":"PRIVATE_OPAQUE"}],"future":{"keep":[1,None]}},
            {"type":"img","url":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg==","width":"55%","caption":[{"text":"Keep private caption","italic":True}],"children":[{"text":""}],"future":{"keep":True}},
        ]
        npc["presentation"]["playerDescription"] = "A paper scribe."
        npc = edit("npc.update", npcId=npc["id"], presentation=npc["presentation"], notes=npc["notes"])["npc"]
        session = edit("session.create", title="Private session",
            whereLeftOff=[*note("PRIVATE_SESSION_ALPHA"), *note("Remove this explicit safe block"),
                         {"type":"customWidget","future":{"keep":True},"children":[{"text":"PRIVATE_SESSION_OPAQUE"}]}],
            prep=note("PRIVATE_PREP_KEEP"), happened=note("PRIVATE_HISTORY_KEEP"), summary=note("PRIVATE_SUMMARY_KEEP"),
            beats=[{"id":"beat","title":"Private beat","notes":note("PRIVATE_BEAT_KEEP"),"status":"planned"}],
            links=[{"kind":"npc","targetId":npc["id"],"label":"PRIVATE_LINK_KEEP"}])["session"]
        thread = edit("thread.create", title="Private thread")["thread"]
        thread["currentSituation"] = [*note("PRIVATE_THREAD_ALPHA"),
                                        {"type":"customWidget","children":[{"text":"PRIVATE_THREAD_OPAQUE"}],"future":[1,None]}]
        thread["gmPossibilities"] = note("PRIVATE_OTHER_KEEP")
        thread["people"] = [{"targetId":npc["id"],"label":"PRIVATE_THREAD_LINK"}]
        thread = edit("thread.update", thread=thread)["thread"]
        edit("campaign.save", path=str(path))
        p.stdin.close()
        assert p.wait() == 0
    return path, npc, session, thread


def readback(path, npc, session, thread):
    requests = [
        ("campaign.open", dict(path=str(path), expectedRevision=0)),
        ("npc.get", dict(npcId=npc["id"])),
        ("session.get", dict(sessionId=session["id"])),
        ("thread.get", dict(threadId=thread["id"])),
        ("presentation.live", {}),
    ]
    rows = [json.loads(line) for line in subprocess.check_output(
        [host, "run"], input="".join(json.dumps(dict(method=m, params=p))+"\n" for m,p in requests), text=True).splitlines()]
    assert all("result" in row for row in rows), rows
    return rows[1]["result"]["npc"], rows[2]["result"]["session"], rows[3]["result"]["thread"], rows[4]["result"]


def visible(tree, key):
    return " ".join(e.get("text") or "" for e in tree["elements"] if e.get("key") == key)


def sent(wire, method):
    return sum(r["phase"] == "sent" and r["method"] == method for r in wire)


def capture(name, owner, save=True):
    path, npc, session, thread = seed(name)
    assert readback(path,npc,session,thread) == (npc,session,thread,None), "Seed must roundtrip raw records"
    events=[]
    def tap(t,key):
        events.append(dict(t=t,type="tap",key=key,hold=.03,window="gm"))
    def type_at(t,value):
        events.append(dict(t=t,type="type",text=value,every=0,window="gm"))
    def scroll(t,dy):
        events.append(dict(t=t,type="scroll",key="pane-2-viewport",dy=dy,dur=.35,window="gm"))
    tap(.35,"open-path")
    type_at(.5,str(path))
    t=len(str(path))*.025+1.1
    tap(t,"open-campaign")
    t+=1.1
    expected_npc=json.loads(json.dumps(npc))
    expected_session=json.loads(json.dumps(session))
    expected_thread=json.loads(json.dumps(thread))
    if owner=="npc":
        prefix="npc-notes"
        tap(t,"npc-0")
        tap(t+.65,"npc-edit")
        tap(t+1,prefix+"-structure-toggle")
        tap(t+2,prefix+"-select-block-0")
        tap(t+3,prefix+"-insert-after-heading-0")
        tap(t+4,prefix+"-structure-undo")
        tap(t+5,prefix+"-structure-redo")
        tap(t+6,prefix+"-leaf-1-c0")
        type_at(t+6.2,"PRIVATE_NEW_HEADING")
        tap(t+7.5,prefix+"-select-block-2")
        tap(t+8.5,prefix+"-move-up-2")
        tap(t+9.5,prefix+"-select-leaf-0-c0")
        tap(t+10.5,prefix+"-mark-bold-whole-0-c0")
        tap(t+11.5,"workspace-sessions")  # explicit structural-draft disposition
        tap(t+12.0,"draft-nav-cancel")
        expected_npc["notes"][0]["children"][0]["bold"]=True
        expected_npc["notes"].insert(2,{"type":"h2","children":[{"text":"PRIVATE_NEW_HEADING"}]})
        end=t+12.4
    elif owner=="nested":
        prefix="session-whereLeftOff"
        tap(t,"workspace-sessions")
        tap(t+1,"directory-2-story-0")
        tap(t+2,"session-edit")
        tap(t+3,prefix+"-structure-toggle")
        tap(t+4,prefix+"-select-block-0")
        tap(t+5,prefix+"-insert-after-columns-0")
        tap(t+6,prefix+"-select-block-1-c0-c0")
        tap(t+7,prefix+"-insert-after-columns-1-c0-c0")
        tap(t+8,prefix+"-structure-undo")
        tap(t+9,prefix+"-structure-redo")
        tap(t+10,prefix+"-leaf-1-c0-c1-c0-c0-c0")
        type_at(t+10.3,"PRIVATE_NESTED_COLUMN")
        expected_session["whereLeftOff"].insert(1,{"type":"column_group","children":[
            {"type":"column","width":"50%","children":[*note(""),{"type":"column_group","children":[
                {"type":"column","width":"50%","children":note("PRIVATE_NESTED_COLUMN")},
                {"type":"column","width":"50%","children":note("")}]}]},
            {"type":"column","width":"50%","children":note("")}]})
        end=t+13
    elif owner=="session":
        prefix="session-whereLeftOff"
        tap(t,"workspace-sessions")
        tap(t+1,"directory-2-story-0")
        tap(t+2,"session-edit")
        tap(t+3,prefix+"-structure-toggle")
        tap(t+4,prefix+"-select-block-1")
        tap(t+5,prefix+"-arm-remove-1")
        tap(t+6,prefix+"-confirm-remove-1")
        tap(t+7,prefix+"-select-block-0")
        tap(t+8,prefix+"-insert-after-columns-0")
        tap(t+9,prefix+"-leaf-1-c0-c0-c0")
        type_at(t+9.3,"PRIVATE_NEW_COLUMN")
        expected_session["whereLeftOff"].pop(1)
        expected_session["whereLeftOff"].insert(1,{"type":"column_group","children":[
            {"type":"column","width":"50%","children":note("PRIVATE_NEW_COLUMN")},
            {"type":"column","width":"50%","children":note("")}]})
        end=t+11
    else:
        prefix="thread-current"
        tap(t,"workspace-threads")
        tap(t+1,"directory-2-story-0")
        tap(t+1.65,"thread-edit")
        scroll(t+2.3,-420)
        tap(t+3,prefix+"-structure-toggle")
        tap(t+4,prefix+"-select-block-0")
        tap(t+5,prefix+"-insert-after-bullets-0")
        tap(t+6,prefix+"-leaf-1-c0-c0-c0")
        type_at(t+6.3,"PRIVATE_LIST_ENTRY")
        tap(t+7.5,prefix+"-select-leaf-0-c0")
        tap(t+8.5,prefix+"-mark-italic-whole-0-c0")
        expected_thread["currentSituation"][0]["children"][0]["italic"]=True
        expected_thread["currentSituation"].insert(1,{"type":"ul","children":[{"type":"li","children":[{"type":"lic","children":[{"text":"PRIVATE_LIST_ENTRY"}]}]}]})
        end=t+10
    if save:
        if owner=="thread":
            scroll(end,1600)
            tap(end+1.1,"thread-apply")
            end+=2.7
        tap(end,"save-campaign")
        end+=2.0
    script=work/f"{name}.json"
    script.write_text(json.dumps(dict(events=events)))
    env=dict(os.environ,CAMPAIGN_HOST=str(proxy),CAMPAIGN_REAL_HOST=host,
             CAMPAIGN_WORKER_TEST_MODE="pass-through",CAMPAIGN_WORKER_TEST_LOG=str(out/f"{name}-wire.jsonl"))
    env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    with (out/f"{name}.log").open("w") as log:
        subprocess.run([binary,"--realtime","--window","gm","--size","1800x1900","--fps","30","--scale","1","--script",str(script),"--at",str(end),
                        "--snap",str(out/f"{name}.png"),"--tree",str(out/f"{name}.json")],env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
    tree=json.loads((out/f"{name}.json").read_text())
    wire=[json.loads(line) for line in (out/f"{name}-wire.jsonl").read_text().splitlines()]
    actual=readback(path,npc,session,thread)
    if not save:
        assert "Navigation canceled; working draft retained." in visible(tree,"status"),visible(tree,"status")
        assert visible(tree,"npc-notes-leaf-2-c0")=="PRIVATE_NEW_HEADING"
        assert not visible(tree,"npc-notes-structure-error")
        assert actual==(npc,session,thread,None),actual
    else:
        assert actual==(expected_npc,expected_session,expected_thread,None),actual
    owner_kind = "session" if owner == "nested" else owner
    for method in ["npc.update","session.update","thread.update"]:
        assert sent(wire, method)==int(save and method==f"{owner_kind}.update"),(method,wire)
    if owner == "nested":
        exact = [(r["phase"], r["method"], r.get("ok")) for r in wire
                 if r["method"] in {"session.update", "campaign.save"}]
        assert exact == [("sent", "session.update", None), ("ack", "session.update", True),
                         ("sent", "campaign.save", None), ("ack", "campaign.save", True)], exact
    assert not any(r["phase"]=="sent" and r["method"] in {"presentation.stage","presentation.play","presentation.layers.apply","presentation.tabs.apply"} for r in wire)
    return path,tree


cases = [("npc-dirty", "npc", False), ("npc-saved", "npc", True),
         ("nested-columns", "nested", True), ("session-saved", "session", True), ("thread-saved", "thread", True)]
for name,owner,save in cases:
    if len(sys.argv)>2 and name != sys.argv[2]:
        continue
    capture(name,owner,save)
print(f"Native rich structure owner persistence, exact raw readback, dirty and private boundaries verified: {out}")
