# Can a drawing move inside a nested group?

[Progress](README.md) · [Watermill](../docs/architecture/map-art-checks.md#watermill-fixture) · [Permissions](../docs/architecture/map-access.md#scoped-map-checks)

**Moving an unlocked group keeps its drawings in map coordinates.**
The [driver](../tests/native/map_art.blood) places Courtyard inside
Buildings. It refuses a transfer under a lock and rejects a request
prepared before a lock and unlock. A fresh transfer moves the red
drawing between leaves. Reordering Courtyard twice, transferring back
and ungrouping restores the initial rows. Compare every row, including
Roads, the fog, pin and token. Red stays at (8, 8).

## Linux service check

On Debian 13 x86-64, Blood 0.0.25, `scripts/test.sh --trial service
--case map-art --case placement-cut` passed 2/2. The nested sequence
took revisions 53–76, one edit, Undo and Redo for each of eight actions.
The map case checked 42 scoped actions, a two-writer race, a disposable
restore and reopen at revision 128. The placement case reopened at 12
after one successful retry.

Run `gm-prep25/build/evidence/native/run-GRzSYZyk` recorded dirty
`cd41b7b4`. Rechecked 188 inputs against `8a800157`, six artifacts,
driver, release manifest and 6,118 events. The selected products were
from `849ba037`, release 63790566. All 11 driver tests passed. See
`dec28/studio/{mill-nest25-svc2,nest29-proof2b,nest29-driver2}.log`.
The first run's event miscounted the actions. The corrected event
records the measured head before and after the sequence.

The [joined run](inspect29.md#what-passed-together) repeated both cases in
`gm-join25/build/evidence/native/run-r831Pr5f`.

J1-M.10–11 and J2-S.11 remain open. A later [independent copy trial](asset-uses26.md)
uses two maps and a second synthetic campaign. Compare gesture hit tests,
recovery, reversal rights and the [mounted checks](layers25.md) separately.
