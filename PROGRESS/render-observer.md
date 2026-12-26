# Why did the large fog trial blank?

[Progress](README.md) · [Trial contract](../tests/native/README.md#large-render-captures) · [Presenter limits](../docs/architecture/presenter.md#idle-and-reconnect)

**The receiver blanked before the expected delivery.** On Debian 13 x86-64 under
concurrent compilation, the [pinned Linux build](log.md#linux-toolchain-and-race-controls)
hit the ACK deadline in a timed reproduction. Keep the two-second limit.
A successful repeat cannot erase an incomplete delivery.

## What failed

At `c372a696`, `scripts/test.sh --integration` exited 101 in
[Trial.capture](../tests/native/capture.blood) during the first Publish in
`fog-large`. Only `lanes` passed in the large run. The separate
`scripts/test.sh --trial render --large` repeat also failed. The same
pre-fix path passed on Debian at `9649e4d9`. In the [Ubuntu container](linux-dependencies.md#ubuntu-2404)
at that same revision the full run exited 101 on `fog-large` with only
`lanes` passed. All three failures caught a blank before the expected
barrier. None recorded a cause.

In a disposable instrumented copy of `5f567a55`, time only the final wire
handoff, verified decode, re-encoding, decoded-plane hash and original
deadline. A 2048² plane sent 128 chunks with 25,165,824 hex characters.
The final decode completed **37 ms before expiry**. The lab receiver then
spent **87 ms** constructing a full hex string that the multi-chunk path
discarded. Hashing took another 8 ms. It blanked without a swap or ACK,
with more than two seconds of lease left. This isolates one failing path.
It does not identify every earlier timeout or the [later Ubuntu renewal failure](render-renewal.md).

## What changed

- `e84ff819` hashes the decoded plane directly above the inline cutoff.
  The [lab receiver](../cmd/labowner/receiver.blood) retains the earlier
  frame or lease deadline through the handoff, then attempts an immediate
  ACK like the [player](../cmd/player/receiver.blood). The [tests](../cmd/labowner/receiver_tests.blood)
  cover both deadline guards and the cutoff below, at and above 98,304 bytes.
- That optimization alone still allowed a timeout under load. At `12313ff6`
  the [driver](../tests/native/capture.blood) also drains a bounded batch
  before validation. [Tests](../tests/native/driver_tests.blood) exercise
  short, malformed, reordered and interrupted input. Retain every observation
  in order, match the decoded RGB hash independently and fail on unexpected
  blank, missing ACK, invalid chunk or extra delivery.

Local evidence is outside the checkout under `gm-blood23-evidence`.
See `base/build/evidence/native/run-PSMFz8xF` and `run-M84qJUu3`,
`diagnose-render/build/evidence/native/run-6jLetvK6` and
`log/render/receiver-recheck.diff`. The Ubuntu failure is in
`log/ubuntu/retained/evidence/native/run-JL3a4GEI` and `log/ubuntu/full`.
The [evidence verifier](../scripts/ci/integration.py) rejected this incomplete
report with exit 1. See `log/ubuntu/incomplete-control`.
Timing probes carry no qualification
credit. Keep [Mac and physical timing](../docs/architecture/display.md#physical-checks)
open even after clean [Linux runs](README.md#find-a-run).
