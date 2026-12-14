# What would a public Projections preview expose?

[Projections](projections.md) · **Pilot disabled.** The existing sticky comment keeps inline counts and the [14-day Actions artifact](../../.github/workflows/projections.yml). After a successful deployment it adds **Open interactive report** at a stable URL such as
`https://ricky-yosh.github.io/ttrpg-gm-campaign-manager/projections/pr-10/`.

## Public data review

The original v0.5.0 HTML embeds a compressed comparison document, engine and renderers. Decoding the local reproduction for PR #10 recovered both full snapshots, **29 entities per side** including 28 unchanged IDs. Only J3 changed. The sticky comment also links the original ZIP under GitHub’s artifact access policy. That ZIP includes **both full snapshots**, including unchanged cases, in JSON and embedded in the offline HTML. Anyone able to download it gets more data than the public page shows.

The [public viewer](../../scripts/projection_view.py) provides collapsible side-by-side comparisons and status filters. Its entire page includes the PR number, full head SHA, counts, changed journey IDs and statuses. For each changed ID it includes all before and after steps and linked matrix requirement, decision and execution text, **including unchanged fields within that ID**. Markdown is escaped literal text. Names, secrets or URLs written in those fields would still be public. Review these fields as public data before opting in. No unchanged entities, artifact HTML, evidence paths, extractor metadata, script, network dependency, project files or campaign data are added by the renderer.

See [what the counts cover](projections.md#what-the-counts-cover). The separate diagnostic cases are outside the report. No runtime verification is implied.

The [PR #10](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/10) check used the producer’s SHA-256-pinned binary, `aad8aca..909e9d0` and GitHub’s read-only run metadata. The artifact download was unavailable here, so this is a reproduction. The decoded document equaled the regenerated JSON. Offline Chromium showed only J3 and passed collapse, expand and filter checks at 390 and 1280 pixels.

## Publication and recovery

The [publisher](../../.github/workflows/projections-comment.yml) serializes builds with a [bounded queue](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency). A trusted read-only job checks the existing producer, same-repo PR, run attempt, live base and head. It independently extracts both revisions from two fixed Markdown inputs, checks even unchanged entities and rebuilds the delta. Only the [pinned renderer and extractor](../../.github/projections/pages.sha256) on the default branch run. No PR checkout occurs there.

A separate contents writer stages revision pointers and digests with a file SHA precondition on `projections-retention`. The writer validates both index sets, every removal and the single changed PR before writing. The branch holds revision and run identifiers, counts, digests, artifact expiry and transition metadata only. The Pages job rechecks freshness and deploys a fresh tree containing all retained reports. Only then may the comment job update bot links. The next build checks the completed publisher run, repository, workflow path, main branch, attempt and deployment job outcome before promoting staged pointers. A failed deployment keeps the previous set. A failed comment sync retries on the next build. A newer run number wins, then a newer attempt. The latest published head remains labeled if the PR advances. A newer count-only comment takes precedence over an older retained report.

Keep the Actions run link and inline counts. On the first successful sync after GitHub’s recorded artifact expiry, replace the ZIP link with an expiry notice independently of the Pages link. The producer requests 14 days. Access restrictions or early deletion can make the ZIP unavailable sooner. Older pointers without an expiry timestamp keep the time-limited label until replacement or page removal.

Every day at 04:37 UTC and on eligible updates, check live PR state. Open PRs remain. At the first successful sweep at least 30 days after closure or merge, remove the directory and mark the link expired while keeping counts. Reopening before expiry cancels removal. The final removal deploys a 404 page alone. Cleanup does not erase Git history, CDN caches or downloaded copies.

## Operator checklist for a future pilot

1. Recheck Pages ownership. At inspection GitHub reported a public repository, `has_pages=false`, no Pages branch or deployment workflow. If a site has appeared, **stop** and integrate its complete build before activation. Pages deployments replace the entire site. Custom domains and unexpected routes fail the guard.
2. After approval and merge, reserve a data-only orphan branch `projections-retention` with root `retained.json` containing `{"active":{},"pending":null}`. Protect it against deletion and untrusted writes. Permit the trusted workflow to update it. Never reset a live index to empty.
3. Configure [GitHub Actions as the Pages source](https://docs.github.com/en/pages/getting-started-with-github-pages/using-custom-workflows-with-github-pages), restrict the `github-pages` environment to `main`, then set the repository variable `GM_PROJECTIONS_PAGES` to `pilot-v1` last. Use fresh same-repository PRs based on the current main. Check both URLs, the older page after a new push, the artifact and the comment. A local replay does not prove Pages routing, permissions, delivery or cleanup.
4. If a build fails, inspect the run before retrying the **whole** workflow. The pilot needs retained Git revisions, the previous workflow job history, a plan of at most 96,000 encoded bytes and sufficient API quota. Missing inputs or a changed extractor digest stop deployment. Restore the last trusted pointers and rerun before changing pins. Removing the variable stops new deployments and automatic cleanup. Already public pages remain online. A subsequent eligible count-only update replaces the comment without a Pages link.

Run `python3 -B scripts/test-projection-pages.py` for [offline checks](../../scripts/test-projection-pages.py). Keep Ichor separate until this pilot has live evidence.

Next → [Report scope and local comparison](projections.md) · [Architecture](README.md)
