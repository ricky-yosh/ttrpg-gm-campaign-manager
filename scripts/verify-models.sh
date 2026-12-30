#!/bin/sh
set -eu

# Keep both the model and Blood's matching pkg/verify outside production.
unset CDPATH BLOOD_DB
export BLOOD_NO_VERDICT_CACHE=1 BLOOD_JOBS="${BLOOD_JOBS:-2}"
if [ "$#" -eq 0 ]; then
    count=8
elif [ "$#" -eq 1 ] && [ "$1" = --focused ]; then
    # Two-order races, bounded seeded walks, and a planted privacy violation
    # with strict shrink/replay. Reserve graph exhaustion for the full run.
    set -- -k 'Both serialization orders' -k 'Presenter model walks complete' -k 'Strict shrinking'
    count=3
else
    echo "Usage: $0 [--focused]" >&2
    exit 2
fi
root=$(cd "$(dirname "$0")/.." && pwd)
blood="$root/scripts/blood"
source=${BLOOD_SRC:-"$root/build/blood-src"}
BLOOD_BIN=$("$blood" --compiler-path)
export BLOOD_BIN
if command -v sha256sum >/dev/null; then
    checksum() { sha256sum "$@"; }
else
    checksum() { shasum -a 256 "$@"; }
fi

work=$(mktemp -d /tmp/cgm-verify.XXXXXXXX)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/pkg/verify/internal" "$work/pkg/verification"
checksums="$root/tests/verification/verify.sha256"
while read -r _digest file; do
    cp "$source/pkg/verify/$file" "$work/pkg/verify/$file"
done < "$checksums"
(cd "$work/pkg/verify" && checksum -c "$checksums" >/dev/null)
for dep in contract presenter; do
    mkdir "$work/pkg/$dep"
    for file in "$root/pkg/$dep"/*.blood; do
        case "$file" in *_tests.blood) continue ;; esac
        cp "$file" "$work/pkg/$dep/"
    done
done
# The process driver uses these same transitions, rasters and tape decoder
# without linking the verifier or any application package.
cp "$root"/tests/verification/*.blood "$work/pkg/verification/"
cp "$root"/tests/verification/core/still.blood "$root"/tests/verification/core/walk.blood "$work/pkg/verification/"
cd "$work"
echo 'Workspace { members: ["pkg/*"] }' > workspace.blood
uname -sm
"$blood" --version
checksum "$BLOOD_BIN" "$checksums"
checksum pkg/contract/*.blood pkg/presenter/*.blood pkg/verification/*.blood
"$blood" check
"$blood" lint pkg/verification
echo 'Presenter model, native engine'
result=$("$blood" --format=compact test pkg/verification --engine native "$@") || {
    printf '%s\n' "$result" >&2
    exit 1
}
printf '%s\n' "$result"
test "$result" = "ok listed=0 picked=$count executed=$count passed=$count failed=0 skipped=0 refused=0"
