#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
exec scripts/test.sh --trial debug "$@"
