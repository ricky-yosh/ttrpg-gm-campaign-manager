# Campaign GM architecture

[Product brief](../../README.md) · **Proposed design.** One local Blood owner commits campaign changes. Only GM approval reveals new content. Safety stops blank the display.

| Start here | Follow the decision |
| --- | --- |
| Save session work | [Owner](owner.md) → [Campaign model](model.md) → [Commit and recovery](save.md) → [History](history.md) → [Package upgrades](migration.md) |
| Watch an agent edit | [RPC](rpc.md) → [GUI catch-up](sync.md) → [Follow](follow.md) · [Query history](audit.md) · [Workspace research](../research/workspace.md) |
| Run a map and reveal a clue | [Map edits](map-edits.md) → [Presenter](presenter.md) · [Puzzles](puzzles.md) · [Live session research](../research/live-map-updates.md) |
| Qualify the stack | [Milestones](milestones.md) → [Probes](gates.md) → [Tear pilot](tear.md) · [Mac display](display.md) |
| Reproduce or report a failure | [Research brief](../research/debug-and-diagnostics.md) → [Dev-only Debug](debug.md) · [Copy Diagnostics](diagnostics.md) · [Checks](diagnostic-checks.md) |
| Audit coverage | [Post-merge audit](../research/post-merge-audit.md) · [Matrix](matrix.md) → [Three acceptance journeys](journeys.md) · [PR reports](projections.md) · [Public Pages viewer](projections-pages.md) |

The GM runs the app offline on macOS. Linux covers development and headless checks. Players need only the read-only projector.
