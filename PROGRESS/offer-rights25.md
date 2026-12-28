# Can a proposal grant authorize a direct edit?

[Progress](README.md) · [J2-R.1](../docs/architecture/record-checks.md#authority-and-the-gm-window) · [Control loss](proposal-loss25.md)

**A text offer and a direct text edit require separate rights.**
The [grants case](../tests/native/proposal_rights.blood) compares the
ordinary CLI and RPC catalog on a disposable restricted campaign. A
proposal author can submit and retry. They cannot write, decide, Apply
or publish. A second author cannot use the ID to read, replace or
withdraw. Revocation invalidates the review, closes the connection and
blocks retries. The trusted GM rejects the blocked offer. Only the
writer's explicit edit advances revision one to two. The same edit
returns its receipt once more, then fails with the old binding after
restart. The record survives.

## Debian 13 x86-64, Blood 0.0.25

- The initial trial exposed a gap in the test-only schema reader. Check
  object field counts so an empty changes object fails but an explicit
  clear passes. See the [driver regression](../tests/native/driver_tests.blood).
  All 11 driver tests passed.
- `scripts/test.sh --trial proposals --case grants --case scope` passed,
  then `scripts/test.sh --trial proposals` passed 10/10. The grants
  trace has 89 request/reply pairs and ten restricted CLI calls. On this
  host 20 inbox samples with 64 pending offers had a 3 ms p95. This
  single run gives no Mac latency guarantee.
- `gm-prep25/build/evidence/native/run-{v3zTot3q,MdzqCzDL}` recorded a
  dirty `1e65dd66`. Rechecked all 99 driver inputs against `6d37a5e1`,
  five binaries, driver, release manifest and traces. Matched products
  `849ba037`, release 63790566. See
  `dec28/studio/offer-rights25-{driver5,check5,checkfull5}.log`.

## Can a revoked reader reuse a comparison?

[Engine tests](../pkg/engine/proposals_tests.blood) keep GM control but
replace the data session after review. Losing write access, one field
or a linked read invalidates the old action even after rights return.
Fresh review permits one Save. Retrying returns the same receipt.
With 17 visible and one hidden offer, replacing the hidden offer changes
neither the hint nor the visible continuation. The continuation works
once and expires on data loss.

Debian 13 x86-64, Blood 0.0.25, `1f3b88ab`. `scripts/test.sh pkg/engine`
passed 62/62 standard native tests. Matched every name and timing in
`dec28/studio/review-gates25-{wrap4,names4}.log`. Extended map tests
are separate. J2-R.1 remains pending for revocation before delivery
and the [continuity boundary](../docs/architecture/audit.md#filter-before-paging).

## One quota across clients

The [capacity trial](../tests/native/proposals.blood) keeps a local RPC
client open. New CLI processes retrieve and retry the same receipt,
but cannot get a seventeenth slot. Denial leaves no receipt. Three more
authors fill the campaign. After withdrawal another author fills the
freed slot. An authorized local retry survives owner restart.

On `791d77a3` with the same matched products and Linux host, rerun
`scripts/test.sh --trial proposals --case capacity --case lifecycle`,
then all proposals. Runs `4ZmdulZe` and `3OkgTNN0` passed 2/2 and
10/10. Each had 64 serial successful submissions on attached RPC
connections (p95 7 and 6 ms), and 20 first-page reads at capacity
(p95 3 ms each). Excludes CLI launch and retries. No concurrent
last-slot or Mac timing claim. Rechecked 99 inputs, binaries, driver,
manifest and trace under `dec28/studio/author-window25-check*.log`.
All 11 driver tests passed.
