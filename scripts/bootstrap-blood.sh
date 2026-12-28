#!/bin/sh
# Install the project-local compiler selected by scripts/blood.
set -eu
unset CDPATH
root=$(cd "$(dirname "$0")/.." && pwd)
version=0.0.25
host=$(uname -sm)
case "$host" in
    'Darwin arm64')
        platform=macos-arm64
        digest=d480f13c805a11a829297fd5dcc9cb0cef71fbcbbacae87725dd3edaabdbe566 ;;
    'Linux x86_64')
        platform=linux-x86_64
        digest=0c5e90877eda2a174500dbe02f37b35b0c5e771a7e60919b3eb42cb517fd7e84 ;;
    'Linux aarch64')
        platform=linux-arm64
        digest=68a0dd09f4386ee8a39c4120857e015fc94afa1830ca98341bb7a0fb294b2249 ;;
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
