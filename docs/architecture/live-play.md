# When may an interaction change Live?

[Architecture](README.md) · [Presenter](presenter.md) · [Q60](matrix.md#q60) · [Source gap](../audit/presentation.md#what-the-studies-add)

**Accepted behavior, implementation pending.** The GM can deliberately act on an already published scene. The owner projects only allowed results against a frozen public basis. The current [local gestures](../../pkg/gmmap/gesture.blood) and still-only [player protocol](../../pkg/presenter/protocol.blood) do not implement this path.

## Separate the effects

| Intent | What changes |
| --- | --- |
| Pan, zoom, inspect, switch workspace or arrange windows | GM view only. The audience camera stays put. |
| Private gesture, ordinary CLI edit, agent, proposal, puzzle move or campaign Undo | Private preview or saved state. Can stale a review or invalidate a gesture. Never a source of new audience pixels. |
| Explicit public gesture while running | Only authorized transient pixels. No database write, watch revision, receipt, Activity entry or Undo item per sample. |
| Changed release | One [guarded edit](map-edits.md#commit-and-reverse) and one Undo unit. Only the separate live authorization may settle its public representation. |
| New or replacement scene, clue, still or [portrait](npc-projection.md) | Deliberate Stage, exact review and Publish or paused Resume. |
| [Pause or deliberate Blank](presenter.md#serialized-transitions) | Hold the last publication or hide it while staying armed. Neither retains a transient sample. |
| Lost safety or display trust | [Revoke and blank](presenter.md#idle-and-reconnect) even during a hold or a write. |

## Approve a bounded scene

During private Stage show the exact initial pixels and separately review **what may subsequently move or become visible**. Freeze the public-only base, allowed subjects and footprints, visibility and coverage masks, camera, scale, clipping, allowed feedback and the maximum eligible reveal region. Review the fully exposed eligible artwork with the GM. Bind both approvals to the same stage and digest of the basis and rules. Default to still-only when this scope is missing. A checked public flag, a GM layer's visibility or a freshly loaded image is insufficient.

Keep unrevealed eligible pixels at the owner. Compose from an allowlist **before** masking, scaling, interpolation, edge sampling or labels. Exclude private layers even behind transparent art. Fill unapproved ground opaquely. Revealing a cell cannot add a hidden actor, label or marker. Send the player only complete sanitized opaque results and minimal control envelopes. Never pre-send a concealed source, GM events, raw geometry with hidden endpoints, drafts or a campaign identifier.

For every start, sample and finish check trusted control, current data rights, initiating host, route, lease, generation, running mode, published scene and public revision, active gesture, subject and consulted versions. Freeze prior settled output at start. Allow one active gesture. Constrain all footprints and feedback to the reviewed region. Reject uncertain geometry or eligibility. An unrelated private edit leaves the basis intact. Changed dependencies invalidate further use, even after an identical Undo. Never patch in newer source data. A revoked right to **display** or an unverifiable retained frame is a safety stop.

## Bind the two accepted gestures

- [Token and distance](../design/ux-live.md#ux73). Require a visible, already public token. Show intermediate pose and relevant safe measurement **before release**, clipped in the audience camera. Test the entire path, including between samples. Refuse crossing fog or exposing a hidden origin, destination, text, scale or private obstruction. Never use a private collision to shape a public path. Remove measurement on finish. [Escape](../design/ux-live.md#ux74) restores the initial pose.
- [Public reveal](../design/ux-live.md#ux77). Show the growing aperture as the GM paints. Every new cell must belong to the approved region on the pinned public base. Check the whole brush footprint. Reject an ineligible expansion. Keep pointer, brush outline and hidden terrain outside the region private. Conceal and ordinary fog edits stay private. The release uses the same exact changed [row spans](map-edits.md#preview-and-release) as the accepted stroke. Undo restores data and future mask choices. It cannot erase knowledge or automatically repaint the projector.

Any additional effect would need its own approved subjects, geometry, visibility, lifetime, clearing rule and tests on this same path. Selection or a turn change alone cannot make it public.

**Proposed control** — explicitly authorize each gesture and reset to Private at end. A persistent public tool would need its own approval and clear escape. Standalone rulers, area effects and pings remain [exploratory](../design/ux-live.md#ux78). Exact styles, units and timing remain open.

Next → [Order and cancellation](live-delivery.md) · [Live trials](live-checks.md) · [Physical display](display.md)
