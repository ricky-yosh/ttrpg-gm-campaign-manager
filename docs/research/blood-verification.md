# Does released Blood cover the planned Tear pilot?

[Verification plan](../architecture/verification.md) · **Blood replaced the proposed Tear host.**
[Blood 0.0.26](../../PROGRESS/blood26.md#released-runner) passed the Linux probes. The Mac result below is historical. See [native process trials](../../tests/native/README.md)
for the app and [Gate E](../architecture/presenter-checks.md#qualification-and-replay)
for the separate generated replay requirement.

## What changed

| Former Tear responsibility | Blood v0.0.23 and direct tests |
| --- | --- |
| Choose actions and arguments, check invariants and reach required paths | [Tape properties](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/verify/pbt.blood#L1-L54), [stateful walks](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/verify/run.blood#L194-L240) and [predeclared coverage](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/verify/reach.blood#L197-L215). An offered action returning no next state [fails a walk](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/verify/model_judge.blood#L88-L139). Generate expected denials explicitly. |
| Compare implementation and model | [Exact exploration](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/verify/space.blood#L186-L220) and [reset and replay](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/verify/conform.blood#L802-L821) check reachable transitions. [Output refinement](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/verify/conform.blood#L891-L913) omits refusals and intermediate retries. Preserve independent ordered captures. |
| Reduce and replay external failures | [ShrinkCursor](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/std/tape/shrink.blood#L94-L155) proposes and accepts simpler tapes. The caller must check failure identity, [strict consumption](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/std/tape.blood#L130-L148) and fresh external state. The [native child test](blood-process.md) demonstrated this separation on a short sequence. |
| Host setup, cleanup, real actions and fault injection | One [integration driver](../architecture/presenter-checks.md#drive-real-processes) launches real clients and owner. Keep [test-only Debug](../architecture/debug.md) separate. No token recreates a database or verifies the audience display. |

Blood also supports [history checking](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/verify/linear.blood#L3-L31). The [v0.0.23 API diff](https://github.com/anomalyco/blood/releases/download/v0.0.23/api-diff.txt)
removes `verify.explore_dfs`, `verify.explore_dpor` and `verify.shrink_choices`.
The SDK no longer includes `pkg/verify/conc.blood`. Our
[Presenter schedules](../../tests/verification/schedules_tests.blood) enumerate both
orders of each conflicting pair and use `verify.shrink` on the planted failures.
The reverse-order check covers only the two named conflicts. It prunes no orders and
does not qualify a general partial-order reduction algorithm. Use
[process trials](../../tests/native/README.md) for actual concurrency.
Inspect the
[actual verdict](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/verify/assert.blood#L48-L68) because
`assert_ok` also accepts samples.

## Does Tear add external coverage?

The [previous pin’s tape](https://github.com/anomalyco/tear/blob/0261c0888f33ab2eee27bf56910f56ae65d57de7/crates/tear-mbt-core/src/tape.rs#L174-L187)
records decisions across streams. Its [host lifecycle](https://github.com/anomalyco/tear/blob/0261c0888f33ab2eee27bf56910f56ae65d57de7/crates/tear-run/src/system/hosts.rs#L435-L452)
distinguishes fresh storage from restart. Tear v0.4.0 can coordinate
[separate hosts, link faults and restarts](https://github.com/anomalyco/tear/blob/5826b5cf4a0fd8bbbca91c3977c6ddde7ec1e434/web/book/src/content/docs/mbt/systems.mdx?plain=1#L324-L344).
That is useful when the system routes its traffic and scheduling through
Tear. [Uncontrolled native races can diverge](https://github.com/anomalyco/tear/blob/5826b5cf4a0fd8bbbca91c3977c6ddde7ec1e434/web/book/src/content/docs/mbt/concurrency.mdx?plain=1#L146-L152).
The documented [database scheduling adapter](https://github.com/anomalyco/tear/blob/5826b5cf4a0fd8bbbca91c3977c6ddde7ec1e434/web/book/src/content/docs/mbt/databases.mdx?plain=1#L227-L228)
targets MySQL.

For this local owner, a second host still needs the actual private socket,
inherited GM authority, disposable bsqlite files, ordered player sink and
real clocks. No distinct coverage was demonstrated for those boundaries.
Reconsider Tear only for a named missing case with a reproducible trial
showing extra evidence beyond Blood and direct integration. Keep E blocked
if the Blood driver fails. This comparison used Tear source, without running it.

## Reproduce the release checks

Use a fresh disposable directory. The 2026-12-26 UTC runs used Blood 0.0.23,
store `ce5d0f30`, on [macOS arm64](blood-macos.md) (`d1b78d0b`) and
[Linux x86-64](blood-linux.md#observed-on-2026-12-26) (`304e45c1`).
The [release](https://github.com/anomalyco/blood/releases/tag/v0.0.23)
pins the source. Copy the package with its [test manifest](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/verify/package.blood)
into a small workspace. Use the installed standard library for this check.

```sh
# Historical 0.0.23 upstream probe only. Supply that release’s source tree and compiler.
export PATH="${BLOOD_023_BIN_DIR:?}:$PATH"
export BLOOD_TOOLCHAIN=local BLOOD_NO_VERDICT_CACHE=1
sdk="${BLOOD_023_SOURCE:?}"
work=$(mktemp -d)
cd "$work"
(
  set -eu
  mkdir -p probe/pkg io
  cp -R "$sdk/pkg/verify" probe/pkg/
  echo 'Workspace { members: ["pkg/verify"] }' > probe/workspace.blood
  (cd probe && blood test pkg/verify && blood test pkg/verify --engine native && blood test pkg/verify --release)
  cp -R "$sdk/std" io/
  echo 'Workspace { members: ["std"] }' > io/workspace.blood
  (cd io && blood test std/sys/process/io_tests.blood -k 'IoChild interactive full-duplex ping-pong' --engine native)
)
```

On each host, default, forced native and release each executed and passed 299
upstream tests with zero skips or refusals. The [interactive pipe test](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/std/sys/process/io_tests.blood#L106-L159)
passed 1/1. The [Linux record](../../PROGRESS/log.md#linux-toolchain-and-race-controls)
separates local probes from [CI and process qualification](../../PROGRESS/queue.md#blood-verification).

For a negative control, run `blood new hello` here. Append the
[pagination example](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/README.md#find-a-pagination-error)
with `sed -n '95,100p' "$sdk/README.md" >> hello/main.blood`. In `hello`
run these separately. Each should fail with exit 1.

```sh
blood test --seed 0 --engine vm
blood test --replay 'bt1_31_hello.all rows fit on the pages_0_535' --engine vm
blood test --replay 'bt1_31_hello.all rows fit on the pages_0_1' --engine vm
```

On both hosts the VM found `525 < 535` and reduced the input in 14 of 192 probes.
The unseeded greeting was skipped by the seed filter. The printed rerun
used the reduced token. The reduced token reproduced `0 < 1` twice.

Next → [Child process probe](blood-process.md) · [Presenter qualification](../architecture/presenter-checks.md)
