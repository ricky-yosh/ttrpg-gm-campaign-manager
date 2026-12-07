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
python3 - "$app_dir/scripts/select-edit-project.json" "$script" <<'PY_SCALE'
import json,sys
p=json.load(open(sys.argv[1]))
for e in p["events"]:
    e["t"]*=1.6
    e["t"]+=1.0
json.dump(p,open(sys.argv[2],"w"))
PY_SCALE

# Empty startup and a completely ordinary New / Save / Open user interaction.
"$binary" --realtime --window gm --scale 1 --at .8 --settle \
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
    t += 0.70 if key in {"new-campaign","open-campaign","create-npc","save-campaign","pending-discard","npc-0"} else 0.18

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
tap("npc-edit")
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
script = json.loads((work / "lifecycle.json").read_text())
# Keep both paths the same length so the event timing remains applicable.
for event in script["events"]:
    if event.get("text") == str(work / "ordinary.campaign"):
        event["text"] = str(work / "pendingx.campaign")
(work / "pending.json").write_text(json.dumps(script))
PY
"$binary" --realtime --window gm --scale 1 --script "$work/pending.json" --at "$(cat "$work/pending-at.txt")" \
  --snap "$out/pending.png" --tree "$out/pending.json"
"$binary" --realtime --window gm --scale 1 --script "$work/lifecycle.json" --at "$(cat "$work/lifecycle-at.txt")" \
  --snap "$out/reopened.png" --tree "$out/reopened.json"

# The feature-enabled fixture is explicitly limited to a NEW synthetic path.
# Use separate packages so repeated captures cannot open or overwrite one another.
capture() {
  local name="$1" window="$2" time="$3"
  time=$(python3 -c "print(float('$time')*1.6+1.0)")
  CAMPAIGN_DEVELOPMENT_FIXTURE_PATH="$work/$name.campaign" \
    "$binary" --realtime --window "$window" --scale 1 --script "$script" --at "$time" \
    --snap "$out/$name.png" --tree "$out/$name.json"
}
capture paused-gm gm 3.1
capture paused-player player 3.1
capture paused-live-gm gm 3.55
capture discarded-gm gm 4.3
capture resumed-player player 5.15
capture closed-gm gm 5.8
capture reset-gm gm 6.5
capture stopped-blank-gm gm 7.5

# Open the paused checkpoint as an ordinary application session and explicitly
# Play it; no fixture seeding or private GM documents enter the player window.
python3 - "$work" <<'PY'
import json
from pathlib import Path
import sys
work = Path(sys.argv[1])
package = str(work / "paused-gm.campaign")
end = len(package) * 0.01 + 1.0
events = [
    {"t": 0.3, "window": "gm", "type": "tap", "key": "open-path", "hold": 0.03},
    {"t": 0.5, "window": "gm", "type": "type", "text": package, "every": 0.01},
    {"t": end, "window": "gm", "type": "tap", "key": "open-campaign", "hold": 0.03},
    {"t": end + 0.8, "window": "gm", "type": "tap", "key": "play", "hold": 0.03},
]
(work / "restore.json").write_text(json.dumps({"events": events}))
(work / "restore-at.txt").write_text(str(end + 1.5))
PY
"$binary" --realtime --window player --scale 1 --script "$work/restore.json" --at "$(cat "$work/restore-at.txt")" \
  --snap "$out/restored-player.png" --tree "$out/restored-player.json"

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
pending, names = tree("pending")
assert "unsaved-confirmation" in json.dumps(pending), names
assert "A retained draft." in json.dumps(pending)
reopened, names = tree("reopened")
assert names["campaign-title"] == "Native lifecycle fixture", names
assert names["selected-npc"] == "Rook", names
assert "A retained draft." in json.dumps(reopened)
assert "UNSAVED CHANGES" not in json.dumps(reopened)

held = "A cheerful ferryman who knows every bend of the river."
next_ = "A ferryman carrying a green lantern."
gm, names = tree("paused-gm")
assert names["presenter-status"] == "Paused • Live held", names
assert names["preview-mode"] == "NEXT • staged", names
assert names["gm-preview-description"] == next_, names
assert "PRIVATE_FIXTURE_IVO" in json.dumps(gm)
assert "live-card" not in json.dumps(gm) and "next-card" not in json.dumps(gm)
assert sum(el.get("key") == "gm-preview-card" for el in gm["elements"]) == 1

gm_live, names = tree("paused-live-gm")
assert names["presenter-status"] == "Paused • Live held", names
assert names["preview-mode"] == "LIVE • checkpoint", names
assert names["gm-preview-description"] == held, names
assert sum(el.get("key") == "gm-preview-card" for el in gm_live["elements"]) == 1

for name, expected in (
    ("paused-player", held),
    ("resumed-player", next_),
    ("restored-player", held),
):
    doc, names = tree(name)
    assert names["public-name"] == "Ivo Reed", names
    assert names["public-description"] == expected, names
    assert "PRIVATE_FIXTURE" not in json.dumps(doc)
    assert "private-note" not in names
    assert doc["title"] == "Player preview"

discarded, names = tree("discarded-gm")
assert names["presenter-status"] == "Paused • Live held", names
assert names["preview-mode"] == "NEXT • staged", names
assert names["gm-preview-description"] == held, names
assert "Discarded Next" in names["status"], names

closed, names = tree("closed-gm")
assert names["presenter-status"] == "Stopped • saved checkpoint", names
assert "Player window closed. Presentation stopped" in names["status"], names
assert names["preview-mode"] == "LIVE • checkpoint", names
assert names["gm-preview-description"] == next_, names
reset, names = tree("reset-gm")
assert names["presenter-status"] == "Stopped • saved checkpoint", names
assert names["preview-mode"] == "LIVE • checkpoint", names
assert names["gm-preview-name"] == "Blank screen", names
assert "Presenter reset" in names["status"], names

stopped, names = tree("stopped-blank-gm")
assert names["presenter-status"] == "Stopped • saved checkpoint", names
assert names["gm-preview-name"] == "Blank screen", names
assert "Presentation stopped" in names["status"], names
print(f"Native lifecycle and Presenter verified: {out}")
PY
