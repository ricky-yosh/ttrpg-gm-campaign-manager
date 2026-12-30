# What changed with Blood 0.0.26?

[Progress](README.md) · [0.0.25 checkpoint](inspect29.md) · [Reproduce](../docs/builds.md#development-checkout)

**Use the pinned compiler, standard library and SDK together.** This upgrade keeps the
native package format. See the [synthetic reopen and restore](transition26.md),
[mounted GM comparisons](windows26.md) and [joined run](joined26.md). Other hosts still need their own checks.

## Pins and rewrite

On 2026-12-29 UTC the [release](https://github.com/anomalyco/blood/releases/tag/v0.0.26)
and SDK archive identified `5e39bf1df33b6f948a10ad29dc8060682bf0233d`.
The three supported [archives](../scripts/bootstrap-blood.sh) and
[compiler and store digests](../scripts/blood) matched. Only Linux x86-64
ran here. Its executable starts `f6f1c44d`, store `33f2e756`,
[SDK archive](../scripts/blood-sources.sh) `36fb208d`.

From checkpoint `27fecb7e` we matched the official [guide](https://github.com/anomalyco/blood/releases/download/v0.0.26/UPGRADE.md)
and [API diff](https://github.com/anomalyco/blood/releases/download/v0.0.26/api-diff.txt) to the bundled files. With `BLOOD_TOOLCHAIN=local` run
`scripts/blood pkg update` and preview `scripts/blood rewrite --to 0.0.26 --from 0.0.25`.
Repeat in `tests/` with `../scripts/blood`. Apply once after inspecting
both previews. `--apply --allow-dirty` covered only the reviewed pins and
rewrite. Both offline locks stayed identical. All 963 vendored files in
eight packages matched the archive. Recheck all 40
[verifier sources](../tests/verification/verify.sha256), including `internal/lib.blood`.

- Of 1,572 notes, 226 were in tracked files. Check also the separate
  [Rune probe](../tests/rprobe/gm.blood). Use `ui.Size` and directional
  `ui.doc.Selection`. Give Desktop direct `sync` and `ui.tokens`
  dependencies. Only the disposable [GM walk](../scripts/trial-probe.sh)
  needs direct `maps` for its extra modules.
- No matching constant shorthand pattern or direct WyHash use was found
  in the application. Stored [art digests](../pkg/vault/digest.blood) use
  SHA-256. [Campaign storage](../docs/architecture/save.md) uses bsqlite.
  Check nested trailing JSON in [RPC](../pkg/wire/canonical_tests.blood) and
  [storage](../pkg/storage/write_tests.blood) independently.

## Application checks

On Debian 13 x86-64-v3, `49097cfa` contains the migration and
`bfd6a80b` adds two malformed JSON checks. The latter passed
`scripts/test.sh`, 470/470 app tests and 11/11 driver tests. Each matched
a native timing record. The focused RPC and storage run passed 17/17.
The tests check rollback at the original revision, exact row values and
refusal on read. `scripts/verify-models.sh` passed 8/8 at `75ae546f`,
which differs from `49097cfa` only in GM trial staging.

[Rune checks](rune-linux.md#reproduce) passed 472/472 at `42dc260e`
before the separate trial staging fix. The first run found missing
Desktop dependencies. The staged GM probe then failed to compile the
map walk. After correcting just the disposable manifest it passed
check, lint and build. See `t02-app.log`, `app-account2.log`,
`t01-models.log`, `t02-rune.log` and `stage-ui2.log` in the log root below.
These checks do not qualify visible Mac behavior.

## Follow-up request parsing

At `0ff83031` (same tree as `d6caeb71`), the fused JSON regression also
exercised [parse_request](../pkg/wire/canonical_tests.blood) with a valid
envelope and a passing control. Check and lint passed. Native tests on
Debian passed 29/29 for `pkg/wire/{canonical,rpc}_tests.blood` and
`pkg/storage/write_tests.blood` excluding the separate extended cases.
See `joined/request-focus.log` under the log root below. This test-only
change followed the [joined product run](joined26.md).

## Released runner

On Debian 13 x86-64-v3 the [Q50 probes](../docs/research/blood-verification.md#reproduce-the-release-checks)
passed at `75ae546f`. Default, native and release each passed 301/301
upstream cases. The interactive pipe passed 1/1 and the [child control](../docs/research/blood-process.md)
passed once per native and release profile. For seed 0 the intentional
failure shrank from `bt1_31_hello.all rows fit on the pages_0_535` to
`bt1_31_hello.all rows fit on the pages_0_1` in 14/192 probes. The
original replay failed as expected. Both reduced replays showed `0 < 1`.

See `dev-evidence/dec29/blood26/` beside the workspace for `stores.log`,
`review1.log`, `freeze-verify.log`, `q50-runner.log` and `runner/`.
Apple Silicon and CI remain open. The [generated owner trials](../tests/verification/README.md#process-witness)
need separate evidence.
