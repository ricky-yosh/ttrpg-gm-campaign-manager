# Campaign GM architecture

[Product brief](../../README.md) · **Beta implementation.** One local Blood owner uses pure Blood `pkg/bsqlite`. The GM alone publishes to a separate read-only player process. Target macOS for play and Linux for headless checks.

Start with [the beta guide](../beta.md) and [CLI examples](../../cmd/campaign/README.md). The [owner](../../cmd/owner/main.blood) serves the [regular CLI](../../cmd/campaign/main.blood) and the [native GM window](../../pkg/desktop/window.blood). The [player](../../cmd/player/main.blood) and [puzzle helper](../../cmd/puzzle/main.blood) are separate processes. The [Debug CLI](../../cmd/labtool/main.blood) uses a development-only owner. Follow the [milestones](milestones.md) and [focused checks](verification.md). The [matrix](matrix.md) links requirements to code and [progress](../../PROGRESS/README.md) records the evidence.

| Workflow | Contract | What would prove it? |
| --- | --- | --- |
| Save and reopen | [Owner](owner.md) → [Model](model.md) → [Save](save.md) · [History](history.md) · [Migration](migration.md) | [J1](journeys.md#j1-save-and-reopen) |
| Make and observe an edit | [JSON-RPC](rpc.md) → [Catch-up](sync.md) → [Follow](follow.md) · [Query history](audit.md) | [Service](service-checks.md) · [J2](journeys.md#j2-observe-an-agent) |
| Reproduce or explain a failure | [Dev-only Debug](debug.md) · [Offline diagnostics and Copy](diagnostics.md) | [Distribution and privacy](diagnostic-checks.md) |
| Run a map | [Token, fog and pin edits](map-edits.md) → [Player recovery](presenter.md#idle-and-reconnect) | [Gestures](map-checks.md) · [Mac trials](../research/live-map-benchmark.md) |
| Build or revise a map | [Mill Lane walkthrough](map-authoring.md) · [Decision record](map-decision.md) · [Agent tools](map-tools.md) | [Authoring checks](map-authoring-checks.md) · [Matrix](matrix.md#map-authoring) |
| Reveal a clue | [Presenter](presenter.md) · [Puzzle plugins](puzzles.md) | [J3](journeys.md#j3-reveal-a-clue) · [Generated replay](presenter-checks.md) · [Physical output](display.md) |

[Verification](verification.md) · [Stack probes](gates.md) · [Open choices](matrix.md#open-choices) · [Audit trail](../research/architecture-audit.md) · [PR reports](projections.md) · [Native report approval](projections-native.md)

Research → [RPC alternatives](../research/rpc-codecs.md) · [Workspace and Zoom](../research/workspace.md) · [Debug and diagnostics](../research/debug-and-diagnostics.md)
