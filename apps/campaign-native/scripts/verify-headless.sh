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
unset CAMPAIGN_DEVELOPMENT_FIXTURE_PATH
# Actual ordinary user journeys with exact acknowledged Save and independent readback.
"$app_dir/scripts/verify-ordinary-lifecycle-x11.py" "$binary" "$out"

# Exercise the same development fixture journey with real settled X11 input.
# The helper preserves exact original milestone assertions on actual semantic trees.
"$app_dir/scripts/verify-fixture-lifecycle-x11.py" "$binary" "$out"
