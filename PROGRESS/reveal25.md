# What did the mounted Reveal gesture send?

[Progress](README.md) · [Q60](../docs/architecture/matrix.md#q60) · [J3-V.2](../docs/architecture/live-checks.md#approved-motion)

**The receiver acknowledged three newly exposed cells before release.** This Linux test
approves fog alone on a disposable 4 × 4 bridge. The GM selects a token
but does not authorize it. Neither the token nor a hidden trap at (1,1)
may appear, even in the maximum exposure.

## Repeat the gesture

Use [the mounted GM](../tests/native/README.md#live-trials). Check the
initial and exposed pixels separately. Review and Publish. Hold on the
already open (0,1), then at (1,1), (2,1) and (2,2). Wait for the
[receiver](../tests/native/gesture_window.blood) at each position.
Check the exact bytes, basis, motion number, frame, redraw and ACK.
The journal, Undo stack and saved rows must stay unchanged through all
four holds.

- Release on (2,1) twice. Frame 6 settles without redrawing. Require
  one fog edit from `f800` to `fe20`, revision 3, one Undo unit and one
  GM receipt. The ordinary peer cannot retrieve it.
- Escape after the third change. The fence through frame 5 must restore
  the hash and ACK of frame 1. No receipt or write.
- Withhold the final reply and [restart](release25.md#recovery-contract).
  A fresh GM must recover the same receipt without a second edit.
  The cold receiver must stay blank. Compare the release reopen too.

## Evidence and limits

Debian 13 x86-64, Blood 0.0.25, [matched binaries](joined25.md), Rune
offscreen at 1180 × 760 and 1×. See `gm-qual25/build/evidence/native/`
and `dev-evidence/dec28/studio/`.

- `c76e3f9d`, `run-r5SbKXzj`, 5/5, 935 events and 43 GM captures.
  `reveal25-confirm1b.log` corrects the first checker. Fog begins with
  motion number 1 at frame 2. Move begins its visible samples at number 2.
- `e9346009`, `run-Z2UHUXZW`, 6/6 including the lost fog reply, 1,154
  events and 52 GM captures. `reveal25-{window2,confirm2}.log` cover
  259 source inputs, six binaries, driver and exact trace checks.

[UX-77](../docs/design/ux-live.md#ux77) review of
`visual/sheets/reveal25-first.jpg` found a small cursor and a weak
public cue. The flat fixture cannot prove the design over artwork.
See the [restricted edge](scope25.md). Keep [Undo and Redo](../tests/native/motion.blood),
mid-gesture fences, Mac input and physical projection separately scoped.

## Combined run

After joining [reading position](reading25.md) with the
[pressure and reconnect trials](reconnect25.md), `4a67ceb0` passed
23/23 in `run-rKXejJRr`. The manifest reports `cdadc4c1…-dirty`.
`reveal-reading25-{joined1,confirm1}.log` trace the merged inputs
separately through 1,502 hashed files including 929 SDK files, seven
binaries plus driver, 5,758 events and 125 captured GM frames.
The six gesture cases matched the ordered bytes, ACKs and receipt
outcomes above and in [Move](motion25.md). This run did not exercise
a restricted edge or the consecutive resize regression.
