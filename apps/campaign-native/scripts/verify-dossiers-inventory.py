#!/usr/bin/env python3
"""Exercise real location/faction/inventory authoring through the Rune worker.
Only synthetic temporary packages are created. Requires native and CLI builds.
"""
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
work = Path(tempfile.mkdtemp(prefix="editor-packages-", dir=out))
environment = dict(os.environ, CAMPAIGN_HOST=host)
environment.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH", None)
# The expanded native GM shell and dossier sections precede the editable
# description. Give the actual editor a tall viewport; do not replace input
# with direct RPCs or change the intended player checkpoint.
GM_SIZE = "1800x1900"


def seed(name):
    package = work / f"{name}.campaign"
    p = subprocess.Popen([host, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    rev = 0
    serial = 0

    def call(method, **params):
        nonlocal rev, serial
        serial += 1
        p.stdin.write(json.dumps(dict(jsonrpc="2.0", id=serial, method=method, params=params)) + "\n")
        p.stdin.flush()
        message = json.loads(p.stdout.readline())
        assert "result" in message, message
        result = message["result"]
        if isinstance(result, dict):
            rev = result.get("revision", rev)
        return result

    def edit(method, **params):
        return call(method, expectedRevision=rev, **params)

    edit("campaign.new", name="Editor proof (synthetic)")
    npc = edit("npc.create", name="Private witness")["npc"]
    location = edit("location.create", name="Lantern Harbor")["location"]
    faction = edit("faction.create", name="Merchants")["faction"]
    archived = edit("location.create", name="ARCHIVED_LOCATION_CANARY")["location"]
    edit("record.archive", target={"kind":"location","id":archived["id"]})
    location["publicDescription"] = "A calm harbor."
    location["gmNotes"] = "PRIVATE_LOCATION_CANARY"
    location["associatedNpcs"] = [{"targetId": npc["id"], "label": "PRIVATE_RELATIONSHIP_CANARY"}]
    faction["description"] = "Ordinary traders."
    faction["gmNotes"] = "PRIVATE_FACTION_CANARY"
    edit("location.update", location=location)
    edit("faction.update", faction=faction)
    inventory = {"gold": 7, "entries": [{"id": "rope-fixture", "name": "Rope", "kind": "item", "quantity": 1, "note": "Public inventory note"}]}
    edit("inventory.update", inventory=inventory)
    edit("campaign.save", path=str(package))
    p.stdin.close()
    assert p.wait() == 0
    return package, location, faction, inventory


def capture(name, window, checkpoint, full, failed_switch=False):
    package, location, faction, inventory = seed(name)
    events = []

    def tap(t, key):
        events.append(dict(t=t, type="tap", key=key, hold=.03, window="gm"))

    def type_at(t, text):
        events.append(dict(t=t, type="type", text=text, every=.025, window="gm"))

    if window == "player":
        # --size selects the captured window, not its GM peer. Resize the
        # actual GM viewport explicitly before replaying the same inputs.
        events.append(dict(t=.1, type="resize", dw=600, dh=1140, dur=.2, window="gm"))
    tap(.35, "open-path")
    type_at(.5, str(package))
    t = len(str(package)) * .025 + 1.1
    tap(t, "open-campaign")
    tap(t+1.0, "workspace-locations")
    tap(t+2.0, "directory-2-dossier-0")
    tap(t+2.5, "dossier-edit")
    tap(t+3.0, "dossier-public-description")
    type_at(t+3.2, " revised")
    tap(t+4.0, "workspace-factions")  # Must prompt for dirty focus change.
    tap(t+4.5, "draft-nav-cancel")
    if failed_switch:
        tap(t+5.0, "open-path")
        type_at(t+5.2, ".missing")
        tap(t+6.0, "open-campaign")
        tap(t+7.0, "pending-discard")
        # A rejected Open deliberately keeps its confirmation prompt and makes
        # the held dossier read-only underneath it. Explicitly Cancel the
        # still-pending switch before inspecting the exact retained draft.
        tap(t+8.7, "pending-cancel")
    if full:
        tap(t+5.0, "dossier-apply")  # Explicit owner Apply; Save remains separate.
        tap(t+6.0, "save-campaign")
        tap(t+7.0, "workspace-factions")
        tap(t+8.0, "directory-2-dossier-0")
        tap(t+8.5, "dossier-edit")
        tap(t+9.0, "dossier-public-description")
        type_at(t+9.2, " revised")
        tap(t+10.0, "dossier-apply")
        tap(t+11.0, "save-campaign")
        tap(t+13.0, "workspace-inventory")
        tap(t+13.6, "inventory-edit")
        tap(t+14.0, "inventory-gold")
        type_at(t+14.2, "5")
        tap(t+15.0, "save-campaign")
        tap(t+17.0, "stage-inventory")
        tap(t+18.0, "play")
    script = work / f"{name}.json"
    script.write_text(json.dumps(dict(events=events)))
    with (out/f"{name}.log").open("w") as log:
        subprocess.run([binary, "--realtime", "--window", window, "--size", GM_SIZE if window == "gm" else "1200x760", "--scale", "1", "--fps", "30",
                        "--script", str(script), "--at", str(t+checkpoint),
                        "--snap", str(out/f"{name}.png"), "--tree", str(out/f"{name}.json")],
                       env=environment, stdout=log, stderr=subprocess.STDOUT, check=True)
    tree = json.loads((out/f"{name}.json").read_text())
    return package, location, faction, inventory, tree


def readback(package, location, faction):
    requests = [
        ("campaign.open", dict(path=str(package), expectedRevision=0)),
        ("location.get", dict(locationId=location["id"])),
        ("faction.get", dict(factionId=faction["id"])),
        ("inventory.get", {}),
        ("presentation.status", {}),
        ("presentation.live", {}),
    ]
    wire = "".join(json.dumps(dict(method=m, params=p)) + "\n" for m,p in requests)
    responses = [json.loads(line) for line in subprocess.check_output([host, "run"], input=wire, text=True).splitlines()]
    assert all("result" in r for r in responses), responses
    return [r["result"] for r in responses]


def visible(tree, key):
    return " ".join(e.get("text") or "" for e in tree["elements"] if e.get("key") == key)


guard = capture("dirty-guard", "gm", 4.8, False)
assert "Navigation canceled; working draft retained." in visible(guard[4], "status"), visible(guard[4], "status")
assert "revised" in visible(guard[4], "dossier-public-description")
assert "ARCHIVED_LOCATION_CANARY" not in json.dumps(guard[4])
_, loc, fac, inv, _, live = readback(*guard[:3])
assert loc["location"] == guard[1] and fac["faction"] == guard[2] and inv["inventory"] == guard[3]
assert live is None

failed = capture("rejected-switch", "gm", 9.6, False, failed_switch=True)
assert visible(failed[4], "dossier-public-description") == "A calm harbor. revised"
assert "Canceled. Working changes retained." in visible(failed[4], "status")
assert "UNSAVED CHANGES" in visible(failed[4], "dirty-indicator")
_, loc, fac, inv, _, live = readback(*failed[:3])
assert loc["location"] == failed[1] and fac["faction"] == failed[2] and inv["inventory"] == failed[3]
assert live is None

done = capture("saved-player", "player", 19.5, True)
_, loc, fac, inv, presenter, live = readback(*done[:3])
expected_loc = dict(done[1], publicDescription="A calm harbor. revised")
expected_fac = dict(done[2], description="Ordinary traders. revised")
assert loc["location"] == expected_loc, loc
assert fac["faction"] == expected_fac, fac
assert inv["inventory"] == dict(done[3], gold=75), inv
assert presenter["live"]["kind"] == "inventory" and presenter["live"]["inventory"] == inv["inventory"], presenter
assert live is None
player_text = json.dumps(done[4])
assert all(canary not in player_text for canary in ("PRIVATE_LOCATION_CANARY","PRIVATE_FACTION_CANARY","PRIVATE_RELATIONSHIP_CANARY"))
assert "Gold: 75" in player_text and "Rope" in player_text and "Public inventory note" in player_text

# A fresh GUI open restores the accepted focused inventory tab and editor.
package = done[0]
events = [dict(t=.35,type="tap",key="open-path",hold=.03,window="gm"),
          dict(t=.5,type="type",text=str(package),every=.025,window="gm")]
t = len(str(package)) * .025 + 1.1
events.append(dict(t=t,type="tap",key="open-campaign",hold=.03,window="gm"))
script = work / "restore.json"
script.write_text(json.dumps(dict(events=events)))
with (out/"restored-inventory.log").open("w") as log:
    subprocess.run([binary,"--realtime","--window","gm","--size",GM_SIZE,"--scale","1","--fps","30","--script",str(script),
                    "--at",str(t+1.3),"--snap",str(out/"restored-inventory.png"),"--tree",str(out/"restored-inventory.json")],
                   env=environment,stdout=log,stderr=subprocess.STDOUT,check=True)
restored = json.loads((out/"restored-inventory.json").read_text())
assert visible(restored,"inventory-gold-read") == "Gold: 75"
assert not visible(restored,"inventory-gold")
assert "Rope" in visible(restored,"inventory-entry-rope-fixture-name-read")
assert "Stopped" in visible(restored,"presenter-status")

print(f"Native dossier/inventory dirty-focus guard, compound Save, persisted readback and isolated player view verified: {out}")
