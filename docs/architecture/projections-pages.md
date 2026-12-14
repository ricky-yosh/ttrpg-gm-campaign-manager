# What does the public Projections viewer expose?

[Projections](projections.md) · **Deploying this viewer will make both complete journey snapshots public.** The live pilot started with changed IDs only. The sticky comment’s **Open interactive report** keeps the same [PR path](https://ricky-yosh.github.io/ttrpg-gm-campaign-manager/projections/pr-11/) across updates.

In the new viewer, **Changes** filters the graph. Choose **All** or **Settings → Show → Everything** to see unchanged entries too. The filter provides no confidentiality.

## What ships in each page

- At the merge base and reported head, every extracted [journey](journeys.md) ID, its normalized steps and its linked [matrix](matrix.md) requirement, decision and execution cells. This includes unchanged and removed text. Markdown links, names, URLs or secrets typed into those fields are public.
- The PR number in the URL. The HTML embeds both full commit SHAs as revision identifiers, IDs as labels, a fixed journey type, graph order, changes, statuses and comparison steps. It includes the projection name, renderer, saved extractor ID, version and format metadata, hashes, attribution and a notice naming `before.json` and `after.json`.
- The [upstream v0.5.0](https://github.com/githubnext/projections/releases/tag/v0.5.0) viewer, engine, graph renderer and licenses are bundled. The [publisher](../../scripts/projection_view.py) builds new saved extractions with no evidence paths, relationships, executable definitions, machine environment or submitted metadata. Shared setup, headings, verification prose, unrelated rows and other files stay out. No app or campaign is read.

The ZIP still contains the producer’s own HTML and JSON with additional provenance. Its [Actions retention](../../.github/workflows/projections.yml) is 14 days. Counts cover changed IDs only, with J3 counted once. They give no evidence that a journey ran.

## Publication and recovery

The [default-branch workflow](../../.github/workflows/projections-comment.yml) serializes the whole transition. The read-only plan checks the producer, same-repository PR, run attempt, live head and base. It compares artifact JSON with two independently extracted Markdown files at each revision. It never checks out PR code or deploys artifact HTML.

The plan checks the [trusted scripts](../../.github/projections/pages.sha256) and the Linux binary’s SHA-256. It runs saved comparisons with fixed filenames in a fresh directory without credentials or `--trust`. It checks the exported viewer shell and decodes both snapshots before upload. The original delta digest and counts must still match each retained pointer. Missing sources, failed checks or failed deployment leave the previous site in place.

A separate writer stages only revision pointers and metadata on `projections-retention` using a file SHA precondition. The deploy job rechecks freshness and publishes all retained pages together. A subsequent plan checks the deployment result before promoting the staged set. Only a successful deployment permits syncing links. Newer producer run numbers win, then higher attempts.

Open PRs stay. Eligible updates and the 04:37 UTC daily sweep remove closed or merged reports after 30 days, mark the link expired and keep inline counts. Reopening before the final guard cancels removal. State can still change between that check and deployment. The last removal leaves only a 404 page. Cleanup cannot recall downloaded copies or caches.

## Rollout on the existing pilot

The [two-PR pilot](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/actions/runs/49195341481) used the earlier viewer. Review **both sides of all retained reports** before merging. With `GM_PROJECTIONS_PAGES=pilot-v1`, the next successful update or sweep rebuilds them with the wider disclosure, including historical unchanged entries. Keep the existing index and settings. Never reinitialize a populated branch. This viewer change has only [offline evidence](../research/projections-viewer.md).

The workflow owns the whole site. Stop if another site needs to share it. The guard rejects custom routes and non-Actions sources. Preserve revision and workflow history, API quota and the 96,000-byte plan limit. Inspect failures before retrying all jobs. Removing the flag stops new deployments and cleanup, leaving published pages online.

Next → [Viewer checks](../research/projections-viewer.md) · [Report scope](projections.md) · [Architecture](README.md)
