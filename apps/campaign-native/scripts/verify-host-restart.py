#!/usr/bin/env python3
"""Real native GUI: bounded cursor check, owned failure/restart, read-only reconcile."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

APP = Path(__file__).resolve().parent.parent
HOST = Path(os.environ.get("CAMPAIGN_RESTART_REAL_HOST", os.environ.get("CAMPAIGN_HOST", APP.parent.parent / "target/debug/campaign"))).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()


def proxy():
    wire = Path(os.environ["CAMPAIGN_RESTART_WIRE"])
    generation = sum(json.loads(line).get("phase") == "spawn" for line in wire.read_text().splitlines()) + 1 if wire.exists() else 1
    with wire.open("a", buffering=1) as log:
        def record(phase, method=None, **fields):
            log.write(json.dumps(dict(generation=generation, phase=phase, method=method, **fields))+"\n")
        child = subprocess.Popen([HOST, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        record("spawn")
        gap = False
        try:
            for line in sys.stdin:
                request = json.loads(line)
                method = request["method"]
                record("sent", method, params=request["params"])
                child.stdin.write(line)
                child.stdin.flush()
                response = child.stdout.readline()
                if not response:
                    break
                row = json.loads(response)
                if generation == 1 and method == "npc.update":
                    assert "result" in row, row
                    record("dropped", method)
                    break
                if generation == 2 and method == "state.events" and not gap:
                    # A syntactically valid changed-epoch gap, not a mutation.
                    row["result"]["baseline"]["cursor"]["hostEpoch"] = "ffffffff-ffff-ffff-ffff-ffffffffffff"
                    row["result"]["events"] = []
                    row["result"]["nextCursor"] = None
                    row["result"]["resnapshotRequired"] = True
                    response = json.dumps(row)+"\n"
                    gap = True
                    record("gap", method)
                record("ack", method, result=row.get("result") if method in ("state.subscribe","state.events","presentation.live") else None, ok="result" in row)
                sys.stdout.write(response)
                sys.stdout.flush()
        finally:
            child.stdin.close()
            try:
                child.wait(timeout=5)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait(timeout=5)
            record("reaped", status=child.returncode)


if os.environ.get("CAMPAIGN_RESTART_PROXY") == "1":
    proxy()
    sys.exit()

OUT = Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="native-host-restart-"))
OUT.mkdir(parents=True, exist_ok=True)
WORK = Path(tempfile.mkdtemp(prefix="synthetic-", dir=OUT))
PACKAGE = WORK / "restart.campaign"
WIRE = WORK / "wire.jsonl"


def rpc(*requests):
    encoded = "".join(json.dumps(dict(method=m, params=p))+"\n" for m,p in requests)
    rows = [json.loads(line) for line in subprocess.check_output([HOST,"run"],input=encoded,text=True,timeout=30).splitlines()]
    assert all("result" in r for r in rows), rows
    return [r["result"] for r in rows]


rpc(("campaign.new",dict(name="Restart synthetic",expectedRevision=0)),
    ("npc.create",dict(name="Lantern guide",expectedRevision=1)),
    ("campaign.save",dict(path=str(PACKAGE),expectedRevision=2)))
events=[]
def tap(t,key):
    events.append(dict(t=t,type="tap",key=key,hold=.04,window="gm"))
def field(t,key,value):
    tap(t,key)
    events.append(dict(t=t+.15,type="key",name="a",cmd=True,window="gm"))
    events.append(dict(t=t+.3,type="type",text=value,every=.01,window="gm"))

tap(1.2,"browse-open")
events.append(dict(t=1.8,type="file-dialog",path=str(PACKAGE),window="gm"))
tap(2.5,"open-campaign")
tap(4.5,"check-host-state")
tap(6.0,"npc-0")
tap(7.5,"stage-npc")
tap(9.0,"play")
tap(10.1,"npc-edit");field(10.6,"description-field","UNSUBMITTED_RESTART_CANARY")
tap(12.4,"apply")
tap(15.5,"review-host-restart")
tap(16.8,"cancel-host-restart")
tap(18.0,"review-host-restart")
tap(19.2,"confirm-host-restart")
tap(22.0,"discard-retired-host-text")
tap(23.5,"dismiss-recovered-description")
tap(25.0,"discard-record-recovery")
tap(27.0,"browse-open")
events.append(dict(t=27.6,type="file-dialog",path=str(PACKAGE),window="gm"))
tap(28.3,"open-campaign")
tap(30.5,"check-host-state")
tap(32.5,"refresh-host")
tap(35.0,"check-host-state")
# Preserve the Play acknowledgement checkpoint and explicitly return to GM
# before the private record edit. All original timings keep their spacing.
for event in events:
    if event["t"] >= 10.1:
        event["t"] += 1.2
tap(10.3,"shell-mode-gm")
events.sort(key=lambda event:event["t"])
script=WORK/"events.json"
script.write_text(json.dumps(dict(events=events)))
environment=dict(os.environ,CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_RESTART_REAL_HOST=str(HOST),CAMPAIGN_RESTART_PROXY="1",CAMPAIGN_RESTART_WIRE=str(WIRE))
for key in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","DBUS_SESSION_BUS_ADDRESS","AT_SPI_BUS_ADDRESS","CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):
    environment.pop(key,None)
for name in ("runtime","cache","config","data"):
    (WORK/name).mkdir(mode=0o700)
environment.update(XDG_RUNTIME_DIR=str(WORK/"runtime"),XDG_CACHE_HOME=str(WORK/"cache"),XDG_CONFIG_HOME=str(WORK/"config"),XDG_DATA_HOME=str(WORK/"data"))
with (OUT/"native.log").open("w") as log:
    subprocess.run([NATIVE,"--realtime","--window","gm","--size","1600x1500","--scale","1","--fps","30","--script",script,"--at","38.2","--tree",OUT/"restart.json","--snap",OUT/"restart.png","--out",OUT/"frames","--every","129","--tree-at","5.8,10.0,13.0,16.0,17.7,19.0,22.7,27.2,31.1,33.2,35.9"],env=environment,stdout=log,stderr=subprocess.STDOUT,check=True,timeout=150)

wire=[json.loads(line) for line in WIRE.read_text().splitlines()]
(OUT/"wire.jsonl").write_text(WIRE.read_text())
def tree(i):
    return json.loads((OUT/f"restart.{i if i == 0 else i+1}.json").read_text())["elements"]
def content(i): return json.dumps(tree(i),ensure_ascii=False)
def methods(gen,phase):return [r["method"] for r in wire if r["generation"]==gen and r["phase"]==phase]
assert "cursor caught up" in content(0),content(0)
assert "UNSUBMITTED_RESTART_CANARY" in content(2) or "UNSUBMITTED_RESTART_CANARY" in content(5)
assert "Review host restart" in content(2) and "Confirm restart" in content(3)
assert "Review host restart" in content(4)
assert "Previous host:" in content(5) and "UNSUBMITTED_RESTART_CANARY" in content(5)
assert "State cursor gap" in content(8) and "Host state refreshed" in content(9)
assert methods(1,"dropped")==["npc.update"], wire
assert methods(1,"sent").count("npc.update")==1
second=methods(2,"sent")
assert second[:4]==["state.subscribe","campaign.inspect","presentation.live","state.subscribe"],wire
assert second.count("campaign.open")==1 and second.index("campaign.open")==4
allowed={"state.subscribe","state.events","campaign.inspect","presentation.live","presentation.status","workspace.status","map.list","map.get","history.status","npc.get","record.lifecycle.get"}
assert set(second)-{"campaign.open"} <= allowed, second
epochs=[next(r["result"] for r in wire if r["generation"]==g and r["phase"]=="ack" and r["method"]=="state.subscribe") for g in (1,2)]
assert epochs[0]["cursor"]["hostEpoch"]!=epochs[1]["cursor"]["hostEpoch"]
assert all(b["cursor"]["sequence"]==0 and not any(b["state"].values()) for b in epochs),epochs
assert all(r["result"] is None for r in wire if r["generation"]==2 and r["phase"]=="ack" and r["method"]=="presentation.live")
gap_start=second.index("state.events")
assert second[gap_start+1:gap_start+3]==["state.subscribe","campaign.inspect"]
assert second[-2:]==["state.subscribe","state.events"]
assert "history.status" in second[gap_start+3:-2]
assert "cursor caught up" in (OUT/"restart.json").read_text()
assert "Player window showing" in (OUT/"restart.1.json").read_text()
assert "GM workspace mode changed locally; Presenter output unchanged." in content(1)
assert "Host outcome uncertain" in content(2)
assert "campaign.save" not in methods(1,"sent")+second
assert [r["generation"] for r in wire if r["phase"]=="spawn"]==[1,2]
assert next(i for i,r in enumerate(wire) if r["generation"]==1 and r["phase"]=="reaped") < next(i for i,r in enumerate(wire) if r["generation"]==2 and r["phase"]=="spawn")
opened,live=rpc(("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("presentation.live",{}))
assert opened["campaign"]["npcs"][0]["presentation"]["playerDescription"]=="" and live is None
print(f"Explicit owned-host restart, retained draft, cursor gap/read-only refresh and saved package verified: {OUT}")
