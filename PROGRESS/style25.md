# Can a shared style change stay private during play?

[Progress](README.md) · [Q58](../docs/architecture/matrix.md#q58) · [J2-U.1](../docs/architecture/journeys.md#j2-native-ui)

**Yes in the Linux mounted test.** This covers a single shared metric
and one action state in Records beside Map. Visible Mac interaction,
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

Next → [Draft and audience boundaries](observation25.md) · [Short panes](choices25.md#short-split-panes)
