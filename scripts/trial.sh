#!/bin/sh
# Build only the external driver, in its own Blood workspace. Product builds
# never see the driver's package manifest, FFI, or test-only entry points.
set -eu
unset CDPATH BLOOD_DB
umask 077
cd "$(dirname "$0")/.."
export TRIAL_BASE="$(pwd -P)"
export BLOOD_NO_VERDICT_CACHE=1 BLOOD_JOBS="${BLOOD_JOBS:-1}"
case ${BLOOD_BIN:-} in
    */*) case "$BLOOD_BIN" in /*) ;; *) export BLOOD_BIN="$TRIAL_BASE/$BLOOD_BIN" ;; esac ;;
esac
export TRIAL_BIN="$TRIAL_BASE/build/trials"
mkdir -p "$TRIAL_BIN" build/evidence/native
export TRIAL_COMPILER="${BLOOD_BIN:-$HOME/.blood/toolchains/v0.0.19/blood}"
export TRIAL_PRESENTER_BLOB="$(git hash-object docs/architecture/presenter-checks.md)"
export TRIAL_PUZZLE_BLOB="$(git hash-object docs/architecture/puzzles.md)"
export TRIAL_BLOOD="$(scripts/blood --version)"
export TRIAL_PLATFORM="$(uname -smr)"
export TRIAL_REVISION="$(git rev-parse HEAD 2>/dev/null || echo archive)"
(
    cd tests
    ../scripts/blood build --dev trial.main -o "$TRIAL_BIN/trial"
)
case ${1:-} in
    storage|diagnostics|ipc|service|collection|vault) scripts/trial-probe.sh "$1" ;;
esac
scratch="$TRIAL_BASE/build"
if [ "$(uname -s)" = Darwin ]; then scratch=/private/tmp; fi
TRIAL_DIR=$(mktemp -d "$scratch/cgm-test-XXXXXXXX")
export TRIAL_DIR
export TRIAL_SUITE="${1:-}"
trap 'rm -rf "$TRIAL_DIR"' EXIT
TRIAL_LOG=$(mktemp -d "$TRIAL_BASE/build/evidence/native/run-XXXXXXXX")
export TRIAL_LOG
echo "Native evidence $TRIAL_LOG"
"$TRIAL_BIN/trial" "$@"
