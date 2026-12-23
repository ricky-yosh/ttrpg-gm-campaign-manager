# What did the Blood process trials reproduce?

[Progress](README.md) · [Commands and case names](../tests/native/README.md) · [Beta fixes](beta-audit.md)

**Local Linux evidence, 2026-12-23 UTC.** Python and Blood drove the same
CLI, owners and subscriber on disposable packages. The [Mac comparisons](../tests/native/mac-comparison.md)
and [manual gates](../docs/architecture/gates.md) remain pending.

## Comparison

The Python 3.12.14 suite at `ed7e25c` passed 17 commands including the subscriber
build, smoke selection and both render modes. At `007eb2a`, the native
driver passed 136 case executions in 18 runs, including its own process
check and repeated map lanes. Counts overlap. With Python blocked on `PATH`,
`scripts/test.sh` passed 299 application and four driver tests. Smoke passed
13 cases and Debug passed ten. The [focused beta checks](beta-audit.md#reproduction)
passed four stream tests, 23 headless GM tests and both selected desktop
logic tests. Four existing lint advisories remain.

| Boundary | Observed agreement |
| --- | --- |
| [Save](../tests/native/campaign.blood), [recovery](../tests/native/recovery.blood) and [service](../tests/native/service.blood) | Same seven campaign, 34 recovery and nine service cases, including a real missed notification, expiry and two-page fog reconnect. |
| [Storage](../tests/native/storage.blood) | Process kills before and after COMMIT yielded old and new tuples. A future schema in the WAL was refused without changes. The original Python reader used SQLite 3.53.1. The same assertions passed under Python 3.13.5 with the exact storage probe and system SQLite 3.46.1 used by the Blood driver. |
| [History](../tests/native/history.blood), [scope](../tests/native/authority.blood) and [media](../tests/native/media.blood) | Six retention checkpoints, 1,000 journal byte counts, 14 access summaries, 97-part image and three replacement receipts matched. |
| [Presenter](../tests/native/reveal.blood) | All 579 ordered player events across 28 cases matched, including redraw intent and wire byte totals. Compared parsed packets with generations numbered by first use and deadlines omitted. [Render](../tests/native/render.blood) matched 547 events across both sizes, including pixels and acknowledgments, excluding timestamps, deadlines and generation IDs. |

The final sweep reused compiled probes. To repeat, run each Linux suite in the
[trial index](../tests/native/README.md#linux-and-mac) once, then repeat
`render --large`. Require exit zero and complete [manifests](../tests/native/README.md#evidence).
Separately, SIGTERM to the supervisor during `reveal --case J3.5-expiry`
and `audit --case distribution` returned 137. The receiver, detached owners
and scratch roots were gone. Both manifests remained incomplete. See
`build/checks/all2/interruptions.log` locally. Neither run counts as a pass.

## Build identity

Linux 6.18.64 x86-64, overlayfs, [Blood v0.0.19](log.md#tested-tools-and-targets)
`5e13f0cd`, store `c0ae8ad1`, native engine, one job and no verdict cache.
The driver used `--dev`. Release `79684935` recorded `ed7e25c-dirty`.
All 1,139 [build inputs](../scripts/build.sh) reproduced its fingerprint.
No product source or build recipe changed during the port. Checked
source, binary and trace hashes in 26 private run folders. The local
index at `build/checks/all2/index.json` lists their artifact hashes.
None of 18 synthetic secret markers appeared in the 86 files checked,
including decompressed captures. Keep this evidence local.

| SHA-256 | Digest |
| --- | --- |
| Product inputs | `e28d75571f4ad918e62c306d2d35a1631936cf237f98d9d6e709b2678f3b12cd` |
| Release manifest | `ce9a5dd500e38adfc7e4a0717f5517b5262fc154c433974a84685351753c7223` |
| Lab owner | `c5dba98c53b67c640de5120838b9ac049c47b1ba24c55e6f34f522c4f7f3d197` |
| Subscriber | `c53e2bbab12d838ad1bddfbd018f0ee7f26e4fece82b12a7c6dbee1445152e72` |
| Driver | `b6a528cecf1afbb204482b818e31864ad906719949c80dc33907920a6584c526` |
| Local index | `ce4fa6ac03866f268188eb45a698629303baa539d5d5b54bf9230a41de2dadb7` |
| Interruption log | `c15529a1a53cabf621f88f70faa5b1b507b7e832dd60cc95d223ba73ec8312f4` |

## What still uses Python?

Of 35 Python files under `tests/`, 21 were removed and 14 remain for
[Mac comparisons](../tests/native/mac-comparison.md), including helpers
and package markers. Mac CI pairs the signed-bundle check on every run and
the other applicable comparisons in the [full profile](../docs/builds.md#choose-a-run).
Build and documentation tools remain separate.

Blood v0.0.19 [SpawnOptions](https://github.com/anomalyco/blood/blob/2d107f137191b2c89b36998034017627a48fbf34/std/sys.blood#L226-L247)
does not map arbitrary inherited sockets to descriptors 3–21. The
[isolated driver](../tests/native/package.blood) uses [POSIX calls](../tests/native/posix.c)
for that mapping, descriptor passing, resource limits, file flags and
child cleanup. A [system SQLite adapter](../tests/native/sqlite.c)
checks detached copies and prepares the future-schema WAL independently
of bsqlite. Neither adapter ships. Existing [models](../tests/verification/README.md)
keep their own evidence requirements.
