# How can I see a previous move on a busy Map?

[Progress](README.md) · [J2-L.8](../docs/architecture/journeys.md#j2-live-comparisons) · [Recording steps](private-edit25.md)

**Keep Mill selectable at F6.** The [Before and After outlines](../pkg/gmmap/paint.blood)
are temporary. Use two contrasting contours and text so both stand out over
roads and grass. Try alternate [caption positions](../pkg/gmmap/draw_tests.blood)
when markers coincide. When there’s no clear pair or the geometry fails,
keep the coordinates in Activity. Do not move the camera to fit them.

## Debian 13 x86-64 · Blood 0.0.25

On the synthetic Briar Glen walk, [the pixel probe](../tests/gm/walk.blood)
failed at `32a0be7d`. At 1180 × 760 the original B3 and E5 outlines almost
blended together at their edges. Compare the opposing rim samples at
`9a1dba32` and `1ae3d83f`. The minimum relative luminance contrast
rose from 1.04 to 12.87. That measures these samples only.

- `scripts/test.sh pkg/gmstyle pkg/gmmap pkg/desktop` passed 269 tests,
  including [Back and fallback](../pkg/desktop/replay_geometry_tests.blood).
- With the matched `849ba037` builds (release 63790566), run
  `scripts/test.sh --trial gm-offscreen --case private-editing` with
  `--dev` and `--release`. In `gm-flow25/build/evidence/native/run-VWC0JMzX`,
  five CLI edits and 100 interactions included Show on Map, Replay on Map and a return
  to the draft at caret 22. Checked 1,533 input hashes and 32 PNGs.
- Compare [24](../docs/design/README.md#d24) at 6.5 s with
  `dec28/visual/sheets/replay25-d24b.jpg`. See `dec28/visual/private-edit25e`
  for the recording of 32 steps, and
  `dec28/studio/replay-contrast25-{names3,bound3,rims3b}.log`.

The pinned Activity panel stays beside the map. The fixture uses a
synthetic pin and measures no native animation timing. Repeat with
Mac input, detached windows, VoiceOver and a separate audience observer.

## With the private and Live edge checks

On `e924b673`, `scripts/test.sh pkg/gmstyle pkg/maps pkg/gmmap pkg/desktop`
passed 299 tests, with 298 individual timings. Ten driver tests passed.
The editing walk passed again with 1,537 input hashes. The final replay
capture in `run-BRf5lOzt` matched `run-VWC0JMzX` byte for byte. All
85 [reveal cases](edge-live25.md) also passed in `run-bBmzdS2m` with
the same driver. See `gm-window25/build/evidence/native` and
`dec28/studio/join-replay-edge25-{names1,driver1,bound1,wire1}.log`.
