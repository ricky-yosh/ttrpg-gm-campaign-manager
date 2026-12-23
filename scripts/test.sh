#!/bin/sh
# Pass package paths for a focused check. Process suites use existing binaries.
set -eu
unset CDPATH BLOOD_DB PYTHONOPTIMIZE
cd "$(dirname "$0")/.."
export BLOOD_NO_VERDICT_CACHE=1 BLOOD_JOBS="${BLOOD_JOBS:-1}"
export BLOOD_SRC="$PWD/build/blood-src"
export PYTHONDONTWRITEBYTECODE=1
case ${BLOOD_BIN:-} in
    */*) case "$BLOOD_BIN" in /*) ;; *) export BLOOD_BIN="$PWD/$BLOOD_BIN" ;; esac ;;
esac

native_checks() {
    scripts/blood check "$@"
    scripts/blood lint "$@"
    # A package selection can include the SDK's own ui.app tests in v0.0.19.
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
    --smoke|--integration) exec python3 scripts/ci/integration.py "$@" ;;
esac

if [ "$#" -gt 0 ]; then
    native_checks "$@"
    exit
fi
host=$(uname -s)
for path in pkg/* cmd/*; do
    case "$path" in
        pkg/abi|pkg/bsqlite|pkg/image|pkg/ui|pkg/verify|cmd/puzzleprobe|cmd/puzzlepreview) continue ;;
        pkg/gm*|pkg/desktop|pkg/routing|pkg/launcher|cmd/gm|cmd/player|cmd/launcher|cmd/puzzle)
            if [ "$host" != Darwin ]; then continue; fi ;;
    esac
    if [ -f "$path/package.blood" ]; then set -- "$@" "$path"; fi
done
[ "$#" -gt 0 ]
scripts/blood --version
python3 scripts/check-coverage.py
python3 scripts/check-doc-links.py
native_checks "$@"
