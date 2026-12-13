# Review journey contract changes in a pull request

[Architecture](README.md) · [Acceptance journeys](journeys.md) · [Evidence matrix](matrix.md)

The informational **Projections** Actions job lists journey IDs added, removed or
modified between the PR head and its merge base. Download its
`campaign-gm-projections` artifact for the interactive offline HTML viewer and
exact before/after JSON. This report
does not post PR comments, change the existing Documentation checks, or prove
that a journey ran. A PR skips the report until its base contains a reviewed
projection definition. Changes to the extractor apply after merge, not to
the comparison that reviews them.

The projection reads only the two linked Markdown files. It matches numbered
cases and legacy numbered procedures by stable journey ID. Each case shows its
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
