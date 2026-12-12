# How can the GM see an agent edit without leaving their work?

[Architecture](README.md) · **Proposed.** Follow shows the actual committed difference where the GM is working. Automatic cues never take them to the edit.

## One rule for every target

When the [GM cache applies a live CLI or agent commit](sync.md#committed-changes), briefly animate only the affected field or object if visible. Count a target as visible only when its bounds are fully exposed in the active GM view. A move needs both marker footprints visible. Otherwise offer one small live before/after preview at the edge of the GM window. Never navigate, scroll, move the camera, resize the workspace or take keyboard focus. Keep selection and caret intact. A dirty field keeps its local text and gets a conflict indicator with the committed comparison available separately.

| Same accepted move of the Mill pin from B3 to E5 | What the GM sees with Follow enabled |
| --- | --- |
| Both positions visible on the map | A faint ghost at B3 and emphasis around the real pin at E5. No edge preview or map-wide flash. |
| Either position outside the viewport | One edge preview frames both cells in its own miniature map. The main map stays at its current center and zoom. |
| GM typing session notes | The same miniature appears beside the notes, labeled “Mill · B3 → E5”. Typing continues in place. Returning to the map shows the original framing and the pin at E5. |

The ghost is a read-only drawing of the old position. It has no hit target, selection, drag behavior, stored entity or influence on encounters. Only the committed destination is authoritative. For a text change, highlight just the changed field or show its old and new values in the preview.

Use the committed before and after values, including their map and grid version. A deletion retires any movement ghost and shows the old value → “Removed” in the preview. On incompatible map changes clear stale drawings and compare labeled coordinates by revision instead of placing them on a different grid. Replay never substitutes a live pin for a historical one.

## Agent Activity and Map replay

Pin **Agent Activity** beside the current work. This read-only GM panel filters the [same recent journal](history.md) by agent or human edits. Its small move preview cannot edit a pin. Pinning the panel keeps the list open independently of pinning one comparison.

Only an explicit **Show on Map** switches to the single existing Map tab, opening it if closed. Preserve the notes draft and return position. Replay the selected revision as a temporary ghost and destination overlay. Keep the camera fixed, using the miniature if necessary. If Mill has moved again, label both historical endpoints and leave the current pin untouched. Draw only when the retained map identity, coordinate system, grid and transform match current geometry. On mismatch or uncertainty show the move as text alone, even if old image bytes still exist. Replay never invokes Undo, commits an edit, stages Next or publishes.

## Follow controls

- **Open UX choices** include automatic versus opt-in Follow and exact timing. Start with a fade about two seconds after the latest change. Hover or keyboard focus within the comparison suspends expiry. Leaving restarts the interval. With Follow off, keep data current and offer **Show change** in private Activity without unsolicited cues.
- Pin keeps the preview until dismissed. Pop out moves that same preview to a GM-only window and pins it. Make all controls keyboard accessible, with Escape inside the preview to dismiss and restore prior focus. Dismiss closes it without undoing anything. A pinned comparison stays on its target. While pinned or held, route other offscreen changes to Activity. Require dismissal before replaying a different target in that slot. Otherwise the newest offscreen target replaces the previous one.
- Coalesce rapid changes to the same target and field during an active comparison. Show the first origin and latest destination. Restart the timer on each update unless held or pinned. Apply every revision in order. Activity can replay individual retained comparisons on demand, labeled with their revision, without mutating state or moving the camera. If history expired, say so. Never infer an old value from the current map.
- With reduced motion, use static outlines and explicit Before/After labels, no movement or fade. Keep the same controls and Activity access.

## GM only

Keep emphasis, ghosts, previews, pop-outs and history outside [Presenter](presenter.md), including Next and all player messages. Allow pop-outs only inside the confirmed GM display. Refuse placement or dragging onto player displays. Hide before revalidating a changed display arrangement, and remain hidden if routing is uncertain. A commit may invalidate staged content. Only explicit GM publication can reveal a change. Paused Live stays frozen through edits, comparisons and replay, subject to Presenter safety stops.

Next → [J2 comparison checks](journeys.md#j2-live-comparisons) · [Physical display checks](display.md)
