#!/usr/bin/env bash
# Isolated native picker proof; does not edit the actual app manifest or lock.
set -euo pipefail
app_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
repo="$(cd "$app_dir/../.." && pwd)"
harness="${1:-$(mktemp -d)}"
if [[ -e "$harness" ]] && [[ ! -d "$harness" || -n "$(find "$harness" -mindepth 1 -maxdepth 1 -print -quit)" ]]; then
  printf 'Choose an empty harness directory: %s\n' "$harness" >&2
  exit 1
fi
mkdir -p "$harness/src"
harness="$(cd "$harness" && pwd)"
python3 - "$app_dir" "$repo" "$harness" <<'PY'
import sys
from pathlib import Path
app,repo,harness=map(Path,sys.argv[1:])
text=(app/"Cargo.toml").read_text().replace('name = "campaign-native"','name = "campaign-file-picker-harness"',1)
text=text.replace('path = "../../crates/campaign-media"',f'path = "{repo}/crates/campaign-media"')
lines=text.splitlines()
for i,line in enumerate(lines):
    if line.startswith("rune = ") and "native-file-dialog" not in line:
        lines[i]=line.rsplit("}",1)[0].rstrip()+', features = ["native-file-dialog"] }'
(harness/"Cargo.toml").write_text("\n".join(lines)+"\n")
(harness/"Cargo.lock").write_bytes((app/"Cargo.lock").read_bytes())
(harness/"src/lib.rs").write_text(f'#[path="{app}/src/file_picker.rs"]\npub mod file_picker;\n')
(harness/"src/main.rs").write_bytes((app/"scripts/file-picker-harness.rs").read_bytes())
PY
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$app_dir/target}"
cargo build --manifest-path "$harness/Cargo.toml"
cargo test --manifest-path "$harness/Cargo.toml" --locked
cargo clippy --manifest-path "$harness/Cargo.toml" --locked --all-targets -- -D warnings
printf 'Harness built: %s/debug/campaign-file-picker-harness\n' "$CARGO_TARGET_DIR"
printf 'Run: CAMPAIGN_FILE_PICKER_BIN=%q python3 %q\n' "$CARGO_TARGET_DIR/debug/campaign-file-picker-harness" "$app_dir/scripts/verify-file-picker.py"
