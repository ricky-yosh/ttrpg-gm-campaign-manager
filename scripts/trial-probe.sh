#!/bin/sh
# Stage test-only sources in disposable workspaces. No changes to pkg/ or cmd/.
set -eu
unset CDPATH BLOOD_DB
umask 077
cd "$(dirname "$0")/.."
root=$(pwd -P)
export BLOOD_NO_VERDICT_CACHE=1 BLOOD_JOBS="${BLOOD_JOBS:-1}"
case ${BLOOD_BIN:-} in
    */*) case "$BLOOD_BIN" in /*) ;; *) export BLOOD_BIN="$root/$BLOOD_BIN" ;; esac ;;
esac
target=${TRIAL_BIN:-"$root/build/trials"}
mkdir -p "$target"
work=$(mktemp -d "$root/build/trial-probe-XXXXXXXX")
trap 'rm -rf "$work"' EXIT
cd "$work"
blood="$root/scripts/blood"
mkdir pkg cmd
printf '%s\n' 'Workspace { members: ["pkg/*", "cmd/*"] }' >workspace.blood

packages() {
    for package do cp -R "$root/pkg/$package" pkg/; done
}

faults() {
    cp "$root/tests/vault/faults.c" pkg/vault/
    file=pkg/vault/package.blood
    test "$(grep -o '"posix.c"' "$file" | wc -l)" -eq 1
    sed 's/"posix.c"/"faults.c"/' "$file" >staged.blood
    mv staged.blood "$file"
}

case "$1" in
    diagnostics)
        packages contract diagnostics
        mkdir cmd/probe
        cp "$root/tests/diagnostics/driver.blood" cmd/probe/
        cat >cmd/probe/package.blood <<'EOF'
Package {
    name: "probe", ffi: Ffi {}, caps: [.Clock, .Env, .Random, .Stdio],
    deps: [Dep { name: "contract" }, Dep { name: "diagnostics", caps: [.Clock, .Env, .Random], allow_ffi: true }],
}
EOF
        ;;
    storage)
        packages contract storage bsqlite verify
        mkdir cmd/probe
        cp "$root/tests/storage/probe.blood" cmd/probe/
        cat >cmd/probe/package.blood <<'EOF'
Package {
    name: "probe",
    deps: [Dep { name: "contract" }, Dep { name: "storage", caps: [.Clock, .Fs, .Random, .Stdio] }],
}
EOF
        ;;
    vault)
        packages contract vault
        faults
        mkdir cmd/probe
        cp "$root/tests/vault/probe.blood" cmd/probe/
        cat >cmd/probe/package.blood <<'EOF'
Package {
    name: "probe", entry: "probe.main",
    deps: [Dep { name: "vault", allow_ffi: true }, Dep { name: "contract" }],
}
EOF
        ;;
    ipc)
        packages contract vault ipc
        cp -R "$root/tests/ipc/probe" cmd/
        "$blood" test --release --engine native pkg/ipc
        "$blood" check
        "$blood" lint
        ;;
    service)
        packages contract client maps sync audit history
        mkdir cmd/subscriber
        cp "$root/tests/service/"*.blood cmd/subscriber/
        "$blood" check cmd/subscriber
        "$blood" lint cmd/subscriber
        "$blood" build subscriber.main -o "$target/service"
        exit
        ;;
    collection)
        cp "$root/workspace.blood" .
        cp -R "$root/pkg/." pkg/
        cp -R "$root/cmd/labowner" cmd/
        faults
        "$blood" build labowner.main --dev -o "$target/collection"
        exit
        ;;
    *) echo "Unknown trial probe" >&2; exit 2 ;;
esac
"$blood" build probe.main -o "$target/$1"
