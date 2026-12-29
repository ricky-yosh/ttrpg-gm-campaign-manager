# What changes while the GM types over a linked record?

[Progress](README.md) · [J2-C.3](../docs/architecture/record-checks.md#preview-a-saved-link) · [Open and Back](read-card25.md#open-the-parked-draft)

**A CLI rename refreshes the hovered name without moving the caret.**
The saved target version changed, so the draft requires comparison
before Save. Unlink and unlink-plus-delete each remove the card and
disable the old trigger. Unlink on the draft is a local edit.

The [mounted walk](../tests/gm/revise_link.blood) checks focus, the
base, local bytes, incoming row and accessible name. After each CLI edit
a full stop advances the same caret from 9 to 10. The [driver](../tests/native/revise_link.blood)
reopens the owner at revision two without the unsaved words.

## Debian 13 x86-64, Blood 0.0.25

`scripts/test.sh --trial gm-offscreen --case link-rename --case link-unlink --case link-delete`
passed 3/3 at `d4370458` with `849ba037` products (release 63790566).
Run `gm-flow25/build/evidence/native/run-lT8BPX2r` recorded an archive.
Rechecked 1,545 inputs, six binaries, driver, manifest, 33 interactions
and 12 PNGs. All 11 driver tests passed. See `dec28/studio/revise-link25-{proof2,driver2}.log`.

Compare `dec28/visual/sheets/link-{rename,unlink,delete,design29}-25b.jpg`
at 1180 × 760, 1×. Independent review found the edit-mode card clear
of the caret and trigger. [29](../docs/design/README.md#d29) shows
reading mode. J2-C.3 remains pending for races, access loss, epoch and
expired watch recovery, IME and a visible Mac repeat with `gm-visible`.
