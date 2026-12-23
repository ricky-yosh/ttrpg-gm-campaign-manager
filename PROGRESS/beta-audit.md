# Beta audit regressions

[Progress](README.md) · [Dependency queue](queue.md) · [Earlier hosted checks](log.md#hosted-beta-checks)

**Local Linux evidence only.** The review started at `4e2df4c`. These fixes
use disposable synthetic campaigns. The [manual gates](../docs/architecture/gates.md)
remain open, including visible Mac interaction, physical projection and power loss.

## What changed

| Regression | Implementation and check |
| --- | --- |
| A small stroke could break reads or a fresh connection | `ccd36b5`, `276ffb1`, `027ee22` · [Bounded reads and whole-row paging](../docs/architecture/sync.md#large-replies). [Owner tests](../pkg/engine/stream_tests.blood) cover two strokes, Undo, Clear Activity and refusal before a receipt or revision. [The subscriber](../tests/native/subscriber.blood) compares eight 4096² masks and all receipt versions after restart. |
| Failed package copies could leave private data | `9d688a9` · The [creator](../pkg/vault/lifecycle.blood) cleans up until handoff. [Repeated faults](../tests/native/vault.blood) check the entire directory and preserve unrelated stages. A crash or failed cleanup can still leave files. |
| An obsolete Undo key hid unrelated work | `8e1f759` · [Checking version guards](../pkg/engine/reversals_tests.blood) leaves an independent edit reachable. A changed key or revision invalidates confirmation. |
| Rejected fog creation left a hidden draft | `f022d50` · [Receipt recovery](../pkg/gmdata/session_tests.blood) keeps uncertain requests pending and leaves unrelated notes editable. |
| Back lost the GM’s map | `2346a91`, `02935e6` · [Map return](../pkg/gmmap/draw_tests.blood) checks framing, marker removal and resizing. [Desktop replay](../pkg/desktop/window_tests.blood) checks repeated replay, deleted-board fallback, draft, focus and paused output. |
| Copy Diagnostics claimed a rollback after artwork removal | `59ae691`, `fbde816`, `abecbcd` · [Faulted cleanup](../tests/native/collection.blood) distinguishes partial removal from a confirmed rollback. [Release export](../tests/native/distribution.blood) preserves the original build across upgrades. |

## Reproduction

On 2026-12-23 UTC the clean application checkout was `abecbcda84384ccf8189fc1f9047331b9cfbd091`.
Linux 6.18.64 x86-64 used Blood 0.0.19 `5e13f0cd`, standard library
`c0ae8ad1`, [pinned packages](log.md#tested-tools-and-targets), native engine,
one Blood job by default, verdict cache disabled and Python 3.12.14.
The release manifest identified local build `78097302`, SHA-256
`598a1f1a1d1b0b4e6995634bdf02f4979be2c82ae9b2b14158a2e2a736451b50`.

- `scripts/test.sh` passed 299/299. Four existing lint advisories remain in
  `puzzle.Game`, `storage.restore`, `engine.Collection` and `maps.envelope`.
  The extended stream selection passed 4/4. The vault process checks and
  nine offline diagnostics tests passed. Counts overlap.
- The native engine passed 23 headless tests from `pkg/gmdata`, `pkg/gmmap`
  and `pkg/gmactivity`, plus nine desktop logic tests. At `02935e6` the two
  updated return tests passed with the `Show on Map twice` and
  `return positions keep pan` filters. The separate native-window test
  cannot open a host on this Linux build without Wayland/XCB/xkbcommon headers.
- Both builds and smoke checks passed, including 6/6 headless Presenter
  cases. The [Debug suite](../scripts/test-debug.sh) passed 10/10.
  The [service cases](../tests/native/service.blood) passed 9/9, including
  `fog-pages`. The [campaign](../tests/native/campaign.blood), [history](../tests/native/history.blood),
  [access](../tests/native/authority.blood), [media](../tests/native/media.blood) and
  [recovery](../tests/native/recovery.blood) trials passed, including 34 recovery cases.
- The test-only lab owner lost a directory sync after unlinking artwork.
  The release CLI reported unconfirmed removal and a distinct confirmed
  rollback offline and after restart. The paused receiver got no update.
  Exports from test build 10503 retained that number in 78097302. The
  CLI’s decoded JSON matched its plain text. The [Mac distribution trial](../tests/native/mac_incident.blood)
  remains separate.

These results used the original Python process drivers. The links and
commands below use the [Blood equivalents](../tests/native/README.md)
in a [prepared checkout](../docs/beta.md#building-and-checking-changes).
See the [same-build comparison](native-tests.md) for the later driver run.

```sh
export BLOOD_JOBS=1 BLOOD_NO_VERDICT_CACHE=1
scripts/test.sh
scripts/build.sh dev
scripts/build.sh release
scripts/test.sh --smoke
scripts/test-debug.sh
scripts/test.sh --trial service
scripts/blood test --engine native pkg/engine/stream_tests.blood --timeout 120
scripts/test.sh --trial vault
scripts/test.sh --trial diagnostics
scripts/test.sh --trial collection
scripts/blood test --engine native pkg/gmdata/*_tests.blood pkg/gmmap/*_tests.blood pkg/gmactivity/*_tests.blood
scripts/blood test --engine native pkg/desktop/window_tests.blood -k 'Show on Map twice' -k 'filtered Undo'
```

## Older beta packages

An additional local trial used a development owner built from `4e2df4c`.
Seed 15 maps with 4096² fog and reveal one cell per map. Close at revision 16,
then back up and restore with the patched CLI. A full list and a size-increasing
write both returned `limit.exceeded`. The direct row read worked, with no
extra receipt or revision. On the restored copy only, a single guarded edit
replaced one large sheet with a fresh concealed sheet. That discards that
sheet’s reveals. A subsequent list showed 15 layers at revision 17. The
original file inventory and hashes were unchanged.

**Unexplained refusal.** The first attempt with test build 10503 returned
`ipc.identity` on the list immediately after the repair receipt. Fresh trials
with 10503 and 78097302 passed.
The [IPC probe](../tests/native/ipc.blood), 48 consecutive CLI operations and eight
pairs of reads during shutdown and after exit passed. Those pairs retained
the same package, lock and election-file identities. Keep [identity checks](../docs/architecture/owner.md#hold-ownership)
in force.

The [Mac and projector procedures](../docs/architecture/display.md#physical-checks)
and [idle power trials](../docs/research/live-map-benchmark.md) require separate evidence.
