#!/bin/sh
# Install the project-local compiler selected by scripts/blood.
set -eu
unset CDPATH
root=$(cd "$(dirname "$0")/.." && pwd)
version=0.0.26
host=$(uname -sm)
case "$host" in
    'Darwin arm64')
        platform=macos-arm64
        digest=d057a989731a975d68da322a5cee546b72dff5a0553ae9a7df0bf3cdbe2bf028 ;;
    'Linux x86_64')
        platform=linux-x86_64
        digest=48d8559540831112ae35d5699db990eec5176566eee8e3ac29505fd34e62c1e6 ;;
    'Linux aarch64')
        platform=linux-arm64
        digest=5dfb7513c951b806aa32caf6c2bfedefd07e509571634624f5f27062ad219870 ;;
    *) echo "No verified Blood archive for $host" >&2; exit 1 ;;
esac

mkdir -p "$root/build"
work=$(mktemp -d "$root/build/blood.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
[ "$#" -le 1 ] || { echo "Usage: $0 [blood-release.tar.gz]" >&2; exit 1; }
sh "$root/scripts/verified-archive.sh" "$work/blood.tar.gz" "$digest" \
    "https://github.com/anomalyco/blood/releases/download/v$version/blood-$version-$platform.tar.gz" "$@"
cd "$work"
mkdir release
tar -xzf blood.tar.gz -C release
test -s release/std-store/sysroot.k2
BLOOD_BIN="$work/release/blood" "$root/scripts/blood" --version

out="$root/build/blood"
if [ -e "$out" ] || [ -L "$out" ]; then
    diff -qr release "$out"
else
    mv release "$out"
fi
