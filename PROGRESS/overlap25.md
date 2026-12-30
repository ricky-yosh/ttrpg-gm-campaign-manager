# Do transparent drawings survive restore and reach only the approved plane?

[Progress](README.md) · [Q09](../docs/architecture/matrix.md#q09) · [Q54](../docs/architecture/matrix.md#q54) · [J1-M.14](../docs/architecture/source-art.md#transparent-import-checks)

**Two Linux campaigns delivered the same planes before and after restore.**
The [media trial](../tests/native/overlap.blood) uses two different
3 × 1 PNGs over a blue P6 base. Change the private label and a third drawing from
magenta in front to cyan behind. Hide and lock the second campaign’s
layer. The private drawing cannot be staged in either campaign.

## Repeat the trial

Run `scripts/test.sh --trial media --case alpha-overlap` with
[matched products](../tests/media/README.md). Use only the disposable
fixture. [Scoped callers](../tests/native/map_art.blood) import,
place, undo and redo via the CLI. The trusted GM separately allows
two placements. The third drawing stays ineligible.

- With red alone require `0000ff bc00bb 080604`. This uses the
  [specified source](../docs/architecture/source-art.md#transparent-import-checks)
  including its hidden color at alpha zero.
- Add green. Its middle pixel has the same alpha, 128/255. The linear
  red, green and blue channels are `a(1−a)`, `a` and `(1−a)²`.
  Apply sRGB once. Reverse the order of the two IDs in the second
  request. The stack still puts green over red. Require `0000ff 89bc88 080604`.
- At import, reopen and copy-only restore, compare all stored bytes,
  reject private Stage, read the preview, review and explicitly publish.
  Check exact receiver swaps, acknowledgements and terminal blank.
  Verify the new epoch and unchanged original and backup files.

## First campaign

Debian 13 x86-64, Blood 0.0.25, driver snapshot `aceff3c6` and
[product pair](joined25.md) from `26fee729`. In
`gm-qual25/build/evidence/native/run-WWHzUlpQ`, the manifest labels
the checkout `a04a358d-dirty`. Matched 79 source hashes, five
binaries, driver, release manifest and 1,395 events. Independent
PNG decoding and 60-digit sRGB calculations matched both sources
and all six planes. See `dec28/studio/overlap25-` logs `attempt1`,
`confirm1` and `driver1`. All eight media cases then passed in
`run-XXrKB7hQ` with the same driver (`full1` and `confirm2`).

## Two independent campaigns

On the same host and product pair, driver snapshot `1e0c5428`
passed the paired case in `run-468utZBB` and all eight media cases
in `run-o1zllLrK`. Both final manifests record `5d9e2551-dirty`.
Matched source, binary and trace hashes (3,012 and 4,717 events).
Checked six fresh generations per run and the same twelve exact
uploads, swaps and acknowledgements. See `dec28/studio/alpha-twin25-`
logs `driver1`, `attempt1`, `confirm1`, `full1` and `confirm2`.

This does not measure scaled edges or the [visible Mac editor](../docs/architecture/map-art-checks.md#visible-map-editing).
Keep [Watermill reorder and stale review](../docs/architecture/map-art-checks.md#player-pixels),
terrain paint, physical display and native import checks separate.

## Refuse a copy and retry

For [J1-S.10](../docs/architecture/storage-checks.md#cli-artwork-and-backup)
run the full `scripts/test.sh --trial media` on the same Linux host
with [matched builds](read-cut25.md#two-readers-two-orders). Use
[one disposable package per format](../tests/native/media.blood).
Allow addressed export of the attached PNG, JPEG and P6 with the
export capability. A read capability alone must yield no file.
Reimport the PNG. Keep the JPEG’s canonical P6 and original P6 exact.

Close the owner. For both backup and restore, twice refuse an occupied
destination and twice limit the release CLI child to 1,024 bytes
per file. Require `storage.write_failed`, no new entries, and
unchanged source, occupied folder and neighboring private stage.
Retry normally, inspect the restored bytes and reject the old
epoch. The file limit does not identify the failing system call.
[Vault faults](../tests/native/vault.blood) target individual steps.

`0f0addf5` passed all eight cases including the overlap trial.
`gm-qual25/build/evidence/native/run-qieMK5TG` names the dirty
parent. Matched 97 source hashes to this snapshot, five binaries,
driver and 4,741 events. Verified twelve occupied and twelve limited
attempts over three formats. Independent layer calculations and the
two player planes matched through each restore. Driver 10/10.
See `dec28/studio/media-recovery25-{all3,check3,driver3}.log`.
[Restricted grants](read-cut25.md) and visible Mac export have
separate checks. This run supplies no physical display evidence.
