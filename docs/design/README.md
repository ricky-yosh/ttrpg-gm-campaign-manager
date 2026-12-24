# Campaign GM design references

Choose a workflow below. Open the PNG for layout, typography and visible state. Watch the MP4 for input, transitions and feedback. Compare the implemented Rune view at the same state using synthetic data.

These designs guide implementation. Use the [matrix](../architecture/matrix.md) for scope and [journeys](../architecture/journeys.md) for acceptance. A depicted control alone does not establish a requirement or prove support.

- For linked records, compare 31a and 31b with 29 and 30. Keep GM secrets private across navigation and previews.
- For external edits, use 35 for the CLI house resize and 25 for conflicts. Preserve unrelated drafts under the [sync contract](../architecture/sync.md).
- For projection, compare 21, 22 and 28 against the [presenter contract](../architecture/presenter.md). Require explicit approval, keep Pause frozen, allow emergency blanking and reconnect blank.

Keep matching numeric IDs across both folders. Letters distinguish stills for one interaction. A dash means no corresponding asset was supplied.

## Campaign records

| ID | UI still | UX walkthrough |
| --- | --- | --- |
| 01 | [Campaign launcher](ui-images/records/01-campaign-launcher.png) | — |
| 02 | [Record directory](ui-images/records/02-record-directory.png) | [Directory filters](ux-videos/records/02-directory-filters.mp4) |
| 03 | [Location detail](ui-images/records/03-location-detail.png) | — |
| 04 | [Item detail](ui-images/records/04-item-detail.png) | — |
| 36 | [Faction detail Millers’ Guild](ui-images/records/36-faction-detail-millers-guild.png) | — |
| 37 | [Npc detail Mara Venn](ui-images/records/37-npc-detail-mara-venn.png) | — |

## Planning and navigation

| ID | UI still | UX walkthrough |
| --- | --- | --- |
| 05 | [Story threads](ui-images/navigation/05-story-threads.png) | — |
| 06 | [Relationships](ui-images/navigation/06-relationships.png) | [Explore relationships](ux-videos/navigation/06-explore-relationships.mp4) |
| 07 | [Session preparation](ui-images/navigation/07-session-preparation.png) | — |
| 08 | [Global search](ui-images/navigation/08-global-search.png) | [Command palette](ux-videos/navigation/08-command-palette.mp4) |
| 29 | [Session NPC hover preview](ui-images/navigation/29-session-npc-hover-preview.png) | [Hover previews](ux-videos/navigation/29-hover-previews.mp4) |
| 30 | — | [Follow a record link](ux-videos/navigation/30-follow-a-record-link.mp4) |
| 31 | [Session reading](ui-images/navigation/31a-session-reading.png) · [Session editing](ui-images/navigation/31b-session-editing.png) | [Switch between reading and editing](ux-videos/navigation/31-switch-between-reading-and-editing.mp4) |

## Map editor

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

| ID | UI still | UX walkthrough |
| --- | --- | --- |
| 15 | [Map change review](ui-images/collaboration/15-map-change-review.png) | [Compare a map proposal](ux-videos/collaboration/15-compare-a-map-proposal.mp4) |
| 16 | [Record proposal](ui-images/collaboration/16-record-proposal.png) | [Accept a field change](ux-videos/collaboration/16-accept-a-field-change.mp4) |
| 24 | [Agent activity](ui-images/collaboration/24-agent-activity.png) | [Replay an agent edit](ux-videos/collaboration/24-replay-an-agent-edit.mp4) |
| 25 | [Editing conflict](ui-images/collaboration/25-editing-conflict.png) | [Preserve a conflicting draft](ux-videos/collaboration/25-preserve-a-conflicting-draft.mp4) |
| 26 | [Undo and redo](ui-images/collaboration/26-undo-and-redo.png) | [Undo and redo](ux-videos/collaboration/26-undo-and-redo.mp4) |
| 33 | — | [Follow a batch edit](ux-videos/collaboration/33-follow-a-batch-edit.mp4) |
| 35 | — | [Agent scale house v2](ux-videos/collaboration/35-agent-scale-house-v2.mp4) |

## Running encounters

| ID | UI still | UX walkthrough |
| --- | --- | --- |
| 17 | [Initiative](ui-images/encounters/17-initiative.png) | [Advance initiative](ux-videos/encounters/17-advance-initiative.mp4) |
| 18 | [Token movement](ui-images/encounters/18-token-movement.png) | [Measure and move a token](ux-videos/encounters/18-measure-and-move-a-token.mp4) |
| 19 | [Fog of war](ui-images/encounters/19-fog-of-war.png) | [Reveal fog of war](ux-videos/encounters/19-reveal-fog-of-war.mp4) |
| 20 | [Live session notes](ui-images/encounters/20-live-session-notes.png) | [Take live notes](ux-videos/encounters/20-take-live-notes.mp4) |

## Player display and puzzles

| ID | UI still | UX walkthrough |
| --- | --- | --- |
| 21 | [Projection controls](ui-images/presentation/21-projection-controls.png) | [Stage publish pause and resume](ux-videos/presentation/21-stage-publish-pause-and-resume.mp4) |
| 22 | [Player display](ui-images/presentation/22-player-display.png) | — |
| 23 | [Puzzle presentation](ui-images/presentation/23-puzzle-presentation.png) | [Present a puzzle](ux-videos/presentation/23-present-a-puzzle.mp4) |
| 28 | [Display recovery](ui-images/presentation/28-display-recovery.png) | [Recover a disconnected display](ux-videos/presentation/28-recover-a-disconnected-display.mp4) |

## Preferences and accessibility

| ID | UI still | UX walkthrough |
| --- | --- | --- |
| 27 | [Preferences](ui-images/preferences/27-preferences.png) | — |
| 34 | — | [Reduce motion](ux-videos/preferences/34-reduce-motion.mp4) |
