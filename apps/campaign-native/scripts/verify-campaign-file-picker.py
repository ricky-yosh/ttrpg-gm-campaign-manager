#!/usr/bin/env python3
"""Actual native GM lifecycle, picker requests and real host Save Copy.

All campaigns are synthetic, created in fresh per-run working directories.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

from replay_evidence import safe_output

app = Path(__file__).resolve().parent.parent
host = Path(os.environ.get("CAMPAIGN_HOST", app.parent.parent / "target/debug/campaign")).resolve()
binary = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", app / "target/debug/campaign-native")).resolve()
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("output", nargs="?", type=Path)
parser.add_argument("--case", action="append", choices=[
    "save-dialog", "save-cancel", "occupied-first-save", "copy-dialog", "copy-cancel",
    "copy-success", "occupied-copy", "nested-copy", "open-dialog", "switch-cancel",
    "reopened", "drop-copy", "bad-copy-ack",
], help="Run one named case; repeat for focused retests. Default runs all cases.")
options = parser.parse_args()
out = safe_output(options.output if options.output is not None else Path(tempfile.mkdtemp()))
out.mkdir(parents=True, exist_ok=True)
if any(out.iterdir()):
    raise ValueError("Choose a fresh empty evidence directory; never overwrite previous evidence.")


def selected(name):
    return options.case is None or name in options.case

proxy = app / "scripts/worker-host-proxy.py"
source = "  Meadow é.campaign"
copy = "  Meadow copy é.campaign"


def private_case_environment(work):
    environment = dict(os.environ)
    environment.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH", None)
    # Each synthetic journey, including its independent readback, owns its
    # home/recovery and config state.
    for variable, directory in [("HOME", "home"), ("XDG_STATE_HOME", "state"),
                                ("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"),
                                ("XDG_CACHE_HOME", "cache"), ("XDG_RUNTIME_DIR", "runtime")]:
        owned = work / directory
        owned.mkdir(mode=0o700, exist_ok=True)
        environment[variable] = str(owned)
    return environment


def readback(work, path):
    wire = "".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in [
        ("campaign.open",dict(path=path,expectedRevision=0)),
        ("presentation.status",{}),
        ("presentation.live",{}),
    ])
    results = [json.loads(line) for line in subprocess.check_output([host, "run"], input=wire, text=True, cwd=work,
                                                                    env=private_case_environment(work), timeout=30).splitlines()]
    assert all("result" in r for r in results), results
    assert results[1]["result"]["status"]=="stopped",results[1]
    assert results[2]["result"] is None,results[2]
    return results[0]["result"]


def capture(name, mode="normal", at=20., kind="full"):
    work = Path(tempfile.mkdtemp(prefix="campaign-picker-", dir=out))
    log = out / f"{name}-wire.jsonl"
    if kind == "occupied-first-save":
        (work / source).mkdir()
        (work / source / "sentinel").write_text("untouched")
    environment = dict(private_case_environment(work), CAMPAIGN_HOST=str(proxy), CAMPAIGN_REAL_HOST=str(host),
                       CAMPAIGN_WORKER_TEST_MODE=mode, CAMPAIGN_WORKER_TEST_LOG=str(log))
    events = []
    def tap(t, key): events.append(dict(t=t, type="tap", key=key, hold=.04, window="gm"))
    def answer(t, path=None):
        item = dict(t=t, type="file-dialog" if path else "file-dialog-cancel", window="gm")
        if path: item["path"] = path
        events.append(item)
    def type_at(t, text): events.append(dict(t=t, type="type", text=text, every=.01, window="gm"))

    tap(.5, "new-campaign")
    tap(1.5, "npc-name"); type_at(1.65, "Rook")
    tap(2.0, "create-npc")
    tap(2.65,"npc-edit");tap(3.0, "description-field"); type_at(3.15, "Committed description")
    tap(3.8, "browse-save"); answer(4.2, "  Meadow é")
    tap(4.6, "browse-save"); answer(5.0)
    tap(5.4, "save-campaign")
    tap(6.9, "npc-name"); type_at(7.1, "Unsaved witness")
    tap(7.55, "create-npc")  # accepted, unsaved working change
    tap(8.6, "npc-0")
    tap(9.1,"npc-edit");tap(9.5, "description-field"); type_at(9.7, " LOCAL_DRAFT")
    tap(10.4, "toggle-save-copy")
    tap(10.8, "browse-copy"); answer(11.2, "  Meadow copy é")
    tap(11.6, "browse-copy"); answer(12.0)
    tap(12.4, "create-saved-copy")
    if kind == "full":
        tap(14.1, "create-saved-copy") # occupied, no overwrite
        tap(15., "browse-open"); answer(15.4, copy)
        tap(15.8, "browse-open"); answer(16.2)
        tap(16.6, "open-campaign")
        tap(17.6, "pending-cancel") # exact local draft retained
        tap(18.3, "open-campaign")
        tap(19.1, "pending-discard")
    elif kind == "nested":
        tap(14.3, "browse-copy"); answer(14.7, source + "/nested")
        tap(15.2, "create-saved-copy")
    script = work / "journey.json"
    script.write_text(json.dumps(dict(events=events)))
    args = [binary, "--realtime", "--window", "gm", "--size", "1600x1450", "--scale", "1", "--script", script,
            "--at", str(at), "--snap", out / f"{name}.png", "--tree", out / f"{name}.json"]
    with (out / f"{name}.log").open("w") as output:
        subprocess.run(args, cwd=work, env=environment, stdout=output, stderr=subprocess.STDOUT, timeout=180, check=True)
    tree = json.loads((out / f"{name}.json").read_text())
    wire = [json.loads(x) for x in log.read_text().splitlines()]
    return work, tree, wire


def visible(tree, key):
    return " ".join(e.get("text") or "" for e in tree["elements"] if e.get("key") == key)


def count(wire, method, phase="sent"):
    return sum(r["method"] == method and r["phase"] == phase for r in wire)


def verify_saved(work):
    for path in (source, copy):
        result = readback(work, path)
        npcs = result["campaign"]["npcs"]
        assert len(npcs) == 1, npcs
        assert npcs[0]["name"] == "Rook", npcs
        assert npcs[0]["presentation"]["playerDescription"] == "Committed description", npcs


if selected("save-dialog"):
    work, tree, wire = capture("save-dialog", at=4.)
    assert tree["fileDialog"]["kind"] == "save", tree.get("fileDialog")
    assert tree["fileDialog"]["fileName"] == "Untitled campaign.campaign"
    assert not (work / source).exists() and count(wire,"campaign.save")==0

if selected("save-cancel"):
    work, tree, wire = capture("save-cancel", at=5.2)
    assert visible(tree,"save-path")==source, visible(tree,"save-path")
    assert "canceled" in visible(tree,"status").lower()
    assert not (work / source).exists() and count(wire,"campaign.save")==0

if selected("occupied-first-save"):
    work, tree, wire = capture("occupied-first-save", at=6.5, kind="occupied-first-save")
    assert "already exists" in visible(tree,"status"),visible(tree,"status")
    assert "Committed description" in visible(tree,"description-field")
    assert "UNSAVED CHANGES" in visible(tree,"dirty-indicator")
    assert count(wire,"campaign.save")==0 and count(wire,"npc.update")==0,wire
    assert (work/source/"sentinel").read_text()=="untouched"

if selected("copy-dialog"):
    work, tree, wire = capture("copy-dialog", at=11.)
    assert tree["fileDialog"]["kind"]=="save"
    assert tree["fileDialog"]["fileName"]=="Untitled campaign copy.campaign"
    assert not (work / copy).exists() and count(wire,"campaign.saveCopy")==0

if selected("copy-cancel"):
    work, tree, wire = capture("copy-cancel", at=12.2)
    assert visible(tree,"copy-path")==copy, visible(tree,"copy-path")
    assert "canceled" in visible(tree,"status").lower()
    assert not (work / copy).exists() and count(wire,"campaign.saveCopy")==0

if selected("copy-success"):
    work, tree, wire = capture("copy-success", at=13.8)
    assert "Saved copy created" in visible(tree,"status"), visible(tree,"status")
    assert "UNSAVED CHANGES" in visible(tree,"dirty-indicator")
    assert "LOCAL_DRAFT" in visible(tree,"description-field"),visible(tree,"description-field")
    assert count(wire,"campaign.save")==1 and count(wire,"campaign.saveCopy")==1 and count(wire,"npc.update")==1,wire
    assert wire[-2:]==[
        {"method":"campaign.saveCopy","phase":"sent"},
        {"method":"campaign.saveCopy","phase":"ack","ok":True},
    ],wire
    verify_saved(work)

if selected("occupied-copy"):
    work, tree, wire = capture("occupied-copy", at=14.8)
    assert "already exists" in visible(tree,"status"), visible(tree,"status")
    assert "LOCAL_DRAFT" in visible(tree,"description-field")
    assert count(wire,"campaign.saveCopy")==1
    verify_saved(work)

if selected("nested-copy"):
    work, tree, wire = capture("nested-copy", kind="nested", at=16.3)
    assert "outside the source package" in visible(tree,"status"), visible(tree,"status")
    assert not (work/source/"nested.campaign").exists() and count(wire,"campaign.saveCopy")==1
    verify_saved(work)

if selected("open-dialog"):
    work, tree, wire = capture("open-dialog", at=15.2)
    assert tree["fileDialog"]["kind"]=="folder"
    assert count(wire,"campaign.open")==0

if selected("switch-cancel"):
    work, tree, wire = capture("switch-cancel", at=18.)
    assert "LOCAL_DRAFT" in visible(tree,"description-field")
    assert "UNSAVED CHANGES" in visible(tree,"dirty-indicator")
    assert count(wire,"campaign.open")==0

if selected("reopened"):
    work, tree, wire = capture("reopened", at=20.6)
    assert "Campaign opened" in visible(tree,"status"), visible(tree,"status")
    assert count(wire,"campaign.open")==1
    assert str(work/copy) in visible(tree,"active-path")
    verify_saved(work)
for mode in ("drop-copy", "bad-copy-ack"):
    if not selected(mode):
        continue
    work, tree, wire = capture(mode, mode=mode, at=13.8)
    status=visible(tree,"status")
    assert "no automatic retry" in status,status
    assert copy in status,status
    assert count(wire,"campaign.saveCopy")==1 and count(wire,"campaign.save")==1
    verify_saved(work)
print(f"Native file-picker replay verified ({options.case or 'all cases'}): {out}")
