#!/usr/bin/env bash
set -euo pipefail
unset CDPATH BLOOD_DB
cd "$(dirname "$0")/.."
root=$(pwd -P)

if [ "$#" -ne 1 ] || { [ "$1" != dev ] && [ "$1" != release ]; }; then
    echo "Usage: $0 dev|release" >&2
    exit 1
fi
mode=$1
case ${BLOOD_BIN:-} in
    */*) case "$BLOOD_BIN" in /*) ;; *) export BLOOD_BIN="$PWD/$BLOOD_BIN" ;; esac ;;
esac

for dir in build pkg; do
    if [ -L "$dir" ]; then
        echo "Refusing symlink at $dir" >&2
        exit 1
    fi
done
mkdir -p build
scripts/blood --frozen pkg fetch --offline
scripts/puzzles --check
compiler=$(scripts/blood --version)
revision=
if [ "$mode" = release ] && [ -e .git ]; then
    revision=$(git rev-parse --verify HEAD)
    if [ -n "$(git status --porcelain --untracked-files=normal)" ]; then
        revision="$revision-dirty"
    fi
fi

sha256_stream() { shasum -a 256 | cut -d " " -f1; }

source_fingerprint() {
    {
        {
            printf '%s\n' VERSION LICENSE workspace.blood package.lock scripts/blood scripts/build.sh
            find cmd pkg -type f -print
        } | LC_ALL=C sort | while IFS= read -r path; do
            printf '%s\0' "$path"
            openssl dgst -sha256 -binary "$path"
        done
    } | sha256_stream
}

if [ "$mode" = release ] && { [ -z "$revision" ] || [ "${revision%\-dirty}" != "$revision" ]; }; then
    fingerprint=$(source_fingerprint)
    if [ -n "$revision" ]; then
        revision="$revision source-sha256:$fingerprint"
    else
        revision="source-sha256:$fingerprint"
    fi
fi

number=
if [ "$mode" = release ]; then
    if [ "${CGM_BUILD_NUMBER+x}" = x ]; then
        assigned=$CGM_BUILD_NUMBER
        case "$assigned" in
            ''|0*|*[!0-9]*) echo "CGM_BUILD_NUMBER must be a decimal integer from 10000 to 49999999" >&2; exit 1 ;;
        esac
        if [ "${#assigned}" -gt 8 ] || [ "$assigned" -lt 10000 ] || [ "$assigned" -ge 50000000 ]; then
            echo "CGM_BUILD_NUMBER must be a decimal integer from 10000 to 49999999" >&2
            exit 1
        fi
        number=$assigned
    else
        digest=$(printf '%s\0%s' "$revision" "$compiler" | sha256_stream)
        seed=$(printf '%s' "$digest" | cut -c1-16)
        number=$(printf '%s\n' "$seed" | awk '
            BEGIN { digits = "0123456789abcdef"; value = 0 }
            { for (i = 1; i <= length($0); i++) value = (value * 16 + index(digits, substr($0, i, 1)) - 1) % 50000000 }
            END { printf "%.0f\n", 50000000 + value }
        ')
    fi
fi

destinations=("$mode")
targets=(campaign:campaign campaign-owner:owner)
if [[ $(uname -s) == Darwin ]]; then
    targets+=(campaign-launcher:launcher campaign-gm:gm campaign-player:player campaign-puzzle:puzzlehelper)
    if [[ $mode == release ]]; then destinations+=("Campaign GM.app"); fi
fi
if [[ $mode == dev ]]; then targets+=(campaign-lab-owner:labowner campaign-debug:labtool); fi
for name in "${destinations[@]}"; do
    if [[ -L build/$name || ( -e build/$name && ! -d build/$name ) ]]; then
        echo "Refusing unsafe build destination build/$name" >&2
        exit 1
    fi
done

work=$(mktemp -d "$PWD/build/.${mode}.XXXXXXXX")
previous="$work.previous"
cleanup() {
    status=$?
    trap - EXIT HUP INT TERM
    if [[ $status != 0 && -d $previous ]]; then
        for name in "${destinations[@]}"; do
            if [[ ! -e $work/$name && -e build/$name ]]; then mv "build/$name" "$work/$name"; fi
            if [[ -e $previous/$name ]]; then mv "$previous/$name" "build/$name"; fi
        done
    fi
    rm -rf "$work"
    exit "$status"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

stage="$work/$mode"
mkdir "$stage"
source_dir=$PWD
if [ "$mode" = release ]; then
    source_dir="$work/src"
    mkdir "$source_dir"
    cp workspace.blood package.lock "$source_dir/"
    cp -R cmd pkg "$source_dir/"
    printf 'namespace diagnostics;\n\npub const BUILD: u64 = %s\n' "$number" >"$source_dir/pkg/diagnostics/build.blood"
fi

for target in "${targets[@]}"; do
    binary=$stage/${target%:*}
    (cd "$source_dir" && "$root/scripts/blood" build "${target#*:}.main" --offline "--$mode" -o "$binary")
    [[ -f $binary && ! -L $binary && -x $binary ]] || { echo "Missing executable $binary" >&2; exit 1; }
done
shopt -s dotglob nullglob
entries=("$stage"/*)
[[ ${#entries[@]} == ${#targets[@]} ]] || { echo "Unexpected build outputs" >&2; exit 1; }

if [[ $mode == release ]]; then
    jq -n --argjson build "$number" --arg revision "$revision" --arg compiler "$compiler" \
        '{build:$build,revision:$revision,compiler:$compiler}' > "$work/identity.json"
fi
if [[ ${#destinations[@]} == 2 ]]; then
    bundle="$work/Campaign GM.app"
    contents="$bundle/Contents"
    mkdir -p "$contents/MacOS" "$contents/Resources"
    cp "${entries[@]}" "$contents/MacOS/"
    cp LICENSE "$contents/Resources/"
    cp "$work/identity.json" "$contents/Resources/manifest.json"
    version=$(cat VERSION)
    short_version=${version%%-*}
    bundle_version=$((number / 10000)).$(((number / 100) % 100)).$((number % 100))
    plist="$contents/Info.plist"
    plutil -convert xml1 -o "$plist" -- - <<EOF
{
  "CFBundleDisplayName": "Campaign GM",
  "CFBundleName": "Campaign GM",
  "CFBundleIdentifier": "org.ricky-yosh.campaign-gm",
  "CFBundleExecutable": "campaign-launcher",
  "CFBundlePackageType": "APPL",
  "CFBundleInfoDictionaryVersion": "6.0",
  "CFBundleVersion": "$bundle_version",
  "CFBundleShortVersionString": "$short_version",
  "NSHighResolutionCapable": true,
  "NSPrincipalClass": "NSApplication",
  "CFBundleDocumentTypes": [{
    "CFBundleTypeName": "Campaign GM package",
    "CFBundleTypeRole": "Editor",
    "LSItemContentTypes": ["org.ricky-yosh.campaign-package"],
    "LSTypeIsPackage": true,
    "LSHandlerRank": "Alternate"
  }],
  "UTExportedTypeDeclarations": [{
    "UTTypeIdentifier": "org.ricky-yosh.campaign-package",
    "UTTypeDescription": "Campaign GM package",
    "UTTypeConformsTo": ["com.apple.package"],
    "UTTypeTagSpecification": {
      "public.filename-extension": ["campaign"]
    }
  }]
}
EOF
    /usr/bin/codesign --force --sign - --timestamp=none "$bundle"
    /usr/bin/codesign --verify --deep --strict "$bundle"
    launcher=$(sha256_stream < "$contents/MacOS/campaign-launcher")
fi
if [[ $mode == release ]]; then
    (cd "$stage" && shasum -a 256 ./*) |
        jq -Rn --slurpfile identity "$work/identity.json" --arg launcher "${launcher:-}" '
            $identity[0] + {files: (reduce inputs as $line ({}; .[$line[68:]] = $line[:64]))}
            + (if $launcher == "" then {} else {appLauncherSha256:$launcher} end)
        ' > "$stage/manifest.json"
fi

mkdir -m 700 "$previous"
for name in "${destinations[@]}"; do
    if [[ -e build/$name ]]; then mv "build/$name" "$previous/"; fi
done
for name in "${destinations[@]}"; do mv "$work/$name" build/; done
trap - EXIT HUP INT TERM
rm -rf "$work"
rmdir "$previous" 2>/dev/null || echo "Previous outputs preserved in $previous" >&2
printf 'Built build/%s\n' "${destinations[@]}"
