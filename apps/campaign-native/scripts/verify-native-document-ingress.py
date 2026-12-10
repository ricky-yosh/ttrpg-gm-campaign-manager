#!/usr/bin/env python3
"""Portable Rune event-hook replay; synthetic packages, not native Finder delivery."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from replay_evidence import safe_output

app = Path(__file__).resolve().parent.parent
host = Path(os.environ.get("CAMPAIGN_HOST", app.parent.parent / "target/debug/campaign")).resolve()
native = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", app / "target/debug/campaign-native")).resolve()
out = safe_output(Path(sys.argv[1])) if len(sys.argv) > 1 else Path(tempfile.mkdtemp(prefix="native-ingress-proof-"))
out.mkdir(parents=True, exist_ok=True)
work = Path(tempfile.mkdtemp(prefix="synthetic-", dir=out))
first = work / "First 旅 %.campaign"
second = work / "Second café.campaign"


# Isolate every synthetic host, including seed and fresh readback. The
# replay's proxy inherits this same disposable recovery environment.
base_env = {key: value for key, value in os.environ.items() if not key.startswith("CAMPAIGN_")}
for key, name in (("HOME", "home"), ("XDG_STATE_HOME", "state"), ("XDG_CONFIG_HOME", "config"),
                  ("XDG_CACHE_HOME", "cache"), ("XDG_DATA_HOME", "data"), ("XDG_RUNTIME_DIR", "runtime"),
                  ("LOCALAPPDATA", "local")):
    path = work / name
    path.mkdir(mode=0o700)
    base_env[key] = str(path)


def rpc(pairs):
    raw = "".join(json.dumps(dict(method=method, params=params), ensure_ascii=False) + "\n" for method, params in pairs)
    rows = [json.loads(line) for line in subprocess.check_output([host, "run"], input=raw, text=True, cwd=work, env=base_env, timeout=60).splitlines()]
    assert len(rows) == len(pairs) and all("result" in row for row in rows), rows
    return [row["result"] for row in rows]


for path, name in [(first, "Ingress first synthetic"), (second, "Ingress second synthetic")]:
    rpc([("campaign.new", dict(name=name, expectedRevision=0)),
         ("campaign.save", dict(path=str(path), expectedRevision=1))])

env = dict(base_env, CAMPAIGN_HOST=str(app / "scripts/worker-host-proxy.py"),
           CAMPAIGN_REAL_HOST=str(host), CAMPAIGN_WORKER_TEST_MODE="normal",
           CAMPAIGN_WORKER_TEST_LOG=str(work / "wire.jsonl"))


def open_files(t, *paths):
    return dict(t=t, open_files=[str(path) for path in paths], window="gm")


def tap(t, key):
    return dict(t=t, type="tap", key=key, hold=.04, window="gm")


events = [
    open_files(0.1, first),
    open_files(1.8, first, second),
    tap(3.2, "open-campaign"),
    tap(5.2, "npc-name"),
    dict(t=5.4, type="type", text="Unsaved native ingress witness", every=.01, window="gm"),
    tap(6.2, "create-npc"),
    open_files(8.5, second),
    tap(10.0, "open-campaign"),
    tap(12.0, "pending-cancel"),
]
script = work / "journey.json"
script.write_text(json.dumps(dict(events=events), ensure_ascii=False))
args = [native, "--realtime", "--window", "gm", "--size", "1600x1400", "--scale", "1",
        "--fps", "30", "--script", script, "--at", "13.2", "--tree-at", "2.8,8.1,9.5,11.6",
        "--tree", work / "ingress.json", "--snap", work / "ingress.png"]
with (work / "ingress.log").open("w") as log:
    subprocess.run(args, env=env, cwd=work, stdout=log, stderr=subprocess.STDOUT, timeout=90, check=True)


def tree(suffix=""):
    return json.loads((work / f"ingress{suffix}.json").read_text())


def visible(value, key):
    return " ".join(element.get("text") or "" for element in value["elements"]
                    if element.get("key") == key and not element.get("exiting", False))


initial, dirty, warm, guarded, final = tree(".0"), tree(".1"), tree(".2"), tree(".3"), tree()
assert visible(initial, "open-path") == str(first), initial
assert "exactly one" in visible(initial, "system-document-notice"), initial
assert visible(initial, "campaign-title") == "No campaign open", initial
assert visible(dirty, "campaign-title") == "Ingress first synthetic", dirty
assert "UNSAVED CHANGES" in visible(dirty, "dirty-indicator"), dirty
assert visible(warm, "open-path") == str(second), warm
assert visible(warm, "campaign-title") == "Ingress first synthetic", warm
assert "UNSAVED CHANGES" in visible(warm, "dirty-indicator"), warm
assert any(e.get("key") == "pending-cancel" and not e.get("exiting", False) for e in guarded["elements"]), guarded
assert visible(final, "campaign-title") == "Ingress first synthetic", final
assert "UNSAVED CHANGES" in visible(final, "dirty-indicator"), final
wire = [json.loads(line) for line in (work / "wire.jsonl").read_text().splitlines()]
assert sum(row == dict(method="campaign.open", phase="sent") for row in wire) == 1, wire
assert sum(row == dict(method="campaign.open", phase="ack", ok=True) for row in wire) == 1, wire
assert sum(row == dict(method="npc.create", phase="sent") for row in wire) == 1, wire
assert not any(row["phase"] == "sent" and row["method"] in ("campaign.save", "campaign.saveCopy", "campaign.new") for row in wire), wire
# Both synthetic saved packages remain unchanged in their modeled campaign records.
for path, name in [(first, "Ingress first synthetic"), (second, "Ingress second synthetic")]:
    saved = rpc([("campaign.open", dict(path=str(path), expectedRevision=0))])[0]
    assert saved["campaign"]["name"] == name and saved["campaign"]["npcs"] == [], saved


def digest(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


report = dict(passed=True, scope="Rune debug event replay, not Finder/AppKit delivery",
              nativeSha256=digest(native), hostSha256=digest(host),
              wireSha256=digest(work / "wire.jsonl"), evidence=str(work))
(work / "report.json").write_text(json.dumps(report, indent=2) + "\n")
print(json.dumps(report))
