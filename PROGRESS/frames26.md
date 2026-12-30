# What changed in the private views?

[Progress](README.md) · [Scope](scope26.md) · [Reference decisions](../docs/design/revisions.md) · [Native checks](../tests/native/mac-comparison.md)

**The NPC reader at `a3545220` follows the three UI fixes at `34ffa85b`.** These focused
comparisons used synthetic fixtures on Debian 13 x86-64 with Blood
0.0.26 and Rune offscreen at 1× on llvmpipe. Keep visible macOS,
VoiceOver and physical display checks open.

## Launcher

[01](../docs/design/README.md#d01) · Q09 · J1-G.1. At 500 × 360 Tab
skipped the last folder. The first fix left a fractional overshoot at
the scroll limit. With the inset, both directions reached the last row
within the strict bounds. Space opened the folder and preserved the name.
[Launcher checks](../cmd/launcher/main_tests.blood) include disabled
Create, composition, stale focus and pending input. `select-b.log`
passed 17/17 with `scripts/test.sh cmd/launcher pkg/launcher` for
`34ffa85b`. In `launch-v5` compare unavailable folder, retry, invalid
name and queued Create at 500 × 360 and 940 × 660. Check
[actual creation](arrival26.md#start-and-recover) separately.

## Directory and Activity

- [02–07, 36 and 37](../docs/design/README.md#d02) · Q05 · J1-G.2.
  Without a selection, Records fills the pane. Selecting a row brings the
  editor alongside. `folio-v3` shows the table at 1600 × 1000 and the
  filtered list beside the open record at 940 × 600. Both compact frames
  matched the earlier captures byte for byte. Compare [row names, wrapping
  and Space](../pkg/gmforms/layout_tests.blood). `index-b.log` passed
  88/88 with `scripts/test.sh pkg/gmforms` for `161c4a87`. This fixture
  has no NPC portrait. Illustrated filters and sorts remain exploratory.
- [UX-40](../docs/design/ux-activity.md#ux40) · Q21. In `pin-v3`
  (1760 × 1000) a synthetic change arrives at 2.86 s while typing.
  Inspect Activity, choose Show on Map and return to the draft at 9.43 s.
  Exercise the [real CLI](mounted26.md) separately.
- [14](../docs/design/README.md#d14) · Q54. In `panel-v2` the linked
  pin and group are separate starting states. Select the layer, inspect
  the wheel and preview a placement privately. The last frame resizes
  to 940 × 600. The lower actions continue below the scroll fold.
  At `34ffa85b`, `choices-v1` started with Left focused. Page Down
  and three Tabs reached Preview. Enter showed the private copy. Place
  image and Cancel both took visible focus. Enter on Cancel removed the
  preview and preserved the drawing and revision. See
  [Layers and Terrain](inspectors26.md) for the other tools.

## Reading an NPC

[37](../docs/design/README.md#d37) · [UX-26](../docs/design/ux-editors.md#ux26) · Q05 · [J2-U.7](../docs/architecture/workspace-checks.md#editors).
Review of `mara-v1` found the editing fields dominated the page.
**Read record** now sets them aside. Keep direct typing as the default.
[Portrait size and editing](identity25.md) remain separate.

- `reader-v1` passed 1/1 on `b9d798a4` with the same production code as
  `a3545220`. Compare `sheets/reader-{read,expand,compact,wide}-v1.jpg`
  and `clips/reader-v1/observed.mp4`. Ten sampled frames span a Map
  split, Maximize and return to Edit at 1600 × 1000 and 1180 × 760.
  The paused fixture kept reviewed Next and sent nothing.
- `scripts/test.sh pkg/gmforms` passed 92/92 at `684aef6d`, the tree
  committed as `a3545220`. The first probes expected routes below the
  viewport. The [test](../pkg/gmforms/portrait_tests.blood) now scrolls
  by wheel and checks nine controls. It also covers 328 × 400, a removed
  link, composition and the unsaved selection. See `reader-f.log`
  and `reader-frame-v1.log` under `dev-evidence/dec29/blood26/joined/`.
  Independent review covered the code and offscreen retake.

## Puzzle boards

[23](../docs/design/README.md#d23) · Q31 · J3-P.2. Keep the board central
and the GM controls together. At 640 × 680 Finish fell out of reach on a
detached host. After fixing the stacked layout in `34222690`, the
[host](../pkg/desktop/puzzle_hosts_tests.blood) and [board](../pkg/gmpuzzle/view_tests.blood)
checks passed 62/62 together. See `puz-c.log` for the native command.
`puzzle-v4` shows a private move, wait and fixture reply, plus compact
and Rune Pairs stills. The bundled games have no matching illustration.
Check [publication, failure and hardware](../docs/architecture/puzzles.md#puzzle-checks) separately.

## Portrait opt-in and return

[UX-81](../docs/design/ux-live.md#ux81) · Q61 · [J3-V.6](../docs/architecture/live-checks.md#introduce-an-npc).
Run [both mounted cases](../tests/native/README.md#private-editing-on-linux).
On Debian 13 x86-64, Blood 0.0.26, `run-xlGJ1mMC` passed both.
The offscreen test tree `6cfe4635` matches commit `0a692c14`.
The matched CLI and owner binaries used `34ffa85b`, build 68344238.
The test changes touch no application code.

- Each run began image-only. Keyboard traversal kept the published map.
  After a private name choice, Escape and reopen restored image-only.
  The new case chose Alias, Image, then Alias again. Equal pixels
  required a new inspection ID. Stage used the last one.
- Check all 24 GM frames at 1180 × 760 and the receiver separately.
  Each case delivered only map, portrait, map. Pause held the portrait.
  Returning required review and Resume. Stop cleared output.
  The [independent fixture](../tests/native/portrait_oracle.blood)
  matched every RGB byte of both 960 × 600 portraits.
- See `t04-caption-pair.log`, `t04-bind-caption-pair.log` and
  `t04-cap-digests.log` in `dev-evidence/dec29/blood26/joined/`.
  The first comparison
  script included two replacement literals as glyph rows. The corrected
  check used 14 rows and matched the separate pixel calculation.
  Solid test colors isolate pixel changes. Check portrait appearance,
  named delivery and the physical return on Mac.

## Local evidence

See `t04-choices-v1.log` for the keyboard walk. The five
`t03-<walk>.log` files in `dev-evidence/dec29/blood26/joined/`
beside the checkout identify the earlier Blood tests. Each used
`b6d4667b` plus only the named patch where applicable. Compare
`clips/<walk>/frames.tsv` with the original PNG hashes. The recordings
preserve observation intervals including readback time. They supply
no latency measurement or evidence of player delivery.
