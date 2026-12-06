#!/usr/bin/env bash
# Verify actual Rune rendering/input and the public-only projection.
set -euo pipefail
app_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export CAMPAIGN_HOST="${CAMPAIGN_HOST:-$app_dir/../../target/debug/campaign}"
binary="${CAMPAIGN_NATIVE_BIN:-$app_dir/target/debug/campaign-native}"
out="${1:-$(mktemp -d)}"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
script="$app_dir/scripts/select-edit-project.json"
"$binary" --window gm --scale 1 --settle \
  --snap "$out/gm.png" --tree "$out/gm.json"
"$binary" --window gm --scale 1 --script "$script" --at 2.0 \
  --snap "$out/gm-edited.png" --tree "$out/gm-edited.json"
"$binary" --window player --scale 1 --script "$script" --at 2.0 \
  --snap "$out/player-edited.png" --tree "$out/player-edited.json"
python3 - "$out" <<'PY'
import json
from pathlib import Path
import sys

out = Path(sys.argv[1])
initial = json.loads((out / "gm.json").read_text())
gm = json.loads((out / "gm-edited.json").read_text())
player = json.loads((out / "player-edited.json").read_text())


def accessible_names(node):
    names = {}
    if "key" in node and "name" in node:
        names[node["key"]] = node["name"]
    for child in node.get("children", []):
        names.update(accessible_names(child))
    return names


assert accessible_names(initial["accessibility"])["public-name"] == "Mira of the Lantern"
assert "PRIVATE_FIXTURE_MIRA" in json.dumps(initial)
for tree in (gm, player):
    names = accessible_names(tree["accessibility"])
    assert names["public-name"] == "Ivo Reed", names
    assert names["public-description"] == "A ferryman carrying a green lantern.", names
assert "PRIVATE_FIXTURE_IVO" in json.dumps(gm)
assert "PRIVATE_FIXTURE" not in json.dumps(player)
assert "private-note" not in accessible_names(player["accessibility"])
assert player["title"] == "Player preview"
for name in ("gm.png", "gm-edited.png", "player-edited.png"):
    assert (out / name).read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
print(f"Native headless fixture verified: {out}")
PY
