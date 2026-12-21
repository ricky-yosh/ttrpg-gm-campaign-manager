# Can reviewers open the full comparison on the PR?

[Projections](projections.md) · **Tested locally. Native delivery is off by default.** The GitHub.com
[preview](https://github.blog/changelog/2026-12-15-pull-request-artifacts-public-preview/)
adds **Artifacts** beside the usual PR tabs. Enable it in your account under
**Feature preview → Pull Request Artifacts** when testing is authorized.
**Files changed** remains the source diff and line review surface.

## What a write would expose

Treat every version as public. The [same approved fields as Pages](projections-pages.md#what-ships-in-each-page)
include the full merge-base and head graphs, unchanged and removed journeys,
linked matrix cells, IDs, links and both SHAs. The page also carries a run and
attempt marker and integrity hashes. Review everything. **Changes** is a filter.
GitHub may retain older versions independently of Pages and the ZIP.

The [trusted workflow](../../.github/workflows/projections-comment.yml) verifies
the same-repo producer, draft, live base and head, merge base and ZIP. A read-only
job independently rebuilds both sides from two Markdown blobs each. It checks the
producer scope and every entity against those records. Only the approved pair
goes to the [pinned CLI](../../scripts/fetch-native-projections.sh) as saved
extractions, without PR code, submitted HTML, credentials or custom renderers.
[Projections v0.10.0](https://github.com/githubnext/projections/blob/6d47e79d7447e52bbd3e225f22b40502ce67c8f5/docs/setup/pull-request-artifacts.md)
provides `--pr-artifact`, a self-contained JavaScript viewer. The Linux x64 pin
was checked against the [release checksum and signing identity](https://github.com/githubnext/projections/blob/6d47e79d7447e52bbd3e225f22b40502ce67c8f5/docs/setup/install.md).

A [second job](../../scripts/publish-native.py) downloads only the artifact ID
from this run’s read-only build. It checks the digest, revalidates the data and
checks the live run and PR around the [named PUT](https://docs.github.com/en/rest/pulls/artifacts).
It requires a matching number, owner, type, body and SHA in the current-head
listing before linking.
Every write to `campaign-gm.journey-contracts` uses `type: embedded_html` and
the full head `commit_oid`. Leave existing Markdown (`generic`), foreign and
ambiguous artifacts alone. A late push can race the final check. The commit
association remains explicit and a detected race suppresses the new link.
The existing sticky writer keeps the counts, ZIP and Pages fallback. With
Pages active, a failed deployment keeps the previous comment. A successful
native upload is still visible under **Artifacts**. A comparison with no
changed IDs creates no native version and never deletes earlier versions.

For recovery use **Re-run all jobs** on **Projections comment** while the
approved draft and producer ZIP are current. Retrying only the failed job can
leave the successful fallback comment unchanged, even if the one-day handoff
is still available. A full retry rechecks the upload and repairs the link for
the same successful Pages deployment without redeploying it.

## Local evidence

[CI](../../.github/workflows/docs.yml) runs the [synthetic tests](../../scripts/test-native-projections.py)
with both pinned binaries and a fake API. A separate local rehearsal kept one
artifact and one comment across three heads and rejected a delayed first run.
In a sandboxed Chromium frame at 1280 and 390 px, **Changes → All / Everything →
Changes** showed 1 → 2 → 1 entries on each head with no external requests.
The browser blocked a worker and the CLI omitted optional stills. GitHub's
sandbox, commit association, link and preview remain unverified.

## One authorized draft, two updates

1. **After separate approval** land this workflow on `main`. Leave Pages settings
   untouched. Review the full existing snapshots before opening the draft.
   The ZIP and any active Pages workflow run independently of native approval.
   Open one same-repo draft targeting that tip with a harmless unextracted
   change. Keep the base fixed and use only synthetic examples.
2. Prepare three local commits. Add “paper kite” to [J3 step 1](journeys.md#j3-reveal-a-clue),
   then substitute “paper lantern” and “paper bell”. From a trusted main
   checkout, use full commit IDs for each proposed head. Inspect both complete
   snapshots each time.

   ```sh
   python3 -I scripts/projection_native.py "$PR_NUMBER" "$MAIN_SHA" "$HEAD_SHA"
   ```

3. Only after disclosure review, set the repository variable
   `GM_PROJECTIONS_NATIVE_REVIEW` to `PR_NUMBER:KEY_A,KEY_B,KEY_C` using the
   printed keys. Each binds one draft number, base tip, both snapshots and the
   renderer. Push one approved commit at a time, waiting for both workflows.
4. Follow **Open interactive report** from the conversation and find the same
   report under **Artifacts**. Record one bot comment ID, one HTML artifact
   number and three successive head associations. On every head check the
   clue, **Changes → All → Changes** (narrow window **Settings → Show →
   Everything**), the unchanged entries, **Files changed**, ZIP and any Pages
   fallback. A static summary alone fails. The current-head version must match
   the latest commit. Stop on a stale link, duplicate, leak or broken interaction.
5. Remove the variable and close the draft without merging. Disabling future
   uploads does not recall previous versions. No broader rollout is implied.

Next → [Pages retention](projections-pages.md#publication-and-recovery) · [Count coverage](projections.md#what-the-counts-cover)
