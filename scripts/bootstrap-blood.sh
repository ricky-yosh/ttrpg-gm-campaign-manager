#!/bin/sh
# Install the project-local compiler selected by scripts/blood.
set -eu
unset CDPATH
root=$(cd "$(dirname "$0")/.." && pwd)
version=0.0.27
host=$(uname -sm)
case "$host" in
    'Darwin arm64')
        platform=macos-arm64
        digest=cc95dee3f8a31e936fe7514a99278d6b0498cbb72079a117b37cb08515e1ce2a ;;
    'Linux x86_64')
        platform=linux-x86_64
        digest=cf8ed8424b7a6bf28425c3464ba9f4d4c005bd0a3c424a14df612ece0e28878a ;;
    'Linux aarch64')
        platform=linux-arm64
        digest=ad4bcbe4fe12e65ca046b0d20f3ee0da6071c7149c9a466cf1626da9133971a8 ;;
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
