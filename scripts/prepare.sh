#!/bin/sh
# Vendor only the package trees Campaign GM uses from the pinned Blood release.
set -eu
unset CDPATH
root=$(cd "$(dirname "$0")/.." && pwd)
for dir in build build/blood-src build/blood-src/pkg pkg; do
    if [ -L "$root/$dir" ]; then
        echo "Refusing symlink at $dir" >&2
        exit 1
    fi
done
"$root/scripts/blood-sources.sh" "$@"
cd "$root"

work=$(mktemp -d build/prepare.XXXXXXXX)
trap 'rm -rf "$work"' EXIT
for name in abi bsqlite color gpu image motion ui verify; do
    src="build/blood-src/pkg/$name"
    dest="pkg/$name"
    test -f "$src/package.blood"
    for dir in "$src" "$dest"; do
        if [ -L "$dir" ] || { [ -d "$dir" ] && [ -n "$(find "$dir" -type l -print -quit)" ]; }; then
            echo "Refusing symlink in $dir" >&2
            exit 1
        fi
    done
    if [ -e "$dest" ]; then
        diff -qr "$src" "$dest"
    else
        cp -R "$src" "$work/$name"
    fi
done

# Leave every existing package in place if any comparison above failed.
for copy in "$work"/*; do
    if [ -d "$copy" ]; then
        mv "$copy" pkg/
    fi
done
