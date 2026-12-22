# How is a native PR report authorized?

[Projections](projections.md) · **Off by default.** Merging the workflow alone
authorizes no report. Without an exact grant, reviewers have the comparison
status, scoped counts and **Files changed**. There is no fallback report.

## Review the entire disclosure

Treat every version as public. **Changes** only filters the display. The
self-contained HTML includes both full SHAs and both complete [extractions](projections.md#what-the-counts-cover),
including removed and unchanged journey text, IDs and linked matrix
requirement, decision and execution cells. Verification links select rows.
The verification cell itself stays out. Review names, URLs and secrets in
all included text, including its embedded links. Also included are graph and
comparison metadata, attribution, hashes, run and attempt identifiers, the
viewer code and licenses, a text summary and any generated stills. Excluded
are source evidence paths, executable extractor definitions, runner environment,
other files and campaign packages.

The [publisher](../../scripts/publish-projections.py) runs on trusted `main`.
It reads two fixed Markdown blobs per revision through GitHub and
[bounds the extracted fields](../../scripts/projection_view.py). The
[review key](../../scripts/projection_native.py) binds the PR number, target
tip, complete merge-base and head snapshots with their commits, and the
renderer executable digest. Rendering needs an approved draft, a successful
comparison and at least one changed ID.
[Projections v0.10.0](https://github.com/githubnext/projections/blob/6d47e79d7447e52bbd3e225f22b40502ce67c8f5/docs/setup/pull-request-artifacts.md)
runs on temporary saved extractions without PR code or GitHub credentials.
Check the [release identity](https://github.com/githubnext/projections/blob/6d47e79d7447e52bbd3e225f22b40502ce67c8f5/docs/setup/install.md)
and [pins](../../.github/projections/native.sha256) before changing versions.

The job separately checks the pinned viewer shell, both decoded snapshots and
changed IDs and statuses. It excludes the commit abbreviations, fallback text
and optional PNGs from the shell hash. It does not independently check fallback
wording or pixels. It appends a hidden stamp with run number, attempt, run ID,
review key and HTML digest. The same job sends
`type: embedded_html`, the full head `commit_oid` and the HTML body in a
[named JSON PUT](https://docs.github.com/en/rest/pulls/artifacts) to
`campaign-gm.journey-contracts`. Compressed JSON inside the HTML powers the
viewer. No ZIP, downloadable Actions artifact or cross-job file is needed.
Only matching ownership, type, name, number, body and current-head association
allow a link. Never overwrite foreign, ambiguous or unrecognized artifacts.

## Recovery

Re-run **Projections comment** for a transient failure while the approved draft,
run and revisions are current. An already confirmed PUT can be rechecked and
linked without another upload. The [identity checks](../../scripts/projection_github.py)
reject stale runs and recheck the PR around writes. A late push can still leave
an artifact on an older commit. If the base or head moved, start a fresh PR
check and review the new pair. A stale event cannot repair an earlier status.

Stopping future uploads never recalls previous versions. Historical hosting,
retention records, downloads, old comments and repository settings are separate
operator follow-up. This workflow neither deploys nor prunes the old site.

## Local evidence

[CI](../../.github/workflows/docs.yml) exercises [synthetic commits and real HTML](../../scripts/test-native-projections.py)
with a simulated GitHub API. Set `GM_NATIVE_BIN` to the pinned executable
when repeating locally. Without it the two renderer tests skip.

[Earlier rehearsal notes](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/c84afaf447efe0c9dee1018a885570f8115ab382/docs/architecture/projections-native.md#L49-L56)
report one comment and artifact number across three
heads, delayed-head rejection and Chromium at 1280 and 390 px showing
1 → 2 → 1 entries with no external requests. A worker was blocked and stills
were absent. This tree includes no browser trace for that rehearsal. GitHub’s
live link, sandbox, version association and viewer remain unverified.

## One separately authorized draft

1. After approval to pilot on GitHub, check the [Artifacts preview](https://github.blog/changelog/2026-12-15-pull-request-artifacts-public-preview/)
   and open one same-repo draft with an unextracted edit. Leave the variable
   unset and confirm no report. Keep the `main` tip fixed.
2. Prepare three synthetic heads changing [J3 step 1](journeys.md#j3-reveal-a-clue)
   to “paper kite”, “paper lantern” and “paper bell”. From a trusted checkout
   with those commits available, inspect **both** snapshots for each full SHA.

   ```sh
   python3 -I scripts/projection_native.py "$PR_NUMBER" "$MAIN_SHA" "$HEAD_SHA"
   ```

3. Only after disclosure approval, set `GM_PROJECTIONS_NATIVE_REVIEW` to
   `PR_NUMBER:KEY_A,KEY_B,KEY_C` using the printed keys (one draft, up to three
   keys). Push one approved head at a time. Wait for both workflows each time.
4. Require one sticky comment, one named HTML artifact, and three successive
   head associations. Verify **Open interactive report**, the **Artifacts** tab,
   the clue, **Changes → All / Everything → Changes** and **Files changed**.
   Stop on any mismatch, leak, duplicate, stale link or static-only result.
5. Remove the grant and close the draft without merging. No wider rollout is implied.

Next → [Comment states and scope](projections.md#read-the-sticky-comment)
