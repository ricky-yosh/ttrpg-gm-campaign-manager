# Campaign GM design references

**Original designs 01–37 are below.** Numbered interactions use different IDs.
Choose [workspaces and panes](ux-workspaces.md), [native windows](ux-windows.md),
[adaptive editors](ux-editors.md), [agent activity](ux-activity.md) or
[Live Play and NPCs](ux-live.md). Read [revision precedence](revisions.md)
before comparing older states. [Inventory and recovery](inventory.md) covers all imports.

Use the [component guide](components.md) to map these references to native controls. Start at a [matrix requirement](../architecture/matrix.md) or follow a Q link below to its owner, implementation and [acceptance plan](../architecture/journeys.md). Use the PNG for layout and visible state, the MP4 for interactions and feedback. Capture the running Mac app with synthetic data under the [UI completion procedure](../architecture/verification.md#ui-completion).

**Compare only the stated behavior within the linked scope.** A design does not approve features or prove implementation. **Proposed** and **deferred** work retain their matrix status. **Explore** means the concept has no approved contract. Flag conflicts for review and follow the owning decision.

An ID pairs related media. Subjects and states can differ. Letters distinguish stills for one interaction. A dash means no dedicated file.

For [12](#d12), [13](#d13), [16](#d16) and [29](#d29), compare the
approved behavior. The clips and stills use 1600 × 1000 pixels except the
1585 × 992 still for 29. Record window size and display scale separately.
Match the [Sea Glass hierarchy](../architecture/visuals.md) within the approved scope. Use the [current decisions](revisions.md) for placement and behavior.

## Campaign records

| ID | UI still | UX walkthrough | Contract and limits |
| --- | --- | --- | --- |
| 01 | <a name="d01"></a>[Campaign launcher](ui-images/records/01-campaign-launcher.png) | — | [Q09](../architecture/matrix.md#q09) · [Q06](../architecture/matrix.md#q06)<br>Create and reopen. Recent artwork, gallery and Continue are exploratory. |
| 02 | <a name="d02"></a>[Record directory](ui-images/records/02-record-directory.png) | [Directory filters](ux-videos/records/02-directory-filters.mp4) | [Q05](../architecture/matrix.md#q05)<br>Browse and find records. The pictured filters, portraits and sort options are exploratory. |
| 03 | <a name="d03"></a>[Location detail](ui-images/records/03-location-detail.png) | — | [Q05](../architecture/matrix.md#q05)<br>Location text and links. Dedicated resident and scene tabs are exploratory. |
| 04 | <a name="d04"></a>[Item detail](ui-images/records/04-item-detail.png) | — | [Q05](../architecture/matrix.md#q05)<br>Item and linked records. Custom item fields and artwork are exploratory. |
| 36 | <a name="d36"></a>[Faction detail · Millers’ Guild](ui-images/records/36-faction-detail-millers-guild.png) | — | [Q05](../architecture/matrix.md#q05)<br>Faction detail and membership-derived roster. Other affiliations cannot add members. |
| 37 | <a name="d37"></a>[NPC detail · Mara Venn](ui-images/records/37-npc-detail-mara-venn.png) | — | [Q05](../architecture/matrix.md#q05) · [Q17](../architecture/matrix.md#q17)<br>NPC name, text and links. Bespoke fields are exploratory. See [portrait view](ux-editors.md#ux26) and [optional projection](ux-live.md#ux81). No concurrent rename is shown. |

## Planning and navigation

Use 29 and 31a–b for *The Midnight Crossing* layout. The corresponding clips show hover and editing behavior on *The Last Ferry* (07). Clip 30 follows the Guild Ledger (04) through Story threads (05) to the Old Watermill (03) and back. Keep GM secrets private throughout.

| ID | UI still | UX walkthrough | Contract and limits |
| --- | --- | --- | --- |
| 05 | <a name="d05"></a>[Story threads](ui-images/navigation/05-story-threads.png) | — | [Q05](../architecture/matrix.md#q05)<br>Linked story threads. Lead checklists and lifecycle states need a decision. |
| 06 | <a name="d06"></a>[Relationships](ui-images/navigation/06-relationships.png) | [Explore relationships](ux-videos/navigation/06-explore-relationships.mp4) | [Q05](../architecture/matrix.md#q05)<br>Affiliations only. Graph layout and zoom are exploratory. A role alone cannot put an NPC on a roster. |
| 07 | <a name="d07"></a>[Session preparation](ui-images/navigation/07-session-preparation.png) | — | [Q05](../architecture/matrix.md#q05)<br>Private session prep and links. Scene blocks and checklist structure are exploratory. |
| 08 | <a name="d08"></a>[Global search](ui-images/navigation/08-global-search.png) | [Command palette](ux-videos/navigation/08-command-palette.mp4) | [Q21](../architecture/matrix.md#q21)<br>Top search and keyboard access for Agent Activity. Global record results and quick creation are exploratory. |
| 29 | <a name="d29"></a>[Session NPC hover preview](ui-images/navigation/29-session-npc-hover-preview.png) | [Hover over linked locations and threads](ux-videos/navigation/29-hover-linked-records.mp4) | [Q56](../architecture/matrix.md#q56) · [Q05](../architecture/matrix.md#q05)<br>**Accepted** private previews on record links, with keyboard and VoiceOver access. Compare Mara in the still, the mill at 0:03 and the thread at 0:06. Portraits and checklist details remain illustrative. |
| 30 | <a name="d30"></a>— | [Follow a record link](ux-videos/navigation/30-follow-a-record-link.mp4) | [Q05](../architecture/matrix.md#q05)<br>Read linked records without losing a draft. A general navigation history is exploratory. |
| 31 | <a name="d31"></a>[31a · Read session](ui-images/navigation/31a-session-reading.png) · [31b · Edit session](ui-images/navigation/31b-session-editing.png) | [Edit and save the prep checklist](ux-videos/navigation/31-edit-and-save-prep-checklist.mp4) | [Q05](../architecture/matrix.md#q05)<br>Read (31a), edit (31b) and explicitly save prep. Rich text and checklist controls are exploratory. |

## Map editor

Layers and terrain strokes are accepted private edits. Keep [structural proposals](../architecture/map-apply.md) and [live gestures](../architecture/map-edits.md) separate. No layer toggle, edit or Apply publishes.

| ID | UI still | UX walkthrough | Contract and limits |
| --- | --- | --- | --- |
| 09 | <a name="d09"></a>[Asset library](ui-images/map-editor/09-asset-library.png) | [Place several assets](ux-videos/map-editor/09-place-several-assets.mp4) | [Q39](../architecture/matrix.md#q39) · [Q42](../architecture/matrix.md#q42)<br>**Proposed** local asset search and placement. No bundled library or interchange promise. |
| 10 | <a name="d10"></a>[Modular roads](ui-images/map-editor/10-modular-roads.png) | [Connect and reshape roads](ux-videos/map-editor/10-connect-and-reshape-roads.mp4) | [Q40](../architecture/matrix.md#q40)<br>**Proposed** connected roads and refits. Handles and width controls are illustrative. |
| 11 | <a name="d11"></a>[Building groups](ui-images/map-editor/11-building-groups.png) | [Edit one part of a group](ux-videos/map-editor/11-edit-one-part-of-a-group.mp4) | [Q39](../architecture/matrix.md#q39)<br>**Proposed** editable parts within a group. Resize and ungroup controls need review. |
| 12 | <a name="d12"></a>[Layers](ui-images/map-editor/12-layers.png) | [Organize layers](ux-videos/map-editor/12-organize-layers.mp4) | [Q54](../architecture/matrix.md#q54)<br>**Accepted** layers. Compare Buildings in the still, Watermill below Roads at 0:03, hidden at 0:05 and locked at 0:08. The Pins row is illustrative. Visibility grants no player access. |
| 13 | <a name="d13"></a>[Terrain painting](ui-images/map-editor/13-terrain-painting.png) | [Paint terrain](ux-videos/map-editor/13-paint-terrain.mp4) | [Q55](../architecture/matrix.md#q55)<br>**Accepted** textured painting and edge softness. Compare the 144 → 72 px change at 0:06–0:09. Swatches, values and toolbar are illustrative. Fog stays independent. |
| 14 | <a name="d14"></a>[Map pin preview](ui-images/map-editor/14-map-pin-preview.png) | [Preview a map pin](ux-videos/map-editor/14-preview-a-map-pin.mp4) | [Q05](../architecture/matrix.md#q05) · [Q36](../architecture/matrix.md#q36)<br>Linked pin and location. Hovering a map pin remains exploratory. [29](#d29) covers record links. Compare the notes state separately in 20. |
| 32 | <a name="d32"></a>— | [Switch contextual tools](ux-videos/map-editor/32-switch-contextual-tools.mp4) | [Explore](../architecture/matrix.md#references-awaiting-review)<br>Contextual toolbar and tool switching. Individual tools retain their own scope. |

## Agent edits and history

Distinguish proposed structural review (15), optional private record proposals (16), ordinary [guarded writes](../architecture/save.md#commit-protocol), committed feedback (35) and read-only replay (24). Preserve unrelated drafts during [sync](../architecture/sync.md#protect-the-draft). [Follow](../architecture/follow.md#follow-controls) starts off even though 27 shows it enabled.

| ID | UI still | UX walkthrough | Contract and limits |
| --- | --- | --- | --- |
| 15 | <a name="d15"></a>[Map change review](ui-images/collaboration/15-map-change-review.png) | [Compare a map proposal](ux-videos/collaboration/15-compare-a-map-proposal.mp4) | [Q41](../architecture/matrix.md#q41) · [Q42](../architecture/matrix.md#q42) · [Q43](../architecture/matrix.md#q43)<br>**Proposed** private comparison and explicit GM Apply after revalidation. Apply never publishes. |
| 16 | <a name="d16"></a>[Record proposal](ui-images/collaboration/16-record-proposal.png) | [Accept a field change](ux-videos/collaboration/16-accept-a-field-change.mp4) | [Q57](../architecture/matrix.md#q57)<br>**Accepted** comparison (0:02) and one explicit guarded acceptance (0:06). Field choices refine one decision. Occupation is illustrative. Refresh stale summaries. See 25 for a separate draft conflict. |
| 24 | <a name="d24"></a>[Agent activity](ui-images/collaboration/24-agent-activity.png) | [Replay an agent edit](ux-videos/collaboration/24-replay-an-agent-edit.mp4) | [Q19](../architecture/matrix.md#q19) · [Q21](../architecture/matrix.md#q21) · [Q22](../architecture/matrix.md#q22) · [Q23](../architecture/matrix.md#q23)<br>Filter and inspect privately. Keep Activity beside work in this workspace only. Explicit Show on Map replays history. Only the current marker stays selectable. |
| 25 | <a name="d25"></a>[Editing conflict](ui-images/collaboration/25-editing-conflict.png) | [Preserve a conflicting draft](ux-videos/collaboration/25-preserve-a-conflicting-draft.mp4) | [Q18](../architecture/matrix.md#q18)<br>Unresolved overlap. The two values omit the base. Preserve all three versions and resolve explicitly before saving. |
| 26 | <a name="d26"></a>[Undo and redo](ui-images/collaboration/26-undo-and-redo.png) | [Undo and redo](ux-videos/collaboration/26-undo-and-redo.mp4) | [Q10](../architecture/matrix.md#q10)<br>Guard and confirm the eligible session edit. No arbitrary rewind. Settings clears and replay are separate. |
| 33 | <a name="d33"></a>— | [Follow a batch edit as a grove fills in](ux-videos/collaboration/33-follow-a-batch-edit.mp4) | [Q19](../architecture/matrix.md#q19) · [Q20](../architecture/matrix.md#q20)<br>Feedback on committed changes only. Coalesce cues for one target. Keep each retained change. Progressive partial commits and work banners are unapproved. |
| 35 | <a name="d35"></a>— | [CLI adds, scales and moves a house (v2)](ux-videos/collaboration/35-cli-add-scale-move-house-v2.mp4) | [Q17](../architecture/matrix.md#q17) · [Q19](../architecture/matrix.md#q19) · [Q42](../architecture/matrix.md#q42) · [Q43](../architecture/matrix.md#q43)<br>Committed feedback only. **Proposed** structural edits still need [GM Apply](../architecture/map-apply.md#apply-once). The clip implies unapproved CLI authority. |

## Running encounters

| ID | UI still | UX walkthrough | Contract and limits |
| --- | --- | --- | --- |
| 17 | <a name="d17"></a>[Initiative](ui-images/encounters/17-initiative.png) | [Advance initiative](ux-videos/encounters/17-advance-initiative.mp4) | [Q05](../architecture/matrix.md#q05)<br>Ordered participants, turn and conditions. Scores, round counters and an on-map tracker are exploratory. |
| 18 | <a name="d18"></a>[Token movement](ui-images/encounters/18-token-movement.png) | [Measure and move a token](ux-videos/encounters/18-measure-and-move-a-token.mp4) | [Q05](../architecture/matrix.md#q05) · [Q32](../architecture/matrix.md#q32) · [Q33](../architecture/matrix.md#q33) · [Q35](../architecture/matrix.md#q35)<br>Placed token, preview and one guarded move. Distance budgets, path rules and HP controls are exploratory. |
| 19 | <a name="d19"></a>[Fog of war](ui-images/encounters/19-fog-of-war.png) | [Reveal fog of war](ux-videos/encounters/19-reveal-fog-of-war.mp4) | [Q32](../architecture/matrix.md#q32) · [Q33](../architecture/matrix.md#q33) · [Q34](../architecture/matrix.md#q34) · [Q35](../architecture/matrix.md#q35) · [Q26](../architecture/matrix.md#q26)<br>Reveal or conceal privately. The clip skips exact review. Fog, including CLI updates, never changes Live automatically. |
| 20 | <a name="d20"></a>[Live session notes](ui-images/encounters/20-live-session-notes.png) | [Take live notes](ux-videos/encounters/20-take-live-notes.mp4) | [Q05](../architecture/matrix.md#q05) · [Q36](../architecture/matrix.md#q36)<br>Same note draft beside Map and in Records. Explicit Save. Formatting, pinning and autosave are exploratory. |

## Player display and puzzles

- **21 at 0:06** shows daylight staged privately while Live stays frozen at night. Use 22 for player-only output. Safety stops override Pause.
- **28 at 0:05** shows blank output after reconnect. The retained preview conflicts with the safety stop. [Display loss](../architecture/presenter.md#idle-and-reconnect) discards Live, Next and approvals. Restore trusted control and a safe route, Start blank, stage again, review and explicitly Publish.
- **23** shows the GM operating a mill lock. Use the [private controls and approved still workflow](../architecture/puzzles.md#private-play) for Nine Lanterns and Rune Pairs. Neither board is depicted.

| ID | UI still | UX walkthrough | Contract and limits |
| --- | --- | --- | --- |
| 21 | <a name="d21"></a>[Projection controls](ui-images/presentation/21-projection-controls.png) | [Publish, pause, stage daylight and resume](ux-videos/presentation/21-publish-pause-stage-and-resume.mp4) | [Q03](../architecture/matrix.md#q03) · [Q26](../architecture/matrix.md#q26) · [Q29](../architecture/matrix.md#q29) · [Q37](../architecture/matrix.md#q37)<br>GM controls and frozen Live. Require exact Review before Publish or Resume and clear Next on success. |
| 22 | <a name="d22"></a>[Player display](ui-images/presentation/22-player-display.png) | — | [Q03](../architecture/matrix.md#q03) · [Q26](../architecture/matrix.md#q26) · [Q29](../architecture/matrix.md#q29) · [Q37](../architecture/matrix.md#q37)<br>Approved flat image only. No GM controls. Static artwork cannot establish routing or redraw behavior. |
| 23 | <a name="d23"></a>[Mill lock · GM controls](ui-images/presentation/23-puzzle-presentation.png) | [Present a puzzle](ux-videos/presentation/23-present-a-puzzle.mp4) | [Q31](../architecture/matrix.md#q31) · [Q26](../architecture/matrix.md#q26)<br>GM play and staging a still. The mill lock is illustrative. Explicit Review and Publish or Resume remain required. |
| 28 | <a name="d28"></a>[Display recovery](ui-images/presentation/28-display-recovery.png) | [Recover a disconnected display](ux-videos/presentation/28-recover-a-disconnected-display.mp4) | [Q26](../architecture/matrix.md#q26) · [Q29](../architecture/matrix.md#q29) · [Q37](../architecture/matrix.md#q37)<br>Blank after display loss. Discard the depicted Next. A data-only disconnect has different rules. |

## Preferences and accessibility

[Follow](../architecture/follow.md#follow-controls) and [local failure recording](../architecture/diagnostics.md#bound-the-local-log) start off in the beta. Both long-term defaults remain open.

| ID | UI still | UX walkthrough | Contract and limits |
| --- | --- | --- | --- |
| 27 | <a name="d27"></a>[Preferences](ui-images/preferences/27-preferences.png) | — | [Q20](../architecture/matrix.md#q20) · [Q49](../architecture/matrix.md#q49)<br>Follow and reduced motion. Report entry only, with Copy qualification deferred. Independent cue, text size and contrast settings are exploratory. |
| 34 | <a name="d34"></a>— | [Enable reduced motion and observe an agent move](ux-videos/preferences/34-reduce-motion.mp4) | [Q20](../architecture/matrix.md#q20)<br>Static, labeled feedback without motion or fades. Check keyboard access separately. |

## Maintain a reference

Use the four columns on this page for originals and the matching topic page
for UX studies. Keep the numeric ID stable across filenames and the row anchor.
Keep original anchors (d01–d37), UX anchors (ux01–ux81) and editions distinct.
Record every source, alias and disposition in [the mapping](sources.tsv).
Use explicit audience labels, including a deliberate blank. A dash records a missing
dedicated state. Require an explicit scope for shared bytes. Follow 31 for
multiple stills. Link the row to each relevant Q and link back from the
matrix’s owning contract cell. If no requirement owns the concept, mark the
row [Explore](../architecture/matrix.md#references-awaiting-review) and list
its ID link under **References awaiting review** in the matrix.
Describe the limits here. Keep criteria in the owning decision or case and
results in the [run log](../../PROGRESS/log.md). Run the [documentation checks](../builds.md#reproduce-the-checks).
