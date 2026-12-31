#!/bin/sh
set -eu
unset CDPATH BLOOD_DB
cd "$(dirname "$0")/.."
export BLOOD_JOBS="${BLOOD_JOBS:-1}"
case ${1:-} in
    ''|--*) export BLOOD_NO_VERDICT_CACHE=1; puzzles=true ;;
    *) puzzles=false ;;
esac
for target do
    case "/${target%/}/" in
        */game*/*|*/puzzle*/*|*/gmpuzzle/*|*/engine/*|*/runtime/*|*/desktop/*|\
        */owner/*|*/labowner/*|*/gm/*|*/pkg/|*/cmd/|/./)
            puzzles=true ;;
    esac
done
if [ "$puzzles" = true ]; then scripts/puzzles --check; fi
case ${BLOOD_BIN:-} in
    */*) case "$BLOOD_BIN" in /*) ;; *) export BLOOD_BIN="$PWD/$BLOOD_BIN" ;; esac ;;
esac

routing_checks() (
    [ "$(uname -s)" = Darwin ] || exit 0
    work=$(mktemp -d "${TMPDIR:-/tmp}/cgm-routing.XXXXXXXX")
    trap 'rm -f "$work/window-check"; rmdir "$work"' EXIT
    clang -fobjc-arc -framework AppKit -framework CoreGraphics pkg/routing/route.m tests/gm/route_window.m -o "$work/window-check"
    "$work/window-check"
)

native_checks() {
    scripts/blood check "$@"
    scripts/blood lint "$@"
    for target do
        case "/${target%/}/" in
            */pkg/routing/*|*/pkg/|/./) routing_checks; break ;;
        esac
    done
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
    if [ "${BLOOD_NO_VERDICT_CACHE:-}" = 1 ]; then set -- --engine native "$@"; fi
    scripts/blood test --skip-tag extended "$@"
}

case ${1:-} in
    --smoke) shift; exec scripts/trial.sh smoke "$@" ;;
    --integration) shift; exec scripts/trial.sh integration "$@" ;;
    --trial)
        shift
        if [ "$#" -eq 0 ]; then
            echo "Use --trial SUITE [--case NAME]. See docs/builds.md#process-trials." >&2
            exit 2
        fi
        exec scripts/trial.sh "$@" ;;
esac

if [ "$#" -gt 0 ]; then
    native_checks "$@"
    exit
fi
scripts/blood --version
(
    cd scripts/testplan
    ../blood check planner
    ../blood lint planner
    ../blood test --engine native planner
)
targets=$(cd scripts/testplan && ../blood run planner -- "$(uname -s)")
while IFS= read -r path; do
    [ -f "$path/package.blood" ] || exit 1
    set -- "$@" "$path"
done <<EOF
$targets
EOF
native_checks "$@"
(
    cd tests
    ../scripts/blood check native
    ../scripts/blood lint native
    ../scripts/blood test --engine native native/driver_tests.blood
)
