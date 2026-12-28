#!/bin/sh
# Build only the external driver, in its own Blood workspace. Product builds
# never see the driver's package manifest, FFI, or test-only entry points.
set -eu
unset CDPATH BLOOD_DB
umask 077
cd "$(dirname "$0")/.."
TRIAL_BASE=$(pwd -P)
export TRIAL_BASE
export BLOOD_NO_VERDICT_CACHE=1 BLOOD_JOBS="${BLOOD_JOBS:-1}"
case ${BLOOD_BIN:-} in
    */*) case "$BLOOD_BIN" in /*) ;; *) export BLOOD_BIN="$TRIAL_BASE/$BLOOD_BIN" ;; esac ;;
esac
case ${1:-} in
    integration)
        [ "$#" -eq 1 ] || exit 2
        unset PYTHONOPTIMIZE
        export PYTHONDONTWRITEBYTECODE=1
        for path in build/dev/campaign-lab-owner build/dev/campaign-debug \
            build/release/campaign build/release/campaign-owner build/release/manifest.json; do
            if [ ! -f "$path" ]; then
                echo "Missing $path. Run scripts/build.sh dev and scripts/build.sh release first." >&2
                exit 1
            fi
        done ;;
    gm-offscreen)
        if [ "$(uname -s)" != Linux ]; then
            echo "Use gm or gm-visible on macOS." >&2
            exit 2
        fi ;;
    gm|gm-visible|player|gate-r|gate-h|puzzle|incident)
        if [ "$(uname -s)" != Darwin ]; then
            echo "This trial requires macOS." >&2
            exit 2
        fi ;;
esac
# Keep optional binary profiles separate from the disposable test roots.
# Only the comparing suites accept overrides. Smoke and distribution checks
# always inspect this checkout's own builds.
unset TRIAL_DEV TRIAL_RELEASE
case ${1:-} in
    history|media|service|audit|proposals|reveal|generated|render|gm|gm-visible|gm-offscreen|puzzle|campaign|recovery|incident|cli|runtime)
        suite=$1
        shift
        while [ "${1:-}" = --dev ] || [ "${1:-}" = --release ]; do
            [ -n "${2:-}" ] || exit 2
            folder=$(cd -P -- "$2" && pwd -P)
            if [ "$1" = --dev ]; then
                [ -z "${TRIAL_DEV:-}" ] || exit 2
                case $suite in campaign|recovery|incident|cli|runtime) exit 2 ;; esac
                export TRIAL_DEV="$folder"
            else
                [ -z "${TRIAL_RELEASE:-}" ] || exit 2
                export TRIAL_RELEASE="$folder"
            fi
            shift 2
        done
        set -- "$suite" "$@"
        ;;
esac
export TRIAL_BIN="$TRIAL_BASE/build/trials"
mkdir -p "$TRIAL_BIN" build/evidence/native
TRIAL_COMPILER=$(scripts/blood --compiler-path)
TRIAL_PRESENTER_BLOB=$(git hash-object docs/architecture/presenter-checks.md)
TRIAL_PUZZLE_BLOB=$(git hash-object docs/architecture/puzzles.md)
TRIAL_BLOOD=$(scripts/blood --version)
TRIAL_PLATFORM=$(uname -smr)
TRIAL_REVISION=archive
if [ -e .git ]; then
    TRIAL_REVISION=$(git rev-parse --verify HEAD)
    changes=$(git status --porcelain --untracked-files=normal)
    if [ -n "$changes" ]; then TRIAL_REVISION="$TRIAL_REVISION-dirty"; fi
fi
export TRIAL_COMPILER TRIAL_PRESENTER_BLOB TRIAL_PUZZLE_BLOB
export TRIAL_BLOOD TRIAL_PLATFORM TRIAL_REVISION
if [ "${1:-}" != generated ]; then
    (
        cd tests
        ../scripts/blood build --dev trial.main -o "$TRIAL_BIN/trial"
    )
fi

# Build the driver once per invocation. Each suite gets a fresh private
# root, supervisor, case list and evidence directory.
mode=${1:-}
run_trial() (
    driver="$TRIAL_BIN/trial"
    case ${1:-} in
        service)
            case " $* " in
                " service "|*" --case raster-cut "*) scripts/trial-probe.sh raster-owner ;;
            esac ;;
        gm-offscreen|gm-visible)
            case " $* " in
                " gm-offscreen "|" gm-visible "|*" --case artwork-loss "*) scripts/trial-probe.sh collection ;;
            esac ;;
    esac
    case ${1:-} in
        gm-offscreen)
            case " $* " in
                " gm-offscreen "|*" --case watch-overflow "*) scripts/trial-probe.sh pressure-owner ;;
            esac
            scripts/trial-probe.sh "$1" ;;
        storage|diagnostics|ipc|service|collection|vault|gm|gm-visible|player|gate-r) scripts/trial-probe.sh "$1" ;;
        generated)
            driver="$TRIAL_BIN/generated-trial"
            if [ "${2:-}" = --replay ]; then
                test -x "$driver"
                python3 -I tests/verification/probe.py --verify "$TRIAL_BIN"
            else
                scripts/trial-probe.sh generated-driver
                scripts/trial-probe.sh generated
            fi ;;
        gate-h)
            test -x /usr/bin/sandbox-exec
            python3 -B scripts/puzzles.py --check
            scripts/blood build puzzleprobe.main -o build/puzzleprobe
            scripts/blood build puzzlepreview.main -o build/puzzlepreview ;;
    esac
    scratch="$TRIAL_BASE/build"
    # The private observation sockets must fit sockaddr_un even under a long
    # Actions checkout. Keep storage trials on the checkout's filesystem.
    case "${1:-}" in runtime|reveal|generated|proposals|gm-offscreen) scratch=/tmp ;; esac
    if [ "$(uname -s)" = Darwin ]; then scratch=/private/tmp; fi
    TRIAL_DIR=$(mktemp -d "$scratch/cgm-test-XXXXXXXX")
    export TRIAL_DIR
    export TRIAL_SUITE="${1:-}"
    trap 'rm -rf "$TRIAL_DIR"' EXIT
    TRIAL_LOG=$(mktemp -d "$TRIAL_BASE/build/evidence/native/run-XXXXXXXX")
    export TRIAL_LOG
    echo "Native evidence $TRIAL_LOG"
    # A signal delivered to the wrapper alone must not remove a live package.
    # POSIX defers these traps until the foreground supervisor returns.
    cancelled=0
    trap 'cancelled=1' HUP INT TERM
    result=0
    "$driver" "$@" || result=$?
    if [ "$result" = 125 ]; then
        trap - EXIT
        echo "Could not confirm trial shutdown. Kept isolated fixture $TRIAL_DIR" >&2
    elif [ "$result" = 0 ] && [ "$mode" = integration ]; then
        python3 -B scripts/ci/integration.py --verify || result=$?
    fi
    if [ "$cancelled" = 1 ] && [ "$result" = 0 ]; then result=143; fi
    exit "$result"
)

if [ "$mode" = integration ]; then
    # The native supervisor bounds each suite and reaps detached owners.
    for suite in driver cli recovery runtime debug reveal campaign proposals audit history media \
        service diagnostics collection ipc vault storage render; do
        run_trial "$suite"
    done
    # The larger run adds card delivery and 2048² fog correctness.
    run_trial render --large
    run_trial generated
    scripts/blood test --engine native --tag extended pkg/storage/write_tests.blood
    # The ordinary app selection skips the cold reopen of eight 4096² fog masks.
    scripts/blood test --engine native --tag extended pkg/engine/stream_tests.blood --timeout 120
    scripts/blood test --engine native --tag extended pkg/engine/terrain_fill_tests.blood --timeout 120
    if [ "$(uname -s)" = Darwin ]; then
        run_trial incident
        run_trial puzzle
        run_trial gate-h
        device=$(python3 -B scripts/ci/integration.py --metal)
        if [ "$device" = metal ]; then
            run_trial gm
            run_trial player
            run_trial gate-r
        fi
        python3 -B scripts/ci/integration.py --references "$device"
    fi
elif [ "$mode" = smoke ]; then
    [ "$#" -eq 1 ] || exit 2
    run_trial cli
    run_trial recovery --case J1-S.6-missing-receipt
    run_trial runtime
    run_trial debug --case release-artifacts --case emitting-build --case ordinary-denial --case one-write
    run_trial reveal --case J3.1 --case J3.2-visibility --case J3.3-edit \
        --case J3.4-identical-resume --case J3.5-paused --case J3.6-snapshot
else
    run_trial "$@"
fi
