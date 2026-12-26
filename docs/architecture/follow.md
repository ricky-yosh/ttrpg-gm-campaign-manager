# How can the GM see an agent edit without leaving their work?

[Architecture](README.md) · **Private, uninterrupted editing is required.** [Follow](../../pkg/client/follow.blood) controls feedback. [Committed edits](sync.md#protect-the-draft) still apply with Follow off. An edit never opens a panel, window or tab by itself. [PR #6](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/6) proposed command search and live Agent Activity. The beta uses an [inline panel](../../pkg/gmactivity/view.blood). Detached pop-out is unsupported.

## Open and pin Activity

Click the visible search at the top of the GM window or focus it with the keyboard, type **Agent Activity**, then choose the result or press Enter. Open one Activity panel in the invoking workspace or move native focus to its existing instance. There is no dedicated Activity button. **Pin Activity** keeps the live, filtered list beside the work in this workspace only. It never follows the GM to another workspace. New matching entries keep arriving while the GM writes. Pinning never freezes a comparison. [Layout restore](windows.md#window-lifetime-and-restart) and [Maximize](workspaces.md#navigate-and-change-shape) are accepted targets. Automatic Activity pin recall remains [research](../research/workspace.md).

The panel reads [retained Activity](history.md) with human, agent and unfiltered views. Unknown actors remain visible unfiltered. Respect the current filter, scroll position and selected change. Check [both sides of retained changes](history.md#historical-access) before displaying any details or calculating a ghost. Recheck on replay and dismiss details on lost access or clear.

## One rule for every target

The agent submits typed operations. Once the [GM cache applies the commit](sync.md#committed-changes), the GUI decides how to present it. With Follow enabled, briefly animate only the affected field or object when fully visible in the active GM view. A move requires both marker footprints in view.

| Mill moves B3 → E5 | GM feedback with Follow enabled |
| --- | --- |
| Both positions visible and the GM is not typing | A faint, noninteractive ghost at B3 and emphasis on the real pin at E5. |
| Either position clipped or offscreen, or the GM is typing notes | A quiet cue in the command bar. No edge preview, automatic navigation or new window. |
| Activity already open and pinned during that offscreen move | The same cue. A matching row may also show “Mill · B3 → E5” read-only in reserved space. Skip the detail if it would disturb the editor. |

Leave keyboard focus, search text, selection, caret, scroll, camera and layout unchanged. Never obscure the caret or interrupt input. Keep local text on a dirty field and mark the [conflict](sync.md#protect-the-draft). Ghosts have no hit target, stored identity or effect on encounters. A deletion retires any movement ghost and marks the change “Removed” in Activity.

## Agent Activity and Map replay

Proposed [map drafts](map-apply.md) stay outside Activity. Offer review through command search in the same Map. Once accepted, show one retained transaction for the edit and its repairs. Reuse [history filtering](audit.md#filter-before-paging). Never recreate a proposal from a historical summary.

The GM can inspect a row and explicitly choose **Show on Map**. Use the invoking workspace’s selected Map view, else its last active eligible Map, else open one on request. If the destination is ambiguous, let the GM choose. Reuse that tab on repeated replay. Other [Map instances](workspaces.md) keep their own framing and selections. Preserve the draft and return position. Never recenter automatically. Replay the retained origin and destination as labeled, temporary overlays at the existing framing. If either footprint is clipped or offscreen, show the coordinates as text.

**Back** restores the original pane, focus, map, selected marker and framing from the first replay. Repeated replay keeps the same return position. [Revalidate against current records](../../pkg/gmmap/state.blood), clamp pan after a resize and fit changed geometry. If the original board is unavailable, warn the GM and use the current valid view. Never resurrect deleted rows or restore an old player frame.

Check view identity, coordinate frame, grid and transform against current geometry. On mismatch or uncertainty use textual before/after only, even if an old image exists. If details expired, report unavailable. Never infer history from current state. A later move leaves only the current pin selectable. Replay never writes, invokes Undo, stages Next or publishes.

If offered, **Pop out** requires an explicit GM request. Inspect one selected change read-only, without following newer edits, creating an editable view or pinning anything to the permanent layout. Escape closes the inspector and restores prior focus.

## Follow controls

- Follow starts off in the beta. Its long-term default and timing remain open. With Follow on, try the two-second hold and 150 ms fade. Hover or keyboard focus holds the cue, then release restarts the interval. With Follow off, keep the filtered list current without automatic command-bar cues, highlights or inline comparisons. Manual inspection remains available. Neither setting opens windows.
- Coalesce rapid changes to the same field or object from first origin to latest destination. Apply each revision in order and keep individual retained changes in Activity.
- With reduced motion use static emphasis, explicit Before/After labels and a static command-bar cue. No animated movement or fade. Keep all actions keyboard accessible.

## GM only

Private layout changes never stage, approve, publish or resume. Keep search cues, Activity, panels, ghosts, replay and inspectors outside [Presenter](presenter.md), including Next and every player message. Allow detached inspectors only on a confirmed GM display. Refuse placement on player displays and hide on routing uncertainty. A source edit can invalidate Next. Comparison UI never changes Presenter or Live. Pause holds the approved frame subject to Presenter safety stops.

Next → [J2 comparison checks](journeys.md#j2-live-comparisons) · [Physical display checks](display.md)
