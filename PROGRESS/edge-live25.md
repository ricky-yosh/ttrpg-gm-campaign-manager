# Can an approved stroke cross a cell boundary?

[Progress](README.md) · [Live checks](../docs/architecture/live-checks.md#approved-motion) · [Private comparison](edge25.md)

**Keep the pointer, snapped position and entire brush inside the reviewed
bounds.** The [two zooms](../pkg/gmmap/live_tests.blood) feed the GM input
handler. A separate [real owner and receiver](../tests/native/edge_live.blood)
use the same 16 × 16 Bridge and a hand-calculated RGB oracle.

- Move from (3, 3). At x = 4.75 the snapped x is still 3. At x = 5 the
  token jumps to 7 with a four-unit ruler. Release removes the ruler.
  Restrict the grant to column 0 and even 4.75 must cancel.
- Reveal two rows through columns 1, 2 and 3 in turn. Only ground
  appears. Withhold the lower right corner and the third sample must
  cancel and restore the initial frame. No partial stroke survives.
- Check all 256 pixels at each swap, including unchanged pixels. Until
  release the committed frame and history stay fixed. One release
  creates one undo group. Repeating release fails. Private Undo, Redo
  and their retries leave the published frame intact.

## Debian 13 x86-64, Blood 0.0.25

At `3d0d0422`, `scripts/test.sh pkg/maps pkg/gmmap` passed 97 tests and
the [trial driver](../tests/native/README.md) passed 10. With matched
`849ba037` builds (release 63790566), run `scripts/test.sh --trial reveal`
with `--dev` and `--release` pointing at those builds. Select
`J3-V.1-edge`, `J3-V.2-edge` and both `-cut` variants for a focused run.

All four passed in `run-UXQAIIs9`, then all 85 in `run-aQY09IR5`.
Rechecked 99 inputs, the binaries and all 13 swaps and acknowledgements
across those four cases in both traces. See `gm-prep25/build/evidence/native`
and `dec28/studio/edge-live25-{wrap3,driver3,all3,wireall3}.log`.
See the [mounted Live repeat](edge-mounted25.md). Native Mac input
and the physical display still require their own checks.
