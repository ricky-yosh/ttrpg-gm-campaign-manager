# Do placements stay independent when they share a source?

[Progress](README.md) · [Q54](queue.md#q54) · [J1-M.10](../docs/architecture/map-art-checks.md#watermill-fixture) · [Nested Watermill](nested-market25.md)

**Moving a copy left the original, a second map and a second campaign intact.**
This is a Linux CLI and storage check. J1-M.10 remains open for the full
visual, hit-target and permissions comparison.

## Repeat the synthetic case

Run `scripts/test.sh --trial media --case asset-uses` on matched builds.
The [trial](../tests/native/asset_uses.blood) uses the [Watermill seed](../tests/native/mill_window.blood).
The import files are removed after admission.

1. Place the same red image at (8,8) and (80,40) on Mill and (32,48)
   on Shore. Repeat both maps using identical row IDs in an independent
   campaign. Require distinct campaign and epoch IDs.
2. Move the copy to (85,44), transfer it to a different leaf, hide the leaf,
   Undo, Redo and reopen. Compare complete row bodies and versions,
   including incoming link guards. Check the changed IDs in receipts and
   retry the commands. Detaching while hidden must fail without a receipt
   or state change.
3. Show the leaf, detach the copy, collect and Undo. Restart both release
   owners. Compare all three original media payloads and asset hashes.
   Require empty reversal stacks and the exact saved state at revisions
   22 and 14. The closed second package must not change during the first
   campaign's edits.

## Evidence

Passed on Debian 13 x86-64-v3, Blood 0.0.26. Used the [matched products](joined26.md)
at `d830f6f2` (build 87671215) and driver source `02ddc75d`.
Run `run-V588wjh0` bound 102 source inputs, five artifacts and driver
`9dd92bcf`. See `copies3-check.log`, `copies3.log` and
`copies3-bound.log` under `../dev-evidence/dec29/blood26/joined/`.
Scoped authorizations, crash recovery and boundary-sized reversals have
[separate checks](../docs/architecture/map-art-checks.md#watermill-fixture).
