#!/usr/bin/env bash
# Native workspace UI -> semantic host actions -> actual checkpoint reopen.
set -euo pipefail
app_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export CAMPAIGN_HOST="${CAMPAIGN_HOST:-$app_dir/../../target/debug/campaign}"
binary="${CAMPAIGN_NATIVE_BIN:-$app_dir/target/debug/campaign-native}"
out="${1:-$(mktemp -d)}"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
work="$(mktemp -d "$out/workspace-packages.XXXXXX")"
unset CAMPAIGN_DEVELOPMENT_FIXTURE_PATH
script="$work/workspace-journey.json"
player_script="$work/workspace-player.json"
reorder_script="$work/workspace-reorder.json"
python3 - "$app_dir/scripts" "$work" <<'PY_SCALE'
import json,sys
from pathlib import Path
src,dst=map(Path,sys.argv[1:])
for name in ("workspace-journey.json","workspace-reorder.json"):
    data=json.loads((src/name).read_text())
    shift=0.0
    first_layout_switch=True
    for e in data["events"]:
        e["t"]=e["t"]*1.8+1.0+shift
        key=e.get("key")
        if name=="workspace-journey.json" and key=="save-layout-as":
            # Allow Save as to finish and checkpoint before its result is inspected.
            shift+=3.0
        elif name=="workspace-journey.json" and key=="layout-1" and first_layout_switch:
            # Leave several frames for the pending-switch prompt before Cancel.
            shift+=2.5
            first_layout_switch=False
    (dst/name).write_text(json.dumps(data))
    if name=="workspace-journey.json":
        data["events"].insert(0,{"t":.1,"window":"gm","type":"resize","dh":1040,"dur":.2})
        (dst/"workspace-player.json").write_text(json.dumps(data))
PY_SCALE

capture() {
    local name="$1" window="$2" time="$3"
    time=$(python3 -c "print(float('$time')*1.8+1.0)")
    local replay="$script" args=() tree_args=()
    if [[ "$window" == gm ]]; then args=(--size 1200x1800); else replay="$player_script"; fi
    if [[ "$name" == layout-confirmation ]]; then
        # One replay records the named-layout state before switching and the
        # pending confirmation after switching, before the scripted Cancel.
        tree_args=(--tree-at "17.10,19.00")
    fi
    CAMPAIGN_DEVELOPMENT_FIXTURE_PATH="$work/$name.campaign" \
        "$binary" --realtime --window "$window" "${args[@]}" --scale 1 --script "$replay" --at "$time" \
        --snap "$out/$name.png" --tree "$out/$name.json" "${tree_args[@]}"
}
capture horizontal gm 2.5
capture back gm 3.0
capture forward gm 3.30
capture draft-guard gm 4.35
capture closed gm 5.20
capture reopened-tab gm 5.55
capture layout-confirmation gm 10.25
capture final gm 12.70
capture final-preview gm 13.50
capture player player 12.70
CAMPAIGN_DEVELOPMENT_FIXTURE_PATH="$work/reorder.campaign" \
    "$binary" --realtime --window gm --scale 1 --script "$reorder_script" --at 3.79 \
    --snap "$out/reorder.png" --tree "$out/reorder.json"

# Query the actual persisted package with an independent CLI process. These
# results are not derived from the native UI's layout tree or screenshot.
readback() {
    local name="$1"
    python3 - "$work/$name.campaign" <<'PY' | "$CAMPAIGN_HOST" run > "$out/$name-readback.jsonl"
import json, sys
print(json.dumps({"method":"campaign.open","params":{"path":sys.argv[1],"expectedRevision":0}}))
print(json.dumps({"method":"workspace.status","params":{}}))
print(json.dumps({"method":"presentation.live","params":{}}))
PY
}
readback horizontal
readback final
readback reorder

# Reopen the same saved final package in a fresh ordinary GUI process.
python3 - "$work/final.campaign" "$work" <<'PY'
import json, sys
from pathlib import Path
package, work = sys.argv[1], Path(sys.argv[2])
end = len(package) * .01 + .55
events = [
    {"t":.1,"window":"gm","type":"tap","key":"open-path","hold":.03},
    {"t":.25,"window":"gm","type":"type","text":package,"every":.01},
    {"t":end,"window":"gm","type":"tap","key":"open-campaign","hold":.03},
]
(work / "restore.json").write_text(json.dumps({"events":events}))
(work / "restore-at.txt").write_text(str(end+.6))
PY
"$binary" --realtime --window gm --size 1200x1800 --scale 1 --script "$work/restore.json" --at "$(cat "$work/restore-at.txt")" \
    --snap "$out/restore.png" --tree "$out/restore.json"

python3 - "$out" <<'PY'
import json, sys
from pathlib import Path
out = Path(sys.argv[1])

def names(node):
    result = {}
    if "key" in node and "name" in node:
        result[node["key"]] = node["name"]
    for child in node.get("children", []):
        result.update(names(child))
    return result

def capture(name):
    doc=json.loads((out/f"{name}.json").read_text())
    assert (out/f"{name}.png").read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
    return doc, names(doc["accessibility"])

def panes(doc):
    return {e.get("key") for e in doc["elements"] if (e.get("key") or "").startswith("workspace-pane-") and not e.get("inert")}

def readback(name):
    rows=[json.loads(line) for line in (out/f"{name}-readback.jsonl").read_text().splitlines()]
    assert all("result" in row for row in rows), rows
    assert rows[2]["result"] is None  # opening a package never resumes presentation
    return rows[1]["result"]

horizontal,n=capture("horizontal")
assert n["selected-npc"]=="Ivo Reed",n
assert panes(horizontal)=={"workspace-pane-2","workspace-pane-5"}
assert n["pane-5-focus-state"]=="Focused pane",n
saved=readback("horizontal")
assert saved["persisted"]
split=saved["state"]["working"]["tree"]
assert split["axis"]=="horizontal" and .56 < split["ratio"] < .67, split

_,n=capture("back")
assert n["selected-npc"]=="Ivo Reed",n
_,n=capture("forward")
assert n["selected-npc"]=="Mira of the Lantern",n
draft,n=capture("draft-guard")
assert n["selected-npc"]=="Mira of the Lantern",n
assert "Draft must remain" in json.dumps(draft)
assert "draft" in n["status"].lower(),n
assert "draft-nav-discard" in json.dumps(draft)
closed,n=capture("closed")
assert panes(closed)=={"workspace-pane-2"},panes(closed)
assert n["selected-npc"]=="Mira of the Lantern",n
reopened,n=capture("reopened-tab")
assert panes(reopened)=={"workspace-pane-2"}
assert n["selected-npc"]=="Ivo Reed",n
assert any(e.get("key")=="t-tab-4" for e in reopened["elements"])
prompt,n=capture("layout-confirmation")
assert "workspace-confirmation" in json.dumps(prompt)
assert "Keep editing" in json.dumps(prompt)

def checkpoint(name):
    doc=json.loads((out/name).read_text())
    return doc,names(doc["accessibility"])
pre_switch,pre_names=checkpoint("layout-confirmation.0.json")
assert pre_names.get("layout-9")=="Session Run",pre_names
assert pre_names.get("layout-switcher-open","").startswith("Session Run"),pre_names
pending,pending_names=checkpoint("layout-confirmation.1.json")
assert "workspace-confirmation" in json.dumps(pending),pending_names
assert pending_names.get("layout-pending-cancel")=="Keep editing",pending_names

final,n=capture("final")
assert n["selected-npc"]=="Mira of the Lantern",n
assert n["presenter-status"]=="Live",n
assert "gm-preview-name" not in n,n
_,preview_names=capture("final-preview")
assert preview_names["gm-preview-name"]=="Ivo Reed",preview_names
assert panes(final)=={"workspace-pane-2","workspace-pane-7"},panes(final)
assert n["pane-2-focus-state"]=="Focused pane",n
assert n["layout-9"]=="Session Run",n
assert n["workspace-sidebar"]=="Show sidebar",n
saved=readback("final")
assert saved["persisted"] and saved["layoutDirty"]
assert saved["state"]["activeLayout"]==9
assert saved["state"]["working"]["tree"]["axis"]=="vertical"
assert saved["state"]["working"]["focusedPane"]==2
assert saved["state"]["working"]["sidebar"]["open"] is False
assert {entry["name"] for entry in saved["state"]["layouts"]}=={"Default","Session Run"}

reorder,n=capture("reorder")
saved=readback("reorder")
assert [tab["id"] for tab in saved["state"]["working"]["tree"]["tabs"]]==[4,5,3]
assert saved["state"]["working"]["tree"]["activeTab"]==3

player,n=capture("player")
assert n["public-name"]=="Ivo Reed",n
assert n["public-description"]=="A cheerful ferryman who knows every bend of the river.",n
assert "PRIVATE_FIXTURE" not in json.dumps(player)

restore,n=capture("restore")
assert n["selected-npc"]=="Mira of the Lantern",n
assert n["presenter-status"]=="Stopped • saved checkpoint",n
assert n["workspace-sidebar"]=="Show sidebar",n
assert panes(restore)==panes(final)
assert n["layout-9"]=="Session Run",n
print(f"Native workspace and persisted reopen verified: {out}")
PY
