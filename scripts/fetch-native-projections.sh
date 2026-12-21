#!/usr/bin/env bash
# Separate from the ZIP and Pages pin. The native HTML profile needs the JS engine.
set -euo pipefail
bin="${RUNNER_TEMP:?}/projections-native"
curl --fail --silent --show-error --location --retry 2 --max-time 90 \
  --proto '=https' --max-filesize 65000000 \
  https://github.com/githubnext/projections/releases/download/v0.10.0/gh-projections-linux-amd64 \
  --output "$bin"
echo "58562e00e2127f7aae81c19183ca7df70cdc10d8fc790d417f1bcb47e324fb33  $bin" | sha256sum --check
chmod 700 "$bin"
