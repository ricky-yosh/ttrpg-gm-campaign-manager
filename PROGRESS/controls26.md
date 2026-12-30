# How did the Sea Glass controls change?

[Run and limits](dossier26.md) · [Component guide](../docs/design/components.md) · [Visual checks](../docs/architecture/verification.md#ui-completion)

**Records was the pilot.** The same labels, hit areas, focus cues, elevation and spacing now carry into Map, the workspace, Activity, launcher and puzzles. The working canvas stays visible. A field still owns its selection and composition.

## Before and after

| Surface | Finding and action | Running check |
| --- | --- | --- |
| [Dossier 37](../docs/design/README.md#d37) · [UX-25](../docs/design/ux-editors.md#ux25) · [UX-26](../docs/design/ux-editors.md#ux26) | Repeat labels and extra tab stops competed with the document. Use one named target per choice, serif headings and lighter separators. Show Add statblock before long notes. | Expand and retract a portrait. Fold the same record into a narrow pane. Check the [stat grid](../pkg/gmforms/stat_layout_tests.blood) at 390, 510 and 1040 pt, including enlarged type. |
| [Initiative](../docs/design/ux-editors.md#ux31) | Repeated primary fills obscured Next turn. Selected rows now include Current and an instance label. Measure HP and speed before choosing columns. | Beside Map at 1380 × 860, advance from Mara to Mara #2. Read 36 HP on that turn and 42 in the starting copy. Resize and preserve the unsaved turn and held player frame. |
| [Map](../docs/design/ux-editors.md#ux28) | In an 882 × 268 view at 200%, Layers had only 1 pt visible after scrolling to a marker. A 4 pt gap hid it. Move the hint, keep action order. | 24.1 pt visible at the same step. The [test](../pkg/gmmap/tools_tests.blood) also scrolls the whole button into view and focuses it. Terrain uses the kit range helpers. |
| [Activity](../docs/design/ux-activity.md#ux40) · [Compare](../docs/design/ux-activity.md#ux45) · [Close](../docs/design/ux-workspaces.md#ux59) | Notes and Close exceeded their allocated widths by 10.6 and 21.9 pt in a short shell. Fit the commands to the available space. | Type through a pin change, inspect the ghost, return, compare a draft and cancel a dirty close. Retain the editor and a visible keyboard target. |
| [Launcher](../docs/design/README.md#d01) · [Puzzles](../docs/design/README.md#d23) | Keep the next action visually distinct from surrounding choices. Limit text width on wide screens. | Refuse an invalid name, correct it and queue creation. Choose a puzzle, operate privately and check pending feedback. |

Across the non-test files in `desktop`, `launcher` and the GM view packages (including shared styles), direct `ui.Font.sized` calls fell from 10 to 3, `v.button_box` from 16 to 11 and numeric `gap` literals from 23 to 6. These counts describe consolidation only. The [Rune checks](../pkg/gmstyle/inspect_tests.blood) caught an initial 6 pt shift and a wrapping failure. Matching control bounds now pass at zero tolerance with normal and enlarged text.

## Retained private evidence

The `Sea-Glass-1b93c476` packet compares `732db88` with `1b93c47` on Debian 13, Blood 0.0.26, Rune Vulkan software rendering at 1×. Synthetic walks captured 165 before and 184 after frames, five frames of compact initiative and 11 mounted GM frames. The packet selects 28 labeled triptychs, six UX clip comparisons, 35 unmodified PNGs, seven sampled walkthroughs, timestamps and checksums. Extract the ZIP delivered privately with this run and open `index.html` offline. Use `SHA256SUMS.txt` to check individual captures. The companion `Sea-Glass-originals-1b93c476` archive pairs all 56 full-size before and after PNGs with their revision, reference ID, resolution, scale and state. It adds three paced walkthroughs of layer recovery, portrait review and workspace docking.

In the main packet, the two before/after videos align input steps. The others use capture intervals. These cannot establish continuous motion or latency.

Independent Luna review found no blocking defect in the comparisons. Long content can continue below the fold with no obvious scrollbar. The locked [Rune scroll column](https://github.com/anomalyco/blood/blob/5e39bf1df33b6f948a10ad29dc8060682bf0233d/pkg/ui/view.blood#L722-L727) has no persistent thumb option. Its [top fade](https://github.com/anomalyco/blood/blob/5e39bf1df33b6f948a10ad29dc8060682bf0233d/pkg/ui/style.blood#L358-L361) starts only after movement. The dossier names its feature count and [wheel checks](../pkg/gmforms/stat_tests.blood) reach all ten actions at both 510 and 1420 pt. Check discovery on a Mac, including VoiceOver, and retain the [paired native evidence](../tests/native/mac-comparison.md) separately.
