# Can a finished raster outlive its grant?

[Progress](README.md) · [J2-S.11](../docs/architecture/map-access.md#scoped-map-checks) · [Paint oracle](../docs/architecture/map-art-checks.md#stroke-oracle)

**The owner rejects a revoked result even for another caller with the same
grants.** The [owner loop](../pkg/runtime/owner.blood) serializes complete
requests. A page, part or inverse can run before or after revocation.
A terrain raster can still be computing while a revoke is handled. The
loop drops results for a dead connection. The [engine](../pkg/engine/terrain.blood)
also checks the principal when consuming the result.

## Check both orders

On Debian 13 x86-64 with Blood 0.0.25, run
`scripts/test.sh pkg/engine pkg/runtime`. In `ddaa28e8` all 72 standard
tests passed, with three existing lint advisories. The [two new tests](../pkg/engine/paint_revocation_tests.blood)
use disposable synthetic packages and real journals. See
`dec28/studio/paint-cut25-{wrap6,names6b}.log`. The two extended
workloads run separately under [integration](../tests/native/README.md).

- Capture a two-tile job and withdraw its connection and author. Complete
  the raster. Neither the old nor a new grantee may install the result.
  Compare rows, head, journal, receipts, both stacks and output.
- Let the new painter compute and commit it. Retry and read the receipt.
  Withdraw access before or after Undo. Require explicit denials for
  each retry and no extra write.
- Withdraw one of two uploaders before or after its final part. Remove its
  partial bytes and admission proof. The second caller must finish its
  own upload before importing the same digest once.

This deliberately offers a late result to the engine. It does not schedule
a real worker inside the IPC loop. Compare the separate ordinary CLI
checks for [pins and Undo](pin-revoke25.md), [pages and chunks](read-cut25.md)
and [placements](placement-cut25.md). Keep the full per-operation comparison,
Mac and projector checks open.
