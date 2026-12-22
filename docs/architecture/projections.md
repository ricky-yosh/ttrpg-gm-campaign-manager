# How do I review journey changes on a pull request?

[Architecture](README.md) · [Acceptance journeys](journeys.md) · [Evidence matrix](matrix.md)

**Use Files changed for the source diff and line review.** The Projections
check compares journey contracts. It cannot tell you whether the app passed
them. This workflow delivers new interactive reports only in the pull
request’s **Artifacts** tab, after [disclosure approval](projections-native.md)
for that exact draft revision.
It does not manage [previously hosted reports](projections-native.md#recovery).

## Read the sticky comment

On eligible PRs, one GitHub Actions comment identifies the head, links to
**Files changed** and the comparison run, and shows counts when available.

| Status | What to do |
| --- | --- |
| Checking or preparing | Wait for the current comparison or GitHub’s upload confirmation. |
| Off, awaiting approval, or outside draft | Review the diff. No interactive report is linked. |
| No changes | Check edits outside the [extractor’s scope](#what-the-counts-cover). No new version is created. |
| Failed | Inspect the workflow status and [retry](projections-native.md#recovery) after resolving the cause. |
| Open interactive report | GitHub confirmed the named HTML artifact for this head. Choose **All**, or **Settings → Show → Everything** in a narrow window, to include unchanged entries. |

The [read-only PR check](../../.github/workflows/projections.yml) compares the
merge base and head with the reviewed base definition. It pipes JSON to the
[count check](../../.github/projections/journey-contracts/check.py) and uploads
nothing. Only GitHub’s [workflow event](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#workflow_run)
connects this check to the [trusted publisher](../../.github/workflows/projections-comment.yml).
The publisher rebuilds both snapshots independently.

The publisher requires one open, same-repository PR targeting `main`, the
unchanged producer workflow, and matching live base, head, run and attempt.
A stale, foreign or ambiguous event leaves the thread alone. Check the head
label before relying on a previous comment. Changes to this check take effect
for publication only after merge.

## What the counts cover

The [extractor](../../.github/projections/journey-contracts/extract.py) reads only
[journeys.md](journeys.md) and [matrix.md](matrix.md). Counts are **changed IDs**.
Explicit case bullets count individually. The numbered J3 procedure counts once.
For each ID the report compares normalized step text and the requirement,
decision and execution cells of rows linked to that ID in the verification column.

Review shared setup, headings and verification prose directly. The counts
exclude [map gestures](map-checks.md), [map authoring](map-authoring-checks.md),
[diagnostics](diagnostic-checks.md), storage, service, migration, [generated Presenter](presenter-checks.md), puzzle
and physical display cases defined on separate pages. Rows linked only to
those cases stay out too.

The [offline coverage test](../../.github/projections/journey-contracts/test_coverage.py)
checks unique case bullets (`- **ID**`) across architecture pages plus the
[J3 procedure](journeys.md#j3-reveal-a-clue). It checks their destinations
in the manual matrix’s verification column. It cannot detect a requirement
that never got a case or determine readiness for a [stack gate](gates.md).

Next → [Native disclosure, recovery and pilot](projections-native.md) · [Offline publisher checks](../../scripts/test-publish-projections.py)
