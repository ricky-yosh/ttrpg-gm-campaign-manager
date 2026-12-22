# Campaign GM architecture

[Product brief](../../README.md) · **Accepted direction, runtime pending.** One local Blood owner and embedded Turso serve the GM on macOS. The GM alone publishes to a separate read-only projector. Linux covers development and headless checks.

Follow the [milestones](milestones.md) from backend and both CLIs to the Rune GUI in Blood. The [implementation matrix](matrix.md) separates [decisions from evidence](matrix.md#evidence-rules).

| Workflow | Contract | What would prove it? |
| --- | --- | --- |
| Save and reopen | [Owner](owner.md) → [Model](model.md) → [Save](save.md) · [History](history.md) · [Migration](migration.md) | [J1](journeys.md#j1-save-and-reopen) |
| Make and observe an edit | [JSON-RPC](rpc.md) → [Catch-up](sync.md) → [Follow](follow.md) · [Query history](audit.md) | [Service](service-checks.md) · [J2](journeys.md#j2-observe-an-agent) |
| Reproduce or explain a failure | [Dev-only Debug](debug.md) · [Offline diagnostics and later Copy](diagnostics.md) | [Distribution and privacy](diagnostic-checks.md) |
| Run a map | [Token, fog and pin edits](map-edits.md) → [Player recovery](presenter.md#idle-and-reconnect) | [Gestures](map-checks.md) · [Mac trials](../research/live-map-benchmark.md) |
| Build or revise a map (planned) | [Mill Lane walkthrough](map-authoring.md) · [Decision record](map-decision.md) · [Agent tools](map-tools.md) | [Authoring checks](map-authoring-checks.md) · [Matrix](matrix.md#map-authoring) |
| Reveal a clue | [Presenter](presenter.md) · [Puzzle plugins](puzzles.md) | [J3](journeys.md#j3-reveal-a-clue) · [Generated replay](presenter-checks.md) · [Physical output](display.md) |

[Verification](verification.md) · [Stack probes](gates.md) · [Open choices](matrix.md#open-choices) · [Audit trail](../research/architecture-audit.md) · [PR reports](projections.md) · [Native report approval](projections-native.md)

Research → [RPC alternatives](../research/rpc-codecs.md) · [Workspace and Zoom](../research/workspace.md) · [Debug and diagnostics](../research/debug-and-diagnostics.md)
