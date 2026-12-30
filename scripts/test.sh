#!/bin/sh
# Pass package paths for a focused check. --smoke and --integration use existing binaries.
# --trial SUITE [--case NAME] runs a single native process suite.
set -eu
unset CDPATH BLOOD_DB
cd "$(dirname "$0")/.."
export BLOOD_NO_VERDICT_CACHE=1 BLOOD_JOBS="${BLOOD_JOBS:-1}"
export BLOOD_SRC="$PWD/build/blood-src"
python3 -I scripts/puzzles.py --check
case ${BLOOD_BIN:-} in
    */*) case "$BLOOD_BIN" in /*) ;; *) export BLOOD_BIN="$PWD/$BLOOD_BIN" ;; esac ;;
esac

native_checks() {
    scripts/blood check "$@"
    scripts/blood lint "$@"
    # Keep the SDK's own ui.app tests outside the application suite.
    # Check all application code above, then select the project's test files.
    for target do
        shift
        if [ -d "$target" ]; then
            for source in "$target"/*_tests.blood; do
                if [ -f "$source" ]; then set -- "$@" "$source"; fi
            done
        else
            set -- "$@" "$target"
        fi
    done
    if [ "$#" -eq 0 ]; then
        echo "Type and lint checks only. No *_tests.blood files under the selected packages."
        return
    fi
    scripts/blood test --engine native --skip-tag extended "$@"
}

case ${1:-} in
    --smoke) shift; exec scripts/trial.sh smoke "$@" ;;
    --integration) shift; exec scripts/trial.sh integration "$@" ;;
    --trial)
        shift
        if [ "$#" -eq 0 ]; then
            echo "Use --trial SUITE [--case NAME]. See tests/native/README.md." >&2
            exit 2
        fi
        exec scripts/trial.sh "$@" ;;
esac

if [ "$#" -gt 0 ]; then
    native_checks "$@"
    exit
fi
host=$(uname -s)
for path in pkg/* cmd/*; do
    case "$path" in
        pkg/abi|pkg/bsqlite|pkg/color|pkg/gpu|pkg/image|pkg/motion|pkg/ui|pkg/verify|cmd/puzzleprobe|cmd/puzzlepreview) continue ;;
        pkg/gm*|pkg/desktop|pkg/routing|pkg/launcher|cmd/gm|cmd/player|cmd/launcher|cmd/puzzle)
            if [ "$host" != Darwin ]; then continue; fi ;;
    esac
    if [ -f "$path/package.blood" ]; then set -- "$@" "$path"; fi
done
[ "$#" -gt 0 ]
scripts/blood --version
native_checks "$@"
# The external driver has its own package graph and never links into an app.
(
    cd tests
    ../scripts/blood check native
    ../scripts/blood lint native
    ../scripts/blood test --engine native native/driver_tests.blood
)
