#!/bin/sh
# Install the project-local compiler selected by scripts/blood.
set -eu
unset CDPATH
root=$(cd "$(dirname "$0")/.." && pwd)
version=0.0.28
host=$(uname -sm)
case "$host" in
    'Darwin arm64')
        platform=macos-arm64
        digest=67037f4b13d6e8eacfd9f320dac2a02f9f6fe393263bed06d02ba281db2d9ee1 ;;
    'Linux x86_64')
        platform=linux-x86_64
        digest=6722f48ec0407017595c0539682077132385607710f1657e3766884a6483365b ;;
    'Linux aarch64')
        platform=linux-arm64
        digest=657610f36a2c0b04148a651f2f1308f58ef304e11f2991a4b7e0ad2207db1bce ;;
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
