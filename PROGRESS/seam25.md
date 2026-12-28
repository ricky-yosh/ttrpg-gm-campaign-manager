# Can private paint cross a public tile edge?

[Progress](README.md) · [Q55](../docs/architecture/matrix.md#q55) · [J3-M.4](../docs/architecture/map-art-checks.md#player-pixels)

**An opaque overpaint still carried a private contributor after reopen.**
The owner refused clearance. Erasing both tiles and repainting from the
approved strip produced identical saved pixels with different provenance.
A new clearance, review and Resume were required.

Run `scripts/test.sh --trial reveal --case J3-M.4` with the
[matched products](../tests/native/README.md). The [eight trials](../tests/native/seam_public.blood)
use disposable maps with no markers. Change one variable at a time
when interpreting the following comparisons.

- Repeat the [tile-edge stroke](../docs/architecture/terrain.md#one-footprint-at-every-zoom).
  Compare the complete 256 × 128 preview, then the received frame.
  Use an opaque strip under fog, a transparent PNG in the open, then
  that PNG under fog. Swap magenta private paint for yellow and switch
  from Publish to paused Resume. Require the same three public results.
- Erase during review. Refuse the old decision, even though repainting
  produces the same digest. Require the saved head and all four tile
  hashes through reopen. Attempting to include the private layer fails.
- Separately erase one texel over ground without public clearance.
  Even a freshly approved upper leaf cannot expose it. Keep the prior
  frame and send no replacement.

## Linux evidence

Debian 13 x86-64, Blood 0.0.25, [owner products](joined25.md) at
`26fee729`. The manifests record `f9367376-dirty`. The focused run
`run-pTBQiyE9` has 82 matching source hashes and 2,909 events. All
72 reveal cases passed in `run-TiwoJzYv` with 85 hashes and 20,873
events. Both match jj snapshot `b252e2b6`, the same driver, five binaries
and the release manifest. Check, lint and 10 driver tests passed.

Keep `gm-qual25/build/evidence/native`, `dec28/studio/terrain-seam25-`
logs `try4`, `driver1`, `reveal1`, `confirm1` and `confirm2`. The separate
`verify-seam25a.py` oracle recomputed coverage and blending, compared
complete previews and wire fields apart from generation and deadlines,
and checked each swap, acknowledgement, Pause fence and final blank.
At (127,9) it found green for the strip and RGB8 (188,0,187) for PNG.
Fog covered the changed samples beyond x = 127.

Keep publication races, display loss, [visible editing](../docs/architecture/map-art-checks.md#visible-map-editing),
macOS and projector checks open. See [layer ordering](layers25.md) and
[restoring transparent sources](overlap25.md).
