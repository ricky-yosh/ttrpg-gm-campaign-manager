# Can a prepared CLI edit overwrite a newer edit?

[Progress](README.md) · [Q13](queue.md#q13) · [J2-S.10](../docs/architecture/service-checks.md#record-commands) · [CLI guide](../cmd/campaign/README.md#edit-with-version-checks)

**The stale submission was rejected.** Preparing did not write.
One reconciled edit kept the new name. An exact retry returned its
receipt without another effect.

## Reproduce

Use [the CLI trial](../tests/native/cli.blood) with disposable fixtures.
On Debian 13 x86-64-v3, Blood 0.0.26 native, run
`scripts/test.sh --trial cli --release ../gm-blood26/build/release`
in the sparse test workspace. Test snapshot `3a4bf57c` used the
[unchanged release](joined26.md) from `d830f6f2` (87671215).
On a fresh checkout with matched products omit the release override.

1. Ask the owner for help and methods. Require all 14 type counts at
   zero. Use the returned binding to create Oak. Compare the full
   listing, filtered search, empty item results and normalized private
   row. Elsewhere in the same trial, searching for a puzzle clue or
   answer returned no rows.
2. Prepare a text edit for version 1. A separate CLI call renames Oak
   to Willow at version 2. Submit the original JSON unchanged. Require
   `conflict.version`, current version 2 and `reconcile`. Compare
   head and Activity, require no stale receipt and reread Willow.
3. Prepare against version 2. Submit twice. Compare the entire receipt,
   three Activity keys and the final version 3 row, including the name,
   text and visibility.

## Evidence

The first check (`249de77d`) expected only the two submitted fields
at read time. [Stored prep](../pkg/model/records.blood) also includes
links, public text and private sharing defaults. The corrected fixture
kept the two-field input and compared all seven returned fields.

From the checkout root see `../gm-guard26/build/evidence/native/run-yRKhHclX` and
`../dev-evidence/dec29/blood26/joined/cli-prepared{1,2,2-bound}.log`.
The manifest identifies an archive. The separate check matched 101
source hashes to the named test tree and bound driver `dabc26d4`,
release and trace `ac909dc8`. Check, lint and all 11 driver tests passed
in the same log directory, `cli-prepared-driver2.log`. Mac execution and [GUI observation](../docs/architecture/journeys.md#j2-observe-an-agent)
remain separate.
