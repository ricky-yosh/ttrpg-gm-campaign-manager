# Debug CLI and Copy Diagnostics

[Research](README.md) · **Earlier design options.** The beta has [development-only Debug](../architecture/debug.md), [offline CLI export](../architecture/diagnostics.md#offline-export) and [Copy Diagnostics in Settings](../architecture/diagnostics.md#later-gm-window). See [Q45–Q49](../architecture/matrix.md#debug-and-diagnostics) for evidence and remaining checks.

## How much setup needs a privilege?

| Approach | Use it when | Cost or limit |
| --- | --- | --- |
| Seed valid data through normal commands | Default for a large linked campaign or scene. Generate repeatable, bounded groups and check the result. | Costs setup time, but exercises validation, links and receipts. |
| Import a pinned synthetic copy | Repeated setup dominates measured run time, or the exact historical format is the subject. | Verify the closed package and schema on each fresh copy. This skips creation coverage. [Django fixtures](https://github.com/django/django/blob/56b3b1bf02099ec86c6a4ef7ed17dd674689cedd/docs/topics/db/fixtures.txt#L116-L125) illustrate how loading can skip normal save logic. |
| Introduce one named defect | Break a disposable copy offline for admission tests. For a transient save error, arm one operation at a precise boundary. | Require proof it fired. [SQLite’s test-only I/O hooks](https://github.com/sqlite/sqlite/blob/78a3a3bfe7aaedced579e98c0547c423392986a0/src/os_common.h#L50-L87) are a precedent. Campaign GM still needs [bsqlite durability tests](../architecture/gates.md). |

## What should a GM share?

Memory alone loses the incident on exit. Time-only rotation leaves bursts unbounded. Keep [small, capped failure records](../architecture/diagnostics.md). Exclude campaign data before logging. Preview **one** failure with the original build, platform, operation, phase, stable error ID and outcome. Sharing is manual.

[Git bugreport](https://github.com/git/git/blob/effcdde351a5f37d13f21ce6d2af9c61f156cfe6/Documentation/git-bugreport.adoc?plain=1#L15-L39) separates text from optional archives. Even [Git’s default archive](https://github.com/git/git/blob/effcdde351a5f37d13f21ce6d2af9c61f156cfe6/Documentation/git-diagnose.adoc?plain=1#L21-L35) includes a raw path. Defer bundles until a support question needs more than text and every additional field can be previewed safely.

**Long-term default open.** [Beta recording starts off](../architecture/diagnostics.md#bound-the-local-log). That leaves less on disk but loses failures before activation. The earlier proposal to start recording by default could help diagnose the first incident. Retention limits still need measurement.

## Two different trials

- **Campaign GM.** [Seed a large campaign](../architecture/debug.md), pause on an approved map, stage a clue and fail a real CLI save. Hold the map through the failure, blank on owner loss and [export the original failure offline](../architecture/diagnostic-checks.md#save-and-restart). Use a [small generated variant](../architecture/presenter-checks.md#using-debug-for-setup). The [retired CLI test](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/crates/campaign-cli/tests/diagnostics.rs#L7-L46) checked cleanup, refused supplied paths and inspected discovery. A release must also reject direct requests.
- **Proposed Ichor comparison.** Once the normal import job and Debug hook exist, try 10,000 synthetic placements through [ordinary scene batches](https://github.com/ricky-yosh/Ichor/blob/6d51196b049baf264b504f94a40284feeb6152b4/docs/architecture/tooling/agent-authoring.md?plain=1#L201-L205). After one good import, have Debug inject malformed importer output once. Reimport via the normal CLI. Require a typed failure, worker cleanup and unchanged product hash and catalog revision ([CONTENT-016](https://github.com/ricky-yosh/Ichor/blob/6d51196b049baf264b504f94a40284feeb6152b4/docs/architecture/delivery/content-design.md?plain=1#L123)). Export only the operation (e.g. `asset.import`), failing build and [domain code](https://github.com/ricky-yosh/Ichor/blob/6d51196b049baf264b504f94a40284feeb6152b4/docs/architecture/tooling/agent-interface.md?plain=1#L35). Reject source, assets, raw paths and artifact links. This narrower report is a research suggestion beyond Ichor’s [development diagnostics](https://github.com/ricky-yosh/Ichor/blob/6d51196b049baf264b504f94a40284feeb6152b4/docs/architecture/tooling/agent-debug.md?plain=1#L186-L197).

Next → [Release and privacy checks](../architecture/diagnostic-checks.md) · [Campaign GM matrix](../architecture/matrix.md#debug-and-diagnostics)
