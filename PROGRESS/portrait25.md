# What did Show portrait show privately?

[Progress](README.md) · [Q61](../docs/architecture/matrix.md#q61) · [J3-V.6](../docs/architecture/live-checks.md#introduce-an-npc)

**Every fresh preview started image-only.** The
[mounted GM](../tests/gm/portrait.blood) used the actual Records
control with output off. Public alias, Escape, Enter, public name,
Escape and another click covered both opt-ins and the anonymous reset.
Each Escape dismissed the card and returned focus to the button.
Stage was absent. The receiver saw only the shutdown blank.

## Replay

Use [portrait-private](../tests/native/README.md#private-editing-on-linux)
on Debian 13 x86-64 with Blood 0.0.25, Rune at 1× and the
[paired builds](joined25.md). The [driver](../tests/native/portrait_window.blood)
seeds a one-pixel synthetic portrait with a distinct private title,
public name and alias. Require three independent 960 × 600
[plane fingerprints](../tests/native/portrait_oracle.blood), matching
margins and glyph samples from the composited GM window, and unchanged
rows, revision, Activity and history even after release reopen.

Tree `8362c480` passed 1/1 at 1180 × 760 in
`gm-prep25/build/evidence/native/run-0cyi8fuD`. See
`dev-evidence/dec28/studio/portrait25-{window4,confirm2,driver1}.log`
for 260 hashed inputs, six binaries plus driver, 105 events, eight
screenshots and 10/10 driver tests. The corrected external checker
excludes one-character replacement literals from its glyph masks.
It compared five preview crops, checking exact flat pixels and bounding
interpolated edges. The earlier `eb41b529` probe checked digests without
reading the composited surface.

## Combined check

On `c1c7ed1d` the same preview and the six
[mounted gestures](reveal25.md) passed 7/7. The trace checker verified
266 recorded source files, the six binaries and driver, 1,255 events and 60
GM captures including the five preview crops. See
`gm-qual25/build/evidence/native/run-mUpugC7w` and
`records-live25-{window1,confirm1}.log` alongside the files above.

Separately `01ad1d04` passed `render --case portraits` against the
paired owner and receiver (`gm-prep25/build/evidence/native/run-HnFhzDrZ`,
`portrait25-planes2.log`). That run covered publication, invalidation and
deliberate map return through the trusted process adapter.

See [the joined run](interrupt25.md#joined-records-and-reveal) and
[private portrait sizing and Edit](identity25.md).

## Still open

Compare [UX-81](../docs/design/ux-live.md#ux81) with actual portrait art.
The flat fixture cannot establish fidelity. The separate
[receiver trial](../tests/native/portrait.blood) covers publication and
return. Repeat these actions from the GM over a live map, including
reduced motion, visible focus on macOS, VoiceOver and the
[physical audience](../docs/architecture/display.md#live-map-checks).
