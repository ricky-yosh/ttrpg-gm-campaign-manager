#!/bin/sh
# Use the package sources from the same release as scripts/bootstrap-blood.sh.
set -eu
unset CDPATH
root=$(cd "$(dirname "$0")/.." && pwd)
revision=2d107f137191b2c89b36998034017627a48fbf34
digest=aac3f00958fc688548b9e7a66cdfa21f4eee339b04891795dd5c960d8e649b3d

mkdir -p "$root/build"
work=$(mktemp -d "$root/build/blood-src.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
case $# in
    0) curl -q -fsSL --proto '=https' --retry 3 --max-time 300 \
        "https://codeload.github.com/anomalyco/blood/tar.gz/$revision" \
        -o "$work/source.tar.gz" ;;
    1) cp "$1" "$work/source.tar.gz" ;;
    *) echo "Usage: $0 [blood-source.tar.gz]" >&2; exit 1 ;;
esac
cd "$work"
printf '%s  source.tar.gz\n' "$digest" > SHA256SUMS
if command -v sha256sum >/dev/null; then
    sha256sum -c SHA256SUMS
else
    shasum -a 256 -c SHA256SUMS
fi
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
