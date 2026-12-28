# What survives a revoked pin grant?

[Progress](README.md) · [Q14](queue.md#q14) · [J2-S.11](../docs/architecture/map-access.md#scoped-map-checks)

**A revoked caller cannot recover a receipt or apply another change.**
The [probe](../tests/native/revocation.blood) uses four ordinary socket
requests against a restricted lab owner. Withhold the newline until
after revocation, or commit first, observe the revision separately as GM
and revoke before reading the reply. Repeat for Undo.

| Cut | Pin move | Undo |
| --- | --- | --- |
| Revoke before the delimiter | No receipt, still at 1 | No receipt, still at 3 |
| Commit before revoke | One change at 2 | One reversal at 5 |

After each cut compare the complete pin, revision, Activity keys and
stacks. Retry the same key and a changed request through the ordinary
CLI with proof on stdin. Compare denial for a new caller on the two
committed keys. Reopen at 5 with empty stacks and unchanged Activity.
Reject the old proofs, including a grant left active until shutdown.

## Debian 13 x86-64

With Blood 0.0.25, driver `14136f4b` and [matched products](joined25.md#build-identity),
`scripts/test.sh --trial service --case access-cut --case access` passed on
disposable maps. In `gm-flow25/build/evidence/native/run-I4yJW9eL` the
new case recorded 368 events and 39 CLI calls, including 33 access
denials. From review of Next to explicit Stop, the paused sink saw six
lease renewals only. The private preview bytes still matched B. The
single swap showed A. See `dec28/studio/cut25-{run3,driver3,proof3b}`
for the trace check, six artifacts, driver and 92 source hashes.

This fixes the order at the wire boundary. A cut **inside** an owner
operation, [page and chunk reads](read-cut25.md), other operation
families and the [mounted Mac checks](../docs/architecture/map-access.md#scoped-map-checks)
remain separate. The lab sink gives no physical projector credit.

## Copy-only restore

The original and restored pins start at version 5. Require different
package identities, the same campaign and different epochs. No former
grant, receipt or history crosses into the copy. Submit the four prior
requests with fresh authority. Even a **new** key and matching guards
must fail with the old epoch. Change just the epoch, commit once on the
copy and retry through direct RPC. Check revision 6 and the same receipt.
Compare the original and backup file hashes before reopening the source at 5.

At `c112e0ac` the lab refused a non-fixture path. Keep the fixed path
check and allocate a separate private root for the copy. At `04fd7600`
with matched `849ba037` builds (release 63790566) run
`scripts/test.sh --trial service --case access-cut --case stroke-fork`
with those `--dev` and `--release` directories. Both passed on Debian 13
x86-64, Blood 0.0.25. Ten driver tests passed. In the pin case 60 scoped
CLI calls included 53 access denials. The paused interval still had only
six leases. The [terrain copy](../tests/native/stroke_fork.blood)
retained the expected 34 tile digests across 13 Undo and Redo pairs.
See `gm-qual25/build/evidence/native/run-poBKzb7G` and
`dec28/studio/epoch-cut25-{run2,driver2,proof2}.log` for the checks
against 182 inputs, binaries and 2,922 events.
