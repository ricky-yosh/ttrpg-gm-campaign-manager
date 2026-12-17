# What changed after the combined PR?

[Architecture](../architecture/README.md) · **Historical audit of [`497fb47`](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/tree/497fb47012446fe0852f8433b051960f1a7ad98e).** The merged tree matches the combined Debug, diagnostics and Pages branch. The earlier local audit at `532debe` supplied draft language and candidate cases. It was never merged. The merged requirements, decision pages and [project instructions](../../AGENTS.md) establish scope. No runtime acceptance was earned.

| Finding at the baseline | Evidence and disposition |
| --- | --- |
| Stale build instructions and missing sequence | [Reset #4](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/4) removed the two apps. The [README](../../README.md#historical-builds-and-references) now labels the old picker. [Milestones](../architecture/milestones.md) route prerequisites to the manual matrix. |
| Conflicting open order and incomplete save checks | Recovery preceded schema checks despite a no-write rule for unsupported formats. [Admission](../architecture/migration.md#format-and-compatibility) and [J1 storage cases](../architecture/storage-checks.md) cover lock ownership, sidecars, invalid groups and recovery. [J1](../architecture/journeys.md#j1-save-and-reopen) now checks linked prep and pins used by Follow. |
| Missing service and privacy checks | The bounded wire and full snapshot contracts lacked an interrupted transfer test. Clear Activity leaves the revision unchanged. [J2 service checks](../architecture/service-checks.md) cover both and distinguish a stale cursor from a mismatched session binding. [Follow checks](../architecture/journeys.md#j2-live-comparisons) cover draft return and private layout changes. |
| Missing separation of evidence | [J3](../architecture/journeys.md#j3-reveal-a-clue) lacked approval replacement and failed-delivery cases. [The matrix](../architecture/matrix.md#evidence-rules) now separates the output boundary, Tear qualification, replay, helper confinement and physical display. |
| Incomplete distribution and Copy checks | [PR #10](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/10) described Copy and test-only controls. [Diagnostic cases](../architecture/diagnostic-checks.md) now check release contents, denial, owner-down CLI upgrade, clipboard cancellation and rotation in separate trials. |
| Missing coverage guard | The baseline extractor included 29 IDs and omitted the five separately defined diagnostic cases. [The coverage test](../../.github/projections/journey-contracts/test_coverage.py) checks all manual case routes without expanding [the report](../architecture/projections.md#what-the-counts-cover). |
| Stale comments and incomplete retention checks | The old publisher always linked the ZIP. A failed comment after successful removal could put a reopened PR’s expired page back into the site. [Offline publisher tests](../../scripts/test-publish-projections.py) and [Pages tests](../../scripts/test-projection-pages.py) check revision identity, expiry, all retained pointers, coexistence and partial failures. |

## Open decisions and evidence limits at that baseline

Choose the [local recording default](debug-and-diagnostics.md#what-should-a-gm-share), which [legacy formats](../architecture/migration.md) to qualify and whether to prototype [workspace options](workspace.md). Follow defaults and retention limits need trials. Caller binding and all [stack gates](../architecture/gates.md) remain unqualified.

Reviewed local Git history, the available project instructions and the standalone panel research listed in the workspace record. Complete chat history, external references and live GitHub settings were not independently verified. No campaign, shipped app or projector was used. The [viewer follow-up](projections-viewer.md) records the later two-PR pilot evidence and distinguishes it from the locally tested change to [public report contents](../architecture/projections-pages.md).

## Later alignment

The next pass compared `main` at `e735940` with `d3472c9` ([RPC research](rpc-codecs.md)) and `62f04db` ([map research](live-map-updates.md)). The GM’s audit brief confirmed [both CLIs first](../architecture/milestones.md), [JSON-RPC](../architecture/rpc.md), [gesture defaults](../architecture/map-edits.md) and [static and lost display behavior](../architecture/presenter.md#idle-and-reconnect). See the [current open choices](../architecture/matrix.md#open-choices) for unadopted options. This is a documentation comparison only.

Next → [Manual matrix](../architecture/matrix.md) · [Report scope](../architecture/projections.md#what-the-counts-cover)
