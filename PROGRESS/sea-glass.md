# Does the running GM app match Sea Glass?

[Progress](README.md) · [Visual contract](../docs/architecture/visuals.md) · [Matrix](../docs/architecture/matrix.md#q58) · [Comparison procedure](../docs/architecture/verification.md#ui-completion)

**Open.** The GM found the running app had lost its canvas-first identity.
The [reference order](../docs/design/revisions.md) still governs behavior.
Compare the actual app side by side, including transitions. A functional
pass cannot close this page. Keep private captures outside the repository.

## Initial comparison

Independent review of [Linux offscreen Rune](rune-linux.md), Debian 13,
Blood 0.0.23, 1×, synthetic data. These are implementation gaps.

| Surface and reference | Observation or comparison still needed |
| --- | --- |
| Q58–59 [rail](../docs/design/ux-workspaces.md#ux02), [focus](../docs/design/ux-workspaces.md#ux56), [menus](../docs/design/ux-workspaces.md#ux58) | Global search and Commands compete. Repeated outlines, dot icons, wide dividers and generic tab names obscure hierarchy. Check menu placement, overflow, drag feedback, Maximize, return and exact restore. |
| Q05, Q56–59 [Records](../docs/design/ux-editors.md#ux25) and [reading](../docs/design/ux-editors.md#ux29) | Uniform sans titles and a large gap before fields. The directory repeats its search prompt. Check portrait controls, reading anchor, linked actions, drafts and conflict states. |
| Q22, Q54–55 [Map](../docs/design/ux-editors.md#ux28), [layers](../docs/design/README.md#d12) and [terrain](../docs/design/README.md#d13) | At 1600 × 1000 the canvas starts at y=230 and ends at 904. Tools and hints consume four rows. Compare a compact palette, overflow and inspector without obscuring or redirecting gestures. |
| Q21–22, Q57 [Activity](../docs/design/ux-activity.md#ux40) and [comparison](../docs/design/ux-activity.md#ux45) | Heavy selection fills and repeated toggles. Exercise a quiet update, Inspect, replay, Back and a denied proposal while typing. |
| Q60–61 [Live](../docs/design/ux-live.md#ux73) and [portrait](../docs/design/ux-live.md#ux81) | Empty player setup leaves a large gap before its action. Inspect private and player views separately through review, Pause, Blank and recovery. |
| [Launcher](../docs/design/README.md#d01), [commands](../docs/design/README.md#d08), [initiative](../docs/design/README.md#d17), [puzzles](../docs/design/README.md#d23), [settings](../docs/design/README.md#d27) | Puzzles and settings spread controls across largely empty panels. Compare chooser, import, command results, encounters, history, issue preview, game input and dialogs individually. |

## Local evidence

Under `dev-evidence/resume`, `offscreen-proof/ink-c5834650/capture-mb9iik6x`
covers controls, private panes and Activity. In
`offscreen-proof/captions-compact1/capture-4ygetxfd`, the combined
`a9e87d87` / `8e5174f8` fixture refreshed the saved directory. Before,
After and Mill are separate at 1380 × 840. The picker stays above the
canvas at 940 × 600 and 1180 × 760 with enlarged high-contrast text.
See `ghost-suite1.log` (23/23) and `compact-suite1.log` (15/15).

## Village comparison

At `96927e63`, `visual/village-1` uses only the [village artwork](../docs/design/ui-images/live/Shell-live-projector.png)
as synthetic private map content. Lossless P6 conversion matched every pixel.
The fixture delivered media parts to the editor and used Rune's native upload.
Space toggled More and the tool orientation. Paused pixels, reviewed Next
and zero deliveries were checked separately. See `visual-village-1.log`,
the saved test, source hashes and `captures.sha`. Compare the [single
pane](../docs/design/ui-images/workspaces/v3-09-single-map-pane.png) and
[tool studies](../docs/design/ux-editors.md#ux28) with `map-ready.png`,
`map-more.png`, `map-vertical.png` and `map-compact.png` in that directory.
This run uses in-process replies and a single pane. The full narrow split,
owner, Mac, accessibility and separate display checks remain open.
