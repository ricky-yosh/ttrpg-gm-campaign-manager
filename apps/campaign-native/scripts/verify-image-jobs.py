#!/usr/bin/env python3
"""Synthetic real-host image-job cancel/uncertainty journeys; no original packages."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
from PIL import Image


def proxy():
    mode = os.environ["IMAGE_JOB_PROXY_MODE"]

    def workspace_witness(result):
        state = result.get("state", {})
        working = state.get("working", {})
        return {"campaignId": result.get("campaignId"),
                "workspaceRevision": result.get("workspaceRevision"),
                "state": {"working": {"focusedPane": working.get("focusedPane"),
                                       "tree": working.get("tree")}}}
    child = subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"], "serve"],
                             stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    delayed = False
    sequence = 0
    try:
        with open(os.environ["IMAGE_JOB_WIRE"], "w", buffering=1) as log:
            for line in sys.stdin:
                req = json.loads(line)
                method = req["method"]
                sequence += 1
                wire_id = f"image-job-{sequence:06d}"
                # Do not log image data or local source text.
                sent = {"method": method, "phase": "sent",
                        "identity": req["params"] if method in ("operation.status", "operation.cancel", "operation.takeResult") else None}
                if mode == "stop-start-dynamic":
                    assert req.get("id") is not None, ("JSON-RPC request lacks an ID", req)
                    sent.update(wireId=wire_id, jsonRpcId=req["id"])
                    if method in ("workspace.status", "workspace.apply", "presentation.stage", "presentation.play", "presentation.stop", "presentation.status"):
                        sent["params"] = req.get("params", {})
                log.write(json.dumps(sent)+"\n")
                child.stdin.write(line)
                child.stdin.flush()
                response = child.stdout.readline()
                if not response:
                    break
                row = json.loads(response)
                if mode == "stop-start-dynamic":
                    assert row.get("id") == req.get("id"), ("JSON-RPC reply ID mismatch", req.get("id"), row.get("id"))
                if not delayed and "result" in row and (
                    (mode in ("cancel-start", "scene-cancel-start", "stale-path", "stop-start") and method == "operation.start")
                    or (mode == "stop-start-dynamic" and method == "operation.start")
                    or (mode == "cancel-take" and method == "operation.takeResult")
                ):
                    delayed = True
                    delayed_row={"method":method,"phase":"delayed"}
                    if mode == "stop-start-dynamic":
                        delayed_row.update(wireId=wire_id, jsonRpcId=row.get("id"),
                                           identity=row.get("result",{}).get("operation"))
                    log.write(json.dumps(delayed_row)+"\n")
                    if mode in ("stop-start", "stop-start-dynamic"):
                        release=Path(os.environ["IMAGE_JOB_RELEASE"])
                        deadline=time.monotonic()+(45 if mode=="stop-start-dynamic" else 22)
                        while not release.exists():
                            if time.monotonic()>=deadline:
                                raise AssertionError("Held synthetic image Start exceeded verifier budget")
                            time.sleep(.025)
                    elif mode=="scene-cancel-start":
                        release=Path(os.environ["IMAGE_JOB_RELEASE"])
                        deadline=time.monotonic()+30
                        while not release.exists():
                            if time.monotonic()>=deadline:
                                raise AssertionError("Held synthetic Scene Start exceeded verifier budget")
                            time.sleep(.025)
                    else:
                        time.sleep(3)
                if mode == "bad-start" and method == "operation.start" and "result" in row:
                    row["result"]["operation"]["hostEpoch"] = "00000000-0000-0000-0000-000000000001"
                    response = json.dumps(row)+"\n"
                if mode == "drop-start" and method == "operation.start" and "result" in row:
                    log.write(json.dumps({"method": method, "phase": "dropped"})+"\n")
                    break
                sys.stdout.write(response)
                sys.stdout.flush()
                ack={"method": method, "phase": "ack", "ok": "result" in row,
                     "identity": row.get("result",{}).get("operation") if method in ("operation.start","operation.status","operation.cancel","operation.takeResult") else None}
                if mode == "stop-start-dynamic":
                    ack.update(wireId=wire_id, jsonRpcId=row.get("id"))
                    if "result" in row and method in ("workspace.status", "workspace.apply"):
                        ack["result"] = workspace_witness(row["result"])
                    if "result" in row and method in ("presentation.stage", "presentation.play", "presentation.stop", "presentation.status"):
                        status = row["result"]
                        ack["result"] = {k:status.get(k) for k in ("campaignId", "presentationRevision", "status", "nextSelection")}
                    if "error" in row:
                        ack["error"] = row["error"]
                log.write(json.dumps(ack)+"\n")
    except BrokenPipeError:
        pass
    finally:
        child.stdin.close()
        try:
            child.wait(timeout=5)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()


if os.environ.get("IMAGE_JOB_PROXY_MODE"):
    proxy()
    sys.exit()

app = Path(__file__).resolve().parent.parent
host = Path(os.environ["CAMPAIGN_HOST"]).resolve()
binary = Path(os.environ["CAMPAIGN_NATIVE_BIN"]).resolve()
out = Path(sys.argv[1]).resolve()
out.mkdir(parents=True, exist_ok=True)


def rpc(requests):
    wire = "".join(json.dumps(dict(method=m, params=p))+"\n" for m,p in requests)
    rows = [json.loads(line) for line in subprocess.check_output([host,"run"], input=wire, text=True).splitlines()]
    assert all("result" in row for row in rows), rows
    return [row["result"] for row in rows]


def capture(mode):
    work = Path(tempfile.mkdtemp(prefix=mode+"-", dir=out))
    package = work/"synthetic.campaign"
    artwork = work/" explicit image.png"
    Image.new("RGB", (53, 37), "#719ad1").save(artwork)
    rpc([("campaign.new", {"name":"Image job synthetic","expectedRevision":0}),
         ("npc.create", {"name":"Public Guide","expectedRevision":1}),
         ("campaign.save", {"path":str(package),"expectedRevision":2})])
    wire=out/(mode+"-wire.jsonl")
    if mode=="scene-cancel-start":
        helper=Path(__file__).with_name("verify-image-jobs-scene-x11.py")
        env=dict(os.environ,CAMPAIGN_REAL_HOST=str(host),CAMPAIGN_NATIVE_BIN=str(binary),
                 IMAGE_JOB_PROXY_SCRIPT=str(Path(__file__).resolve()))
        subprocess.run([sys.executable,str(helper),str(work),str(package),str(artwork),str(wire)],
                       env=env,check=True,timeout=120)
        trace=[json.loads(line) for line in wire.read_text().splitlines()]
        final=json.loads((work/"scene-cancel-start.json").read_text())
        opened, maps, live = rpc([("campaign.open",{"path":str(package),"expectedRevision":0}),("map.list",{}),("presentation.live",{})])
        assert maps["maps"]==[] and live is None,(maps,live)
        assert len(opened["campaign"]["npcs"])==1 and not opened["campaign"].get("scenes",[])
        return trace,final
    if mode=="stop-start":
        helper=Path(__file__).with_name("verify-image-jobs-stop-start-x11.py")
        env=dict(os.environ,CAMPAIGN_REAL_HOST=str(host),CAMPAIGN_NATIVE_BIN=str(binary),
                 IMAGE_JOB_PROXY_SCRIPT=str(Path(__file__).resolve()))
        subprocess.run([sys.executable,str(helper),str(work),str(package),str(artwork),str(wire)],
                       env=env,check=True,timeout=300)
        # Preserve the helper's exact held-state artifacts at the same outer
        # evidence paths consumed by the original end-to-end assertions.
        for name in ("stop-start.0.json", "stop-start.0.png", "stop-start-held-wire.jsonl",
                     "stop-start.json", "stop-start.png", "stop-start-diagnostic.json"):
            source = work / name
            if source.exists():
                (out / name).write_bytes(source.read_bytes())
        trace=[json.loads(line) for line in wire.read_text().splitlines()]
        final=json.loads((work/"stop-start.json").read_text())
        opened,maps,live=rpc([("campaign.open",{"path":str(package),"expectedRevision":0}),
                             ("map.list",{}),("presentation.live",{})])
        assert maps["maps"]==[] and live is None,(maps,live)
        assert len(opened["campaign"]["npcs"])==1 and not opened["campaign"].get("scenes",[])
        return trace,final
    events = []
    def tap(t,key):
        events.append(dict(t=t,type="tap",key=key,hold=.04,window="gm"))
    def answer(t,path):
        events.append(dict(t=t,type="file-dialog",path=str(path),window="gm"))
    tap(.5,"browse-open");answer(.9,package);tap(1.4,"open-campaign")
    t=0
    if mode!="scene-cancel-start":
        tap(t+2.9,"workspace-maps");tap(t+3.8,"new-map")
        tap(t+4.5,"browse-map-image");answer(t+5,artwork)
        tap(t+5.6,"new-map-name");events.append(dict(t=t+5.8,type="type",text="Prepared map",every=0,window="gm"))
        tap(t+6.8,"new-map-image")
        if mode=="cancel-start": tap(t+7.3,"new-map-cancel-image")
        if mode=="stale-path":
            tap(t+7.3,"map-image-path");events.append(dict(t=t+7.5,type="key",name="a",cmd=True,window="gm"));events.append(dict(t=t+7.7,type="type",text=str(artwork)+".changed",every=0,window="gm"))
        if mode=="cancel-take": tap(t+8.0,"new-map-cancel-image")
        if mode=="stop-start": tap(t+7.3,"stop")
    script=work/"journey.json"
    script.write_text(json.dumps(dict(events=events)))
    wire=out/(mode+"-wire.jsonl")
    env=dict(os.environ,CAMPAIGN_HOST=str(Path(__file__).resolve()),
             CAMPAIGN_REAL_HOST=str(host),IMAGE_JOB_PROXY_MODE=mode,IMAGE_JOB_WIRE=str(wire))
    env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    args=[binary,"--realtime","--window","gm","--size","1700x1600","--scale","1","--fps","30",
          "--script",str(script),"--at",str(t+12.5),"--tree-at",f"{t+7.6},{t+8.4}",
          "--snap",str(out/(mode+".png")),"--tree",str(out/(mode+".json"))]
    with (out/(mode+".log")).open("w") as log:
        if mode=="stop-start":
            # Simulated Rune frame time and wall-clock proxy sleep can
            # diverge under software rendering. Hold the exact successful
            # Start reply until the actual early tree proves immediate Stop
            # clearance while the serial host still has no Stop request.
            release=work/"release-start"
            sample=out/"stop-start.0.json"
            assert not release.exists() and not sample.exists()
            env["IMAGE_JOB_RELEASE"]=str(release)
            with subprocess.Popen(args,env=env,stdout=log,stderr=subprocess.STDOUT) as native:
                deadline=time.monotonic()+240
                held_at=None
                try:
                    while time.monotonic()<deadline:
                        rows=[json.loads(line) for line in wire.read_text().splitlines() if line.endswith("}")] if wire.exists() else []
                        if rows and rows[-1]==dict(method="operation.start",phase="delayed"):
                            if held_at is None:held_at=time.monotonic()
                            assert time.monotonic()-held_at<20,"held Start verifier budget exceeded"
                            if sample.exists():
                                try:observed=json.loads(sample.read_text())
                                except json.JSONDecodeError:continue
                                assert any("Player cleared immediately. Waiting for authoritative Stop" in (x.get("text")or"") for x in observed["elements"]), "early tree lacks immediate Stop clearance"
                                assert not any(r["method"]=="operation.start" and r["phase"]=="ack" or
                                               r["method"]=="presentation.stop" and r["phase"]=="sent" for r in rows)
                                (out/"stop-start-held-wire.jsonl").write_text("".join(json.dumps(r)+"\n" for r in rows))
                                release.touch(exist_ok=False)
                                break
                        assert native.poll() is None,"native exited before held Start sample"
                        time.sleep(.025)
                    else:raise AssertionError("No held Start sample")
                    assert native.wait(timeout=240)==0
                finally:
                    release.touch()
                    if native.poll() is None:
                        native.terminate()
                        try:native.wait(timeout=5)
                        except subprocess.TimeoutExpired:native.kill();native.wait()
        else:
            subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
    trace=[json.loads(line) for line in wire.read_text().splitlines()]
    final=json.loads((out/(mode+".json")).read_text())
    opened, maps, live = rpc([("campaign.open",{"path":str(package),"expectedRevision":0}),("map.list",{}),("presentation.live",{})])
    assert maps["maps"]==[] and live is None, (maps,live)
    assert len(opened["campaign"]["npcs"])==1 and not opened["campaign"].get("scenes",[])
    return trace, final


def count(trace,method,phase="sent"):
    return sum(x["method"]==method and x["phase"]==phase for x in trace)


for mode in (sys.argv[2:] or ["cancel-start","scene-cancel-start","cancel-take","stale-path","bad-start","drop-start","stop-start"]):
    trace, tree=capture(mode)
    assert count(trace,"operation.start")==1, trace
    assert all(not count(trace,m) for m in ("asset.prepareImage","map.create","scene.create","campaign.save")), trace
    text=" ".join(x.get("text")or"" for x in tree["elements"])
    if mode not in ("bad-start","drop-start"):
        identity=next(x["identity"] for x in trace if x["phase"]=="ack" and x["method"]=="operation.start")
        assert identity and all(x["identity"]==identity for x in trace if x["method"] in ("operation.status","operation.cancel","operation.takeResult") and x["phase"] in ("sent","ack")),trace
    if mode in ("cancel-start","scene-cancel-start","stale-path"):
        assert count(trace,"operation.cancel")==1 and count(trace,"operation.takeResult")==0,trace
        assert "No prepared image" in text and "explicit image.png" in text,text
    if mode=="stale-path":
        assert ".changed" in text,text
    if mode=="cancel-take":
        assert count(trace,"operation.takeResult")==1 and not count(trace,"operation.cancel"),trace
        assert "No prepared image" in text and "explicit image.png" in text,text
    if mode=="bad-start":
        assert not count(trace,"operation.status") and "unavailable for this host" in text,text
    if mode=="drop-start":
        assert not count(trace,"operation.status") and ("uncertain" in text.lower() or "unavailable" in text.lower()), text
    if mode=="stop-start":
        assert count(trace,"presentation.stop")==1,trace
        # Sticky Stop wins the next serial host ticket after delayed Start.
        sent=[x["method"] for x in trace if x["phase"]=="sent"]
        before_stop=sent[sent.index("operation.start")+1:sent.index("presentation.stop")]
        assert all(m=="presentation.status" for m in before_stop),sent
        early=json.loads((out/"stop-start.0.json").read_text())
        assert any("Player cleared immediately. Waiting for authoritative Stop" in (x.get("text")or"") for x in early["elements"]),early
        assert count(trace,"presentation.stage")==1,trace
        assert count(trace,"presentation.play")==1,trace
    print(f"{mode} PASS",flush=True)
