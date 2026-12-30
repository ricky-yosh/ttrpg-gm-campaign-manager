# Can a private layer change a reviewed Watermill?

[Progress](README.md) · [Q54](../docs/architecture/matrix.md#q54) · [J3-M.3](../docs/architecture/map-art-checks.md#player-pixels)

**The two Linux receivers got the same two frames.** The
[trial](../tests/native/mill_public.blood) starts with a 2 × 2 blue
clue. Run `scripts/test.sh --trial reveal --case J3-M.3` with
[matched products](../tests/native/README.md). Use two disposable
campaigns and keep public input off.

- Import a white base, red mill, blue road and private artwork. Change
  the private name, position, order, source and lock. Show that drawing
  and hide the eligible mill in the GM view. The explicit public
  selection still puts red above blue. Moving the private drawing
  leaves the review valid. Locking the included drawing invalidates it.
- Reverse public order. Reject promotion both before and after Undo.
  Assert all saved rows and versions after reorder, guarded Undo and
  retry. The data channel cannot reverse a GM decision. Missing review
  of the current head also fails.
- Moving red withdraws its eligibility. Only blue can be staged until
  fresh approval. Review again. Publish while running or Resume while
  paused. Compare the [complete preview and wire](../tests/native/present.blood)
  with a hand-built 256 × 128 plane, including opaque blue fog.
  Require one replacement swap, its acknowledgement and a final blank.

## Linux observations

Debian 13 x86-64, Blood 0.0.25, owner products
[26fee729](joined25.md). In `gm-qual25/build/evidence/native/run-170FccMY`,
the manifest records `e6eda0f8-dirty`. All 81 recorded source hashes
match jj snapshot `bc8c6411`. The driver, five binaries, release manifest
and 1,524 events matched. A separate coordinate oracle checked both
wire frames, every swap, fence and acknowledgement. All six review
digests and dimensions and both public frames matched across campaigns,
apart from generation and lease deadlines. The pause fence did not redraw.

Keep `dec28/studio/mill-private25-` logs `try1` through `try6`,
`driver2`, `confirm4`, `reveal1` and `confirm5`. Check, lint and ten
driver tests passed. The identical driver passed all 64 reveal cases in
`run-MiPSXayJ`. Both Mac-only entry points refused Linux. Early attempts caught string assembly,
the distinction between Live and static fog, and both Undo denials.
The last run includes the independent review correction for row equality.
Repeat on macOS. Check [actual projector routing](../docs/architecture/display.md)
separately. See [PNG overlap and restore](overlap25.md) for alpha.
