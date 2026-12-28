# Can the linked preview leave the caret line readable?

[Progress](README.md) · [Link previews](../docs/architecture/link-previews.md) · [Q56](../docs/architecture/matrix.md#q56) · [J2-C.2](../docs/architecture/record-checks.md#preview-a-saved-link)

**Protect both the link and the saved line.** Tab gives the link
focus. Resolve the editor’s [saved input](../pkg/gmforms/text.blood)
within its original pane. Use the visible part of that line and the
current focus ring to [choose a side](../pkg/gmforms/link_card.blood).
Keep a continuous path from the link onto the card.

## Repeat in Records

Run [record-review](../tests/native/README.md#visible-private-editing)
with the [paired builds](joined25.md). On Debian 13 x86-64, Blood
0.0.25, Rune offscreen at 1180 × 760 and 1×, the original keyboard
card covered “dawn”. `16a7ffe6` failed on that intersection. The
driver saw a closed stream. Reusing the same binaries identified
`probe.link-overlap-record-key-card` in the window.

On `f051306e` the card cleared the note and trigger. Crossed the gap,
held the pointer over the card for 473 ms, then dismissed. Tab and
Escape kept the link focused. Both note selection endpoints stayed
at 22. Matched 273 source files, driver, six binaries, 162 events
and 14 captures. Check, lint and 57 selected app tests and ten driver tests passed.

See `gm-prep25/build/evidence/native/run-{JVYdjkPB,geWPUR0Z}`,
`dec28/studio/note-placement25-{red1,window1,confirm1,tests1,driver1}.log`,
`note-placement25-red1-diag.trace` and
`dec28/visual/sheets/preview29-placement25a.jpg`.

## Keyboard contrast

Rune can draw focused text in light ink without painting a text leaf’s
background. `7e4df3bf` failed the [mounted ink check](../tests/gm/walk.blood).
The reused binary reported `probe.link-ink`. Giving every link a clickable
container fixed the fill but lost the accessible name when a description
was present. Two of 104 checks failed on `8533ec8c`.

Use a [named button](../pkg/gmstyle/controls.blood) with a decorative label
to measure wrapped text. Preserve its native title when the preview
description changes. Check unavailable links for disabled semantics,
no action and no title leakage. Other wrapping actions paint their own
surface. Verify normal, hover and pressed contrast in both themes.

On `1540c78c` the [same walk](../tests/gm/records.blood) passed in
`gm-prep25/build/evidence/native/run-eHfSrisB`. Checked 273 sources,
six binaries, driver, 162 events and 14 screenshots. The card held for
600 ms across pointer travel. Tab and Escape preserved the link and the
note selection at byte 22. See `dec28/studio/link-ink25-` logs `red1`,
`diag1.trace`, `bound1`, `bound2`, `window1` and `confirm1`.
Compare `dec28/visual/sheets/preview29-{key-ink25b,return-ink25}.jpg`.
The wrapper passed check, lint and 153/153 app cases in `bound3`.
Independent review confirmed the text and noted the card can overlap
an inactive public field. The active line and trigger stay clear.

Keep the [second session](../docs/architecture/link-previews.md),
Mac keyboard, enlarged text, VoiceOver and physical checks separate.

## Keyboard outline

Rune paints its focus ring from the window palette. The default dark
window drew an almost white ring on the light sheet. Choose the
[light palette](../pkg/gmstyle/theme.blood) for private windows and
keep screen sharing private. Player windows keep their own palette.

On `ea36f6f1` the same record walk passed in
`gm-prep25/build/evidence/native/run-9wsk2RaM`. For Tab and Escape
require visible focus on Mara and at least 150 of 160 sampled columns
above the label at 3:1 against the page. Before and after closing
the card, all 160 passed at 4.04:1. The earlier capture measured
1.06:1. This checks one edge at 1×. Repeat on the native display.

Independent review compared the [launcher](sea-glass25.md), the
400 × 420 [detached editor](windows25.md) at 150% text and the
linked card. See `dec28/visual/chooser-ring25a`, `private-host-ring25a`
and `sheets/preview29-ring25b.jpg`. The wrapper passed check, lint
and 89 tests. See `dec28/studio/focus-ink25-` logs `bound1`,
`window1`, `confirm1` and `contrast1`.
