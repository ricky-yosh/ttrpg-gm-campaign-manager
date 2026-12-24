# Campaign GM progress

[Beta guide](../docs/beta.md) · [Delivery order](../docs/architecture/milestones.md) · [Open choices](../docs/architecture/matrix.md#open-choices)

## Where to resume

1. Find the feature in the [dependency queue](queue.md#requirements). Read its scope, state, prerequisites and evidence by target. A missing qualification limits what you can claim. Independent beta work can continue.
2. Find the same Q ID in the [matrix](../docs/architecture/matrix.md). Follow its owning contract and acceptance cases. For UI work, compare the [design references](../docs/design/README.md) with the GM workflow.
3. Choose a [focused check](../docs/architecture/verification.md) for the change. For a process boundary, use the [native trial index](../tests/native/README.md) with matching builds. Use disposable synthetic fixtures only.

## Find a run

| Question | Evidence |
| --- | --- |
| Which regressions did the beta audit reproduce? | [Linux fixes, checks and an unexplained refusal](beta-audit.md) |
| Did the native process drivers reproduce earlier observations? | [Linux trials](native-tests.md) · [Apple Silicon comparisons](native-tests.md#apple-silicon-comparisons) |
| What did the Mac helper and hidden GM window exercise? | [Native puzzle checks](native-puzzles.md#integrated-mac-checks) · [Qualification limits](native-puzzles.md#qualification-limits) |
| Which build ran, and what still needs manual testing? | [Integration log](log.md) · [Deferred and manual checks](log.md#deferred-and-manual-checks) |

## Updating a result

Keep the ID stable. Update its [queue row](queue.md) with the state, evidence or blocker for each affected target. Use the [matrix definitions](../docs/architecture/matrix.md#evidence-rules) for scope and state. A successful experiment cannot approve an open choice.

- Record source and spec revisions, build, OS, architecture, tools, engine, fixture and commands. Compare expected and observed results, include counts and link retained artifacts. Follow the [evidence and replay rules](../docs/architecture/verification.md#what-counts) for failures too. Exclude campaign data and secrets.
- Keep the matrix’s backend, CLI and GUI notes aligned with the affected surfaces. When coverage changes, update the owning cases, [journeys](../docs/architecture/journeys.md), matrix and queue together. Reopen affected rows and dependents after a change or counterexample.
- Run the [documentation checks](../.github/workflows/docs.yml) from the repository root. They check links, case routes and dependencies. They grant no runtime credit.

```sh
python3 scripts/check-coverage.py
python3 scripts/check-doc-links.py
python3 -B scripts/test-coverage.py
git diff --check
```
