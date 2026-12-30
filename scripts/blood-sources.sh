#!/bin/sh
# Use the package sources from the same release as scripts/bootstrap-blood.sh.
set -eu
unset CDPATH
root=$(cd "$(dirname "$0")/.." && pwd)
revision=5e39bf1df33b6f948a10ad29dc8060682bf0233d
digest=36fb208d58bd6f8c749ca3d540fd16a3fa39a9d50f78456350c7fe72bf13f6ac

mkdir -p "$root/build"
work=$(mktemp -d "$root/build/blood-src.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
[ "$#" -le 1 ] || { echo "Usage: $0 [blood-source.tar.gz]" >&2; exit 1; }
sh "$root/scripts/verified-archive.sh" "$work/source.tar.gz" "$digest" \
    "https://codeload.github.com/anomalyco/blood/tar.gz/$revision" "$@"
cd "$work"
tar -xzf source.tar.gz
for package in abi bsqlite color gpu image motion ui verify; do
    test -s "blood-$revision/pkg/$package/package.blood"
done

out="$root/build/blood-src"
if [ -e "$out" ] || [ -L "$out" ]; then
    diff -qr "blood-$revision" "$out"
else
    mv "blood-$revision" "$out"
fi
