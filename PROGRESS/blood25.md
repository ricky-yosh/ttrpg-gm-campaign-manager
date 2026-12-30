# What changed with Blood 0.0.25?

[Progress](README.md) · [Reproduce the checks](../docs/builds.md#reproduce-the-checks) · [Queue](queue.md#requirements)

**Linux evidence only.** The upgrade preserves the app’s data contracts.
It neither opens campaigns nor rewrites packages. Work below used disposable
synthetic inputs on Debian 13.7 x86-64-v3, Clang and LLD 19.1.7, native
engine, one Blood job and no verdict cache. Private artifacts are under
`dev-evidence/dec28/` beside the checkout.

## Baseline

Keep `cb273ff5` with its original 0.0.23 compiler, locks and matched
binaries for comparison. After [the earlier run](dev-linux.md#large-fog),
`dev-evidence/pass2/integration` stopped at the 2048² transfer on
that revision. In `run-rIz3FAsg` the first
late decode finished 604 ms past its delivery deadline. The last observed
read was still inside the lease. No completed swap or ACK was recorded.
This does not establish the cause of the separate 14 ms miss.

On this host two quiet repeats and one run with two CPU loads passed
`scripts/test.sh --trial render --large`. Each showed two exact RGB
planes of 128 chunks, 276 ordered events, two swaps, four ACKs and a
final Blank. See `old23-readback.log` and `old23-load-readback.log`.
Keep [Q38](queue.md#q38) open. The original limits still apply.

## Toolchain

On December 28, 2026 UTC the [stable release](https://github.com/anomalyco/blood/releases/tag/v0.0.25)
pointed to `427981f4`. Compare both release notes, `UPGRADE.md` and
`api-diff.txt` in `blood/{24,25}/` and `blood/notes{24,25}.txt`. The
[0.0.24 rules](https://github.com/anomalyco/blood/releases/tag/v0.0.24)
apply. After package update, replace retired Rune theme APIs directly,
preview the rewrite, apply once and pin 0.0.25. Both locks were unchanged.
The rewrite skipped local packages. A separate scan checked 585 Blood
files against 135 rules. See `blood/applicability-v1`. No second compiler path or old theme
adapter is needed.

- `311fa55b` checks the [host archives](../scripts/bootstrap-blood.sh),
  [executable and complete store](../scripts/blood), and
  [SDK sources](../scripts/blood-sources.sh). The Linux x86-64 executable
  starts `1b4f8035`, store vintage `e480e909`, SDK archive `dfb8e56d`.
  Other host archives were hash-checked only. See `blood/store.log`,
  `blood/deny.log`, `blood/rewrite-*.log` and `migrate1/compiler.sha256`.
- The first model run refused an incomplete SDK test batch before
  executing a model. `5911b50d` pins all 40 verification sources.
  `scripts/verify-models.sh` then passed 7/7 and its focused run 3/3.
  See `blood/models-{pins,focus}.log`. Neither result covers general
  schedule exploration.

The [Mac link preview bridge](../pkg/routing/preview.m) reads `nodeId`
and traverses `accessibilityChildren` in the pinned
[Rune elements](https://github.com/anomalyco/blood/blob/427981f4d5a53da52eaa1f70b75170bd23c2de46/pkg/ui/mac/a11y_mac.m).
This is a source check only. Exercise Open, Preview, withdrawal and
focus return with [VoiceOver](../tests/native/mac-comparison.md) on Mac.

## Released runner

**Q50 remains manual.** On the pinned Linux SDK the [runner and library](../docs/research/blood-verification.md#reproduce-the-release-checks)
passed 299/299 each with default, native and release settings. The
[child process](../docs/research/blood-process.md#reproduce-the-positive-control)
passed native and release. The standard I/O check passed. See
`runner25/{commands,status,inputs.sha256}`.

The intentional VM seed 0 counterexample produced `525 < 535` and
reduced from `bt1_31_hello.all rows fit on the pages_0_535` to
`bt1_31_hello.all rows fit on the pages_0_1` in 14 of 192 probes.
The original failure replayed. Two reduced replays reproduced `0 < 1`.
The seed filter excluded the greeting. None of these intentional failures
counts as a passing app test. Repeat on Apple Silicon and in CI.

## First build

**Two stops at `311fa55b`.** Follow [the ordered suite](../docs/builds.md#reproduce-the-checks).
The app passed 457/457 and the driver 10/10. After the model refusal above,
both builds succeeded. Integration reached the generated witness but the
old injection point was absent. Smoke, Linux packaging and extracted checks
passed independently. See `migrate1/{status,tests,models,dev,release,binaries,integration,package,verify}`
and [trial results](qualification25.md).

Use [the current ledger](queue.md) for follow-up revisions and the
[Blood 0.0.25 visual comparisons](sea-glass25.md) for offscreen results.
