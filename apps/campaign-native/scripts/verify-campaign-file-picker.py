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


# The automatic recovery worker is real, runs on its own wall-clock 3-second
# debounce, and briefly disables authoritative actions.  A short virtual-time
# script can accidentally tap while that worker is busy.  Give each accepted
# authoring/draft change a full quiet interval before the next guarded action;
# 30 FPS keeps replay closer to realtime on software-rendered Linux.  Every
# click still happens once and every dialog reply still follows a real picker.
CHECKPOINT = {
    "save-dialog": 20.4,
    "save-cancel": 23.3,
    "occupied-first-save": 25.6,
    "copy-dialog": 44.4,
    "copy-cancel": 47.3,
    "copy-success": 49.8,
    "occupied-copy": 52.5,
    "nested-copy": 55.0,
    "open-dialog": 53.4,
    "switch-cancel": 60.0,
    "reopened": 65.7,
    "drop-copy": 49.8,
    "bad-copy-ack": 49.8,
}


def capture(name, mode="normal", kind="full"):
    at = CHECKPOINT[name]
    work = Path(tempfile.mkdtemp(prefix="campaign-picker-", dir=out))
    log = out / f"{name}-wire.jsonl"
    if kind == "occupied-first-save":
        (work / source).mkdir()
        (work / source / "sentinel").write_text("untouched")
    environment = dict(private_case_environment(work), CAMPAIGN_HOST=str(proxy), CAMPAIGN_REAL_HOST=str(host),
                       CAMPAIGN_WORKER_TEST_MODE=mode, CAMPAIGN_WORKER_TEST_LOG=str(log))
    events = []
    admission = []

    def mark(t, label):
        events.append(dict(t=t, type="mark", name=f"{len(admission):02d}-{label}", window="gm"))

    def tap(t, key):
        if t <= at:
            # Pinned Rune wait_s waits for key existence, not enablement.
            # Retain a separate pre-click rendered tree to prove this action
            # was mounted and focusable/non-inert before its sole dispatch.
            admission.append(dict(time=t-.2, action=t, key=key))
        mark(t, f"tap-{key}")
        events.append(dict(t=t, type="tap", key=key, wait_s=6, hold=.08, window="gm"))

    def answer(t, kind, path=None):
        if t <= at:
            admission.append(dict(time=t-.2, action=t, dialog=kind))
        mark(t, f"answer-{kind}-{'select' if path else 'cancel'}")
        item = dict(t=t, type="file-dialog" if path else "file-dialog-cancel", window="gm")
        if path:
            item["path"] = path
        events.append(item)

    def type_at(t, text):
        events.append(dict(t=t, type="type", text=text, every=.01, window="gm"))

    tap(2.0, "new-campaign")
    tap(7.0, "npc-name"); type_at(7.2, "Rook")
    tap(8.1, "create-npc")
    tap(14.0, "npc-edit"); tap(14.5, "description-field"); type_at(14.7, "Committed description")
    tap(20.0, "browse-save"); answer(20.8, "save", "  Meadow é")
    tap(22.0, "browse-save"); answer(22.8, "save")
    tap(24.0, "save-campaign")
    tap(28.0, "npc-name"); type_at(28.2, "Unsaved witness")
    tap(29.2, "create-npc")  # accepted, unsaved working change
    tap(35.0, "npc-0")
    tap(37.0, "npc-edit"); tap(37.6, "description-field"); type_at(37.8, " LOCAL_DRAFT")
    tap(43.0, "toggle-save-copy")
    tap(44.0, "browse-copy"); answer(44.8, "save", "  Meadow copy é")
    tap(46.0, "browse-copy"); answer(46.8, "save")
    tap(48.0, "create-saved-copy")
    if kind == "full":
        tap(51.0, "create-saved-copy")  # occupied, no overwrite
        tap(53.0, "browse-open"); answer(53.8, "folder", copy)
        tap(55.0, "browse-open"); answer(55.8, "folder")
        tap(57.0, "open-campaign")
        tap(59.0, "pending-cancel")  # exact local draft retained
        tap(61.0, "open-campaign")
        tap(63.0, "pending-discard")
    elif kind == "nested":
        tap(51.0, "browse-copy"); answer(51.8, "save", source + "/nested")
        tap(53.0, "create-saved-copy")
    script = work / "journey.json"
    script.write_text(json.dumps(dict(events=events)))
    # Make the pre-action evidence index explicit and retain it even if the
    # subprocess stops before its final capture. The trees are in input order.
    index_path = out / f"{name}-admission.json"
    index_path.write_text(json.dumps(admission, indent=2) + "\n")
    args = [binary, "--realtime", "--window", "gm", "--size", "1600x1450", "--scale", "1", "--fps", "30", "--script", script,
            "--at", str(at), "--snap", out / f"{name}.png", "--tree", out / f"{name}.json",
            "--tree-at", ",".join(f"{entry['time']:.3f}" for entry in admission)]
    with (out / f"{name}.log").open("w") as output:
        subprocess.run(args, cwd=work, env=environment, stdout=output, stderr=subprocess.STDOUT, timeout=180, check=True)
    for i, entry in enumerate(admission):
        before = json.loads((out / f"{name}.{i}.json").read_text())
        if "key" in entry:
            matches = [e for e in before["elements"] if e.get("key") == entry["key"] and not e.get("exiting", False)]
            assert len(matches) == 1 and matches[0].get("focusable") and not matches[0].get("inert"), (entry, matches)
        else:
            assert (before.get("fileDialog") or {}).get("kind") == entry["dialog"], (entry, before.get("fileDialog"))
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
    work, tree, wire = capture("save-dialog")
    assert tree["fileDialog"]["kind"] == "save", tree.get("fileDialog")
    assert tree["fileDialog"]["fileName"] == "Untitled campaign.campaign"
    assert not (work / source).exists() and count(wire,"campaign.save")==0

if selected("save-cancel"):
    work, tree, wire = capture("save-cancel")
    assert visible(tree,"save-path")==source, visible(tree,"save-path")
    assert "canceled" in visible(tree,"status").lower()
    assert not (work / source).exists() and count(wire,"campaign.save")==0

if selected("occupied-first-save"):
    work, tree, wire = capture("occupied-first-save", kind="occupied-first-save")
    assert "already exists" in visible(tree,"status"),visible(tree,"status")
    assert "Committed description" in visible(tree,"description-field")
    assert "UNSAVED CHANGES" in visible(tree,"dirty-indicator")
    assert count(wire,"campaign.save")==0 and count(wire,"npc.update")==0,wire
    assert (work/source/"sentinel").read_text()=="untouched"

if selected("copy-dialog"):
    work, tree, wire = capture("copy-dialog")
    assert tree["fileDialog"]["kind"]=="save"
    assert tree["fileDialog"]["fileName"]=="Untitled campaign copy.campaign"
    assert not (work / copy).exists() and count(wire,"campaign.saveCopy")==0

if selected("copy-cancel"):
    work, tree, wire = capture("copy-cancel")
    assert visible(tree,"copy-path")==copy, visible(tree,"copy-path")
    assert "canceled" in visible(tree,"status").lower()
    assert not (work / copy).exists() and count(wire,"campaign.saveCopy")==0

if selected("copy-success"):
    work, tree, wire = capture("copy-success")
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
    work, tree, wire = capture("occupied-copy")
    assert "already exists" in visible(tree,"status"), visible(tree,"status")
    assert "LOCAL_DRAFT" in visible(tree,"description-field")
    assert count(wire,"campaign.saveCopy")==1
    verify_saved(work)

if selected("nested-copy"):
    work, tree, wire = capture("nested-copy", kind="nested")
    assert "outside the source package" in visible(tree,"status"), visible(tree,"status")
    assert not (work/source/"nested.campaign").exists() and count(wire,"campaign.saveCopy")==1
    verify_saved(work)

if selected("open-dialog"):
    work, tree, wire = capture("open-dialog")
    assert tree["fileDialog"]["kind"]=="folder"
    assert count(wire,"campaign.open")==0

if selected("switch-cancel"):
    work, tree, wire = capture("switch-cancel")
    assert "LOCAL_DRAFT" in visible(tree,"description-field")
    assert "UNSAVED CHANGES" in visible(tree,"dirty-indicator")
    assert count(wire,"campaign.open")==0

if selected("reopened"):
    work, tree, wire = capture("reopened")
    assert "Campaign opened" in visible(tree,"status"), visible(tree,"status")
    assert count(wire,"campaign.open")==1
    assert str(work/copy) in visible(tree,"active-path")
    verify_saved(work)
for mode in ("drop-copy", "bad-copy-ack"):
    if not selected(mode):
        continue
    work, tree, wire = capture(mode, mode=mode)
    status=visible(tree,"status")
    assert "no automatic retry" in status,status
    assert copy in status,status
    assert count(wire,"campaign.saveCopy")==1 and count(wire,"campaign.save")==1
    verify_saved(work)
print(f"Native file-picker replay verified ({options.case or 'all cases'}): {out}")
