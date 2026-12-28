# Do the GM and player agree at the snap boundary?

[Progress](README.md) · [Q35](../docs/architecture/matrix.md#q35) · [Hand calculation](edge25.md#hand-calculation)

**The mounted GM and Linux receiver agree on the 16 × 16 Bridge.**
At fit and double zoom, x = 4.75 stays at 3. The tie at 5 moves to 7.
The [GM ruler](../pkg/gmmap/ruler.blood) leaves Hero’s caption clear.
The brush opens two rows to widths 8, 12 and 16 in ground pixels.
The receiver never gets the private Hero on Reveal.

## Reproduce

On Debian 13 x86-64 with Blood 0.0.25, use the [offscreen guide](../tests/native/README.md#private-editing-on-linux).
Use matched `849ba037` builds (release 63790566). The GM probe is built
from the named tree. In a burst the [window](../tests/gm/gesture.blood)
queues both Move events before servicing the owner. The [driver](../tests/native/gesture_window.blood)
still requires every intermediate frame in order. Check the published
frame and head before Up, one saved edit and a cold release reopen at 3.

- `83da6db0` reproduced the ruler crossing Hero. The [focused test](../pkg/gmmap/live_tests.blood)
  passed after the fix. `b41b936d` passed ten driver tests and eight
  mounted cases in `run-ko1YxGGd`. Compare D18/D19 and UX-73/77 with
  `dec28/visual/sheets/snap-{move,reveal}25b.jpg`. The 1180 × 760,
  1× captures in `snap25-{move,reveal}b/recording.mp4` use PNG write
  intervals, with no interpolated frames or native timing claim.
- `bdfa770e` also checks that no distance label accompanies a brush.
  When the stamp fills the height, the session bar still identifies Reveal.
  Both held fit comparisons matched the earlier captures byte for byte.
  `scripts/test.sh pkg/maps pkg/gmmap` passed 98 tests. All 21 mounted
  cases passed in `run-oZaDVs3v`. Checked 1,538 source hashes, the
  binaries, 176 captures, all 36 full swaps and ACKs for the eight new
  paths, plus 24 private release and reversal records.
- `scripts/test.sh --trial reveal` passed all 85 cases in `run-hXJsoflB`.
  Rechecked the [13 edge swaps, cancellations and reversals](edge-live25.md).
  See `gm-prep25/build/evidence/native` and
  `dec28/studio/edge-mounted25-{wrap7,walk7,wire7,reveal7,revealwire7}.log`.

Independent review confirmed the two annotations are mutually exclusive.
This synthetic board does not establish legibility on textured scenes.
Keep [visible Mac input and physical output](../docs/architecture/display.md#live-map-checks) open.
