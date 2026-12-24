# What did the Campaign GM audit establish?

[Research archive](README.md#historical-builds-and-references) · **Historical documentation audit.** The [matrix](../architecture/matrix.md) and [queue](../../PROGRESS/queue.md) supersede the counts and status below. The [documentation checks](../../.github/workflows/docs.yml) replace the retired reporting workflow. This audit verified no app behavior.

## Decisions and gaps

Compared [main at `c84afaf`](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/commit/c84afaf447efe0c9dee1018a885570f8115ab382), [the earlier audit at `f2aaf1f`](post-merge-audit.md#current-alignment) and the GM’s instructions. The local [codec](rpc-codecs.md) and [live map](live-map-updates.md) studies (`d3472c9`, `62f04db`) supply alternatives. The brief confirms JSON-RPC, local token preview with one undoable release, batched changed fog rows and zero app redraws for unchanged player pixels.

| Review finding | Correction and next evidence |
| --- | --- |
| Replacing a lock could admit a second writer. A faction relationship need not be membership. | [Ownership proposal](../architecture/owner.md#hold-ownership), [creation and record checks](../architecture/storage-checks.md) and [J1 reopen](../architecture/journeys.md#j1-save-and-reopen). |
| A reconnect could lose a draft or expose historical values. Clearing Activity must leave sync and session Undo usable. | [Watch and drafts](../architecture/sync.md), [retention](../architecture/history.md), [CLI permissions](../architecture/service-checks.md) and [J2](../architecture/journeys.md#j2-observe-an-agent). |
| A structural preview could go stale when a shop joins a shared path. | `708c041` follows `f2aaf1f` directly. [Map authoring](../architecture/map-decision.md) remains proposed. [Apply and Undo checks](../architecture/map-authoring-checks.md#apply-and-reverse) require continued shop access. [Live gestures](../architecture/map-checks.md) retain their own commit rules. |
| An idle channel can stay open after the owner stalls. A reconnect could reveal a private edit. | [Independent blanking](../architecture/presenter.md#independent-blanking) is proposed. [J3](../architecture/journeys.md#j3-reveal-a-clue) requires blank through fresh Start and review until explicit Publish. Check [generated replay](../architecture/presenter-checks.md) and [hardware](../architecture/display.md) separately. |
| Two lifecycle checks were missing. | [J3 step 7](../architecture/journeys.md#j3-reveal-a-clue) checks that losing all data clients leaves safe, GM-controlled output intact. [J3-P.2](../architecture/puzzles.md#puzzle-checks) requires a helper timeout to invalidate the unpublished puzzle still while the paused frame holds. |
| A restart must discard Debug authority. A complete retained failure record must remain exportable. | [Release denial](../architecture/diagnostic-checks.md#release-boundary), [restart](../architecture/diagnostic-checks.md#save-and-restart) and [offline report checks](../architecture/diagnostic-checks.md#offline-report). |

## Evidence limits

Independent Luna reviewers challenged retries, visibility, player recovery and test prerequisites. Corrections include separate lab and distribution observations and a permitted CLI operation for the save-failure trial. All four [panel sources](workspace.md#standalone-sources) matched the earlier SHA-256 prefixes. Layout recall and Zoom remain candidates.

## Offline checks on 2026-12-22

Used isolated local checkouts on Linux x86-64 with Git 2.56.1 and CPython 3.12.14. Repeated the [then-current link, checksum and test commands](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/a80c17b5f26e58014c593c4942151e5cf6a99f61/.github/workflows/docs.yml) with an existing Projections 0.10.0 executable matching the [binary pin](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/a80c17b5f26e58014c593c4942151e5cf6a99f61/scripts/projection_native.py). Publisher tests simulated the GitHub API. The reporting workflow has since been retired.

| Local revision | Markdown link check | Pinned files | Journey, publisher and native tests |
| --- | --- | --- | --- |
| `c84afaf` main | 30 files passed | 6/6 | 8 + 21 + 4 passed, no skips |
| `f2aaf1f` prior audit | 40 files passed | 6/6 | 8 + 21 + 4 passed, no skips |
| `c5eb27b` contracts | 47 files passed | 6/6 | 8 + 21 + 4 passed, no skips |
| `ec5b793` lifecycle checks | 48 files passed | 6/6 | 8 + 21 + 4 passed, no skips |

At `ec5b793`, `git diff --check` passed against both baselines. Three of 49 [matrix](../architecture/matrix.md) rows point directly to stack probes. The rest route 78 unique cases, retaining all 56 from main. The [PR comparison](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/a80c17b5f26e58014c593c4942151e5cf6a99f61/docs/architecture/projections.md#what-the-counts-cover) covered 30 IDs. Offline rendering and validation of both complete snapshots found 22 changed against main and 14 against the prior audit. No interactive report was published.

Reproduced all 24 [codec](codec-bytes.md) and 12 [fog](fog-payloads.md) byte counts on Linux. No battery, latency, audience privacy or compatibility claim follows.

## Blood verification update

The [released toolchain reassessment](blood-verification.md) supersedes the
planned Tear host. The [manual matrix](../architecture/matrix.md#verification-progress)
separates the Mac probes from app evidence. Against `7e038a8c`, the updated
contracts retain all 78 case IDs and all seven numbered J3 steps. At that checkpoint the
[real process pilot](../architecture/presenter-checks.md) was blocked. See
[generated replay](../../PROGRESS/queue.md#generated-replay) for current prerequisites and limits.

Next → [Open choices](../architecture/matrix.md#open-choices) · [Stack qualification](../architecture/gates.md)
