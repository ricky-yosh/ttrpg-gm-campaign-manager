#!/usr/bin/env python3
"""Real native v17 composition journey with synthetic saved records and CLI readback."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(__file__).resolve().parent.parent
host = os.environ.get("CAMPAIGN_HOST", str(app.parent.parent / "target/debug/campaign"))
binary = os.environ.get("CAMPAIGN_NATIVE_BIN", str(app / "target/debug/campaign-native"))
out = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True, exist_ok=True)
work = Path(tempfile.mkdtemp(prefix="composition-packages-", dir=out))
proxy = app / "scripts/worker-host-proxy.py"
PNG = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg=="

def seed(name):
    path = work / f"{name}.campaign"
    p = subprocess.Popen([host, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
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
    edit("campaign.new", name="Composition proof (synthetic)")
    guide = edit("npc.create", name="Public Guide")["npc"]
    unknown = edit("npc.create", name="PRIVATE_UNKNOWN_NAME")["npc"]
    location = edit("location.create", name="Public Harbor")["location"]
    guide["presentation"]["playerDescription"] = "A familiar guide."
    guide["presentation"]["portrait"] = {"type":"img", "url":PNG}
    edit("npc.update", npcId=guide["id"], presentation=guide["presentation"],
         notes=[{"type":"p", "children":[{"text":"PRIVATE_GUIDE_NOTE"}]}])
    unknown["presentation"]["portrait"] = {"type":"img", "url":PNG}
    unknown["presentation"]["playerDescription"] = "PRIVATE_UNKNOWN_DESCRIPTION"
    edit("npc.update", npcId=unknown["id"], presentation=unknown["presentation"],
         notes=[{"type":"p", "children":[{"text":"PRIVATE_UNKNOWN_NOTE"}]}])
    edit("knowledge.set", target={"kind":"npc", "id":guide["id"]}, state="known")
    edit("campaign.save", path=str(path))
    # A prepared cast in the stopped checkpoint; the real UI stages the
    # directory, starts playback, picks the saved spotlight, enables hint
    # categories, pauses and changes Next. The fixture contains no UI mock.
    status = call("presentation.status")
    call("presentation.layers.apply", campaignId=status["campaignId"],
         expectedPresentationRevision=status["presentationRevision"],
         action={"kind":"setPresence","settings":{"visible":True,"placement":"bottom","entries":[
             {"npcId":unknown["id"],"speaking":True},
             {"npcId":guide["id"],"identity":"public","speaking":False}
         ]}})
    p.stdin.close()
    assert p.wait() == 0
    return path, guide["id"], unknown["id"], location["id"]

def capture(name, window, checkpoint, delayed_stop=False):
    path, guide, unknown, location = seed(name)
    events = []
    def tap(t, key):
        events.append(dict(t=t,type="tap",key=key,hold=.03,window="gm"))
    def scroll(t, dy):
        events.append(dict(t=t,type="scroll",key="presenter-scroll",dy=dy,dur=.35,window="gm"))
    tap(.3,"open-path")
    events.append(dict(t=.5,type="type",text=str(path),every=.01,window="gm"))
    t=len(str(path))*.01+1.2
    tap(t,"open-campaign")
    tap(t+1.0,"shell-mode-presenter")
    tap(t+2.2,"stage-directory-characters")
    tap(t+3.2,"play")
    tap(t+4.2,"presenter-compose-mode")
    scroll(t+4.7,-1150)
    tap(t+5.5,"presenter-layer-source-2-spotlight")
    if delayed_stop:
        # The real host accepts the spotlight, but its acknowledgement is
        # held by the test proxy. Stop remains available and suppresses any
        # late publication before the serialized authoritative Stop.
        scroll(t+5.85,1250)
        tap(t+6.55,"stop")
    else:
        tap(t+6.5,"presenter-layer-hint-inventory")
        tap(t+7.5,"presenter-layer-hint-characters")
        tap(t+8.5,"presenter-layer-show-hint")
        scroll(t+9.0,1250)
        tap(t+9.7,"pause")
        tap(t+10.7,"stage-saved-inventory")
        scroll(t+11.2,-270)
        tap(t+11.9,"presenter-layer-dismiss-spotlight")
        tap(t+12.7,"presenter-layer-presence-0-speaking")
        scroll(t+13.3,1250)
        tap(t+14.0,"presenter-preview-mode")
        tap(t+15.0,"resume")
        # The offscreen renderer advances a scripted timeline, but the
        # actual native hint scheduler uses a monotonic clock. Leave a long
        # idle interval after Resume before the exact expiry/Stop captures.
        tap(t+33.2,"stop")
    script = work / f"{name}.json"
    script.write_text(json.dumps(dict(events=events)))
    environment = dict(os.environ, CAMPAIGN_HOST=str(proxy), CAMPAIGN_REAL_HOST=host,
                       CAMPAIGN_WORKER_TEST_MODE="delay-layer" if delayed_stop else "pass-through",
                       CAMPAIGN_WORKER_TEST_LOG=str(out/f"{name}-wire.jsonl"))
    environment.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    with (out/f"{name}.log").open("w") as log:
        subprocess.run([binary,"--realtime","--window",window,"--scale","1","--script",str(script),
                        "--at",str(t+checkpoint),"--snap",str(out/f"{name}.png"),
                        "--tree",str(out/f"{name}.json")],env=environment,stdout=log,stderr=subprocess.STDOUT,check=True)
    tree=json.loads((out/f"{name}.json").read_text())
    wire=[json.loads(line) for line in (out/f"{name}-wire.jsonl").read_text().splitlines()]
    return path, guide, unknown, location, tree, wire

def readback(path):
    requests=[("campaign.open",dict(path=str(path),expectedRevision=0)),("presentation.status",{}),
              ("presentation.live",{}),("knowledge.list",{}),("history.status",{})]
    data="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)
    rows=[json.loads(line) for line in subprocess.check_output([host,"run"],input=data,text=True).splitlines()]
    assert all("result" in row for row in rows),rows
    return [row["result"] for row in rows]

def has(tree,key,text=None):
    return any(e.get("key")==key and (text is None or text in (e.get("text") or "")) for e in tree["elements"])

def assert_private(tree, guide, unknown, location):
    serialized=json.dumps(tree)
    for canary in ("PRIVATE_UNKNOWN_NAME","PRIVATE_UNKNOWN_DESCRIPTION","PRIVATE_UNKNOWN_NOTE","PRIVATE_GUIDE_NOTE",
                   guide, unknown, location, "data:image"):
        assert canary not in serialized, canary

def ack_count(wire,method):
    return sum(row["method"]==method and row["phase"]=="ack" and row.get("ok") for row in wire)

def public_frame(frame, base, spotlight, hint, speaking=True):
    assert frame["kind"]=="composition", frame
    assert frame["base"]["kind"]==base, frame
    assert (frame["spotlight"] is not None)==spotlight, frame
    assert (frame["hint"] is not None)==hint, frame
    assert frame["presence"]["entries"][0]=={"identity":"unknown","label":"Unknown","speaking":speaking}
    assert frame["presence"]["entries"][1]["name"]=="Public Guide"
    assert frame["presence"]["entries"][1]["portraitUrl"]==PNG

if __name__ == "__main__":
    # Optional single run while diagnosing a graphical environment.
    mode = sys.argv[2] if len(sys.argv)>2 else "all"
    if mode == "held" or mode == "all":
        path,guide,unknown,location,tree,wire=capture("held","player",14.5)
        assert_private(tree,guide,unknown,location)
        opened,status,live,knowledge,history=readback(path)
        print("Held status",status["status"],status["checkpointPaused"],status["live"]["kind"],status["next"]["kind"])
        public_frame(status["live"],"directory",True,True)
        public_frame(status["next"],"inventory",False,True,False)
        assert status["checkpointPaused"] and live is None
        assert opened["campaign"]["partyKnowledge"]["npcIds"]==[guide]
        assert unknown not in opened["campaign"]["partyKnowledge"]["npcIds"]
        assert not history["history"]["canUndo"] and not history["history"]["canRedo"]
        assert has(tree,"public-directory") and has(tree,"public-spotlight")
        assert has(tree,"public-presence-silhouette-0") and has(tree,"public-presence-image-1")
        assert has(tree,"public-directory-image-0") and has(tree,"public-hint-Characters")
        assert ack_count(wire,"presentation.pause")==1
    if mode == "all":
        path,guide,unknown,location,tree,wire=capture("resumed","player",16.5)
        assert_private(tree,guide,unknown,location)
        opened,status,live,knowledge,history=readback(path)
        public_frame(status["live"],"inventory",False,True,False)
        assert not status["checkpointPaused"] and status["live"]==status["next"] and live is None
        assert not has(tree,"public-spotlight") and not has(tree,"public-directory")
        assert has(tree,"public-hint-Inventory") and has(tree,"public-presence-image-1")
        assert ack_count(wire,"presentation.resume")==1
        path,guide,unknown,location,tree,wire=capture("expired","player",32.5)
        assert_private(tree,guide,unknown,location)
        opened,status,live,knowledge,history=readback(path)
        public_frame(status["live"],"inventory",False,False,False)
        assert not has(tree,"public-hint") and has(tree,"public-presence-image-1")
        assert ack_count(wire,"presentation.layers.apply")==7,wire
        assert ack_count(wire,"presentation.resume")==1 and ack_count(wire,"presentation.stop")==0
        methods=[row["method"] for row in wire if row["phase"]=="ack" and row.get("ok")]
        assert methods[methods.index("presentation.resume")+1:].count("presentation.layers.apply")==1
        path,guide,unknown,location,tree,wire=capture("stopped","gm",34.2)
        opened,status,live,knowledge,history=readback(path)
        public_frame(status["live"],"inventory",False,False,False)
        assert live is None and has(tree,"presenter-status","Stopped")
        assert ack_count(wire,"presentation.stop")==1
        assert ack_count(wire,"presentation.resume")==1 and ack_count(wire,"presentation.layers.apply")==7,wire
        methods=[row["method"] for row in wire if row["phase"]=="ack" and row.get("ok")]
        assert methods[methods.index("presentation.resume")+1:methods.index("presentation.stop")].count("presentation.layers.apply")==1
    if mode in ("all","delayed-stop"):
        path,guide,unknown,location,tree,wire=capture("delayed-stop","gm",9.7,True)
        opened,status,live,knowledge,history=readback(path)
        assert live is None and has(tree,"presenter-status","Stopped")
        public_frame(status["live"],"directory",True,False)
        assert ack_count(wire,"presentation.layers.apply")==1 and ack_count(wire,"presentation.stop")==1
        assert sum(row["phase"]=="delayed" and row["method"]=="presentation.layers.apply" for row in wire)==1
        methods=[row["method"] for row in wire if row["phase"]=="sent"]
        assert methods.index("presentation.layers.apply")<methods.index("presentation.stop")
        print("Presenter layer GUI and persisted checkpoint verification passed.")
