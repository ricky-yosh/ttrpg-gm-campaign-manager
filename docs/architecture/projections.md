# Review journey contract changes in a pull request

[Architecture](README.md) · [Acceptance journeys](journeys.md) · [Evidence matrix](matrix.md)

The informational **Projections** Actions job lists journey IDs added, removed or
modified between the PR head and its merge base. Download its
`campaign-gm-projections` artifact for the interactive offline HTML viewer and
exact before/after JSON. A PR skips the report until its base contains a reviewed
projection definition. Changes to the extractor apply after merge. The report
is informational and does not verify that a journey ran.
The sticky comment’s **Open interactive report** opens the [public Pages
viewer](projections-pages.md). After the upstream viewer rolls out, **All** will show
every extracted journey, including unchanged ones. The [viewer checks](../research/projections-viewer.md)
distinguish local verification from live delivery.

The separate **Projections comment** workflow runs from the default branch
after a successful producer run. It publishes one comment on eligible
same-repository PRs targeting `main`. It checks the run's PR association and
live head and base. It verifies that the PR preserves the reviewed producer
workflow, then reads bounded JSON from the matching artifact. It
skips missing, expired, ambiguous, or stale reports. Subsequent reports update
the comment identified by the GitHub Actions bot and a stable marker.

The publisher uses GitHub's
[workflow_run event](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#workflow_run).
The [upstream reusable commenting workflow](https://github.com/githubnext/projections/blob/main/.github/workflows/pull-request.yml)
postdates the pinned v0.5.0 release.

## What the counts cover

The projection reads only the two linked Markdown files. Counts are changed
IDs. The numbered J3 procedure counts once. The extractor matches explicit
cases and numbered procedures by stable journey ID. Each case shows its
check text and the linked matrix rows' requirement, design references and
execution gate. Headings, shared setup paragraphs, other design prose, and
matrix rows without a numbered journey link are not projected. The matrix
remains manually maintained.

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
