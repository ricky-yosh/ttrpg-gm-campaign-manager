# Does a picker protect the work behind it?

[Progress](README.md) · [Session comparison](windows25.md#combined-walkthrough) · [Required trials](../docs/architecture/workspace-checks.md)

**Q05, Q16, Q58, Q59 remain open on Mac.** These are Debian 13,
Blood 0.0.25 checks on synthetic data. Logs and media below are under
`dev-evidence/dec28/`. The [earlier pass](windows25.md) explains the
starting composition.

## Session beside Map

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
include 2× text. The footer prompt and enlarged control placement still
need work against [UX-59](../docs/design/ux-workspaces.md#ux59).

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

Next → [Interactive owner and CLI](observation25.md) · [Host recovery](../docs/architecture/windows.md) · [Native comparison](../tests/native/mac-comparison.md)
