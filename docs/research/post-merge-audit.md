# What changed after the combined PR?

[Architecture](../architecture/README.md) · **Offline audit of [`497fb47`](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/tree/497fb47012446fe0852f8433b051960f1a7ad98e).** The earlier local audit at `532debe` supplied draft language and candidate cases. It was never merged. The merged requirements, decision pages and [project instructions](../../AGENTS.md) establish scope. No runtime acceptance was earned.

| Finding at the baseline | Evidence and disposition |
| --- | --- |
| Stale build instructions and missing sequence | [Reset #4](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/4) removed the two apps. The [README](../../README.md#historical-builds-and-references) now labels the old picker. [Milestones](../architecture/milestones.md) route prerequisites to the manual matrix. |
| Conflicting open order and incomplete save checks | Recovery preceded schema checks despite a no-write rule for unsupported formats. [Admission](../architecture/migration.md#format-and-compatibility) and [J1 storage cases](../architecture/storage-checks.md) cover lock ownership, sidecars, invalid groups and recovery. [J1](../architecture/journeys.md#j1-save-and-reopen) now checks linked prep and pins used by Follow. |
| Missing service and privacy checks | The bounded wire and full snapshot contracts lacked an interrupted transfer test. Clear Activity leaves the revision unchanged. [J2 service checks](../architecture/service-checks.md) cover both and distinguish a stale cursor from a mismatched session binding. [Follow checks](../architecture/journeys.md#j2-live-comparisons) cover draft return and private layout changes. |
| Missing separation of evidence | [J3](../architecture/journeys.md#j3-reveal-a-clue) lacked approval replacement and failed-delivery cases. [The matrix](../architecture/matrix.md#evidence-rules) now separates the output boundary, Tear qualification, replay, helper confinement and physical display. |
| Incomplete distribution and Copy checks | [PR #10](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/10) described Copy and test-only controls. [Diagnostic cases](../architecture/diagnostic-checks.md) now check release contents, denial, owner-down CLI upgrade, clipboard cancellation and rotation in separate trials. |
| Missing coverage guard | The baseline extractor included 29 IDs and omitted the five separately defined diagnostic cases. [The coverage test](../../.github/projections/journey-contracts/test_coverage.py) checks all manual case routes without expanding [the report](../architecture/projections.md#what-the-counts-cover). |
| Stale report links | The original publisher could keep an obsolete link. [Publisher tests](../../scripts/test-publish-projections.py) now cover the reviewed revision, comment ordering, failure and recovery. |

## Open decisions and evidence limits at that baseline

Choose the [local recording default](debug-and-diagnostics.md#what-should-a-gm-share), which [legacy formats](../architecture/migration.md) to qualify and whether to prototype [workspace options](workspace.md). Follow defaults and retention limits need trials. Caller binding and all [stack gates](../architecture/gates.md) remain unqualified.

Reviewed local Git history, the available project instructions and the standalone panel research listed in the workspace record. Complete chat history, external references and live GitHub settings were not independently verified. No campaign, shipped app or projector was used. [Native viewer evidence](../architecture/projections-native.md#local-evidence) is tracked separately.

## Later alignment

The GM’s audit brief confirmed [both CLIs before the GUI](../architecture/milestones.md), the [JSON-RPC default](../architecture/rpc.md) from `d3472c9` and the [map gestures](../architecture/map-edits.md) and [projector behavior](../architecture/presenter.md#idle-and-reconnect) studied in `62f04db`. Both research commits started from the `e735940` line. Their [byte counts](fog-payloads.md) cannot establish battery life or projector safety.

Compared the local audit at `234fae0` with [main at `c84afaf`](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/commit/c84afaf447efe0c9dee1018a885570f8115ab382). [PR #16](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/16) supersedes the old Pages workflow. Keep [native report approval](../architecture/projections-native.md) separate from app evidence.

Next → [Current open choices](../architecture/matrix.md#open-choices) · [Report scope](../architecture/projections.md#what-the-counts-cover)
