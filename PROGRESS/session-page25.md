# Can the GM check a link without leaving the page?

[Progress](README.md) · [Linked previews](../docs/architecture/link-previews.md) · [D31](../docs/design/README.md#d31)

**Reading a linked session or note folds the directory.** A wide
[page](../pkg/gmforms/read_page.blood) puts the references beside the
prose. Narrow panes stack them in the same scroll area. Back to Records
returns to the index. Only real references can open a card. Matching
names and IDs in the text stay inert.

## Reproduce on Debian 13

Use Blood 0.0.25 x86-64 and disposable data. Keep
`dec28/studio/sheet-read25-` and `dec28/visual/session-page25b`.

- At `c64a9b8f` the prose crossed the intended rail. After the change,
  65 [Records](../pkg/gmforms/prep_tests.blood) and desktop tests passed
  (`fit1`). At `026a5d9b` all 13 prep tests passed (`scale1`).
  D31a follows a focused reference through wide, narrow and wide again
  at 1×, 1.8× and 2×, then checks the draft on return to the directory.
- Run `scripts/test.sh --trial gm-offscreen --case record-review`
  with [matched CLI and owners](joined25.md). At `7b4abf8a` the
  [walk](../tests/gm/records.blood) passed (`window1`, `run-uoDC3Utz`).
  The driver records its Git parent plus a dirty flag. `proof1` matched
  277 source hashes against the jj snapshot, the driver, six binaries,
  release manifest, events and 21 images. The hovered mill card stayed
  open for 532 ms. Escape, a second link and return to Dawn preserved
  the existing edit and caret.
- Compare `sheets/session-{read,edit}25b.jpg` and the 17 captured frames
  in `recording.mp4`. The separate Rune fixture at `7b4abf8a` resizes the
  main window to 940 × 680, 1585 × 992, 1586 × 992 and 1840 × 1160.
  Its first run asked for 730 points. Rune enforces the 940-point
  [minimum](../pkg/desktop/hosts.blood). The retake uses real resize events.
  Local text, paused pixels and reviewed Next survived. The video pads
  the right edge by one pixel for H.264. This is capture cadence.

## After integration

Repeat `record-review` with the [portrait and held style cases](slot25.md).
At `10911844` all four passed (`sheet-read25-join1`,
`gm-window25/build/evidence/native/run-IKUtcdsm`). The archive check
`sheet-read25-join-proof1` matched 283 sources, six binaries plus driver,
release manifest, 512 events and 44 images. In this run the pointer
remained on the mill card for 1,039 ms.

## Page typography

On the first comparison the heading was only 28 points at 1585 × 992.
The wide test caught that at `fa952879`. The [shared page type](../pkg/gmstyle/theme.blood)
now uses pane width and height, then applies the GM's scale. At full room
it sets the heading to 52, sections to 34 and text to 22 points at 1×.
Compact panes keep the original measure. Link states share a text size.
Visual emphasis on plain lines never supplies heading semantics.

At `cc422286` the [type](../pkg/gmstyle/type_tests.blood) and
[Records](../pkg/gmforms/prep_tests.blood) run passed 79 selected tests
directly and through `scripts/test.sh`
(`dec28/studio/sheet-type25-fit2` and `sheet-type25-wrapped1`). Compare `sheets/session-read25d.jpg`
and `session-page25d/recording.mp4` under `dec28/visual`. The left image
is the design reference. The right and the 17 recorded frames use the
synthetic fixture above, with its own prose, links, selection and draft.

The four cases above passed together at `d985144a`. See
`gm-window25/build/evidence/native/run-3c8ThOTp` and
`dec28/studio/type-fork25-window1`. The `type-fork25-window-proof1`
check matched 285 sources, the driver, six binaries, the release manifest
and 510 events. Return to Dawn preserved both caret and anchor at 16.

The [Edit retake](edit-page25.md) keeps the page in place and moves
the mode action to the top. Keep visual acceptance open. Repeat the [split](reading25.md),
[Mac and VoiceOver walk](../docs/architecture/record-checks.md)
and independent projector checks.
