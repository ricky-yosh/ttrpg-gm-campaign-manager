#!/usr/bin/env bash
# Exercise native Rune pointer/keyboard input against real temporary packages.
# Build with --features development-fixture first; normal builds have no fixture code.
set -euo pipefail
app_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export CAMPAIGN_HOST="${CAMPAIGN_HOST:-$app_dir/../../target/debug/campaign}"
binary="${CAMPAIGN_NATIVE_BIN:-$app_dir/target/debug/campaign-native}"
out="${1:-$(mktemp -d)}"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
work="$(mktemp -d "$out/synthetic-packages.XXXXXX")"
unset CAMPAIGN_DEVELOPMENT_FIXTURE_PATH
script="$work/select-edit-project.json"
player_script="$work/select-edit-project-player.json"
resumed_player_script="$work/select-edit-project-resumed-player.json"
gm_size="1200x1800"
python3 - "$app_dir/scripts/select-edit-project.json" "$script" "$player_script" "$resumed_player_script" <<'PY_SCALE'
import json,sys
p=json.load(open(sys.argv[1]))
for e in p["events"]:
    e["t"]*=2.2
    e["t"]+=1.0
json.dump(p,open(sys.argv[2],"w"))
# --size applies only to the selected capture window. Match the GM peer
# viewport before replaying the same inputs in player-window captures.
p["events"].insert(0,{"t":.1,"window":"gm","type":"resize","dh":1040,"dur":.2})
json.dump(p,open(sys.argv[3],"w"))
# The resumed-player capture has no subsequent close request. Its entire
# prefix, including the single Resume, is identical; the GM lifecycle
# captures still replay the original close and retained checkpoint.
resume = [i for i,e in enumerate(p["events"]) if e.get("key")=="resume"]
assert len(resume)==1 and p["events"][resume[0]+1].get("close_request") is True
p["events"] = p["events"][:resume[0]+1]
json.dump(p,open(sys.argv[4],"w"))
PY_SCALE

# Empty startup and a completely ordinary New / Save / Open user interaction.
"$binary" --realtime --window gm --size "$gm_size" --scale 1 --at .8 --settle \
  --snap "$out/default.png" --tree "$out/default.json"
python3 - "$work" <<'PY'
import json
from pathlib import Path
import sys

work = Path(sys.argv[1])
events = []
t = 0.4

def tap(key):
    global t
    events.append({"t": t, "window": "gm", "type": "tap", "key": key, "hold": 0.03})
    t += 1.8 if key == "save-campaign" else 0.70 if key in {"new-campaign","open-campaign","create-npc","pending-discard","npc-0"} else 0.18

def write(key, value, replace=False):
    global t
    tap(key)
    if replace:
        events.append({"t": t, "window": "gm", "type": "key", "name": "a", "cmd": True})
        t += 0.15
    events.append({"t": t, "window": "gm", "type": "type", "text": str(value), "every": 0.01})
    t += len(str(value)) * 0.01 + 0.25

package = work / "ordinary.campaign"
write("campaign-name", "Native lifecycle fixture", replace=True)
tap("new-campaign")
write("npc-name", "Rook")
tap("create-npc")
tap("npc-edit")
write("description-field", "A trusted guide.")
write("save-path", package)
tap("save-campaign")  # Applies local draft, saves an unused package.
(work / "first-save-at.txt").write_text(str(t - 0.2))
tap("npc-edit")
# Observe the editor after it has had time to render. The script driver resolves
# keyed actions synchronously; the prior 180 ms gap was shorter than occasional
# Rune frame stalls after saving this package.
pending_edit_tree_at = t + 0.8
(work / "pending-edit-tree-at.txt").write_text(str(pending_edit_tree_at))
t += 1.2
write("description-field", "A retained draft.", replace=True)
write("open-path", package)
tap("open-campaign")
(work / "pending-at.txt").write_text(str(t + 0.1))
t += 0.3
tap("pending-cancel")  # Draft must survive.
tap("save-campaign")  # Saves retained draft to the active package.
tap("new-campaign")
tap("open-campaign")
tap("pending-discard")  # Explicitly discard the second empty campaign.
tap("npc-0")
(work / "lifecycle-at.txt").write_text(str(t + 0.4))
(work / "lifecycle.json").write_text(json.dumps({"events": events}))
PY
# Each capture needs a separate new package. Capture the pending switch by
# rewriting only its generated fixture path; never touch an existing campaign.
python3 - "$work" <<'PY'
import json
from pathlib import Path
import sys
work = Path(sys.argv[1])
# Keep all paths the same length so the event timing remains applicable.
for name in ("pendingx", "firstsav"):
    prefix = json.loads((work / "lifecycle.json").read_text())
    for event in prefix["events"]:
        if event.get("text") == str(work / "ordinary.campaign"):
            event["text"] = str(work / (name + ".campaign"))
    (work / (name + ".json")).write_text(json.dumps(prefix))
PY
"$binary" --realtime --window gm --size "$gm_size" --scale 1 --script "$work/firstsav.json" --at "$(cat "$work/first-save-at.txt")" \
  --snap "$out/first-save.png" --tree "$out/first-save.json"
"$binary" --realtime --window gm --size "$gm_size" --scale 1 --script "$work/pendingx.json" --at "$(cat "$work/pending-at.txt")" \
  --tree-at "$(cat "$work/pending-edit-tree-at.txt")" \
  --snap "$out/pending.png" --tree "$out/pending.json"
"$binary" --realtime --window gm --size "$gm_size" --scale 1 --script "$work/lifecycle.json" --at "$(cat "$work/lifecycle-at.txt")" \
  --snap "$out/reopened.png" --tree "$out/reopened.json"

# Read both first-Save and retained-Save package snapshots independently.
for name in firstsav pendingx ordinary; do
  python3 - "$work/$name.campaign" <<'PY_READBACK' | "$CAMPAIGN_HOST" run > "$out/$name-readback.jsonl"
import json,sys
print(json.dumps({"method":"campaign.open","params":{"path":sys.argv[1],"expectedRevision":0}}))
print(json.dumps({"method":"campaign.inspect","params":{}}))
PY_READBACK
done

python3 - "$out" <<'PY'
import json
from pathlib import Path
import sys

out = Path(sys.argv[1])

def accessible_names(node):
    names = {}
    if "key" in node and "name" in node:
        names[node["key"]] = node["name"]
    for child in node.get("children", []):
        names.update(accessible_names(child))
    return names

def tree(name):
    doc = json.loads((out / (name + ".json")).read_text())
    assert (out / (name + ".png")).read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
    return doc, accessible_names(doc["accessibility"])

initial, names = tree("default")
assert "No campaign open" in json.dumps(initial)
assert "PRIVATE_FIXTURE" not in json.dumps(initial)
first_save, names = tree("first-save")
assert names["campaign-title"] == "Native lifecycle fixture", names
assert names["selected-npc"] == "Rook" and "npc-edit" in names, names
assert "A trusted guide." in json.dumps(first_save)
assert "UNSAVED CHANGES" not in json.dumps(first_save)
assert "reconcile" not in names["status"].lower(), names
pending_edit = json.loads((out / "pending.0.json").read_text())
assert any(el.get("key") == "description-field" for el in pending_edit["elements"]), pending_edit
pending, names = tree("pending")
assert "unsaved-confirmation" in json.dumps(pending), names
assert "A retained draft." in json.dumps(pending)
reopened, names = tree("reopened")
assert names["campaign-title"] == "Native lifecycle fixture", names
assert names["selected-npc"] == "Rook", names
assert "A retained draft." in json.dumps(reopened)
assert "UNSAVED CHANGES" not in json.dumps(reopened)

for name, expected in (("firstsav", "A trusted guide."), ("pendingx", "A trusted guide."), ("ordinary", "A retained draft.")):
    replies = [json.loads(line) for line in (out / (name+"-readback.jsonl")).read_text().splitlines()]
    assert len(replies) == 2 and all("result" in r for r in replies), replies
    readback = replies[-1]["result"]
    assert readback["dirty"] is False and readback["campaign"]["name"] == "Native lifecycle fixture", readback
    npcs = readback["campaign"]["npcs"]
    assert len(npcs) == 1 and npcs[0]["name"] == "Rook", npcs
    assert npcs[0]["presentation"]["playerDescription"] == expected, npcs

PY

# Exercise the same development fixture journey with real settled X11 input.
# The helper preserves exact original milestone assertions on actual semantic trees.
"$app_dir/scripts/verify-fixture-lifecycle-x11.py" "$binary" "$out"
