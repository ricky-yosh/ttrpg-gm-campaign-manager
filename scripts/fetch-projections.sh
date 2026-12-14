#!/usr/bin/env bash
# Used by read-only CI and the trusted Pages plan. projection_view.py verifies
# the ZIP producer's binary digest before every invocation.
set -euo pipefail
bin="${RUNNER_TEMP:?}/projections"
curl --fail --silent --show-error --location --retry 2 --max-time 60 \
  --proto '=https' --max-filesize 60000000 \
  https://github.com/githubnext/projections/releases/download/v0.5.0/gh-projections-linux-amd64 \
  --output "$bin"
chmod 700 "$bin"
