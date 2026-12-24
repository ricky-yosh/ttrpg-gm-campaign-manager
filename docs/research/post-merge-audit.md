# What changed after the combined PR?

[Research archive](README.md#historical-builds-and-references) · **Historical audit of [`497fb47`](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/tree/497fb47012446fe0852f8433b051960f1a7ad98e).** The [matrix](../architecture/matrix.md) and [queue](../../PROGRESS/queue.md) supersede the status and open-work lists below. This audit earned no runtime credit.

The earlier local audit at `532debe` supplied draft language and candidate cases. It was never merged.

| Finding at the baseline | Evidence and disposition |
| --- | --- |
| Stale build instructions and missing sequence | [Reset #4](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/4) removed the two apps. See the [retired picker](README.md#historical-builds-and-references). [Milestones](../architecture/milestones.md) route prerequisites to the manual matrix. |
| Conflicting open order and incomplete save checks | Recovery preceded schema checks despite a no-write rule for unsupported formats. [Admission](../architecture/migration.md#format-and-compatibility) and [J1 storage cases](../architecture/storage-checks.md) cover lock ownership, sidecars, invalid groups and recovery. [J1](../architecture/journeys.md#j1-save-and-reopen) now checks linked prep and pins used by Follow. |
| Missing service and privacy checks | The bounded wire and full snapshot contracts lacked an interrupted transfer test. Clear Activity leaves the revision unchanged. [J2 service checks](../architecture/service-checks.md) cover both and distinguish a stale cursor from a mismatched session binding. [Follow checks](../architecture/journeys.md#j2-live-comparisons) cover draft return and private layout changes. |
| Missing separation of evidence | [J3](../architecture/journeys.md#j3-reveal-a-clue) lacked approval replacement and failed-delivery cases. [The matrix](../architecture/matrix.md#evidence-rules) now separates the output boundary, [driver qualification](../architecture/presenter-checks.md#qualification-and-replay) (originally Tear), replay, helper confinement and physical display. |
| Incomplete distribution and Copy checks | [PR #10](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/10) described Copy and test-only controls. [Diagnostic cases](../architecture/diagnostic-checks.md) now check release contents, denial, owner-down CLI upgrade, clipboard cancellation and rotation in separate trials. |
| Missing coverage guard | The baseline extractor included 29 IDs and omitted the five separately defined diagnostic cases. [The original coverage test](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/a80c17b5f26e58014c593c4942151e5cf6a99f61/.github/projections/journey-contracts/test_coverage.py) checked all manual case routes. The [coverage checker](../../scripts/check-coverage.py) now enforces that rule independently. |
| Stale report links | The original publisher could keep an obsolete link. [Publisher tests](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/a80c17b5f26e58014c593c4942151e5cf6a99f61/scripts/test-publish-projections.py) covered the reviewed revision, comment ordering, failure and recovery. |

## Open decisions and evidence limits at that baseline

The [local recording default](debug-and-diagnostics.md#what-should-a-gm-share), [legacy formats](../architecture/migration.md), [workspace options](workspace.md), Follow defaults and retention limits were open. The audit did not qualify caller binding or any [stack gate](../architecture/gates.md).

Reviewed local Git history, the available project instructions and the standalone panel research listed in the workspace record. Complete chat history, external references and live GitHub settings were not independently verified. No campaign, shipped app or projector was used. The [archived viewer evidence](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/a80c17b5f26e58014c593c4942151e5cf6a99f61/docs/architecture/projections-native.md#local-evidence) concerned only the retired report.

## Current alignment

The `f2aaf1f` checkpoint compared the local audit at `234fae0` with [main at `c84afaf`](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/commit/c84afaf447efe0c9dee1018a885570f8115ab382). The GM’s audit brief confirmed the [delivery order](../architecture/milestones.md) and the defaults below at that checkpoint.

| Source and gap | Where to verify the correction |
| --- | --- |
| [PR #5](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/5) and [#6](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/6) separate private edits, retained Activity and owner-session Undo. Client lifetime was ambiguous. | [Standalone CLI exit](../architecture/storage-checks.md#one-owner), [history controls](../architecture/journeys.md#j1-history-controls) and [Follow while typing](../architecture/journeys.md#j2-live-comparisons). Layout restoration and Zoom remain [research](workspace.md). |
| [PR #10](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/10) requires offline export before GUI Copy. An uncertain save needs a distinct report. | [Release denial, export and Copy](../architecture/diagnostic-checks.md) cover separate builds and the GM display boundary. |
| Main lacked the local [RPC](rpc-codecs.md) and [live map](live-map-updates.md) research from `d3472c9` and `62f04db`. The brief confirms JSON-RPC, local drag preview, one release commit and changed fog spans. | [Map checks](../architecture/map-checks.md) include zoom and edges. [Data reconnect](../architecture/journeys.md#j2-observe-an-agent) and [blank player recovery](../architecture/presenter.md#idle-and-reconnect) have different outcomes. [Byte counts](fog-payloads.md) cannot establish battery life, zero redraws or projector safety. |
| [PR #16](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/16) superseded the local Pages instructions. | [Native report approval](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/a80c17b5f26e58014c593c4942151e5cf6a99f61/docs/architecture/projections-native.md) was separate from app evidence. |

Next → [Full architecture audit](architecture-audit.md) · [Current open choices](../architecture/matrix.md#open-choices)
