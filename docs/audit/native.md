# Can the current shell host independent editors?

[Audit](README.md) · [Q03](../architecture/matrix.md#q03) · [Q58](../architecture/matrix.md#q58)

**Source at `11a7071`.** The pinned Rune runner can reconcile several windows. Campaign GM binds input, display safety, resource ownership and shutdown to one per process. A second copy of the desktop would also duplicate control state.

## What is reusable

[Runner at the pinned SDK](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/ui/app/runner.blood) has a declaration diff in `Runner.reconcile_windows`, per-window slots, a monotonic sequence for polled events, close-message handling and removal of descriptor watches. `window_handle` returns zero on a miss. `find_slot` and `with_window` find the current host by ID. A slot index is transient. Neither a title nor a host handle proves GM display trust.

- [`desktop.window`](../../pkg/desktop/window.blood) guards around `Runner.next`. `feedback` and `resources` take slot 0 for preedit, focus, clipboard and textures. `redraw` invalidates window 1. `service` sets 4 or 40 ms idle waits. These are requested waits. Measure GM wake rates and player redraws independently. Leaving the loop aborts control and frees Map and Presenter resources.
- [`shell` and `draw`](../../pkg/desktop/view.blood) request one standard window with Ask on close. Drawing ignores its ID. [`State`](../../pkg/desktop/state.blood) carries a single focus, query, board, return point, ordinary destination and control port. [`field_id`](../../pkg/gmforms/text.blood) builds an absolute path. [`update`](../../pkg/desktop/update.blood) receives bare child messages. Before reparenting, identify the host and editor lifetime on every input, callback, capture and reply. A late accepted Save still belongs to the campaign even after the originating widget disappears.

## Which controls need consolidation?

| Current path | Retain and challenge |
| --- | --- |
| [Tabs and command cue](../../pkg/desktop/view.blood) | Literal active blue, 12 × 7 padding, radius 6, fixed 36 pt bars. Preserve the cue's stable hit area and matched command during feedback. Test long strings and interruption before replacing the toolbar. |
| [Layout](../../pkg/desktop/state.blood) and [form](../../pkg/gmforms/view.blood) | A 320 pt side column plus gap, thresholds 1280/1612 and a 172 pt map deduction drive hiding or stacking. A heading highlight avoids reflow. Fields split paragraphs into lines. Preserve IME, line identity and reading anchors through width changes. |
| [Activity](../../pkg/gmactivity/view.blood), [Plans](../../pkg/gmauthor/panel.blood) and [puzzles](../../pkg/gmpuzzle/board.blood) | Local heading styles and ordinary buttons, dark kit controls with disabled styling, palette-driven puzzle buttons with decorative glyphs. Share roles for state, names and error feedback. Keep puzzle artwork separate from chrome. |
| [Map](../../pkg/gmmap/draw.blood) and [painting](../../pkg/gmmap/paint.blood) | Fixed tool row, 12 pt controls, truncated names, one canvas input path. Preserve text status and keyboard preview. Painted markers and fog need equivalent discoverable actions and accessible state. Pixels alone cannot establish that. |

[SDK tokens](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/ui/tokens/README.md) offer roles and text measurement. The [forms manifest](../../pkg/gmforms/package.blood) lists them under test dependencies. No application-wide semantic theme, reusable state vocabulary or VoiceOver proof follows from that dependency. Compare [keyboard focus](../design/ux-workspaces.md#ux56) and [reduced motion](../design/ux-workspaces.md#ux62) on real Mac controls. Preserve [headless window tests](../../pkg/desktop/window_tests.blood) and add a real stale-callback and two-host teardown witness before retiring single-slot assumptions.

Next → [Routing hazards](routing.md) · [UI checks](../architecture/journeys.md#j2-native-ui)
