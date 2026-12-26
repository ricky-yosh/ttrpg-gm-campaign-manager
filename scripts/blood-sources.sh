#!/bin/sh
# Use the package sources from the same release as scripts/bootstrap-blood.sh.
set -eu
unset CDPATH
root=$(cd "$(dirname "$0")/.." && pwd)
revision=f3fc22cb0beab5bef698feaf274a7d472deb61af
digest=c60354962c04f70e8a442c07977edf244d5383e2d626469df023f9e4fc55b4f9

mkdir -p "$root/build"
work=$(mktemp -d "$root/build/blood-src.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
[ "$#" -le 1 ] || { echo "Usage: $0 [blood-source.tar.gz]" >&2; exit 1; }
sh "$root/scripts/verified-archive.sh" "$work/source.tar.gz" "$digest" \
    "https://codeload.github.com/anomalyco/blood/tar.gz/$revision" "$@"
cd "$work"
tar -xzf source.tar.gz
for package in abi bsqlite image ui verify; do
    test -s "blood-$revision/pkg/$package/package.blood"
done

out="$root/build/blood-src"
if [ -e "$out" ] || [ -L "$out" ]; then
    diff -qr "blood-$revision" "$out"
else
    mv "blood-$revision" "$out"
fi
