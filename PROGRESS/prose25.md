# Can I keep writing while resizing a split?

[Progress](README.md) · [UX-29](../docs/design/ux-editors.md#ux29) · [J2-U.7](../docs/architecture/workspace-checks.md#editors)

**The draft and selection survived the resize.** [Edit](edit-page25.md)
now uses the same paragraph leads and body type as Read. Whitespace
separates paragraphs. The [native field](../pkg/gmstyle/controls.blood)
keeps its identity, keyboard actions and accessible name. A lead is
ordinary private text. The session stores no additional structure.

## Debian 13 x86-64, Blood 0.0.25, d740132d

- `scripts/test.sh pkg/gmforms pkg/gmstyle` passed 95/95. Logs
  `dec28/studio/prose25-wrap2` and `prose25-names2` include the
  [paragraph and whitespace checks](../pkg/gmforms/prep_tests.blood).
  Placement still draws a size advisory.
- In a disposable offscreen Rune runner, select the typed period
  after “At the mill” and start marked text. With Map beside the
  session, resize from 1600 down to 940, up to 1840 and back. At
  ten resize steps check the field, both selection endpoints (12 and 11),
  marked range, draft and map center. Check the full bookmark on each
  return to 1600 with the same session strip. A comparison across
  different strip heights had failed. The viewport is part of the
  bookmark. [Paused Live and reviewed Next](../pkg/desktop/appearance_tests.blood)
  kept their pixels with no delivery. Cancel composition and read the
  draft. The separate full-page run kept endpoints 42 and 41 during
  Japanese composition. Neither recording saves.
- `dec28/visual/verify-prose25d.log` matched both fixtures, 513 app
  and 758 SDK sources per run, 48 image hashes and two 17-frame
  recordings. See `session-page25j` and `split-ime25d` for inputs,
  fixture, capture times and `recording.mp4`. Use `sheets/split-read25d.jpg` for
  paused Live. It replaces the mislabeled 25a sheet made from a
  pre-Pause frame. The split clip pads
  unused width in teal at 1×. No frame rate claim.

## Review

The map remains usable alongside the page. Headings and prose agree
across modes. The [reference](../docs/design/ui-images/editors/v3-30-narrow-session-note.png)
shows a resting session. Dirty controls and Pause remain available.
In `sheets/split-draft25d.jpg` a long Edit row clips at narrow width.
Resolve that before signing off. Repeat with native input, VoiceOver
and the other [adaptive states](../docs/architecture/workspace-checks.md#editors)
on Mac. Linux captures supply no physical display evidence.
