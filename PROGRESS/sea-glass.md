# Does the running GM app match Sea Glass?

[Progress](README.md) · [Visual contract](../docs/architecture/visuals.md) · [Matrix](../docs/architecture/matrix.md#q58) · [Comparison procedure](../docs/architecture/verification.md#ui-completion)

**Open.** See the [running-window retakes](sea-glass-trials.md) for
subsequent improvements and remaining checks. The GM found the running app had lost its canvas-first identity.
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

## Shared controls

On Debian 13 x86-64 with Blood 0.0.23 and offscreen Rune, the
[mounted comparison](../pkg/desktop/appearance_tests.blood) at `cb273ff5`
passed once with a modified radius, a local action override, dirty text,
selection, composition, paused Live, reviewed Next and zero deliveries
(`join4-ui.log`). At `1e2ee6a9`, the
[symbol checks](../pkg/gmstyle/symbols_tests.blood) and the rest of the
package tests passed. Independent review compared 16, 24, 32 and 48 px
swatches with the [workspace](../docs/design/ux-workspaces.md#ux08)
and [Live](../docs/design/ux-live.md#ux73) controls. The Linux Undo and
Redo marks now have distinct directions. Final swatches were identical
to those reviewed. See `Q58symbol-v4-swatch/capture-ynnl24av` in `dev-evidence/dev-studio`.

At `bf43374e` all ten `scripts/test.sh pkg/gmstyle` checks
passed with zero lint findings (`instrument-4.log`). The
[control trial](../pkg/gmstyle/controls_tests.blood) sends pointer and
Space input through the rendered button positions. It checks selection
marks, focus, contrast and disabled actions at logical scales 1 and 2.

Rune's default button fill differed between the window and the swatch.
At `e4daeb9d` idle symbols explicitly preserve the underlying surface.
Independent review compared `visual/ink-first` and `visual/ink-corrected`
(`bf43374e` and `e935e11c`, same application sources as the fix for the
latter). Undo now matches the rail pixels at both logical scales and Pan
matches its panel. The host used a 1× backing scale throughout. See
`instrument-swatch.log` and `instrument-5.log` (10/10, zero lint).
Repeat in the full window and check Mac symbols, Retina and VoiceOver.

## Activity recording

At `cb273ff5`, `visual/arrival-1/recording.mp4` (1380 × 840,
Linux 1×) recorded 49 frames from the running private window. Start
with the pinned panel open and Follow off. Compare
[UX-40 and UX-41](../docs/design/ux-activity.md#ux40) and
[replay 24](../docs/design/README.md#d24). The GM typed in a session,
selected text, then received a synthetic pin move through the incremental
sync reader. Independent review found these differences.

| Frames | Observed | Still needed |
| --- | --- | --- |
| 0–12 | The new row leaves the selection, draft and camera intact. | Quiet the repeated Join controls, competing search targets and large pin switch. |
| 13–26 | Inspect exposes retained coordinates before the GM chooses Show on Map. | Distinguish the selected entry from commands. Keep both sides authorized. |
| 27–38 | The two marker labels render on a user-requested Map tab. | Clarify two Back actions and the repeated replay affordance. |
| 39–48 | Back returns to the session, restores the selection and keeps the draft. | Repeat after visual changes, with keyboard discovery, Follow on, clipping and lost access. |

The single run checked held Live, reviewed Next and no output at each
capture. See `sea_glass_walk_tests.blood`, `frames.tsv`, `captures.sha` and
`clip-info.txt` in that directory. Capture-triggered redraws cannot
measure animation timing or idle behavior. The fixture does not run a CLI
subprocess, operate a separate player host or qualify a Mac.
