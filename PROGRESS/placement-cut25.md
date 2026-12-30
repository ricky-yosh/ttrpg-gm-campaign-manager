# Who can recover a placement move after a lost reply?

[Progress](README.md) · [J2-S.11](../docs/architecture/map-access.md#scoped-map-checks) · [Watermill](../docs/architecture/map-art-checks.md#watermill-fixture)

**The original, still authorized caller recovered one receipt by CLI.**
A revoked caller and a new caller with equal grants could neither repeat
the old edit nor read that receipt. Changing the authorized retry’s payload
returned `conflict.key`.

## Reproduce the two orders

Use the [service driver](../tests/native/README.md) on Debian 13 x86-64,
Blood 0.0.25, matched dev and release from `849ba037` (release 63790566).
With test sources `b899e3bb`, run
`scripts/test.sh --trial service --case placement-cut --case access-cut --case map-art --case read-cut`.
The [new case](../tests/native/placement_cut.blood) creates only synthetic
art. Deny nine incomplete or stale scopes by both RPC and ordinary CLI.
Separately reject a malformed media grant at issuance.

- Revoke before the [final newline](../tests/native/revocation.blood).
  Expect no move at revision 10. Revoke after commit with the reply unread.
  Expect exactly one move to (30, 24) at 11.
- Keep a fresh grant active for another unread move to (34, 28). Check
  the CLI and RPC receipt, one Activity group and one Undo entry at 12.
  Reopen and check saved positions, expired bindings and empty session history.
- Keep a separate map paused with reviewed Next. Check exact Next pixels,
  unchanged Live and four lease renewals only during the paused interval.

All four service cases and 10 driver tests passed. The new case recorded
773 events, including 58 CLI calls with 37 denials and one key conflict.
See `gm-prep25/build/evidence/native/run-QHRGllVT` and
`dec28/studio/placement-cut25-{run4,proof4,driver4}.log` for 182 source
hashes, executable and event checks. These orders bracket a complete move.
Keep other operations, in-owner overlap, the open Mac window and
[physical output](../docs/architecture/gates.md) pending. Compare
[pin revocation](pin-revoke25.md) and [reader isolation](read-cut25.md).

## Integrated retest

The same four cases passed with the [Records comparison](conflict-fields25.md)
on `29c18d6d` (same tree as `8bc0299d`). See `gm-flow25/build/evidence/native/run-77Jjgsa0`
and `dec28/studio/join-compare-place25-serviceproof1.log`. The placement run
had 771 events. The 58 CLI calls again included 37 denials and one key
conflict. Both cut orders and the four paused leases were checked.
