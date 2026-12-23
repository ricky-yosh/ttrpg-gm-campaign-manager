#!/bin/sh
# Every download must match its independently reviewed pin, including
# local archive arguments and every cache hit. Never cache an extracted tree.
set -eu
dest=$1
digest=$2
url=$3
shift 3
cache=${CI_DOWNLOAD_CACHE:-}
if [ "$#" = 1 ]; then
    cp "$1" "$dest"
elif [ -n "$cache" ] && [ -f "$cache/$digest" ]; then
    cp "$cache/$digest" "$dest"
else
    curl -q -fsSL --proto '=https' --retry 3 --max-time 300 "$url" -o "$dest"
fi
(
    cd "$(dirname "$dest")"
    printf '%s  %s\n' "$digest" "$(basename "$dest")" > SHA256SUMS
    if command -v sha256sum >/dev/null; then
        sha256sum -c SHA256SUMS
    else
        shasum -a 256 -c SHA256SUMS
    fi
)
if [ -n "$cache" ] && [ ! -e "$cache/$digest" ]; then
    mkdir -p "$cache"
    cp "$dest" "$cache/$digest"
fi
