# Does a picker protect the work behind it?

[Progress](README.md) · [Session comparison](windows25.md#combined-walkthrough) · [Required trials](../docs/architecture/workspace-checks.md)

**Q05, Q16, Q58, Q59 remain open on Mac.** These are Debian 13,
Blood 0.0.25 checks on synthetic data. Logs and media below are under
`dev-evidence/dec28/`. The [earlier pass](windows25.md) explains the
starting composition.

## Session beside Map

See the [reading and editing retake](reading25.md) for the next comparison.

`147612bb` gives the note both gutters and a full action row before
adding a directory. Otherwise use Records and Return. At 820 points
the [test](../pkg/gmforms/editors_tests.blood) captures two mounted
scroll offsets. At 560 the absent directory cannot overwrite its saved
offset. `studio/session25-broad.log` exposed the old test assumption.
`studio/session25-broad2.log` passed 90/90 including the [filter and
note preedit](../pkg/gmforms/layout_tests.blood) checks on `e8040a37`.

Compare `visual/sheets/split-{fit,session,close}-{a,b}`. In
`visual/canvas-25b` (`661225ba`, same product code) one zoom step keeps
the map legible beside the session at 1600 × 1000. The 20 frames in
`recording.mp4` cover note editing and cancelling Close with exact held
Live and reviewed Next bytes and zero deliveries. The 940 × 600 stills
include 2× text. This first take exposed a footer prompt and clipped
enlarged controls. Compare [UX-59](../docs/design/ux-workspaces.md#ux59).

## Short split panes

**Q05, Q56, Q58, Q59 · J2-U.7.** Compare the 940 × 600 retake at 2×
text in `visual/sheets/split-2x-d.jpg` with `visual/canvas-25c/work-enlarged.png`.
The later `canvas-25d` on `08a7b851` also records a 1600 × 1000
edit and Cancel. The Map keeps six controls and puts idle instructions
behind More when space runs out. Notes reserve room for the four draft
actions. [Back from a linked NPC](../pkg/gmforms/layout_tests.blood)
keeps the draft and at least one editable line. That test supplies a
texture slot for geometry only. It cannot qualify portrait rendering.

In `studio/adaptive25-request-red.log` the loading cue vanished
before the [Watermill reply](../pkg/gmmap/tools_tests.blood) arrived.
`24325aef` keeps it visible. `studio/adaptive25-request-green.log`
passed 7/7 and
`studio/adaptive25-wide2.log` passed 127/127 across Map, forms, preview
and appearance. The capture predates this pending-state fix. On
`5fd6102d` the stronger [field check](../pkg/gmforms/layout_tests.blood)
scrolls the NPC name into view and asserts focus and all four bounds.
`studio/adaptive25-line.log` passed 18/18. Native sizing, actual
keyboard and VoiceOver remain open.

## Docked close

**Q03, Q16, Q58, Q59 · J2-U.4.** The [UX-59 decision](../pkg/desktop/layout_decision.blood)
uses the saved title and leaves the editor mounted through composition.
The shade intercepts presses and wheel input over the workspace.
The [routed Stop trial](observation25.md#stop-during-a-dirty-close)
checks the safety bar. Native Close on a detached editor still means Return.

In `visual/sheets/split-close-e.jpg` the 1× button labels sat 48–62
pixels left of center. The [shared single-line action](../pkg/gmstyle/controls.blood)
uses Rune’s cap alignment for fixed heights. Compare `split-close-f.jpg`
with [UX-59](../docs/design/ux-workspaces.md#ux59). Both sets of labels
measure within half a pixel of center in `visual/ink-{ux59,25f}.log`.
The smaller serif heading keeps explicit record wording. Discard keeps
its destructive cue. The card centers on the private work area.

`visual/canvas-25f` on `2d98edcf` has 940 × 600 stills at 1× and 2×
text and a 20-frame 1600 × 1000 recording of Edit → Close → Cancel.
It does not show Save or Discard. The [keyboard and draft tests](../pkg/desktop/layout_items_tests.blood)
and [mixed-puzzle tests](../pkg/desktop/puzzle_hosts_tests.blood) cover
guarded actions. `studio/close25-keys2.log` passed 45/45 and
`studio/close25-wide.log` passed 147/147. Verify Mac focus and VoiceOver separately.
At `8e64151c`, `studio/panes25-wide.log` passed 295/295 across desktop,
gmstyle, gmmap and gmforms. [All three paired workflows](observation25.md#stop-during-a-dirty-close)
also passed on that joined source.

## Placement and focus

`f8d50380` guards the picker by host, connection, editor, layout and
visit. `studio/sheet25-hosts-broad.log` passed 93/93. The
[selection checks](../pkg/desktop/layout_sheet_tests.blood) include
marked text, cancellation, reopening, lost focus and resizing.
`visual/sheets-25a` (`6bf748a0`) exposed a missing visual cue. The empty
backdrop lost the pane context visible in [UX-61](../docs/design/ux-workspaces.md#ux61).

Review found two more stale actions. A move confirmation must refer to
the destination, edge and insertion the GM saw. A detached Dock Cancel
must not dismiss a later primary picker. Quit suspends the picker.
`studio/choices25-red.log` and `studio/dock25-red.log` record the failures.
`c8383ebb` passed 129/129 on the merged sources in
`studio/dock25-joined.log`. This includes both the button and
Escape in a detached window. Keep native focus and IME checks open.

## Find an existing tab

Q59, [J2-U.2](../docs/architecture/workspace-checks.md#workspace-changes).
`197fb67c` keeps the work visible beneath the pane menu.
`studio/context25-final.log` passed 133/133. Compare
`visual/sheets-25d/{pane-actions,live-actions}.png` with the empty
backdrop above. See the [Stop trial](observation25.md#stop-with-a-pane-menu-open) for the safety control.

[UX-61](../docs/design/ux-workspaces.md#ux61) leaves menu styling open.
The count opens a private search across the pane’s committed captions.
`visual/sheets/overflow-d.jpg` pairs the reference with a 1600 × 1000
capture. In `visual/overflow-25d/recording.mp4` the GM filters and selects
the existing session. The draft, selection and adjacent camera survive.
This is a 20-frame Rune offscreen sequence at 1× on `b040055e`. The
earlier `25c` sampling failed. The retake checks the selection before
leaving, then after the restored field is mounted and painted.

A click queued with preedit used to select the tab. The [input checks](../pkg/desktop/layout_sheet_tests.blood)
now require feedback from the mounted scene before changing tabs.
`studio/overflow25-wide2.log` caught a compact test expecting an
immediate switch. The [retest](../pkg/desktop/layout_tests.blood)
keeps all nine editors and requires activation after feedback.
`503e0ef0` passed 134/134 in `studio/overflow25-wide3.log`. Only test
changes separate the capture and test builds. Real keyboard, IME,
VoiceOver and native timing remain unqualified.

Next → [Interactive owner and CLI](observation25.md) · [Host recovery](../docs/architecture/windows.md) · [Native comparison](../tests/native/mac-comparison.md)
