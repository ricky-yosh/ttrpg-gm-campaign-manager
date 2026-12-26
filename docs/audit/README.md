# What does the current app actually do?

[Architecture](../architecture/README.md) · [Requirements](../architecture/matrix.md) · [Design authority](../design/revisions.md) · [Progress](../../PROGRESS/README.md)

**Preserve the owner and permission boundaries while replacing the single private shell.** This source walk follows [the pre-UI baseline](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/tree/11a70719fb1ae37f2b573441db28fd0af06e0599) with Blood 0.0.23. Links name code and tests to revisit. Only the [run index](../../PROGRESS/README.md#find-a-run) establishes what ran on a particular target.

1. Start at [launch and command search](shell.md). Inspect [Rune windows and controls](native.md) before changing layout, placement, focus or lifecycle.
2. Follow [records, encounters and notes](records.md) through [owner services](services.md), [draft conflicts and Activity](collaboration.md) and [Undo, Settings and Copy](settings.md).
3. Compare [maps, painting and artwork](maps.md) and [private puzzles](puzzles.md) with [the actual reveal path](presentation.md). Examine [display safety](routing.md) separately from the [modeled races](concurrency.md).
4. Pick the affected Q in the [queue](../../PROGRESS/queue.md#requirements). Run `python3 scripts/check-coverage.py --focus Q26` with that ID to see the contract, comparisons, surface gaps and acceptance route together.

## What to change first

- Keep the [owner, CLI and ordered sink](services.md) running on a matched Blood build. Reproduce the fixed cases before expanding caller policy or delivery.
- Probe native routing and callback safety before moving a real editor. Consolidate [controls and layout](native.md) on one data client. Preserve input, stable targets and drafts before adding more views.
- In parallel prove [map rights and alpha](maps.md) and [public scene eligibility and fences](presentation.md) headlessly. Repeat through the GM controls. [Milestones](../architecture/milestones.md) order the remaining UI work and physical checks.

## Read evidence narrowly

The bundled paths start in [launcher](../../cmd/launcher/main.blood), [GM](../../cmd/gm/main.blood), [player](../../cmd/player/main.blood), [CLI](../../cmd/campaign/main.blood), [owner](../../cmd/owner/main.blood) and [puzzle helper](../../cmd/puzzle/main.blood). A declared command, test driver or drawing does not make a workflow reachable. Check the distinction in each path.

- [gmview](../../pkg/gmview/types.blood) carries context and effects. It does not host a second desktop. Preserve the port checks when combining controls.
- [Gate R](../../scripts/check-ui.py) builds a synthetic authority in a temporary workspace. [Hidden GM](../../tests/gm/window.blood) uses [test routing](../../tests/gm/route.m). [Hidden player](../../tests/player/hidden.blood) can inspect submissions without a physical projector. Keep their distinct oracles until real paths have equivalent coverage.
- [Package allowlists](../../scripts/ci/distribution.py) and [distribution checks](../../tests/native/distribution.blood) exclude the design library, lab programs and probes. Repeat against the exact archive. A source review cannot certify a built package.

Next → [Known gaps and evidence rules](../architecture/matrix.md#evidence-rules) · [Compare running UI](../architecture/verification.md#ui-completion)
