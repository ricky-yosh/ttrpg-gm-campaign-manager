# Does the public viewer match the downloadable report?

[Public data and rollout](../architecture/projections-pages.md) · **The upstream graph matched offline.** The notice describes saved extractions instead of a repository definition. GitHub also records a later deployment from `main`.

## What was checked

- Downloaded the actual Actions ZIPs for [#11](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/actions/runs/49195083566/artifacts/16708754850) and [#12](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/actions/runs/49195315146/artifacts/16710485166). Read the compressed `projections-export` documents as data. Each matched its JSON. The whole HTML shell, including scripts, engine, renderer and licenses, matched the new exports after excluding only the document and paired CSP nonce.
- Rebuilt both comparisons from the two Markdown blobs at `497fb47` and heads `a89cc65` and `980735e`. Both ZIPs and both Pages builds had 29 IDs, 32 steps and 29 linked row occurrences per side. Only J3 changed. Checked every approved field and confirmed the Pages graphs omit the ZIP’s evidence arrays.
- In offline Chromium 156, compared locally regenerated ZIP references with locally assembled Pages output. Never executed submitted HTML. At 1280 px the graph screenshots matched through **Changes → All → Changes**. At 390 px used **Settings → Show → Everything** and switched back. Both paths showed 1 → 29 → 1 IDs on each PR. Desktop Diff, Side by side, Animated and Swipe opened. No external requests or browser errors were observed.
- Replayed the original `60b8ac8` index with active #11 and #12 and a pending #12 update. A simulated failed deployment preserved the earlier pair. Updating #12 preserved #11 byte for byte. With staggered synthetic closure dates, #11 expired and #12 stayed byte-identical.
- The two PRs actually closed together. With captured GitHub metadata, both reports survived until one second before 2027-01-13 02:00:31 UTC. At that cutoff the simulated sweep left only a 404 and marked both original comments expired with counts intact. All writes were simulated.

GitHub reported a public Actions site and a successful earlier deployment. The `github-pages` environment allowed only `main` and listed no required reviewers. The integration could not read the pilot variable. Check these settings again before rollout.

## Deployment record

After [#13](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/13), the [#14 smoke test comment](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/14#issuecomment-7686194945) linked a report with one changed ID. The [retention snapshot](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/d9619510908c35f7c49589fef3807a698da4c345/retained.json) lists #11–14 for [scheduled run 50039641389](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/actions/runs/50039641389) on `e735940`. GitHub reports successful deployment and link sync. This establishes workflow completion only. Signed-out access and live browser rendering were not verified in this audit.

## Repeat the regression checks

On Linux x86-64 use the [producer’s pinned download](../../.github/workflows/projections.yml). The following fetches only the binary and uses synthetic data. No GitHub token or deployment is needed.

```sh
export RUNNER_TEMP="$(mktemp -d)"
bash scripts/fetch-projections.sh
GM_PROJECTIONS_BIN="$RUNNER_TEMP/projections" python3 -B scripts/test-projection-pages.py
```

Without `GM_PROJECTIONS_BIN`, the [suite](../../scripts/test-projection-pages.py) skips the real exports. [Read-only CI](../../.github/workflows/docs.yml) supplies it. For a release change, independently check the binary hash and compare the full shell and decoded contents against the ZIP before updating any pin. Repeat the browser and two-PR checks above. Verify live routing, permissions and CDN behavior separately before claiming browser results.

Next → [Publication and recovery](../architecture/projections-pages.md#publication-and-recovery) · [Architecture](../architecture/README.md)
