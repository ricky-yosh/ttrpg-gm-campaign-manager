# Review journey contract changes in a pull request

[Architecture](README.md) · [Acceptance journeys](journeys.md) · [Evidence matrix](matrix.md)

The informational **Projections** Actions job lists journey IDs added, removed or
modified between the PR head and its merge base. Download its
`campaign-gm-projections` artifact for the interactive offline HTML viewer and
exact before/after JSON. A PR skips the report until its base contains a reviewed
projection definition. Changes to the extractor apply after merge. The report
is informational and does not verify that a journey ran.
While a report is published, the sticky comment’s **Open interactive report**
links to the [public Pages viewer](projections-pages.md). **All** includes
unchanged entries. The [viewer record](../research/projections-viewer.md)
separates offline checks from deployment evidence.

The separate **Projections comment** workflow runs from the default branch
after a successful producer run. It publishes one comment on eligible
same-repository PRs targeting `main`. It checks the run's PR association and
live head and base. It verifies that the PR preserves the reviewed producer
workflow, then reads bounded JSON from the matching artifact. The ordinary publisher
checks the recorded merge base and head against GitHub and counts validated
IDs and statuses from that producer. The Pages pilot additionally reconstructs
the content independently. The publisher
skips missing, expired, ambiguous, or stale reports. Subsequent reports update
the comment identified by the GitHub Actions bot and a stable marker.
A newer run wins, with the attempt breaking ties. The artifact link is time
limited. With Pages off, the comment changes only on eligible producer updates.

The publisher uses GitHub's
[workflow_run event](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#workflow_run).
The [upstream reusable commenting workflow](https://github.com/githubnext/projections/blob/main/.github/workflows/pull-request.yml)
postdates the pinned v0.5.0 release.

## What the counts cover

The [extractor](../../.github/projections/journey-contracts/extract.py) reads only
[journeys.md](journeys.md) and [matrix.md](matrix.md). Counts are **changed IDs**.
Explicit case bullets count individually. The numbered J3 procedure counts once.
For each ID the report compares normalized step text and the requirement,
decision and execution cells of rows linked to that ID in the verification column.

Shared setup, headings and verification prose are outside the comparison.
A change confined to the [map checks](map-checks.md), [diagnostic checks](diagnostic-checks.md), storage,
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

On Linux the pinned renderer unpacks its Python helper into the cache. If the
extractor reports `No module named 'projections'` with the default cache,
retry with a writable temporary cache. No package install is needed.

```sh
XDG_CACHE_HOME="$(mktemp -d)" projections compare --trust -p journey-contracts BASE..HEAD
```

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
