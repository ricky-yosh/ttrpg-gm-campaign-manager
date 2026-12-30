# What has been checked for Sea Glass and statblocks?

[Progress](README.md) · [Q05](queue.md#q05) · [Q58](queue.md#q58) · [Field sets](../docs/architecture/statblocks.md) · [Controls](../docs/design/components.md)

**Linux checks use only disposable synthetic fixtures. Native Mac acceptance stays open.** This work starts at `732db88` on Debian 13 x86-64-v3 with Blood 0.0.26 (`9278c48e`, store `33f2e756`) and [locked packages](../package.lock) from `5e39bf1d`. Earlier gallery passes do not carry forward automatically.

## Controls and layout

The Records pilot preceded wider use of the same tokens. Rune caught a 6 pt shift in control bounds and another failure when text wrapped. At `03b2cf4`, [strict layout, contrast and invariance checks](../pkg/gmstyle/inspect_tests.blood) covered normal and enlarged controls with 0 pt tolerance across matching bounds. In the short shell a notes control and Close exceeded their available widths by 10.6 and 21.9 pt. The [compact shell](../pkg/desktop/layout_view.blood) and short-pane cases were rechecked on Linux.

The first joined walkthrough covered launcher, Records, Map, Activity, panel actions, puzzles and private Live controls. The initial statblock capture showed Speed and HP wrapping unnecessarily. The [reader](../pkg/gmforms/stat_read.blood) now measures each value and caption, and the [turn list](../pkg/gmforms/initiative.blood) separates current selection from Next turn. These are private window changes.

## Creature and encounter checks

| Revision and command | Evidence and limits |
| --- | --- |
| `5023be1` · `scripts/test.sh pkg/gmforms` | 106/106. Inline authoring, sparse and long fields, parked drafts, Save replies, conflict and Cancel, repeated NPCs and separate current values. |
| `b7b6b59` · `scripts/test.sh` | 478/478 app, 11/11 driver, 2/2 planner. Linux omits UI packages by design. [Owner tests](../pkg/engine/statblock_tests.blood) cover Undo, Redo, reopen, older free-form values, scoped history and exact receiver card pixels. |
| `b7b6b59` · `scripts/verify-models.sh` | 8/8 Presenter models. This does not test an actual display. |
| `fab9278` · `scripts/test.sh pkg/desktop/token_inspect_tests.blood` | 2/2. A mounted token action opens its NPC without disturbing either draft, map camera, held frame or reviewed Next. A delayed action cannot interrupt an armed or streaming reveal. |
| `7a9a209` · `scripts/test.sh pkg/gmforms/initiative_style_tests.blood pkg/gmforms/encounter_tests.blood` | 8/8, including keyboard activation, one accessible turn target and disambiguation. |

## Native follow-up

On an awake Apple Silicon Mac run the [visible trial](../tests/native/README.md#visible-private-editing) including `--case statblock --case initiative`. Compare compact, wide and detached panes at ordinary and enlarged text. Check pointer, keyboard, VoiceOver, reduced motion, contrast, and the [full J1-G.4 workflow](../docs/architecture/journeys.md#j1-mac-editing). Inspect public pixels separately with a physical audience observer. Keep [the held checks](scope26.md#six-pending-requirements) apart.
