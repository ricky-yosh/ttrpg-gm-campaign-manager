# Does initiative commit one guarded turn?

[Progress](README.md) · [Q05](queue.md#q05) · [J1-G.4](../docs/architecture/journeys.md#j1-mac-editing)

**One Save committed the reordered encounter and the new token
backlink.** The [mounted editor](../tests/gm/initiative_walk.blood)
kept Ash current during reorder. Its picker excluded the wrong map
and the wrong actor. Add Slowed, advance to River and keep Prone.
The compact list omits private statistics. The [owner check](../tests/native/initiative_walk.blood)
verified both statistics in the saved record.

## Repeat on disposable data

Blood 0.0.25, Debian 13 x86-64. Use the [matched build](joined25.md#build-identity),
adapter `a347428e` and `scripts/test.sh --trial`. Look under
`gm-flow25/build/evidence/native` and `dec28/studio/initiative25-`.

- `gm-offscreen --case initiative` passed (`run4`, `run-XRbvIfV7`).
  The logical state stayed unchanged until Save at revision 2.
  Rename Ash via CLI at 3. Save on the next draft became unavailable,
  the draft stayed intact and reopening returned the saved turn.
  `proof4` matched 285 source hashes, six binaries, driver, release
  manifest, 138 events and ten captures. `driver4` passed 10/10.
- Run `campaign` with one `--case` each for `J1-S.4-commit`,
  `J1-S.4-undo` and `J1-S.4-redo`. All three passed (`guard5`,
  `run-bagOP8jT`). `guard-proof5` checked 771 events including three
  wrong-map refusals. The [editor check](../pkg/gmforms/prep_tests.blood)
  at `0e074f64` also rejects the wrong token with unchanged drafts,
  cursor and assignment. Native tests passed 14/14 (`token5`).
- Earlier runs looked below the scroll area, compared UTF-8 with a
  lossy speech simulator and assumed Save would close initiative.
  Check both compact labels from the actual accessibility tree.

On an awake Mac repeat `gm-visible --case initiative` and compare
[UX-31](../docs/design/ux-editors.md#ux31). The Linux player was off.
No visible Mac, VoiceOver or player privacy qualification follows.
