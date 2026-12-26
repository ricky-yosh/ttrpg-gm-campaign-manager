# Campaign GM architecture

[Product brief](../../README.md) · [Beta guide](../beta.md) · [CLI examples](../../cmd/campaign/README.md) · [Design references](../design/README.md)

The [native GM window](../../pkg/desktop/window.blood) and [ordinary CLI](../../cmd/campaign/main.blood) share one [Blood owner](../../cmd/owner/main.blood). Only the owner writes the campaign through pure Blood `pkg/bsqlite`. On Mac, only the GM can publish to the read-only [player process](../../cmd/player/main.blood). A separate [helper](../../cmd/puzzle/main.blood) runs private puzzles. Linux runs headless. The [Debug CLI](../../cmd/labtool/main.blood) uses a development-only owner.

Read the [source audit](../audit/README.md) for current paths and gaps. Choose a workflow or follow a [queue ID](../../PROGRESS/queue.md#requirements) to its [matrix row](matrix.md) for code and checks. See [run evidence](../../PROGRESS/README.md#find-a-run) for results and limits.

| Workflow | Owning contracts | Acceptance checks |
| --- | --- | --- |
| Save and reopen | [Owner](owner.md) → [Model](model.md) → [Save](save.md) · [History](history.md) · [Migration](migration.md) | [J1](journeys.md#j1-save-and-reopen) · [Mac editing](journeys.md#j1-mac-editing) · [Storage](storage-checks.md) |
| Arrange private work | [Visual language](visuals.md) → [Workspaces](workspaces.md) → [Native hosts](windows.md) | [UI](journeys.md#j2-native-ui) · [Workspace checks](workspace-checks.md) |
| Make and observe an edit | [JSON-RPC](rpc.md) → [Catch-up](sync.md) → [Follow](follow.md) · [Query history](audit.md) | [Service](service-checks.md) · [J2](journeys.md#j2-observe-an-agent) |
| Preview a link or review a suggestion | [Linked-record cards](link-previews.md) · [Ordinary proposals](record-proposals.md) | [Ferry fixture](record-checks.md) |
| Reproduce or explain a failure | [Dev-only Debug](debug.md) · [Offline diagnostics and Copy](diagnostics.md) | [Distribution and privacy](diagnostic-checks.md) |
| Run a map | [Token, fog and pin edits](map-edits.md) → [Player recovery](presenter.md#idle-and-reconnect) | [Gestures](map-checks.md) · [Mac workload](map-checks.md#workload-budget) |
| Import or delegate private map edits | [Scoped authorization](map-access.md) · [Transparent artwork](source-art.md) | [Action grants](map-access.md#scoped-map-checks) · [Alpha oracle](source-art.md#transparent-import-checks) |
| Organize and paint a map | [Layers](map-layers.md) → [Terrain](terrain.md) · [Independent copies](map-assets.md#originals-and-placed-copies) | [Watermill and tile checks](map-art-checks.md) |
| Build or revise a map | [Mill Lane walkthrough](map-authoring.md) · [Decision record](map-decision.md) · [Agent tools](map-tools.md) | [Authoring checks](map-authoring-checks.md) · [Matrix](matrix.md#map-authoring) |
| Reveal a clue | [Presenter](presenter.md) · [Trusted displays](audience-route.md) | [J3](journeys.md#j3-reveal-a-clue) · [Generated replay](presenter-checks.md) · [Physical output](display.md) |
| Act on a published scene | [Live Play](live-play.md) · [Delivery](live-delivery.md) · [NPC portrait](npc-projection.md) | [Positive and negative cases](live-checks.md) · [Physical evidence](display.md#live-map-checks) |
| Run a private puzzle | [Mac helper and private play](puzzles.md) · [Authoring](../puzzle-authoring.md) | [Confinement and reviewed stills](puzzles.md#puzzle-checks) |

[Milestones](milestones.md) · [Verification](verification.md) · [Stack gates](gates.md) · [Open choices](matrix.md#open-choices) · [Research and audits](../research/README.md)
