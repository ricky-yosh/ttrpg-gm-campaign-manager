# What does the public Projections viewer expose?

[Projections](projections.md) · **Deploying this viewer will make both complete journey snapshots public.** The live pilot started with changed IDs only. The [PR path](https://ricky-yosh.github.io/ttrpg-gm-campaign-manager/projections/pr-11/) stays stable across updates. In the sticky comment it is **Open interactive report** or, after a confirmed [native upload](projections-native.md), **Pages fallback**.

In the new viewer, **Changes** filters the graph. Choose **All** or **Settings → Show → Everything** to see unchanged entries too. The filter provides no confidentiality.

## What ships in each page

- At the merge base and reported head, every extracted [journey](journeys.md) ID, its normalized steps and its linked [matrix](matrix.md) requirement, decision and execution cells. This includes unchanged and removed text. Markdown links, names, URLs or secrets typed into those fields are public.
- The PR number in the URL. The HTML embeds both full commit SHAs as revision identifiers, IDs as labels, a fixed journey type, graph order, changes, statuses and comparison steps. It includes the projection name, renderer, saved extractor ID, version and format metadata, hashes, attribution and a notice naming `before.json` and `after.json`.
- The [upstream v0.5.0](https://github.com/githubnext/projections/releases/tag/v0.5.0) viewer, engine, graph renderer and licenses are bundled. The [publisher](../../scripts/projection_view.py) builds new saved extractions with no evidence paths, relationships, executable definitions, machine environment or submitted metadata. Shared setup, headings, verification prose, unrelated rows and other files stay out. No app or campaign is read.

The ZIP still contains the producer’s own HTML and JSON with additional provenance. The [producer](../../.github/workflows/projections.yml) requests 14 days of retention. Access restrictions or early deletion can shorten availability. [Counts](projections.md#what-the-counts-cover) cover changed IDs and give no evidence that a journey ran.

## Publication and recovery

The [default-branch workflow](../../.github/workflows/projections-comment.yml) uses a [single queue](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency). PR jobs stay read-only. The read-only plan checks the producer, same-repository PR, run attempt, live head and base. It compares artifact JSON with two independently extracted Markdown files at each revision. It never checks out PR code or deploys artifact HTML.

The plan checks the [trusted scripts](../../.github/projections/pages.sha256) and the Linux binary’s SHA-256. It runs saved comparisons with fixed filenames in a fresh directory without credentials or `--trust`. It checks the exported viewer shell and decodes both snapshots before upload. The original delta digest and counts must still match each retained pointer. Missing sources, failed checks or failed deployment leave the previous site in place.

A separate writer validates the active and proposed sets, removals and at most one replacement. It stages revision pointers, counts, digests and expiry metadata on `projections-retention` with a file SHA precondition. The deploy job rechecks the site, updated PR and removals and publishes all retained pages together. Before promoting staged pointers, the next plan verifies the prior publisher, repository, main branch, completed attempt and deployment result.

Only a successful deployment permits syncing bot links. Keep the published head labeled even if the PR advances. Newer run numbers win, then higher attempts. Preserve newer count-only comments. One failed thread leaves others eligible for updates. Replace the ZIP link with an expiry notice on the first successful sync after recorded expiry. Keep the run link. Original pointers without an expiry timestamp keep the time-limited label until replacement or page removal.

Open PRs stay. Eligible updates and the 04:37 UTC daily sweep remove closed or merged reports after 30 days, mark the link expired and keep inline counts. Reopening before the final guard cancels removal. State can still change between that check and deployment. A comment retry cannot restore a removed page. Reopening after removal needs a new report. The last removal leaves only a 404 page. Cleanup cannot recall downloaded copies or caches.

## Rollout on the existing pilot

The [two-PR pilot](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/actions/runs/49195341481) used the earlier viewer. **Treat merge as approval to publish both sides of all retained reports.** Review historical unchanged entries before merging. With `GM_PROJECTIONS_PAGES=pilot-v1`, the next successful update or sweep rebuilds every page. The workflow has no separate approval pause. Keep the existing index and settings. Never reinitialize a populated branch. This viewer change has only [offline evidence](../research/projections-viewer.md).

The workflow owns the whole site. Stop if another site needs to share it. The guard rejects custom routes and non-Actions sources. It cannot detect unrelated content at the expected URL. Preserve revision and workflow history, API quota and the 96,000-byte plan limit. A viewer rollback must keep an index reader that accepts optional `expires` and `comment_only` fields once written.

After a failed deployment, retry all jobs while eligible. A new attempt needs its own plan and artifact. After a comment failure, use the next sweep or fresh update. A duplicate run can be skipped. Removing the flag stops new deployments and cleanup, leaving published pages online. The next eligible count-only update omits the Pages link.

Next → [Viewer checks](../research/projections-viewer.md) · [Report scope](projections.md) · [Architecture](README.md)
