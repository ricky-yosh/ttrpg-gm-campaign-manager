# What can be verified first?

[Architecture](README.md) · **Proposed order. Every milestone is blocked.** Use the [gate experiments](gates.md) for prerequisites and the [manual matrix](matrix.md) for evidence. A passing probe unlocks work. Each product claim needs its own run.

| Milestone | Prerequisites | Exit checks |
| --- | --- | --- |
| One local owner | B on Linux and macOS | Exercise the lock, peer checks, both launch orders and shutdown with test peers. Repeat with disposable packages in [J1-S](storage-checks.md#one-owner) after T. |
| Durable campaign | B and T | [J1](journeys.md#j1-save-and-reopen), [guard and recovery checks](storage-checks.md) and [J1-H.1, J1-H.4 and J1-H.5](journeys.md#j1-history-controls) on disposable packages. Run the owner portions of J1-H.2 and J1-H.3 here. Qualify each [upgrade reader](migration.md) separately. |
| CLI and service | Durable campaign | [Wire, retry and resync checks](service-checks.md), [map commands](map-checks.md#owner-commands), [history privacy](journeys.md#j2-history-privacy) with proven caller binding and [offline diagnostics](diagnostic-checks.md#offline-report) on a distribution build. |
| Private presentation | Durable campaign, CLI, trusted GM control and ordered test sink | [J3](journeys.md#j3-reveal-a-clue) at the output boundary, then E and [generated replay](tear.md#qualification-and-replay). Run [Debug setup](diagnostic-checks.md#disposable-setup) and [save fault checks](diagnostic-checks.md#save-and-restart) in test builds only. |
| Shared editing on Mac | Durable campaign, CLI and R | [J2](journeys.md#j2-observe-an-agent), [map gestures](map-checks.md#gm-gestures), [Follow](journeys.md#j2-live-comparisons) and [Settings UI for J1-H.2 and J1-H.3](journeys.md#j1-history-controls). Verify physical routing under D. |
| In-person session | Shared editing, private presentation and a distribution build | [Test controls absent](diagnostic-checks.md#release-boundary) and [physical display D](display.md). Record [live map costs](map-checks.md#workload-budget) separately from distribution checks. Check [puzzles](puzzles.md#puzzle-checks) after D and H. Verify the [later Copy button](diagnostic-checks.md#copy-in-the-gm-window) separately. |

The Rune and helper probes R and H can start after B while T is pending. The deterministic J3 checks and Mac tests can proceed independently of E. No generated run replaces projector evidence. [Representative campaign review](migration.md#representative-campaign-review) needs separate authorization. The [workspace options](../research/workspace.md) remain research.

Next → [Evidence rules](matrix.md#evidence-rules) · [Three journeys](journeys.md)
