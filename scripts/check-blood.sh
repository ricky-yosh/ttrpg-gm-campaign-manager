#!/bin/sh
set -eu

unset CDPATH BLOOD_DB
export BLOOD_NO_VERDICT_CACHE=1
blood=$(cd "$(dirname "$0")" && pwd)/blood
case ${BLOOD_BIN:-} in
    /*) ;;
    */*) export BLOOD_BIN="$PWD/$BLOOD_BIN" ;;
esac

expect_output() {
    expected=$1
    shift
    actual=$("$@")
    printf '%s\n' "$actual"
    if [ "$actual" != "$expected" ]; then
        printf 'Expected %s from %s\n' "$expected" "$*" >&2
        exit 1
    fi
}

work=$(mktemp -d /tmp/cgm-blood.XXXXXXXX)
trap 'rm -rf "$work"' EXIT
cd "$work"
uname -sm
"$blood" --version
"$blood" new hello
cd hello
for mode in --dev --release; do
    echo "Checking $mode"
    expect_output 'ok listed=0 picked=1 executed=1 passed=1 failed=0 skipped=0 refused=0' \
        "$blood" --format=compact test "$mode"
    expect_output 'hello from hello' "$blood" run "$mode"
done
"$blood" check
"$blood" lint
"$blood" build -o hello-native
expect_output 'hello from hello' ./hello-native
