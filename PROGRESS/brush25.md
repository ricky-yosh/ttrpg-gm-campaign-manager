# What does the GM see during Reveal?

[Progress](README.md) · [Q35](../docs/architecture/matrix.md#q35) · [GM gestures](../docs/architecture/map-checks.md#gm-gestures)

**The held brush uncovers the swept cells on the private canvas.**
Corner marks follow the clipped square [footprint](../pkg/maps/preview.blood)
to show the cells beyond the round cursor. Keep the opening faithful
to the selected cells, including the corners.
Keep the mode label, GM-only markers and draft artwork off the
[receiver](motion25.md). Only the owner renders the public result.

## Repeat the private comparison

Compare [UX-77](../docs/design/ux-live.md#ux77) with the 1600 × 1000
Briar Glen split of visible and concealed ground. Arm Reveal, move over
the bridge in twelve steps, then Escape. Check the opening, unchanged
open cells and darkening over still-covered ground, then exact restoration.

- Use a 64 × 40 mask with a 7 × 7 stamp. [Adjacent bands](../pkg/gmmap/fog_view.blood)
  use shared triangle edges. The previous translucent rectangles darkened
  a horizontal line twice every 85 pixels at this zoom.
- Repeat with a 320 × 200 mask and 35 × 35 stamp. Alternate the last
  40 columns to force 4,200 runs. The [tile path](../pkg/gmmap/fog_tiles.blood)
  updates affected images and retains working pixels only at the cursor.
  [Upload loss](../pkg/desktop/reveal_failure_tests.blood) must cancel the
  stroke and fence queued motion, even after a late Up.

## Linux offscreen

Debian 13 x86-64, Blood 0.0.25, software Vulkan at 1×, source
`5631fcfcdb174401c31e4cc304b4747b5cf82a4c`. The wrapper passed check, lint and 106 tests.
Both 17-frame runs held the cached rows and local Presenter state
unchanged. All 20,292 pixels
inside the sweep agreed. The maximum covered-patch channel difference
fell from 53 to 1 at rest and zero during Live. All 877,800 sampled map pixels returned after Escape.

Local evidence in `dec28/visual` includes `briar-reveal-after25g` and
`briar-dense-after25e` with fixtures, frames and timed MP4s. See
`visual/sheets/briar-{reveal-retake25g,dense-retake25e}.jpg`,
`checks/fog-aperture25.py` and `studio/brush-aperture25-check5.log`
under `dec28/`. These isolated draws use a prepared public basis
without an attached player. The round cursor, dark cover and label passed
independent Linux review. Repeat on Metal with an independent player
observer and under [load](../docs/architecture/map-checks.md#workload-budget).

Repeat `scripts/test.sh` with `pkg/gmmap`, `pkg/gmstyle`,
`pkg/maps/preview_tests.blood` and the `pkg/desktop` tests for reveal,
presentation, reveal failure and appearance. Compare the wrapper log
`studio/fog-view25-wrapped4.log`.

## Tile costs

On the same Linux host, time only `gmmap.resources` with Rune's
monotonic clock. Use the 4096² alternating-cell fixture in
`visual/dense-time25c.blood`. From row 64, sweep x = 63 to 87 by twos.
Check both terminal spans in one release command.

The twelve moves after first contact took a median 43.15 ms before
buffer reuse (`tile-base25c`, `ac4f1978`) and 1.92 ms after
(`tile-reuse25a`, `0d631a3f`). Another run (`tile-shade25a`,
`51469c16`) gave 2.33 ms but took 630 ms to initialize, 261 ms on
first contact and up to 45 ms on later moves. These single runs exclude
sampling, drawing, transport and player work. Cold latency remains a risk.
Repeat on the integrated build before drawing performance conclusions.
