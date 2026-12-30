# Where does focus go after Open?

[Progress](README.md) · [Linked previews](../docs/architecture/record-checks.md#preview-a-saved-link) · [Return to the draft](read-card25.md#open-the-parked-draft)

**Keyboard Open lands on Back. Pointer Open updates the tab without
moving keyboard focus to Back.** The [read completion](../pkg/desktop/preview.blood)
binds the editor to Mara on either route. It consumes one focus request
only for a keyboard activation that kept the same trigger and private host.

## Debian 13, Blood 0.0.25, synthetic Records

At `3ac9430f` the old walk needed 22 Tabs. After focus was repaired,
a pointer visit could still leave the generic Records title. Compare
`gm-flow25/build/evidence/native/run-{CcoEjKj4,TR5ZE64s,boE7ogDz}`
in order. The last visit used adapter `b0d78a66` with matched
`849ba037` products (release 63790566). Repeat with
`scripts/test.sh --trial gm-offscreen --case link-return --case record-review`.

- [Open and Back](../tests/gm/records.blood) passed 30 actions and nine
  frames. Shift-Tab then Tab returned to Back. Both openings named Mara.
  Both returns restored the source link selection and two unsaved drafts.
  Only the seed remained on disk. The pointer return matched the prior
  return pixel for pixel.
- The second walk passed 62 actions and 22 frames, including the mill and
  thread in *The Last Ferry*, a sibling draft and one explicit acceptance.
  The owner reopened at revision three. The two suites bound 1,537 source
  files. `scripts/test.sh pkg/gmforms pkg/desktop` passed 273/273.
- See `dec28/studio/visit-focus25-{proof3,names3}.log` and
  `dec28/visual/visit-pixels25d.log`. The latter separates whole PNG
  hashes from the 200 × 34 RGB tab samples. Compare the 1× 1180 × 760
  Rune captures in `visual/sheets/visit-{focus25b,target25b,card25b}.jpg`
  and `visual/sheets/visit-{mill,thread}-25b.jpg` with [29](../docs/design/README.md#d29).

These are offscreen results for a single editor. Check scroll position,
other hosts, focus rings and VoiceOver on [Mac](../tests/native/README.md#visible-private-editing).
