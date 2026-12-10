#!/usr/bin/env python3
"""Synthetic real-host native lifecycle/search journey; no user campaign paths."""
import base64
import io
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path
from PIL import Image

app = Path(__file__).resolve().parent.parent
host = os.environ.get("CAMPAIGN_HOST", str(app.parent.parent / "target/debug/campaign"))
binary = os.environ.get("CAMPAIGN_NATIVE_BIN", str(app / "target/debug/campaign-native"))
out = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True, exist_ok=True)
work = Path(tempfile.mkdtemp(prefix="record-packages-", dir=out))
proxy = app / "scripts/worker-host-proxy.py"


def session():
    proc = subprocess.Popen([host, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    serial = revision = 0
    def call(method, **params):
        nonlocal serial, revision
        serial += 1
        proc.stdin.write(json.dumps(dict(jsonrpc="2.0", id=serial, method=method, params=params)) + "\n")
        proc.stdin.flush()
        reply = json.loads(proc.stdout.readline())
        assert "result" in reply, reply
        result = reply["result"]
        if isinstance(result, dict):
            revision = result.get("revision", revision)
        return result
    def edit(method, **params):
        return call(method, expectedRevision=revision, **params)
    def close():
        proc.stdin.close()
        assert proc.wait() == 0
    return call, edit, close


def seed():
    path = work / "records.campaign"
    call, edit, close = session()
    edit("campaign.new", name="Record lifecycle (synthetic)")
    npc = edit("npc.create", name="Twin lantern")["npc"]
    npc = edit("npc.update", npcId=npc["id"], notes=[dict(type="p", children=[dict(text="PRIVATE_LIFECYCLE_CANARY")])])["npc"]
    location = edit("location.create", name="Twin lantern")["location"]
    item = edit("item.create", name="Amber key")["item"]
    raster = io.BytesIO()
    Image.new("RGB", (8, 8), (35, 110, 160)).save(raster, format="PNG")
    map_record = edit("map.create", name="Archive chart", kind="City", image=dict(type="img", url="data:image/png;base64,"+base64.b64encode(raster.getvalue()).decode()), width=8, height=8, locationIds=[location["id"]])["map"]
    definition = edit("creature.definition.create", sourceId="example", sourceVersion="1", name="Archive creature", statblock=dict(fieldSetId="dnd-5.5e", fieldSetVersion=1, tokenImage=None, data=dict(hitPoints=5)))["definition"]
    instance = edit("creature.instance.create", definitionId=definition["id"], name="Archive individual", notes="PRIVATE_CREATURE_CANARY")["instance"]
    edit("record.archive", target=dict(kind="map", id=map_record["id"]))
    edit("record.archive", target=dict(kind="creatureDefinition", id=definition["id"]))
    edit("campaign.save", path=str(path))
    presenter = call("presentation.status")
    close()
    return path, npc, location, item, map_record, definition, instance, presenter


def launch(name, path, compose, at_offset, tree_times=()):
    events = []
    def tap(t, key): events.append(dict(t=t, type="tap", key=key, hold=.03, window="gm"))
    def type_at(t, text): events.append(dict(t=t, type="type", text=text, every=.018, window="gm"))
    def replace(t, key, text):
        tap(t, key)
        events.append(dict(t=t+.1, type="key", name="a", cmd=True, window="gm"))
        type_at(t+.2, text)
    tap(.35, "open-path")
    type_at(.5, str(path))
    t = len(str(path))*.018 + 1.2
    tap(t, "open-campaign")
    compose(t, tap, replace)
    script = work / f"{name}.json"
    script.write_text(json.dumps(dict(events=events)))
    env = dict(os.environ, CAMPAIGN_HOST=str(proxy), CAMPAIGN_REAL_HOST=host,
               CAMPAIGN_WORKER_TEST_MODE="pass-through", CAMPAIGN_WORKER_TEST_LOG=str(out / f"{name}-wire.jsonl"))
    env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH", None)
    args = [binary, "--realtime", "--window", "gm", "--size", "1800x1480", "--scale", "1",
            "--script", str(script), "--at", str(t+at_offset), "--snap", str(out/f"{name}.png"),
            "--tree", str(out/f"{name}.json")]
    if tree_times:
        args.extend(["--tree-at", ",".join(str(t+offset) for offset in tree_times)])
    with (out / f"{name}.log").open("w") as log:
        subprocess.run(args, env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
    return json.loads((out/f"{name}.json").read_text())


def methods(name):
    return [row["method"] for row in map(json.loads, (out/f"{name}-wire.jsonl").read_text().splitlines()) if row["phase"]=="sent"]


def wire_rows(name):
    return [json.loads(line) for line in (out/f"{name}-wire.jsonl").read_text().splitlines()]


def keys(tree):
    return {e.get("key"):e for e in tree["elements"] if e.get("key")}


def readback(path, target, expected, before_presenter):
    call, edit, close = session()
    edit("campaign.open", path=str(path))
    result = call("record.search", query="", scope="all")
    record = next((r for r in result["records"] if r["target"]==target), None)
    assert (record["status"] if record else None)==expected, (target,record)
    status=call("presentation.status")
    assert status["live"] == before_presenter["live"] and status["next"] == before_presenter["next"]
    workspace = call("workspace.status")
    close()
    return workspace


path, npc, location, item, map_record, definition, instance, presenter = seed()
npc_target=dict(kind="npc", id=npc["id"])

def archive_npc(t,tap,replace):
    tap(t+1.0,"workspace-search")
    replace(t+2.0,"record-search-query","Twin")
    tap(t+3.0,"record-search-scope-all")
    tap(t+3.6,"record-search-kind-0")
    tap(t+4.4,"record-search-submit")
    tap(t+5.5,"record-search-result-0")
    tap(t+6.1,"npc-edit")
    replace(t+6.5,"description-field","UNSUBMITTED_DRAFT_CANARY")
    tap(t+7.5,"record-archive") # disabled with local draft; preserve original witness
    tap(t+9.0,"workspace-search") # let the draft UI settle before the sole navigation
    tap(t+11.5,"draft-nav-cancel") # one deliberate Cancel, 2.5s after navigation
    # Preserve every post-Cancel action interval while giving Cancel and draft
    # recovery a stable frame before the original discard/archive sequence.
    post_cancel_shift=3.5
    tap(t+9.3+post_cancel_shift,"discard")
    tap(t+10.4+post_cancel_shift,"record-archive")
    tap(t+11.8+post_cancel_shift,"save-campaign")
    tap(t+13.0+post_cancel_shift,"workspace-archive")
    tap(t+14.0+post_cancel_shift,"record-archive-kind-0")
    tap(t+15.0+post_cancel_shift,"record-archive-record-0")
    tap(t+16.2+post_cancel_shift,"stage-archived-disabled")
tree=launch("archived-npc",path,archive_npc,20.8)
assert "record-restore" in keys(tree), keys(tree).keys()
assert "description-field" not in keys(tree) and "npc-edit" not in keys(tree)
assert "PRIVATE_LIFECYCLE_CANARY" in json.dumps(tree)
assert methods("archived-npc").count("record.archive")==1
assert "record.deletePermanent" not in methods("archived-npc")
assert "npc.update" not in methods("archived-npc")
assert methods("archived-npc").count("workspace.apply")==4
assert "presentation.stage" not in methods("archived-npc")
readback(path,npc_target,"archived",presenter)

def restore_delete(t,tap,replace):
    tap(t+1.2,"record-restore")
    tap(t+2.5,"record-review-delete")
    tap(t+3.7,"record-cancel-delete")
    tap(t+4.7,"record-review-delete")
    tap(t+6.0,"record-confirm-delete")
    tap(t+7.5,"save-campaign")
tree=launch("confirmed-delete",path,restore_delete,9.0)
assert methods("confirmed-delete").count("record.restore")==1
assert methods("confirmed-delete").count("record.deletePreview")==2
assert methods("confirmed-delete").count("record.deletePermanent")==1
assert "description-field" not in keys(tree) and "npc-edit" not in keys(tree)
readback(path,npc_target,None,presenter)

def archive_location_and_item(t,tap,replace):
    tap(t+1,"workspace-search")
    replace(t+2,"record-search-query","Twin")
    tap(t+3,"record-search-scope-all")
    tap(t+4,"record-search-submit")
    tap(t+5,"record-search-result-0")
    tap(t+6.3,"record-archive")
    tap(t+7.4,"workspace-search")
    replace(t+8.4,"record-search-query","Amber")
    tap(t+9.4,"record-search-submit")
    tap(t+10.5,"record-search-result-0")
    tap(t+11.8,"record-archive")
    tap(t+13.0,"save-campaign")
    tap(t+14.2,"workspace-archive")
tree=launch("archive-directory",path,archive_location_and_item,15.7)
assert methods("archive-directory").count("record.archive")==2
assert "record-archive-directory" in keys(tree)
readback(path,dict(kind="location",id=location["id"]),"archived",presenter)
readback(path,dict(kind="item",id=item["id"]),"archived",presenter)

def map_readonly(t,tap,replace):
    tap(t+1.1,"workspace-search")
    replace(t+2.1,"record-search-query","Archive chart")
    tap(t+3.4,"record-search-scope-all")
    tap(t+4.4,"record-search-submit")
    tap(t+5.5,"record-search-result-0")
    tap(t+6.8,"record-restore")
    # Restore refreshes the record, lifecycle summary, map, and workspace.
    # Admit Archive only after a same-run snapshot can observe that the map is
    # active and the exact enabled Archive control is mounted.
    tap(t+10.0,"record-archive")
    tap(t+13.6,"save-campaign")
    # Leave time for the saved archived lifecycle response to replace the
    # active map view before the disabled archived-stage assertion.
    tap(t+17.2,"stage-archived-disabled")
tree=launch("archived-map",path,map_readonly,19.5,tree_times=(9.3,12.8,16.4))
restore_ready=json.loads((out/"archived-map.0.json").read_text())
archive_ready=json.loads((out/"archived-map.1.json").read_text())
stage_ready=json.loads((out/"archived-map.2.json").read_text())
restore_rows=keys(restore_ready)
assert "record-restore" not in restore_rows and "map-reveal-left" in restore_rows
assert restore_rows.get("record-archive",{}).get("focusable") is True, restore_rows.get("record-archive")
archive_rows=keys(archive_ready)
assert "record-restore" in archive_rows and "stage-archived-disabled" in archive_rows
assert archive_rows["record-restore"].get("focusable") is True, archive_rows["record-restore"]
assert archive_rows["stage-archived-disabled"].get("focusable") is False, archive_rows["stage-archived-disabled"]
stage_rows=keys(stage_ready)
assert "record-restore" in stage_rows and "stage-archived-disabled" in stage_rows
assert stage_rows["stage-archived-disabled"].get("focusable") is False, stage_rows["stage-archived-disabled"]
archived_map_wire=wire_rows("archived-map")
assert len(archived_map_wire)%2==0
for sent_row,ack_row in zip(archived_map_wire[::2],archived_map_wire[1::2]):
    assert sent_row["phase"]=="sent" and ack_row["phase"]=="ack"
    assert sent_row["method"]==ack_row["method"] and ack_row["ok"], (sent_row,ack_row)
archived_map_methods=[r["method"] for r in archived_map_wire if r["phase"]=="sent"]
restore_at=archived_map_methods.index("record.restore")
archive_at=archived_map_methods.index("record.archive")
save_at=archived_map_methods.index("campaign.save")
assert restore_at<archive_at<save_at
assert archived_map_methods.count("record.restore")==1
assert archived_map_methods.count("record.archive")==1
assert archived_map_methods.count("campaign.save")==1
assert "presentation.stage" not in archived_map_methods
assert "record-restore" in keys(tree) and "map-reveal-left" not in keys(tree)
assert "presentation.stage" not in methods("archived-map")
assert methods("archived-map").count("record.restore")==1 and methods("archived-map").count("record.archive")==1
readback(path,dict(kind="map",id=map_record["id"]),"archived",presenter)

def definition_readonly(t,tap,replace):
    tap(t+1.1,"workspace-search")
    replace(t+2.1,"record-search-query","Archive creature")
    tap(t+3.4,"record-search-scope-all")
    tap(t+4.4,"record-search-submit")
    tap(t+5.5,"record-search-result-0")
tree=launch("archived-definition",path,definition_readonly,7.0)
assert "record-restore" in keys(tree)
assert "Historical backlinks" in json.dumps(tree) and "Archive individual" in json.dumps(tree)
workspace=readback(path,dict(kind="creatureDefinition",id=definition["id"]),"archived",presenter)
assert '"recordKind": "creatureDefinition"' in json.dumps(workspace)
print(out)
