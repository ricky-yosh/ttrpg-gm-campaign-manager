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
if [ "$1" = --check-locks ]; then
    for suite in storage player gate-r; do
        "$root/scripts/trial-probe.sh" "$suite" --check-lock
    done
    exit 0
fi
check_only=no
if [ "${2:-}" = --check-lock ]; then check_only=yes; fi
target=${TRIAL_BIN:-"$root/build/trials"}
mkdir -p "$target"
work=$(mktemp -d "$root/build/trial-probe-XXXXXXXX")
trap 'rm -rf "$work"' EXIT
cd "$work"
blood="$root/scripts/blood"
mkdir pkg cmd
cp "$root/workspace.blood" .
case "$1" in
    generated|gm|gm-visible|gm-offscreen|raster-owner|pressure-owner|collection)
        cp "$root/package.lock" .
        cp -R "$root/pkg/." pkg/
        ;;
    storage|player|gate-r) ;; # Each stages its own subset lock below.
    *) cp "$root/tests/package.lock" . ;;
esac

# Resolve the staged subset only from its reviewed lock and the root prefetch.
probe_lock() {
    cp "$root/tests/$1/package.lock" .
    "$blood" --frozen pkg fetch --offline
    if [ "$check_only" = yes ]; then exit 0; fi
}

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
    generated-driver)
        cp -R "$root/tests/native" pkg/
        cp -R "$root/tests/verification/core" pkg/verification
        cp "$root/tests/verification/process/"*.blood pkg/native/
        file=pkg/native/package.blood
        test "$(grep -c 'name: "trial"' "$file")" -eq 1
        sed '/name: "trial"/a\
    deps: [Dep { name: "verification" }],
' "$file" >staged.blood
        mv staged.blood "$file"
        "$blood" check pkg/native
        "$blood" lint pkg/native
        "$blood" test --engine native pkg/native/walk_tests.blood
        "$blood" build --dev trial.main -o "$target/generated-trial"
        exit
        ;;
    generated)
        # One controlled change per build. The inherited GM and transport
        # are unchanged. Never patch the checkout.
        cp -R "$root/cmd/." cmd/
        python3 -I "$root/tests/verification/probe.py" --build "$target"
        exit
        ;;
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
        packages contract storage
        mkdir cmd/probe
        cp "$root/tests/storage/probe.blood" cmd/probe/
        cat >cmd/probe/package.blood <<'EOF'
Package {
    name: "probe",
    deps: [Dep { name: "contract" }, Dep { name: "storage", caps: [.Clock, .Fs, .Random, .Stdio] }],
}
EOF
        probe_lock storage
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
        packages contract client maps sync audit history model structure roads
        mkdir cmd/subscriber
        cp "$root/tests/service/"*.blood cmd/subscriber/
        "$blood" check cmd/subscriber
        "$blood" lint cmd/subscriber
        "$blood" build subscriber.main -o "$target/service"
        exit
        ;;
    gm|gm-visible|gm-offscreen)
        # The walks decode typed pins and gestures in ordinary modules of
        # this disposable target. Keep maps test-only in the shipped desktop.
        file=pkg/desktop/package.blood
        test "$(grep -c '^    test_deps: .*Dep { name: "maps" }, ' "$file")" -eq 1
        sed '/^    test_deps:/s/Dep { name: "maps" }, //
/^    deps: /a\
        Dep { name: "maps" },
' "$file" >staged.blood
        mv staged.blood "$file"
        mkdir cmd/gm
        cp "$root/cmd/gm/package.blood" "$root/tests/gm/main.blood" cmd/gm/
        cp "$root/tests/gm/records.blood" pkg/desktop/smoke_records.blood
        cp "$root/tests/gm/linked_save.blood" pkg/desktop/smoke_linked_save.blood
        cp "$root/tests/gm/revise_link.blood" pkg/desktop/smoke_revise_link.blood
        cp "$root/tests/gm/reversals.blood" pkg/desktop/smoke_reversals.blood
        cp "$root/tests/gm/initiative_walk.blood" pkg/desktop/smoke_initiative_walk.blood
        cp "$root/tests/gm/statblock_walk.blood" pkg/desktop/smoke_statblock_walk.blood
        cp "$root/tests/gm/plan_history.blood" pkg/desktop/smoke_plan_history.blood
        cp "$root/tests/gm/maximize_walk.blood" pkg/desktop/smoke_maximize_walk.blood
        cp "$root/tests/gm/workspace_walk.blood" pkg/desktop/smoke_workspace_walk.blood
        cp "$root/tests/gm/workspace_targets.blood" pkg/desktop/smoke_workspace_targets.blood
        cp "$root/tests/gm/artwork.blood" pkg/desktop/smoke_artwork.blood
        cp "$root/tests/gm/gesture_receipt.blood" pkg/gmdata/smoke_receipt.blood
        cp "$root/tests/gm/walk.blood" pkg/desktop/smoke_walk.blood
        cp "$root/tests/gm/disconnect.blood" pkg/gmdata/smoke_disconnect.blood
        # Only the worker owns its socket. Interrupt it in this copy at
        # a checked boundary. No production method, role or socket hook.
        awk -v suite="$1" '
            $0 == "            if work.method == \"close\" { return }" {
                sites++
                print "            if work.method == \"trial.drop-subscription\" { ipc.abort(mut session.client); continue }"
                if (suite != "gm-visible") {
                    print "            if work.method == \"trial.pressure\" {"
                    print "                let _ = output.send(pressure_witness(mut session,generation))"
                    print "                continue"
                    print "            }"
                }
            }
            { print }
            END { if (sites != 1) exit 1 }
        ' "$root/pkg/gmdata/worker.blood" >pkg/gmdata/worker.blood
        if [ "$1" = gm-visible ]; then
            # Keep production display safety. Only the hidden probe fakes a route.
            cp "$root/tests/gm/visible.blood" pkg/desktop/smoke.blood
            "$blood" check cmd/gm pkg/desktop/smoke.blood pkg/desktop/smoke_walk.blood pkg/desktop/smoke_records.blood pkg/desktop/smoke_linked_save.blood pkg/desktop/smoke_revise_link.blood pkg/desktop/smoke_reversals.blood pkg/desktop/smoke_initiative_walk.blood pkg/desktop/smoke_statblock_walk.blood pkg/desktop/smoke_plan_history.blood pkg/desktop/smoke_maximize_walk.blood pkg/desktop/smoke_workspace_walk.blood pkg/desktop/smoke_workspace_targets.blood pkg/desktop/smoke_artwork.blood pkg/gmdata/smoke_receipt.blood pkg/gmdata/smoke_disconnect.blood
            "$blood" lint cmd/gm pkg/desktop/smoke.blood pkg/desktop/smoke_walk.blood pkg/desktop/smoke_records.blood pkg/desktop/smoke_linked_save.blood pkg/desktop/smoke_revise_link.blood pkg/desktop/smoke_reversals.blood pkg/desktop/smoke_initiative_walk.blood pkg/desktop/smoke_statblock_walk.blood pkg/desktop/smoke_plan_history.blood pkg/desktop/smoke_maximize_walk.blood pkg/desktop/smoke_workspace_walk.blood pkg/desktop/smoke_workspace_targets.blood pkg/desktop/smoke_artwork.blood pkg/gmdata/smoke_receipt.blood pkg/gmdata/smoke_disconnect.blood
        else
            cp "$root/tests/gm/gesture.blood" pkg/desktop/smoke_gesture.blood
            cp "$root/tests/gm/edge.blood" pkg/desktop/smoke_edge.blood
            cp "$root/tests/gm/gesture_restart.blood" pkg/desktop/smoke_gesture_restart.blood
            cp "$root/tests/gm/window.blood" pkg/desktop/smoke.blood
            cp "$root/tests/gm/mill.blood" pkg/desktop/smoke_mill.blood
            cp "$root/tests/gm/map_setup.blood" pkg/desktop/smoke_map_setup.blood
            cp "$root/tests/gm/portrait.blood" pkg/desktop/smoke_portrait.blood
            cp "$root/tests/gm/introduce.blood" pkg/desktop/smoke_introduce.blood
            cp "$root/tests/gm/held.blood" pkg/desktop/smoke_held.blood
            cp "$root/tests/gm/style.blood" pkg/desktop/smoke_style.blood
            cp "$root/tests/gm/reconnect.blood" pkg/desktop/smoke_reconnect.blood
            cp "$root/tests/gm/sibling.blood" pkg/desktop/smoke_sibling.blood
            cp "$root/tests/gm/uncertain.blood" pkg/desktop/smoke_uncertain.blood
            cp "$root/tests/gm/lost_ack.blood" pkg/gmdata/smoke_lost_ack.blood
            cp "$root/tests/gm/pressure.blood" pkg/gmdata/smoke_pressure.blood
            cp "$root/tests/gm/backlog.blood" pkg/ipc/smoke_backlog.blood
            cp "$root/tests/gm/head_clock.blood" pkg/client/smoke_clock.blood
            if [ "$1" = gm-offscreen ]; then
                test "$(uname -s)" = Linux
                # The fixture contains only C. Link it solely into this
                # disposable Runner build, never a distribution package.
                cp "$root/tests/gm/route.m" pkg/routing/route.c
                cat >pkg/routing/package.blood <<'EOF'
Package {
    name: "routing",
    ffi: Ffi {
        symbols: ["cgm_route_*"],
        linux: Link { c_sources: ["route.c"], c_flags: ["-std=c11", "-Wall", "-Wextra"] },
    },
}
EOF
                "$blood" check cmd/gm pkg/desktop/smoke.blood pkg/desktop/smoke_walk.blood pkg/desktop/smoke_records.blood pkg/desktop/smoke_linked_save.blood pkg/desktop/smoke_revise_link.blood pkg/desktop/smoke_reversals.blood pkg/desktop/smoke_initiative_walk.blood pkg/desktop/smoke_statblock_walk.blood pkg/desktop/smoke_plan_history.blood pkg/desktop/smoke_maximize_walk.blood pkg/desktop/smoke_workspace_walk.blood pkg/desktop/smoke_workspace_targets.blood pkg/desktop/smoke_artwork.blood pkg/desktop/smoke_mill.blood pkg/desktop/smoke_map_setup.blood pkg/desktop/smoke_portrait.blood pkg/desktop/smoke_introduce.blood pkg/desktop/smoke_held.blood pkg/desktop/smoke_style.blood \
                    pkg/desktop/smoke_uncertain.blood pkg/desktop/smoke_sibling.blood pkg/gmdata/smoke_lost_ack.blood \
                    pkg/gmdata/smoke_pressure.blood pkg/ipc/smoke_backlog.blood \
                    pkg/desktop/smoke_reconnect.blood pkg/gmdata/smoke_disconnect.blood pkg/client/smoke_clock.blood \
                    pkg/desktop/smoke_gesture.blood pkg/desktop/smoke_edge.blood pkg/desktop/smoke_gesture_restart.blood pkg/gmdata/smoke_receipt.blood
                "$blood" lint cmd/gm pkg/desktop/smoke.blood pkg/desktop/smoke_walk.blood pkg/desktop/smoke_records.blood pkg/desktop/smoke_linked_save.blood pkg/desktop/smoke_revise_link.blood pkg/desktop/smoke_reversals.blood pkg/desktop/smoke_initiative_walk.blood pkg/desktop/smoke_statblock_walk.blood pkg/desktop/smoke_plan_history.blood pkg/desktop/smoke_maximize_walk.blood pkg/desktop/smoke_workspace_walk.blood pkg/desktop/smoke_workspace_targets.blood pkg/desktop/smoke_artwork.blood pkg/desktop/smoke_mill.blood pkg/desktop/smoke_map_setup.blood pkg/desktop/smoke_portrait.blood pkg/desktop/smoke_introduce.blood pkg/desktop/smoke_held.blood pkg/desktop/smoke_style.blood \
                    pkg/desktop/smoke_uncertain.blood pkg/desktop/smoke_sibling.blood pkg/gmdata/smoke_lost_ack.blood \
                    pkg/gmdata/smoke_pressure.blood pkg/ipc/smoke_backlog.blood \
                    pkg/desktop/smoke_reconnect.blood pkg/gmdata/smoke_disconnect.blood pkg/client/smoke_clock.blood \
                    pkg/desktop/smoke_gesture.blood pkg/desktop/smoke_edge.blood pkg/desktop/smoke_gesture_restart.blood pkg/gmdata/smoke_receipt.blood
            else
                cp "$root/tests/gm/route.m" pkg/routing/route.m
            fi
        fi
        "$blood" build --dev gm.main -o "$target/$1"
        exit
        ;;
    player)
        packages contract ipc vault presenter routing
        mkdir cmd/player
        cp "$root/cmd/player/package.blood" "$root/cmd/player/receiver.blood" cmd/player/
        cp "$root/tests/player/hidden.blood" cmd/player/main.blood
        probe_lock player
        "$blood" build player.main -o "$target/player"
        exit
        ;;
    gate-r)
        packages contract ipc vault presenter sync wire
        mkdir tests
        cp -R "$root/tests/rprobe" tests/
        sed 's|"cmd/\*"|"tests/rprobe"|' "$root/workspace.blood" >workspace.blood
        probe_lock rprobe
        "$blood" --format=compact check tests/rprobe
        "$blood" --format=compact lint tests/rprobe
        for mode in dev release; do
            verdict=$("$blood" --format=compact test "--$mode" --engine native tests/rprobe)
            echo "$verdict"
            test "$verdict" = 'ok listed=0 picked=1 executed=1 passed=1 failed=0 skipped=0 refused=0'
            if [ "$mode" = dev ]; then set -- --dev; else set --; fi
            "$blood" --format=compact build "$@" rprobe.main -o "$target/gate-r-$mode"
        done
        exit
        ;;
    raster-owner)
        # Witness worker pickup and foreground consumption. Keep the
        # queue, access checks, rasterizer and server dispatch intact.
        cp -R "$root/cmd/labowner" cmd/
        cp "$root/tests/gm/raster_witness.blood" pkg/ipc/smoke_raster.blood
        awk '
            /^priv fn raster\(/ { signature += sub(/ \{$/, " needs { ipc.Native } {") }
            $0 == "        if output.send(engine.render_paint(move job)).is_err() { return }" {
                picked++
                print "        ipc.hold_brush()"
            }
            { print }
            END { if (signature != 1 || picked != 1) exit 1 }
        ' "$root/pkg/runtime/terrain.blood" >pkg/runtime/terrain.blood
        awk '
            { print }
            $0 == "        if queue.output.try_recv() is .Ok(ready) {" {
                consumed++
                print "            defer ipc.brush_consumed()"
            }
            END { if (consumed != 1) exit 1 }
        ' "$root/pkg/runtime/owner.blood" >pkg/runtime/owner.blood
        "$blood" check pkg/ipc/smoke_raster.blood
        "$blood" lint pkg/ipc/smoke_raster.blood
        "$blood" build labowner.main --dev -o "$target/raster-owner"
        exit
        ;;
    pressure-owner)
        # Same lab owner with one observation at the real send queue.
        # Keep the unmodified development owner for the control case.
        cp -R "$root/cmd/labowner" cmd/
        cp "$root/tests/gm/queue_witness.blood" pkg/ipc/smoke_queue.blood
        awk '
            { sites += gsub(/queue_append\(mut peer[.]output, frame\)/, "probe_append(mut peer, frame)"); print }
            END { if (sites != 1) exit 1 }
        ' "$root/pkg/ipc/server.blood" >pkg/ipc/server.blood
        "$blood" check pkg/ipc/smoke_queue.blood
        "$blood" lint pkg/ipc/smoke_queue.blood
        "$blood" build labowner.main --dev -o "$target/pressure-owner"
        exit
        ;;
    collection)
        cp -R "$root/cmd/labowner" cmd/
        faults
        "$blood" build labowner.main --dev -o "$target/collection"
        exit
        ;;
    *) echo "Unknown trial probe" >&2; exit 2 ;;
esac
"$blood" build probe.main -o "$target/$1"
