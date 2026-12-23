#!/bin/sh
# Export BLOOD_BIN="$PWD/build/blood/blood" for subsequent scripts/blood calls.
set -eu
unset CDPATH
root=$(cd "$(dirname "$0")/.." && pwd)
version=0.0.19
host=$(uname -sm)
case "$host" in
    'Darwin arm64')
        platform=macos-arm64
        digest=7cbb55dae59d7224e2d1fb1c6a204a4d360105c258f7a8a0e463637ced922128 ;;
    'Linux x86_64')
        platform=linux-x86_64
        digest=1ed9c1a22f26a5de04901a0cd2ac4e5dc86fc74dc1151231d30cc01f88a1b9c8 ;;
    'Linux aarch64')
        platform=linux-arm64
        digest=248d179c4d42c238a05ab8508b5de2c9ee32782290532274e8056393e46d1e90 ;;
    *) echo "No verified Blood archive for $host" >&2; exit 1 ;;
esac

mkdir -p "$root/build"
work=$(mktemp -d "$root/build/blood.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
case $# in
    0) curl -q -fsSL --proto '=https' --retry 3 --max-time 300 \
        "https://github.com/anomalyco/blood/releases/download/v$version/blood-$version-$platform.tar.gz" \
        -o "$work/blood.tar.gz" ;;
    1) cp "$1" "$work/blood.tar.gz" ;;
    *) echo "Usage: $0 [blood-release.tar.gz]" >&2; exit 1 ;;
esac
cd "$work"
printf '%s  blood.tar.gz\n' "$digest" > SHA256SUMS
if command -v sha256sum >/dev/null; then
    sha256sum -c SHA256SUMS
else
    shasum -a 256 -c SHA256SUMS
fi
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
