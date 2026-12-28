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
operation, concurrent page and chunk reads, a new epoch, other operation
families and the [mounted Mac checks](../docs/architecture/map-access.md#scoped-map-checks)
remain separate. The lab sink gives no physical projector credit.
