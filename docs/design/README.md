# Campaign GM design references

Choose a workflow below. Open the PNG for layout, typography and visible state. Watch the MP4 for input, transitions and feedback. Compare the implemented Rune view at the same state using synthetic data.

These designs guide implementation. Use the [matrix](../architecture/matrix.md) for scope and [journeys](../architecture/journeys.md) for acceptance. A depicted control alone does not establish a requirement or prove support.

IDs pair a screen with a related interaction. The examples can use different records or states. Letters distinguish stills for one interaction. A dash means there is no dedicated file for that ID.

## Campaign records

| ID | UI still | UX walkthrough |
| --- | --- | --- |
| 01 | [Campaign launcher](ui-images/records/01-campaign-launcher.png) | — |
| 02 | [Record directory](ui-images/records/02-record-directory.png) | [Directory filters](ux-videos/records/02-directory-filters.mp4) |
| 03 | [Location detail](ui-images/records/03-location-detail.png) | — |
| 04 | [Item detail](ui-images/records/04-item-detail.png) | — |
| 36 | [Faction detail · Millers’ Guild](ui-images/records/36-faction-detail-millers-guild.png) | — |
| 37 | [NPC detail · Mara Venn](ui-images/records/37-npc-detail-mara-venn.png) | — |

## Planning and navigation

Use 29 and 31a–b for *The Midnight Crossing* layout. The corresponding clips show hover and editing behavior on *The Last Ferry* (07). Clip 30 follows the Guild Ledger (04) through Story threads (05) to the Old Watermill (03) and back. Keep GM secrets private throughout.

| ID | UI still | UX walkthrough |
| --- | --- | --- |
| 05 | [Story threads](ui-images/navigation/05-story-threads.png) | — |
| 06 | [Relationships](ui-images/navigation/06-relationships.png) | [Explore relationships](ux-videos/navigation/06-explore-relationships.mp4) |
| 07 | [Session preparation](ui-images/navigation/07-session-preparation.png) | — |
| 08 | [Global search](ui-images/navigation/08-global-search.png) | [Command palette](ux-videos/navigation/08-command-palette.mp4) |
| 29 | [Session NPC hover preview](ui-images/navigation/29-session-npc-hover-preview.png) | [Hover over linked locations and threads](ux-videos/navigation/29-hover-linked-records.mp4) |
| 30 | — | [Follow a record link](ux-videos/navigation/30-follow-a-record-link.mp4) |
| 31 | [31a · Read session](ui-images/navigation/31a-session-reading.png) · [31b · Edit session](ui-images/navigation/31b-session-editing.png) | [Edit and save the prep checklist](ux-videos/navigation/31-edit-and-save-prep-checklist.mp4) |

## Map editor

Use 32 to see how the toolbar changes across tools. Check [map proposals](../architecture/map-apply.md) and [live edits](../architecture/map-edits.md) before deciding when an edit commits.

| ID | UI still | UX walkthrough |
| --- | --- | --- |
| 09 | [Asset library](ui-images/map-editor/09-asset-library.png) | [Place several assets](ux-videos/map-editor/09-place-several-assets.mp4) |
| 10 | [Modular roads](ui-images/map-editor/10-modular-roads.png) | [Connect and reshape roads](ux-videos/map-editor/10-connect-and-reshape-roads.mp4) |
| 11 | [Building groups](ui-images/map-editor/11-building-groups.png) | [Edit one part of a group](ux-videos/map-editor/11-edit-one-part-of-a-group.mp4) |
| 12 | [Layers](ui-images/map-editor/12-layers.png) | [Organize layers](ux-videos/map-editor/12-organize-layers.mp4) |
| 13 | [Terrain painting](ui-images/map-editor/13-terrain-painting.png) | [Paint terrain](ux-videos/map-editor/13-paint-terrain.mp4) |
| 14 | [Map pin preview](ui-images/map-editor/14-map-pin-preview.png) | [Preview a map pin](ux-videos/map-editor/14-preview-a-map-pin.mp4) |
| 32 | — | [Switch contextual tools](ux-videos/map-editor/32-switch-contextual-tools.mp4) |

## Agent edits and history

Compare proposal review (15–16), live CLI feedback (35) and read-only replay (24). Preserve unrelated drafts during [sync](../architecture/sync.md#protect-the-draft). [Follow](../architecture/follow.md#follow-controls) starts off even though 27 shows it enabled.

| ID | UI still | UX walkthrough |
| --- | --- | --- |
| 15 | [Map change review](ui-images/collaboration/15-map-change-review.png) | [Compare a map proposal](ux-videos/collaboration/15-compare-a-map-proposal.mp4) |
| 16 | [Record proposal](ui-images/collaboration/16-record-proposal.png) | [Accept a field change](ux-videos/collaboration/16-accept-a-field-change.mp4) |
| 24 | [Agent activity](ui-images/collaboration/24-agent-activity.png) | [Replay an agent edit](ux-videos/collaboration/24-replay-an-agent-edit.mp4) |
| 25 | [Editing conflict](ui-images/collaboration/25-editing-conflict.png) | [Preserve a conflicting draft](ux-videos/collaboration/25-preserve-a-conflicting-draft.mp4) |
| 26 | [Undo and redo](ui-images/collaboration/26-undo-and-redo.png) | [Undo and redo](ux-videos/collaboration/26-undo-and-redo.mp4) |
| 33 | — | [Follow a batch edit as a grove fills in](ux-videos/collaboration/33-follow-a-batch-edit.mp4) |
| 35 | — | [CLI adds, scales and moves a house (v2)](ux-videos/collaboration/35-cli-add-scale-move-house-v2.mp4) |

## Running encounters

| ID | UI still | UX walkthrough |
| --- | --- | --- |
| 17 | [Initiative](ui-images/encounters/17-initiative.png) | [Advance initiative](ux-videos/encounters/17-advance-initiative.mp4) |
| 18 | [Token movement](ui-images/encounters/18-token-movement.png) | [Measure and move a token](ux-videos/encounters/18-measure-and-move-a-token.mp4) |
| 19 | [Fog of war](ui-images/encounters/19-fog-of-war.png) | [Reveal fog of war](ux-videos/encounters/19-reveal-fog-of-war.mp4) |
| 20 | [Live session notes](ui-images/encounters/20-live-session-notes.png) | [Take live notes](ux-videos/encounters/20-take-live-notes.mp4) |

## Player display and puzzles

- **21 at 0:06** shows daylight staged privately while Live stays frozen at night. Use 22 for player-only output. Safety stops override Pause.
- **28 at 0:05** shows blank output after reconnect. The preview artwork is illustrative. [Display loss](../architecture/presenter.md#idle-and-reconnect) discards Live, Next and approvals. Start blank, stage again, review and explicitly Publish.
- **23** shows the GM operating a mill lock. Apply the private controls and approved still workflow to [Nine Lanterns](../architecture/puzzles.md#private-play), the bundled beta puzzle.

| ID | UI still | UX walkthrough |
| --- | --- | --- |
| 21 | [Projection controls](ui-images/presentation/21-projection-controls.png) | [Publish, pause, stage daylight and resume](ux-videos/presentation/21-publish-pause-stage-and-resume.mp4) |
| 22 | [Player display](ui-images/presentation/22-player-display.png) | — |
| 23 | [Mill lock · GM controls](ui-images/presentation/23-puzzle-presentation.png) | [Present a puzzle](ux-videos/presentation/23-present-a-puzzle.mp4) |
| 28 | [Display recovery](ui-images/presentation/28-display-recovery.png) | [Recover a disconnected display](ux-videos/presentation/28-recover-a-disconnected-display.mp4) |

## Preferences and accessibility

| ID | UI still | UX walkthrough |
| --- | --- | --- |
| 27 | [Preferences](ui-images/preferences/27-preferences.png) | — |
| 34 | — | [Enable reduced motion and observe an agent move](ux-videos/preferences/34-reduce-motion.mp4) |
