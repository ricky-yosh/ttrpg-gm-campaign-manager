# What would a public Projections preview expose?

[Projections](projections.md) · **Off by default. A live pilot needs separate approval.** An eligible update normally writes inline counts and the [Actions artifact](../../.github/workflows/projections.yml) to the existing bot comment. After a successful Pages deployment, **Open interactive report** points to a stable path, for example
`https://ricky-yosh.github.io/ttrpg-gm-campaign-manager/projections/pr-10/`.

## Public data review

- **Public page.** The [viewer](../../scripts/projection_view.py) shows PR number, full head SHA, [counts](projections.md#what-the-counts-cover), changed journey IDs and statuses. Each changed ID contains all before and after steps and linked matrix requirement, decision and execution text, **including unchanged fields within that ID**. The renderer escapes Markdown as literal text. Names, secrets or URLs in those fields would be public. Review the exact text before opting in.
- **Excluded by construction.** No entirely unchanged IDs, raw artifact HTML, evidence paths, extractor metadata, scripts, external requests or campaign files. Filters only change visibility.
- **Separate ZIP.** The sticky comment links the original artifact under GitHub’s access policy. It contains both **full snapshots**, including unchanged cases, in JSON and embedded in the interactive HTML.

The earlier [PR #10](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/10) review used the pinned v0.5.0 binary, `aad8aca..909e9d0` and read-only run metadata. The original artifact download was unavailable. The reproduced HTML decoded to the regenerated JSON with 29 entities per side, 28 unchanged. Only J3 changed. The earlier offline Chromium check exercised collapse, expand and filters at 390 and 1280 pixels. None of these checks establishes live delivery.

## Publication and recovery

The [publisher](../../.github/workflows/projections-comment.yml) uses a [single queue](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency) and trusted default-branch code. PR jobs are read-only.

1. **Plan.** Check the producer, same-repository PR, run attempt, live base and head. Verify the [pins](../../.github/projections/pages.sha256), independently extract two Markdown inputs at the merge base and head, compare even unchanged entries and rebuild the delta. No PR checkout. A newer run number wins, then a newer attempt.
2. **Store.** The contents writer validates the active and proposed sets, removals and at most one replacement. It writes revision pointers, counts, digests, artifact expiry and transition metadata to `projections-retention` with a file SHA precondition. No report text.
3. **Deploy.** Recheck the site, updated PR and removals. Deploy one fresh tree from all retained revisions. Missing inputs or digest disagreement block deployment. The next plan verifies the previous publisher workflow, repository, main branch, completed attempt and deployment job before accepting staged pointers. Failed deployments keep the previous set.
4. **Sync.** Only a successful deployment permits updating bot links. Label the published head even if the PR advances. Preserve a newer count-only comment. A failed thread leaves other threads eligible for updates and the next successful sweep retries unfinished work.

The daily sweep is scheduled for 04:37 UTC. Eligible updates also sweep. Keep open PRs. On the first successful sweep at least 30 days after closure or merge, remove the directory, mark its link expired and keep counts. If the PR reopens before the final guard, that guard rejects the planned removal and the next build recomputes eligibility. PR state can still change between that check and deployment. Once removal succeeds, a pending comment retry cannot restore the old page. A reopened PR needs a fresh report. The last removal deploys only a 404 page. Cleanup cannot erase Git history, caches or downloads.

Keep the Actions run link. On the first successful sync after GitHub’s recorded ZIP expiry, replace the artifact link with an expiry notice. The producer requests 14 days. Access restrictions or early deletion can shorten availability. Pointers without an expiry timestamp keep the time-limited label until replacement or page removal.

## Operator checklist for a future pilot

1. Recheck site ownership. The pre-merge inspection reported a public repository with `has_pages=false`. If another site now exists, **stop** and integrate its complete build first. Deployments replace the entire site. The route guard rejects custom domains, other paths and branch publishing. It cannot detect unrelated content at the expected URL.
2. After approval, reserve a data-only orphan branch `projections-retention` with root `retained.json` containing `{"active":{},"pending":null}`. Protect it against deletion and untrusted writes. Permit the trusted workflow to update it. Never reset a live index to empty.
3. Configure [GitHub Actions as the Pages source](https://docs.github.com/en/pages/getting-started-with-github-pages/using-custom-workflows-with-github-pages), restrict the `github-pages` environment to `main`, then set `GM_PROJECTIONS_PAGES` to exactly `pilot-v1` last. Check two fresh same-repository PRs, retained URLs after updates, counts, ZIP and expiration. Keep Ichor separate until live evidence exists.
4. Inspect a failure before retrying. If deployment failed, rerun **all jobs** while the candidate is eligible. An attempt cannot reuse an earlier plan or Pages artifact. If only comments failed, use the next scheduled sweep or fresh eligible update. A duplicate producer run can be skipped. Preserve Git revisions, publisher job history and API quota. Plans are limited to 96,000 encoded bytes.
5. Removing the variable stops new deployments and automatic cleanup. Published pages remain online. The next eligible count-only update replaces the comment without a Pages link.

Run `python3 -B scripts/test-projection-pages.py` locally without credentials.

Next → [Offline checks](../../scripts/test-projection-pages.py) · [Report scope](projections.md) · [Architecture](README.md)
