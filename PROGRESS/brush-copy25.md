# What survives a change of brush texture?

[Progress](README.md) · [Q55 and J1-M.13](../docs/architecture/map-art-checks.md#stroke-oracle) · [Stroke oracle](stroke25.md)

**The replacement changes only new work in the restored copy.**
The [test](../tests/native/stroke_fork.blood) uses two independently created
disposable campaigns with identical record keys and strip pixels.
Restore a backup of the first into a third package. Require a new epoch
and the original campaign ID. Each lab owner checks a separate fixed
`fixture.campaign` path. Keep the originals and backup closed during edits.

## Reproduce

Run `scripts/test.sh --trial service --case stroke-fork` with
[matched products](joined25.md). On Debian 13 x86-64 with Blood 0.0.25,
`06858b81` passed in `gm-qual25/build/evidence/native/run-NMzQhOOh`.

- Start both leaves with the same three-color strip. Remove the input
  files after each upload. Admit a blue replacement. Keep the existing
  tile and source references unchanged until painting the left leaf.
- The scoped CLI painted at revision 20. GM data saved a private note
  at 21. The brush caller could neither read nor reverse it. Undo at 22
  and Redo at 23 preserved every unrelated row. Erase, reverse and
  reapply. Check the saved bytes and all row versions on cold reopen.
- The restored copy reached 26. Both originals stayed at 16. Compare
  file hashes, modes, timestamps and inodes before reopening either.
  All four restricted reopens denied the old binding, denied the old
  proof with current identifiers and had no active grants.
- Keep `dec28/studio/stroke-fork25-first5` and `confirm5`. The verifier
  matched 86 sources, six binaries plus driver, release manifest and
  2,414 events. It recalculated 34 digests across 557,056 texels, including
  the untouched right leaf and both independent campaigns.

The full service run `run-z8ApgmzD` passed 14/14 on that same tree.
Both independent raster checks passed on the 13,021-event trace.
Keep `stroke-fork25-service1` and `stroke-fork25-combined1` and `2`.
Native driver check, lint and 10 tests passed (`stroke-fork25-driver1`).
The Mac-only host guards declined this Linux host.

The first fixture tried to select an arbitrary lab path. Later attempts
omitted the private note's default fields and the generated link guards
from comparison. The final checks include both. A restore alone did not
establish isolation across campaign identities.

Repeat on Mac. Fault injection, invalid input and work limits, concurrent
updates, multipart recovery and full [access coverage](../docs/architecture/map-access.md#scoped-map-checks)
remain separate checks.
