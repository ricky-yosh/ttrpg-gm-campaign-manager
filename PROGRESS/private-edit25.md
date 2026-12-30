# Can a GM inspect a move and still finish a draft?

[Progress](README.md) · [Activity](../docs/architecture/journeys.md#j2-live-comparisons) · [Native repeat](../tests/native/README.md#visible-private-editing)

**Back returned to the same notes field at character 22.** After a
different record conflicted, the GM saw all three versions, kept the
draft and explicitly saved it. The release owner reopened at 6.

## Repeat the private walk

Run `scripts/test.sh --trial gm-offscreen --case private-editing`.
The synthetic Briar Glen [driver](../tests/native/visible.blood) uses
the owner for Linux fixture art and the ordinary CLI for five edits.
The [shared walk](../tests/gm/walk.blood) confirms Clear Activity for
the seed, opens Activity twice by search, pins it and types a note.
At 125% keep the headless backing size fixed, as on the Mac window.

- Agent move B3 → E5, unknown rename, human move E5 → F6. Require
  three rows or one per actor filter. Dismiss the comparison without
  closing Activity. Replay twice with one Map and Mill still at F6.
  Compare the full state before and after. Player off throughout.
- Check the accessible text for Old Watermill, East Ferry and North
  Bridge. No revision for comparison or resolution. Save once at 6,
  cancel close with the note still dirty, then check saved records
  after restart. This does not recover an unsaved note on restart.

## Debian 13 x86-64 · Blood 0.0.25 · release build 63790566

`c8dc571c` captured all three versions but looked outside their card
group. See `gm-flow25/build/evidence/native/run-ozTytRf2/comparison.png`.
`1c107735` passed in `run-zeZi5UzJ`. The trace checks cover 100
interactions, 32 PNGs, seven checkpoints and 298 recorded source
hashes. See `dec28/studio/private-edit25-{run5,proof5,driver5}.log`
and the ten driver tests. The earlier manifest binds only part of the
staged source. `dec28/visual/private-edit25a/recording.mp4` shows
captured steps with runner intervals, without native timing credit.

With [complete package fingerprints](trial-inputs25.md), `f967619b`
repeated private editing, Maximize, Plans and grouped Save on the
same release build. All four passed in
`gm-window25/build/evidence/native/run-BrFcmP9L`. Checked 1,532 source
hashes, 352 interactions, 101 PNGs and 28 checkpoints. Also passed
267 desktop, Map and Activity tests. See
`dec28/studio/join-focus-edit25-{walk1,walkproof1,wrap1,names1}.log`.

Compare `sheets/activity-edit25a.jpg` and `sheets/mara-conflict25a.jpg`
under the same visual directory against [UX-41 and UX-45](../docs/design/ux-activity.md).
Keep [sibling conflicts](../docs/architecture/workspace-checks.md#editors),
multi-window replay, geometry fallback, native focus and VoiceOver open.
