# Can a shared style change stay private during play?

[Progress](README.md) · [Q58](../docs/architecture/matrix.md#q58) · [J2-U.1](../docs/architecture/journeys.md#j2-native-ui)

**Yes in the Linux mounted test.** This covers a single shared metric
and a [single action override](#one-action) in Records beside Map.
Visible Mac interaction,
minimum sizing, keyboard traversal, contrast, larger text, reduced
motion, non-color cues and VoiceOver still need the [native comparison](../tests/native/mac-comparison.md).

## What changed

With A paused and B reviewed, the [probe](../tests/gm/style.blood)
changed the shared radius from 6 to 10. Compare, Save, Discard draft and
More map tools each kept every other style field. Activating Compare
changed its role styling and expanded its comparison in Records. The
other three styles stayed fixed. The checks use mounted accessible
buttons, names, enabled states and expansion. The probe changes a
semantic source in memory. There is no appearance settings screen.

The ordinary [CLI move](../tests/native/held_window.blood) advanced the
saved pin from revision 2 to 3 on a separate private map. The input
stayed unsent with anchor 6 and caret 5. The editor tickets, layout,
camera, trusted control and both approved image digests survived. The
receiver held A until Blank. B appeared only after fresh Stage,
review and explicit Publish. The two permitted swaps were A and B.

## One action

Expansion alone exercises a state. To prove local customization, change
[Compare’s radius](../pkg/gmstyle/controls.blood) to 4 while it is still
collapsed. Match the entire action ID including its editor. Save,
Discard draft and More map tools keep 10. Then expand Compare. Remove
the override before observing the CLI edit and require 10 again.

On Debian 13 x86-64, Blood 0.0.25, `a3b96b5c` with `849ba037` dev and
release profiles (63790566), `run-lgqksiZI` passed `held-style` and
`held-edit`. Matched 1,537 inputs, the driver, six binaries, receipt
order and 152 events. All 182 changed pixels in the override step are
inside Compare’s corners. Map is identical. The 21 style receiver
events include five renewals and exactly two swaps, A and the fresh B.
The style changes and CLI move delivered no frame. `scripts/test.sh pkg/gmstyle pkg/desktop`
passed 201 tests with individual timings. All ten driver tests passed.

Inspect `dec28/studio/corner25-{held1,check1,wrap1,names1,driver1}.log`
and `dec28/visual/sheets/style-{tokens,corner,session}25a.jpg`.
The 1180 × 760 1× split holds a dirty editor beside a synthetic grid.
[UX-29](../docs/design/ux-editors.md#ux29) shows a narrower reading
pane beside artwork. Check that [reading state](session-page25.md)
separately. The style test supplies no full layout or native pass.

## How to inspect it

Run [held-style](../tests/native/README.md#private-editing-on-linux) with
the [paired profiles](joined25.md). Use Blood 0.0.25 on Debian 13 x86-64,
synthetic offscreen Rune at 1180 × 760 and 1×. See
`dev-evidence/dec28/` beside the checkout and the named runs under
`gm-upgrade/build/evidence/native/`.

- The first test failed at `style.pixels`. It expected the rim color
  at the center of a private pin. The new check requires the slate
  center and orange rim at the correct site and absence at the old
  site after the move. See `studio/style25-{mount1,observe1}.log`.
- `run-rOFJZyC5` on `3a601991` (the tree of `f3aea304`) passed.
  `studio/style25-{mount2,confirm2}.log` checked 236 source hashes,
  six binaries, driver, manifest and 79 events. The 23 receiver events
  included seven content-free renewals. Compare `visual/sheets/style25-{shared,local,pin}.jpg`.
  Only Records changed between the shared and expanded frames.
  The [pixel check](../tests/gm/style.blood) also checks both sides
  of the pin move. This run predates the joined close prompt.
- `run-hwKtKHjk` on `5ff5c8a2` passed all four paired workflows
  including [Stop during close](observation25.md#stop-during-a-dirty-close).
  `studio/style25-all.log` and `studio/style25-all-confirm-b.log` cover
  237 source hashes, six binaries, driver, manifest, 362 events and eight
  frame hashes. Both held cases had 20 receiver events and four renewals.
  An external comparison originally counted the elapsed clock as Map.
  Inspect `visual/frames/5ff5-style-{shared,local}-time.png`. All 55 changed
  pixels left of Records are in one clock digit, x 128–135, y 60–69.
  The Map pane matched byte for byte. See `visual/sheets/style25-joined-{shared,local,pin}.jpg`.

## Joined with scoped previews

On Debian x86-64 with Blood 0.0.25 and build `63790566`, run
`6t0Ovtdc` at `b09d3dfa` repeated `held-style`, `held-edit` and
`record-review`. Only 182 Compare corner pixels changed for the
instance override. Each held trace had 23 receiver events, seven
renewals and exactly two swaps with matching acknowledgements.
Records reopened at 3 after one acceptance.

On the same tree, `7FParyXy` at `2781ff92` exercised the
[preview grants](read-card25.md) through 386 request/reply pairs.
Of 31 preview requests, 29 succeeded, one lacked authority and one
was malformed. Only the approved blue frame reached the receiver.
At `73d237a1` the focused gmstyle, desktop, engine, gmdata and
gmforms wrapper passed 369 checks and the native driver passed ten.
See `dec28/studio/join-corner-card25-{walk1,wire1,service1,preview1,wrap1,names1,driver1}.log`.
These Linux runs do not cover Mac windows or physical output.

Next → [Draft and audience boundaries](observation25.md) · [Short panes](choices25.md#short-split-panes)
