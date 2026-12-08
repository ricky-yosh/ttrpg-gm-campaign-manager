#!/usr/bin/env python3
"""Headless native worker test against fresh synthetic packages and real host proxy."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

app = Path(__file__).resolve().parent.parent
real = os.environ.get("CAMPAIGN_HOST", str(app.parent.parent/"target/debug/campaign"))
binary = os.environ.get("CAMPAIGN_NATIVE_BIN",str(app/"target/debug/campaign-native"))
out=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True,exist_ok=True)
work=Path(tempfile.mkdtemp(prefix="worker-packages-",dir=out))
proxy=app/"scripts/worker-host-proxy.py"

def rpc(reqs):
    data="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in reqs)
    res=[json.loads(s) for s in subprocess.check_output([real,"run"],input=data,text=True).splitlines()]
    assert all("result" in r for r in res),res
    return [r["result"] for r in res]
def seed(name):
    path=work/f"{name}.campaign"
    rpc([("campaign.new",dict(name="Worker synthetic",expectedRevision=0)),
         ("npc.create",dict(name="Rook",expectedRevision=1)),
         ("campaign.save",dict(path=str(path),expectedRevision=2))])
    return path

def capture(name,mode,kind,checkpoint):
    package=seed(name)
    environment=dict(os.environ,CAMPAIGN_HOST=str(proxy),CAMPAIGN_REAL_HOST=real,
                     CAMPAIGN_WORKER_TEST_MODE=mode,CAMPAIGN_WORKER_TEST_LOG=str(out/f"{name}-wire.jsonl"))
    environment.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    events=[]
    def tap(t,key):events.append(dict(t=t,type="tap",key=key,hold=.03,window="gm"))
    tap(.3,"open-path")
    events.append(dict(t=.5,type="type",text=str(package),every=.01,window="gm"))
    t=len(str(package))*.01+1.
    tap(t,"open-campaign")
    if kind=="bad-open":
        tap(t+.35,"stop");tap(t+5.5,"refresh-host")
    else:
        tap(t+.7,"npc-0")
    if kind=="play":
        tap(t+1.7,"stage-npc")
        # Enter the explicit Presenter workspace while still idle; the
        # independent GM preview lives there, not in the compact GM strip.
        tap(t+2.8,"shell-mode-presenter");tap(t+4.0,"play")
        # The proxy delays the Play acknowledgement. Independent GM preview
        # toggling and Stop must remain responsive during the pending request.
        tap(t+4.3,"preview-next");tap(t+4.8,"stop")
    elif kind=="save":
        tap(t+1.0,"npc-edit")
        tap(t+1.3,"description-field")
        events.append(dict(t=t+1.45,type="key",name="a",cmd=True,window="gm"))
        events.append(dict(t=t+1.6,type="type",text="A saved worker description.",every=.01,window="gm"))
        tap(t+2.05,"save-campaign")
    script=work/f"{name}.json";script.write_text(json.dumps(dict(events=events)))
    args=[binary,"--realtime","--window","gm","--size","1600x1400","--scale","1","--fps","30","--script",str(script),
          "--at",str(t+checkpoint),"--snap",str(out/f"{name}.png"),"--tree",str(out/f"{name}.json")]
    if kind=="bad-open":
        args+=["--tree-at",f"{t+.2},{t+.65}"]
    elif name=="stopped":
        args+=["--tree-at",f"{t+4.95}"]
    with (out/f"{name}.log").open("w") as log:
        if mode=="delay-play":
            release=out/f"{name}-release"
            environment["CAMPAIGN_WORKER_PLAY_RELEASE"]=str(release)
            sample=out/(f"{name}.json" if name=="busy" else f"{name}.0.json")
            assert not release.exists() and not sample.exists(), "Held Play requires fresh evidence paths"
            with subprocess.Popen(args,env=environment,stdout=log,stderr=subprocess.STDOUT) as native:
                # Capture the actual completed scripted tree while a real
                # exact Play response is withheld. Never infer its phase from
                # wire after native shutdown or synthetic virtual time.
                deadline=time.monotonic()+120
                wire_path=out/f"{name}-wire.jsonl"
                held_at=None
                try:
                    while time.monotonic()<deadline:
                        rows=[json.loads(l) for l in wire_path.read_text().splitlines() if l.endswith("}")] if wire_path.exists() else []
                        if rows and rows[-1]==dict(method="presentation.play",phase="delayed"):
                            if held_at is None:held_at=time.monotonic()
                            assert time.monotonic()-held_at<20, "held Play verifier budget exceeded"
                            if sample.exists():
                                try: observed=json.loads(sample.read_text())
                                except json.JSONDecodeError: continue
                                assert observed["elements"]
                                assert rows[-1]==dict(method="presentation.play",phase="delayed")
                                assert sum(r==dict(method="presentation.stop",phase="sent") for r in rows)==0
                                (out/f"{name}-held-wire.jsonl").write_text("".join(json.dumps(r)+"\n" for r in rows))
                                release.touch()
                                break
                        assert native.poll() is None, "native exited before held sample"
                        time.sleep(.025)
                    else:raise AssertionError("No held Play sample")
                    assert native.wait(timeout=120)==0
                finally:
                    release.touch()
                    if native.poll() is None:
                        native.terminate()
                        try:native.wait(timeout=5)
                        except subprocess.TimeoutExpired:native.kill();native.wait()
        else:
            subprocess.run(args,env=environment,stdout=log,stderr=subprocess.STDOUT,check=True)
    tree=json.loads((out/f"{name}.json").read_text())
    wire=[json.loads(s) for s in (out/f"{name}-wire.jsonl").read_text().splitlines()]
    return package,tree,wire

def visible(tree,key):
    values=[e.get("text") for e in tree["elements"] if e.get("key")==key and e.get("text")]
    return values[-1] if values else ""
def count(wire,method,phase):
    return sum(r["method"]==method and r["phase"]==phase for r in wire)

selected=sys.argv[2] if len(sys.argv)>2 else "all"
assert selected in ("all","busy","stopped","drop-refresh","drop-save","bad-open")
if selected in ("all","busy"):
    _,busy,wire=capture("busy","delay-play","play",4.6)
    assert "Working" in visible(busy,"status"),visible(busy,"status")
    assert "NEXT" in visible(busy,"preview-mode"),visible(busy,"preview-mode")
    assert any(e.get("key")=="preview-next" and e.get("focusable") for e in busy["elements"])
    assert count(wire,"presentation.play","delayed")==1
    assert count(wire,"presentation.stop","sent")==0
    assert count(wire,"presentation.stage","sent")==1
    at_sample=[json.loads(l) for l in (out/"busy-held-wire.jsonl").read_text().splitlines()]
    assert at_sample[-1]["method"]=="presentation.play" and at_sample[-1]["phase"]=="delayed"
    assert wire[:len(at_sample)]==at_sample
if selected in ("all","stopped"):
    _,stopped,wire=capture("stopped","delay-play","play",8.5)
    assert "Stopped" in visible(stopped,"presenter-status"),visible(stopped,"status")
    assert count(wire,"presentation.play","sent")==1
    assert count(wire,"presentation.stop","ack")==1,wire
    queued=json.loads((out/"stopped.0.json").read_text())
    assert "Waiting for authoritative Stop" in visible(queued,"status"),visible(queued,"status")

for mode in ("drop-refresh","drop-save"):
    if selected not in ("all",mode):
        continue
    package,tree,wire=capture(mode,mode,"save",4.8)
    status=visible(tree,"status")
    assert "Host outcome uncertain" in status,status
    assert "no automatic retry" in status,status
    if mode=="drop-refresh":
        assert "Campaign saved" in status,status
    assert count(wire,"campaign.save","sent")==1,wire
    opened=rpc([("campaign.open",dict(path=str(package),expectedRevision=0))])[0]
    assert opened["campaign"]["npcs"][0]["presentation"]["playerDescription"]=="A saved worker description.",opened
    assert count(wire,"campaign.save","dropped" if mode=="drop-save" else "ack")==1,wire
if selected in ("all","bad-open"):
    _,tree,wire=capture("bad-open-ack","bad-open-ack","bad-open",7.5)
    assert "Host state refreshed" in visible(tree,"status"),visible(tree,"status")
    assert count(wire,"campaign.open","sent")==1
    assert count(wire,"campaign.inspect","sent")>=3,wire
    before=json.loads((out/"bad-open-ack.0.json").read_text())
    queued=json.loads((out/"bad-open-ack.1.json").read_text())
    assert "Working" in visible(before,"status"),visible(before,"status")
    assert any(e.get("key")=="stop" and e.get("focusable") for e in before["elements"])
    assert "Waiting for authoritative Stop" in visible(queued,"status"),visible(queued,"status")
    # The exact recovered host was already stopped: guarded Stop consumes
    # readback, not a synthetic mutation or automatic replay.
    assert count(wire,"presentation.stop","sent")==0,wire
    assert "Stopped" in visible(tree,"presenter-status")
print(f"Native worker verification ({selected}) passed: {out}")
