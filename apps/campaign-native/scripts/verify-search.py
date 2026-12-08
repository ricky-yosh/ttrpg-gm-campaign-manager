#!/usr/bin/env python3
"""Actual native Rune GM search: exact duplicate/ancestry targets and history.

A disposable synthetic campaign only; host pass-through records bounded search
and workspace requests. The native scripted renderer drives actual input and
captures actual widget trees and pixels without a desktop session.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


APP = Path(__file__).resolve().parent.parent
HOST = Path(os.environ.get("CAMPAIGN_SEARCH_REAL_HOST", os.environ.get("CAMPAIGN_HOST", APP.parent.parent / "target/debug/campaign"))).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()


def proxy():
    child = subprocess.Popen([HOST, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    try:
        with open(os.environ["CAMPAIGN_SEARCH_WIRE"], "w", buffering=1) as wire:
            for line in sys.stdin:
                request = json.loads(line)
                method = request["method"]
                sent = dict(method=method, phase="sent")
                if method in ("record.search", "workspace.apply"):
                    sent["params"] = request["params"]
                wire.write(json.dumps(sent) + "\n")
                child.stdin.write(line)
                child.stdin.flush()
                response = child.stdout.readline()
                if not response:
                    break
                parsed = json.loads(response)
                ack = dict(method=method, phase="ack", ok="result" in parsed)
                if method == "record.search" and ack["ok"]:
                    ack["result"] = parsed["result"]
                wire.write(json.dumps(ack) + "\n")
                sys.stdout.write(response)
                sys.stdout.flush()
    except BrokenPipeError:
        pass
    finally:
        child.stdin.close()
        try:
            child.wait(timeout=5)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait(timeout=5)


if os.environ.get("CAMPAIGN_SEARCH_PROXY") == "1":
    proxy()
    sys.exit()


OUT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(tempfile.mkdtemp(prefix="native-search-"))
OUT.mkdir(parents=True, exist_ok=True)
WORK = Path(tempfile.mkdtemp(prefix="synthetic-", dir=OUT))
PACKAGE = WORK / "search.campaign"
WIRE = OUT / "wire.jsonl"


def cli(*requests):
    encoded = "".join(json.dumps(dict(method=m, params=p)) + "\n" for m, p in requests)
    rows = [json.loads(line) for line in subprocess.check_output([HOST, "run"], input=encoded, text=True, timeout=30).splitlines()]
    assert len(rows) == len(requests) and all("result" in row for row in rows), rows
    return [row["result"] for row in rows]


def seed():
    with subprocess.Popen([HOST, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as child:
        serial = rev = 0

        def call(method, **params):
            nonlocal serial, rev
            serial += 1
            child.stdin.write(json.dumps(dict(jsonrpc="2.0", id=serial, method=method, params=params)) + "\n")
            child.stdin.flush()
            row = json.loads(child.stdout.readline())
            assert "result" in row, row
            result = row["result"]
            if isinstance(result, dict):
                rev = result.get("revision", rev)
            return result

        def edit(method, **params):
            return call(method, expectedRevision=rev, **params)

        def location(name, parent=None, note=""):
            record = edit("location.create", name=name, parentId=parent)["location"]
            if note:
                record["gmNotes"] = note
                record = edit("location.update", location=record)["location"]
            return record

        campaign = edit("campaign.new", name="PRIVATE_SEARCH_CAMPAIGN")["campaign"]["id"]
        north = location("North Pass")
        south = location("South Pass")
        grove = location("Archive Grove")
        first = location("Twin lantern", north["id"], "PRIVATE_SEARCH_NORTH")
        second = location("Twin lantern", south["id"], "PRIVATE_SEARCH_SOUTH")
        historical = location("Twin lantern", grove["id"], "PRIVATE_SEARCH_ARCHIVED")
        npc = edit("npc.create", name="Twin lantern")["npc"]
        npc["presentation"]["playerDescription"] = "Only the public guide."
        npc = edit("npc.update", npcId=npc["id"], presentation=npc["presentation"],
                   notes=[{"type": "p", "children": [{"text": "PRIVATE_SEARCH_NOTE"}]}])["npc"]
        edit("record.archive", target=dict(kind="location", id=historical["id"]))
        edit("record.archive", target=dict(kind="location", id=grove["id"]))
        edit("campaign.save", path=str(PACKAGE))

        def presenter(method, **params):
            status = call("presentation.status")
            return call(method, campaignId=campaign,
                        expectedPresentationRevision=status["presentationRevision"], **params)

        presenter("presentation.stage", selection=dict(kind="npc", npcId=npc["id"]))
        presenter("presentation.play")
        presenter("presentation.pause")
        presenter("presentation.stage", selection=dict(kind="location", locationId=first["id"]))
        child.stdin.close()
        assert child.wait(timeout=5) == 0
        return dict(north=first["id"], south=second["id"], archived=historical["id"], npc=npc["id"], campaign=campaign)


IDS = seed()
OPEN = ("campaign.open", dict(path=str(PACKAGE), expectedRevision=0))
QUERY = {"query": "Twin lantern", "kind": "location", "scope": "active", "offset": 0, "limit": 100}
before, initial_search, held, previous_live = cli(OPEN, ("record.search", QUERY), ("presentation.status", {}), ("presentation.live", {}))
assert previous_live is None and held["checkpointPaused"]
assert held["live"]["name"] == "Twin lantern" and held["next"]["name"] == "Twin lantern"
active_ids = [r["target"]["id"] for r in initial_search["records"]]
assert set(active_ids) == {IDS["north"], IDS["south"]}
south_index = active_ids.index(IDS["south"])


events = []


def tap(t, key):
    events.append(dict(t=t, type="tap", key=key, hold=.04, window="gm"))


def type_field(t, key, value, replace=False):
    tap(t, key)
    if replace:
        events.append(dict(t=t+.15, type="key", name="a", cmd=True, window="gm"))
    events.append(dict(t=t+.35, type="type", text=value, every=.012, window="gm"))


tap(.4, "browse-open")
events.append(dict(t=.9, type="file-dialog", path=str(PACKAGE), window="gm"))
tap(1.5, "open-campaign")
tap(3.5, "workspace-search")
type_field(5.0, "record-search-query", "Twin lantern")
tap(6.3, "record-search-submit")
tap(8.2, "record-search-kind-1")
tap(9.4, "record-search-submit")
tap(11.5, f"record-search-result-{south_index}")
tap(13.1, "dossier-edit")
type_field(13.9, "dossier-name", "UNSUBMITTED_SEARCH_DRAFT", replace=True)
tap(15.4, "workspace-search")  # explicit dirty navigation disposition
tap(16.1, "draft-nav-cancel")
tap(17.0, "dossier-discard")
tap(18.7, "workspace-search")
type_field(20.4, "record-search-query", "North Pass Twin lantern", replace=True)
tap(21.8, "record-search-submit")
tap(23.8, "record-search-result-0")
tap(26.0, "workspace-search")
type_field(27.6, "record-search-query", "PRIVATE_SEARCH_NORTH", replace=True)
tap(29.0, "record-search-submit")
type_field(31.0, "record-search-query", "Twin lantern", replace=True)
tap(32.2, "record-search-scope-all")
tap(33.4, "record-search-submit")
tap(35.5, "record-search-scope-archived")
tap(36.8, "record-search-submit")
tap(38.9, "record-search-result-0")
tap(41.0, "stage-archived-disabled")

script = WORK / "search-events.json"
script.write_text(json.dumps(dict(events=events)))
environment = dict(os.environ, CAMPAIGN_HOST=str(Path(__file__).resolve()),
                   CAMPAIGN_SEARCH_REAL_HOST=str(HOST), CAMPAIGN_SEARCH_PROXY="1",
                   CAMPAIGN_SEARCH_WIRE=str(WIRE))
for key in ("DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "XAUTHORITY",
            "DBUS_SESSION_BUS_ADDRESS", "AT_SPI_BUS_ADDRESS", "DBUS_STARTER_ADDRESS",
            "DBUS_STARTER_BUS_TYPE", "CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):
    environment.pop(key, None)
for name in ("runtime", "cache", "config", "data"):
    (WORK / name).mkdir(mode=0o700)
environment.update(XDG_RUNTIME_DIR=str(WORK / "runtime"), XDG_CACHE_HOME=str(WORK / "cache"),
                   XDG_CONFIG_HOME=str(WORK / "config"), XDG_DATA_HOME=str(WORK / "data"))
with (OUT / "native.log").open("w") as log:
    subprocess.run([NATIVE, "--realtime", "--window", "gm", "--size", "1600x1500",
                    "--scale", "1", "--fps", "30", "--script", script, "--at", "43",
                    "--tree", OUT / "search.json", "--snap", OUT / "search.png",
                    "--out", OUT / "frames", "--every", "117",
                    "--tree-at", "7.8,11.1,13.5,16.5,18.2,23.4,25.5,30.5,35.1,38.5,40.8"],
                   env=environment, stdout=log, stderr=subprocess.STDOUT, check=True, timeout=150)


def tree(i):
    return json.loads((OUT / f"search.{i}.json").read_text())["elements"]


def has(t, key):
    return any(e.get("key") == key and not e.get("exiting") for e in t)


def content(t):
    return json.dumps(t, ensure_ascii=False)


def count(t, expected):
    assert any(e.get("key") == "record-search-count" and
               f"{expected} result(s)" in str(e.get("text")) for e in t), expected


count(tree(0), 3)
assert all(s in content(tree(0)) for s in ("North Pass", "South Pass", "NPC · Active", "Location · Active"))
assert "PRIVATE_SEARCH_NOTE" not in content(tree(0)) and "PRIVATE_SEARCH_SOUTH" not in content(tree(0))
count(tree(1), 2)
assert "NPC · Active" not in content(tree(1))
assert has(tree(2), "dossier-editor") and "PRIVATE_SEARCH_SOUTH" in content(tree(2))
assert has(tree(3), "dossier-editor") and "UNSUBMITTED_SEARCH_DRAFT" in content(tree(3))
assert not has(tree(3), "record-search-query")
assert "UNSUBMITTED_SEARCH_DRAFT" not in content(tree(4))
count(tree(5), 1)
assert "North Pass" in content(tree(5)) and "South Pass" not in content(tree(5))
assert has(tree(6), "dossier-editor") and "PRIVATE_SEARCH_NORTH" in content(tree(6))
count(tree(7), 0)
assert has(tree(7), "record-search-empty")
count(tree(8), 3)
assert "Location · Archived" in content(tree(8)) and "Archive Grove" in content(tree(8))
count(tree(9), 1)
assert "Location · Archived" in content(tree(9)) and "Open read-only" in content(tree(9))
assert has(tree(10), "record-restore") and not has(tree(10), "dossier-editor")
assert "PRIVATE_SEARCH_ARCHIVED" in content(tree(10))
archived_stage = next(e for e in tree(10) if e.get("key") == "stage-archived-disabled")
assert archived_stage.get("focusable") is False

wire = [json.loads(line) for line in WIRE.read_text().splitlines()]
sent = [r for r in wire if r["phase"] == "sent"]
acks = [r for r in wire if r["phase"] == "ack"]
assert all(r["ok"] for r in acks), acks
queries = [r["params"] for r in sent if r["method"] == "record.search"]
assert [(q["query"], q.get("kind"), q["scope"]) for q in queries] == [
    ("Twin lantern", None, "active"),
    ("Twin lantern", "location", "active"),
    ("North Pass Twin lantern", "location", "active"),
    ("PRIVATE_SEARCH_NORTH", "location", "active"),
    ("Twin lantern", "location", "all"),
    ("Twin lantern", "location", "archived"),
], queries
assert all(q["offset"] == 0 and q["limit"] == 100 for q in queries)
pages = [r["result"]["records"] for r in acks if r["method"] == "record.search"]
assert {r["target"]["id"] for r in pages[0]} == {IDS["north"], IDS["south"], IDS["npc"]}
assert [r["target"]["id"] for r in pages[2]] == [IDS["north"]] and pages[3] == []
assert [r["target"]["id"] for r in pages[-1]] == [IDS["archived"]]
def identity_path(row):
    t = row["target"]
    return (t["kind"], t["id"]), (row["status"], row["locationPath"], row["locationPathTruncated"])

assert dict(map(identity_path, pages[0])) == {
    ("npc", IDS["npc"]): ("active", None, False),
    ("location", IDS["north"]): ("active", "North Pass", False),
    ("location", IDS["south"]): ("active", "South Pass", False),
}
assert dict(map(identity_path, pages[-1])) == {
    ("location", IDS["archived"]): ("archived", "Archive Grove", False),
}
opens = [r["params"]["action"]["destination"] for r in sent if r["method"] == "workspace.apply" and r["params"]["action"]["kind"] == "open"]
search = dict(kind="directory", directory="search")
def target(name):
    return dict(kind="record", recordKind="location", recordId=IDS[name])
assert opens == [search, target("south"), search, target("north"), search, target("archived")], opens
assert all(r["method"] in {
    "state.subscribe", "campaign.inspect", "campaign.open", "presentation.status", "presentation.live",
    "map.list", "workspace.status", "workspace.apply", "record.search", "location.get",
    "record.lifecycle.get", "record.references", "record.backlinks", "recovery.autoCheckpoint",
} for r in sent), sent
assert [r["method"] for r in sent[:4]] == [
    "state.subscribe", "campaign.inspect", "presentation.live", "state.subscribe",
]
assert sum(r["method"] == "state.subscribe" for r in sent) == 2
assert sum(r["method"] == "workspace.apply" for r in sent) == len(opens)
assert not any("PRIVATE_SEARCH_" in json.dumps(r) for page in pages for r in page)

after, workspace, checkpoint, live = cli(OPEN, ("workspace.status", {}), ("presentation.status", {}), ("presentation.live", {}))
assert before["campaign"] == after["campaign"]
assert live is None and checkpoint["status"] == "stopped"
assert checkpoint == held
assert "PRIVATE_SEARCH_" not in json.dumps([checkpoint["live"], checkpoint["next"]])
assert checkpoint["liveSelection"] == dict(kind="npc", npcId=IDS["npc"])
assert checkpoint["nextSelection"] == dict(kind="location", locationId=IDS["north"])
working = workspace["state"]["working"]
def focused(node):
    if node["kind"] == "pane":
        return next((t["destination"] for t in node["tabs"] if t["id"] == node["activeTab"]), None) if node["id"] == working["focusedPane"] else None
    return focused(node["first"]) or focused(node["second"])
assert focused(working["tree"]) == target("archived")
print(f"Actual native exact search filters, duplicate ancestry, dirty guard and historical open; unchanged records and held checkpoint: {OUT}")
