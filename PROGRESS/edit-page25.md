# Does Edit keep the session in place?

[Progress](README.md) · [Read](session-page25.md) · [D31](../docs/design/README.md#d31)

**Edit keeps the page open.** Read and Edit share a heading, toolbar
and linked records. The [form](../pkg/gmforms/record.blood) remembers
its mode. Returning to the directory is explicit. Delete suspends
the fields until Cancel or Save. Encounter initiative still returns
to the regular form.

## Reproduce on Debian 13

Use Blood 0.0.25 x86-64 and synthetic data. Logs below start with
`dec28/studio/sheet-edit25-`.

- `scripts/test.sh pkg/gmforms pkg/gmstyle` passed 95/95 at
  `3d9b78bf` (`wrap3`, names and hashes in `names4`). Lint advises on
  the existing 100-byte [Placement](../pkg/gmforms/link_card.blood).
  The [tests](../pkg/gmforms/prep_tests.blood) check a stable header,
  keyboard focus, draft, late preview, marked text and Delete/Cancel.
  J1-G.4 returns from initiative, scrolls to both inputs and checks
  the pending turn, condition and statistics before Save. Earlier
  checks mistook a shared turn indicator for a mode indicator and
  expected an offscreen field to be actionable without scrolling.
- At `86728178` run `scripts/test.sh --trial gm-offscreen --case record-review`
  with [matched processes](joined25.md). The release owner reopened
  at revision 3. Both selection endpoints in Dawn returned to 16.
  `window-proof1` matched 277 sources, six binaries, driver, release
  manifest and 197 events with 21 captures in `gm-prep25`
  (`run-97KvUOrP`). The later change is confined to the initiative test.
- Compare `dec28/visual/sheets/session-{read,edit}25e.jpg` with the
  17 frames in `session-page25e/recording.mp4`. These are earlier
  offscreen captures at `6c843d45`. The directory no longer moves the
  prose. The tinted edit area and repeated labels still compete with it.

## Joined run

With the [puzzle return](puzzle-return25.md) at `b9068616`,
`dec28/studio/page-return25-wrap1` passed 166/166 Records, style, host
and puzzle checks. `page-return25-names1` records targets, names and hashes.
Run `gm-offscreen` with one `--case` per name for `record-review`,
`portrait-private`, `portrait-live` and `held-style`. All four passed in
`gm-window25/build/evidence/native/run-nDTTavnH`. The
`page-return25-window-proof1` check matched 285 sources, the driver, six
binaries, the release manifest and 512 events. The run kept 44 PNGs.

Keep [linked Save and encounter Save](../docs/architecture/journeys.md#j1-mac-editing),
[Mac keyboard and VoiceOver](../docs/architecture/record-checks.md),
[reflow](../docs/architecture/workspace-checks.md#editors) and physical
display qualification open.
