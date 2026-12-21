# Review journey contract changes in a pull request

[Architecture](README.md) · [Acceptance journeys](journeys.md) · [Evidence matrix](matrix.md)

The informational **Projections** Actions job lists journey IDs added, removed or
modified between the PR head and its merge base. Download its
`campaign-gm-projections` artifact for the interactive offline HTML viewer and
exact before/after JSON. A PR skips the report until its base contains a reviewed
projection definition. Changes to the extractor apply after merge. The report
is informational and does not verify that a journey ran.

**Files changed** is the source diff. The [native pilot](projections-native.md)
adds an interactive HTML viewer in **Artifacts** for a reviewed draft. When
GitHub confirms that upload, **Open interactive report** in the same sticky
comment links directly to it. Otherwise the existing [Pages viewer](projections-pages.md)
remains the interactive link when available. The Actions ZIP remains separate.
**All** includes unchanged entries. The [Pages viewer checks](../research/projections-viewer.md)
cover the separate web export.

The separate **Projections comment** workflow runs from the default branch
after a successful producer run. It publishes one comment on eligible
same-repository PRs targeting `main`. It checks the run's PR association and
live head and base. It verifies that the PR preserves the reviewed producer
workflow, then reads bounded JSON from the matching artifact. The ordinary publisher
checks the recorded merge base and head against GitHub and counts validated
IDs and statuses from that producer. Pages and native HTML independently
rebuild both snapshots. Missing, expired, ambiguous or stale reports are skipped.
Eligible updates edit the comment identified by the GitHub Actions bot and a
stable marker. A newer run wins, with the attempt breaking ties. The Actions ZIP
link expires. With Pages off, the comment changes only on eligible producer updates.

The publisher uses GitHub's
[workflow_run event](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#workflow_run).
The [upstream Actions](https://github.com/githubnext/projections/blob/main/docs/reference/github-action.md)
expect a different comparison handoff. Keep one sticky writer and the existing
v0.5.0 ZIP and Pages pins. Only the native renderer uses v0.10.0.

## What the counts cover

The [extractor](../../.github/projections/journey-contracts/extract.py) reads only
[journeys.md](journeys.md) and [matrix.md](matrix.md). Counts are **changed IDs**.
Explicit case bullets count individually. The numbered J3 procedure counts once.
For each ID the report compares normalized step text and the requirement,
decision and execution cells of rows linked to that ID in the verification column.

Shared setup, headings and verification prose are outside the comparison.
A change confined to the [diagnostic checks](diagnostic-checks.md), storage,
service, migration, Tear, puzzle or physical display checks may yield **zero**
changes. Rows linked solely to those pages also stay out. Review those diffs
directly. The [offline coverage test](../../.github/projections/journey-contracts/test_coverage.py)
checks the manual matrix against all defined architecture case IDs and their
destinations. It does not expand the report or run the app.

With the pinned [Projections release](https://github.com/githubnext/projections/releases/tag/v0.5.0)
installed, try a local comparison after reviewing the custom extractor:

```sh
projections compare --trust -p journey-contracts BASE..HEAD
```

Replace `BASE` with a commit. Use `--definition-revision HEAD` if that
historical range predates the projection definition. The same extractor is
used on both sides. No AI, app toolchain, or campaign files are involved.


## Preview the comment on a Mac

Use an existing artifact's `journey-contracts.json`. The preview uses no token
or network. Run and artifact IDs are used to render the links.

```sh
python3 -I scripts/publish-projections.py --preview /path/to/journey-contracts.json \
  --head e62cbe9734274e59696c2d86786d9dbc413c1bcf \
  --run-id 49177201057 --artifact-id 16702363683
```

For the PR #8 report, the result is **No journey contract changes.** The
comment also links to the Actions run and its HTML and JSON artifact.

Run `python3 scripts/test-publish-projections.py` for offline create, update,
no-op and skip simulations. See [publication and recovery](projections-pages.md#publication-and-recovery)
for the separate deployment and comment checks.
