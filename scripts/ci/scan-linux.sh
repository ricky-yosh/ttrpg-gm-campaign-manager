#!/usr/bin/env bash
# Scan the packages actually supplying the ELF dependencies, not the runner's
# unrelated software or the unselected examples in the pinned upstream source.
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
sh scripts/verified-archive.sh "$work/trivy.tgz" \
    c9504e6ff8184b91e8e7266c84ad8538f76347f1e5488e07cb083855883cd9a6 \
    https://github.com/aquasecurity/trivy/releases/download/v0.77.0/trivy_0.77.0_Linux-64bit.tar.gz
tar -xzf "$work/trivy.tgz" -C "$work" trivy
root="$work/root"
mkdir -p "$root/etc" "$root/var/lib/dpkg"
cp -L /etc/os-release "$root/etc/"
ldd build/release/{campaign,campaign-owner} > "$work/linked"
if grep -F 'not found' "$work/linked"; then exit 1; fi
awk '$2 == "=>" {print $3} $1 ~ /^\// {print $1}' "$work/linked" | sort -u |
while read -r lib; do
    dpkg-query -S "$(realpath "$lib")" | cut -d: -f1
done | sort -u > "$work/packages"
grep -x libc6 "$work/packages"
grep -E '^libssl[0-9]' "$work/packages"
while read -r package; do
    dpkg-query -s "$package"
    echo
done < "$work/packages" > "$root/var/lib/dpkg/status"

"$work/trivy" rootfs --scanners vuln --pkg-types os --list-all-pkgs --no-progress \
    --format json --output "$work/native.json" "$root"
# A successful scan of zero packages provides no evidence.
jq -e '.Metadata.OS.Family == "ubuntu"' "$work/native.json"
jq -r '.Results[].Packages[].Name' "$work/native.json" | sort -u > "$work/scanned"
diff -u "$work/packages" "$work/scanned"
jq -r '.Results[].Vulnerabilities[]? | [.PkgName,.VulnerabilityID,.Severity,.FixedVersion] | @tsv' \
    "$work/native.json"
jq -e 'all(.Results[].Vulnerabilities[]?;
    (.Severity != "CRITICAL" and .Severity != "HIGH") or ((.FixedVersion // "") == ""))' "$work/native.json"

# Recognized project package-manager manifests only. Blood has no advisory feed.
"$work/trivy" fs --scanners vuln --pkg-types library --no-progress --skip-db-update \
    --skip-dirs build --skip-dirs .blood --skip-dirs 'pkg/{abi,bsqlite,color,gpu,image,motion,ui,verify}' \
    --severity HIGH,CRITICAL --exit-code 1 .
