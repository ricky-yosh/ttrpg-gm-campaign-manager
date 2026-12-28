# Does revoking one reader end another reader’s session?

[Progress](README.md) · [History tokens](../docs/architecture/audit.md#filter-before-paging) · [J2-S.11](../docs/architecture/map-access.md#scoped-map-checks)

**Revoking A now drops A’s tokens and leaves B’s own cursor and
checkpoint usable.** With matching grants, B still cannot use A’s
tokens. The [registry](../pkg/audit/query.blood) keeps shared policy
invalidation separate. A [regression test](../pkg/audit/query_tests.blood)
checks both paths.

## Two readers, two orders

In the [service case](../tests/native/read_cut.blood) both readers page
through mixed-visibility pin history and read Harbor art. Another map
uses the same digest. Deny the twin and reject a nonzero offset
on A’s second socket. Send both JSON bodies [without the newline](../tests/native/rpc.blood)
and revoke A, or read both replies first and then revoke. Check both sockets close,
retry by CLI with proof on stdin, and finish B’s image from byte 262144.
Compare the full head, pin, Activity, stacks, reviewed Next and player.

- `2788a786` failed on B’s second page. Revocation had cleared
  every reader’s cursor. Keep `gm-prep25/build/evidence/native/run-GBCmKwYx`.
- Debian 13 x86-64, Blood 0.0.25, synthetic fixture only. Build both
  profiles from `849ba037` with one Blood job (release 63790566).
  `381e5348` adds checkpoint tests only. Run
  `scripts/test.sh --trial service --case read-cut --case access-cut --case access`
  and `scripts/test.sh --trial audit` with those binaries.
- `scripts/test.sh pkg/audit pkg/engine` passed 71/71, with two
  existing lint advisories. See `dec28/studio/read-cut25-wrap3.log`.
- All 3 service and 10 audit cases passed. In `run-bzAR7JjT` the new case
  recorded 326 events. Four of six CLI reads were denied as expected.
  While paused the sink received only two leases. `run-jKgpF6sS`
  includes 92 scoped CLI calls and the campaign and epoch checks.
  See `dec28/studio/read-cut25-{build2,run3,proof3,audit4,proof4}.log`
  for source, binary and trace checks.
- `9e3dac25` explicitly checks both raw requests contain no newline
  before [writing exactly those bytes](../tests/native/posix.c).
  `run-QTZv22vr` repeated all three service cases and the same two
  read orders. See `read-cut25-{run5,proof5,driver5}.log` for 2,693 events,
  94 source hashes and 10 passing driver tests.

The combined tree `35b51bd1` passed all seven selected service cases
on build `63790566`. `gm-window25/build/evidence/native/run-G1EEIaWc`
records the two read orders and four pin cuts. See
`dec28/studio/join-maxread25-{service1,service-proof1}.log` for
95 source hashes, 12,705 events and only lease renewals while paused
in those two cases.

These orders bracket complete requests. See the [owner boundary](paint-cut25.md)
for asynchronous paint. Keep the remaining operation comparisons,
Mac and [physical output](../docs/architecture/gates.md) open. Compare [pin edits and Undo](pin-revoke25.md).
