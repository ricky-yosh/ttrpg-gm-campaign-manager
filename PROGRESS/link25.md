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

**Open visual defect.** The focused label still loses contrast.
Keep the [second session](../docs/architecture/link-previews.md),
Mac keyboard, enlarged text, VoiceOver and physical checks separate.
