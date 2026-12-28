#!/bin/sh
# Use the package sources from the same release as scripts/bootstrap-blood.sh.
set -eu
unset CDPATH
root=$(cd "$(dirname "$0")/.." && pwd)
revision=427981f4d5a53da52eaa1f70b75170bd23c2de46
digest=dfb8e56d2ba0c6db691c971b5eaff9f90c2eaffb21c30b80cf037b14817ba0a6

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
