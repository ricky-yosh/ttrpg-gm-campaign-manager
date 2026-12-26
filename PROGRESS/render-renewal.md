# Why did the large render lose a renewal on Ubuntu?

[Runs](README.md) · [Earlier blank](render-observer.md) · [Ordered capture](../tests/native/README.md#large-render-captures)

**One failure remains unexplained.** On 2026-12-26 UTC the [Ubuntu 24.04
container](linux-dependencies.md#ubuntu-2404) used [Blood 0.0.23](log.md#linux-toolchain-and-race-controls)
and matching binaries from `12313ff6`, build `82685859`. Debian completed
the full run. Ubuntu’s `scripts/test.sh --integration` exited 101 in
`fog-large` after only `lanes` passed in the large render suite.

The GM channel returned an unexpected RPC error in [drain](../tests/native/capture.blood)
after Publish. The last saved phase was review. The old trace omitted the
error kind and the incomplete phase’s observations. It cannot tell us what
the receiver displayed. With the same driver and binary hashes, a separate
`scripts/test.sh --trial render --large` passed all three cases. Both extended
tests and package verification passed separately. The full run still failed.

## Controlled timing check

The [driver](../tests/native/screen.blood) copied 25,165,824 characters of
expected pixels after Publish and before reading the observation socket.
The [lab receiver](../cmd/labowner/receiver.blood) allows 500 ms for each
observation write. A stalled reader can lose the channel even before the
two-second frame deadline.

In disposable copies, hold the same Ubuntu binaries fixed. Use the
[`b39c7f31` error recorder](../tests/native/rpc.blood) throughout. Vary only
`screen.blood`. Delay the first 2048² Publish trial by 625 ms as follows.

| Where the driver waits | Observed result | Report |
| --- | --- | --- |
| Before preparing the expected plane in the old order, after Publish | Renewal rejected with `presenter.state`, exit 101 | `run-z95qrjYo` |
| Before the same preparation in the new order, before Publish | All three large render cases passed | `run-ldSsCi8o` |
| After Publish even with preparation complete | Same rejection and exit 101 | `run-yKiPmM8S` |

This reproduces one failure mode. It does not establish the cause of the
original run. The revised driver preserves the deadlines, ordered pixel
checks and failure assertions. A [negative control](../tests/native/driver_tests.blood)
also checks that unknown strings stay out of the failure event.

## Local evidence

Under `gm-blood23-evidence/log`, see `ubuntu-final/full` and
`ubuntu-final/retained/evidence/native/run-SND8VuBR`, the separate
`ubuntu-followup/status` and `ubuntu-diag/unmodified` (`run-SNkeMb5C`).
`ubuntu-diag` holds the three diffs, run IDs in `status` and the
[verifier](../scripts/ci/integration.py) outcomes in `verify-records`.
It rejected each incomplete report. Instrumented results give no release credit.

Next → [Later clean runs](linux-native.md) · [Stack gates](../docs/architecture/gates.md) · [Physical timing](../docs/architecture/display.md#loss-and-timing)
