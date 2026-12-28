# Do transparent drawings survive restore and reach only the approved plane?

[Progress](README.md) · [Q09](../docs/architecture/matrix.md#q09) · [Q54](../docs/architecture/matrix.md#q54) · [J1-M.14](../docs/architecture/source-art.md#transparent-import-checks)

**All three Linux generations delivered the same two RGB planes.**
The [media trial](../tests/native/overlap.blood) uses two different
3 × 1 PNGs over a blue P6 base. A third, opaque magenta drawing
covers the artwork in the private stack. It cannot be staged.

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
  Apply sRGB once. With the green ID first and the red ID second
  in the request, the stack puts green over red. Require `0000ff 89bc88 080604`.
- At import, reopen and copy-only restore, compare all stored bytes,
  reject private Stage, read the preview, review and explicitly publish.
  Check exact receiver swaps, acknowledgements and terminal blank.
  Verify the new epoch and unchanged original and backup files.

## Observed

Debian 13 x86-64, Blood 0.0.25, driver snapshot `aceff3c6` and
[product pair](joined25.md) from `26fee729`. In
`gm-qual25/build/evidence/native/run-WWHzUlpQ`, the manifest labels
the checkout `a04a358d-dirty`. Matched 79 source hashes, five
binaries, driver, release manifest and 1,395 events. Independent
PNG decoding and 60-digit sRGB calculations matched both sources
and all six planes. See `dec28/studio/overlap25-` logs `attempt1`,
`confirm1` and `driver1`. All eight media cases then passed in
`run-XXrKB7hQ` with the same driver (`full1` and `confirm2`).

This does not measure scaled edges or the [visible Mac editor](../docs/architecture/map-art-checks.md#visible-map-editing).
Keep [paired private variations](../docs/architecture/map-art-checks.md#player-pixels),
terrain paint, physical display and native import checks separate.
