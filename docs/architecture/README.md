# Campaign GM architecture

[Product brief](../../README.md) · **Proposed design.** One local Blood owner commits campaign changes. Only a separate GM approval changes what players see.

| Start here | Follow the decision |
| --- | --- |
| Save session work | [Owner](owner.md) → [Campaign model](model.md) → [Commit and recovery](save.md) → [History](history.md) → [Package upgrades](migration.md) |
| Watch an agent edit | [RPC](rpc.md) → [GUI catch-up](sync.md) → [Live comparisons](follow.md) · [Query history](audit.md) |
| Reveal a clue | [Presenter](presenter.md) → [Puzzles](puzzles.md) |
| Qualify the stack | [Probes](gates.md) → [Tear pilot](tear.md) · [Mac display](display.md) |
| Reproduce or report a failure | [Research brief](../research/debug-and-diagnostics.md) → [Dev-only Debug](debug.md) · [Copy Diagnostics](diagnostics.md) · [Checks](diagnostic-checks.md) |
| Audit coverage | [Matrix](matrix.md) → [Three acceptance journeys](journeys.md) · [PR reports](projections.md) |

The GM runs the app offline on macOS. Linux covers development and headless checks. Players need only the read-only projector.
