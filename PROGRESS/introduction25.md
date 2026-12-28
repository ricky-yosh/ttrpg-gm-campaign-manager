# What did the player receive while the GM introduced Mara?

[Progress](README.md) · [Q61](../docs/architecture/matrix.md#q61) · [J3-V.6](../docs/architecture/live-checks.md#introduce-an-npc)

**Three confirmed swaps.** On Debian 13 x86-64 with Blood 0.0.25,
the mounted GM published a blue map, then an anonymous portrait, then
the identical map by deliberate Resume. Pause held the portrait. Stop
blanked the receiver. The [driver](../tests/native/introduce.blood)
checked every packet, swap, ACK and intervening lease. A release owner
reopened the same synthetic rows and empty history.

## Repeat the mounted check

Use [matched products](joined25.md) and
`scripts/test.sh --trial gm-offscreen --case portrait-live`.
At 1180 × 760, 1×, the [Records probe](../tests/gm/introduce.blood)
[checks the caption choices](caption25.md), dismisses a private preview
with Escape and reopens with Enter under
reduced motion. Check visible focus, default image-only and separate
Stage, Review and Publish. Return requires a fresh review before Resume.

The first run `ff05ec71` matched the wire but a capture still showed
“Awaiting confirmation”. Sampling Live on `a0d6f18b` exposed that race.
Pause was mounted even before repaint. Require rendered empty Next,
then sample the composited map or portrait. No deadline changed.
`011e8eb7` passed in `gm-prep25/build/evidence/native/run-pSTv5F7C`.
Checked 269 sources, six binaries, driver, 129 events including 44 player
observations and ten GM captures. See `dec28/studio/introduction25-`
logs `window2`, `red2.trace`, `window3` and `confirm2`.

## Can turning a caption off reuse a review?

**No.** On `41dccb5f` the [render trial](../tests/native/portrait.blood)
held a named portrait. Inspecting image-only invalidated a reviewed
alias. Resume with the old proof failed. The receiver saw no replacement
or ACK. Check `--trial render --case portraits` against `run-kRfKEGBs`,
six deliveries and 108 observations. The same tree passed both
`portrait-private` and `portrait-live` in `run-u2Ynxck1`. Checked
234 events and 18 GM images. See `introduction25-{render1,window4,confirm3,confirm4}.log`.

## Compare the actual artwork

The [solid fixture](portrait25.md) detects stray text. A separate visual
run used the [UX-81 still](../docs/design/ui-images/live/UX81-Portrait.png)
cropped to 187 × 256 with the same synthetic private markers. Recreate
the expected planes with `dec28/visual/portrait-oracle25a.py` and run
`portrait-art25a.py a0d6f18b intro-render25a render` in a fresh evidence
directory. Only archived test inputs and oracles change.

In `intro-render25a/evidence/native/run-TO8ZB9Dc` all six deliveries and
106 observations matched, including two holds, two map returns,
alias and name. See `intro-render25a-confirm2.log` and
`sheets/intro-{anonymous,alias,name}-25a.jpg`. The reviewer found the
crop and margins close. The Linux glyphs are visibly blockier than the
reference. [Mac CoreText](../pkg/artwork/text.c) still needs inspection.

In `intro-mounted25b` the stopped and live cases passed with that
art on `011e8eb7`. See `intro-mounted25b-confirm1.log` and
`sheets/intro-gm-before25b.jpg`. This earlier editor gives Mara a
small thumbnail.

## Joined Records and Live checks

On `1eed6fde`, the [interruptions](interrupt25.md), [guarded decision](review25.md)
and both portrait walks passed together. The manifest records the first
parent with a dirty tree. Matched 277 source hashes to this exact jj
revision, plus driver, six binaries, release manifest and event trace.
Independent review repeated the check. In `gm-qual25/build/evidence/native/` the two runs cover different paths.

- `run-xjp4o0ZO` passed 12 offscreen cases, 2,112 events and 111 GM
  captures. The portrait walk checked 43 receiver observations.
- `run-WnWyDUTj` passed the separate caption and return case, six
  deliveries and 108 observations. No frame on invalidation.

The ten driver and 89 selected app tests passed. See
`dec28/studio/review-introduction25-` logs `driver1`, `tests1`, `window1`,
`render1`, `confirm1`, `confirm2` and retained `gm-qualifying-1eed6fde`.
The [private editor](identity25.md) now places the portrait next to
the title. With the supplemental crop, `intro-mounted25c` passed
both walks in `run-hEIseaQG`. The image remains small next to the
[UX-81](../docs/design/ux-live.md#ux81) reference. Compare
`sheets/intro-gm-after25c.jpg` under `dec28/visual/`.

Keep mounted caption changes, visible Mac input, VoiceOver,
[physical routing](../docs/architecture/display.md#live-map-checks) and
audience observations open.
