# What held when the private window changes met?

[Progress](README.md) · [Q56](../docs/architecture/matrix.md#q56) · [Q58](../docs/architecture/matrix.md#q58) · [Q61](../docs/architecture/matrix.md#q61)

**All eight selected Linux cases passed.** This check combines the
[linked card](link25.md#keyboard-outline), [decision sheet](decision25.md),
[portrait loading](identity25.md#loading-the-image) and
[caption focus](caption25.md). It predates the Inspector placement work.

## Repeat on Debian 13 x86-64

Use Blood 0.0.25 with [offscreen Rune](rune-linux.md) and disposable
synthetic packages. Run `scripts/test.sh --trial gm-offscreen` with
`--dev` and `--release` pointing at the same [product pair](joined25.md).
Select these cases with repeated `--case` arguments.

- `focus-save-reopen` and `watermill` checked reopen and a
  [layer reorder](observation25.md#watermill) followed by Undo and Redo.
  The sampled overlap changed from red to blue, back to red and then blue.
- `portrait-private` and `portrait-live` checked the five private crops,
  opt-in caption and three exact deliveries, including deliberate return.
- `record-review` crossed the gap, held the card, returned keyboard focus,
  resolved the conflicting draft and accepted once. The unrelated
  [draft](review25.md) kept both selection endpoints at byte 16.
- `held-style` and `watch-focus` checked [shared and local styling](style25.md)
  and [private catch-up](reconnect25.md). Each receiver saw exactly two
  approved swaps, no redraw at Pause, a Blank fence and terminal blank.
- `live-reveal-pause` checked the [intermediate fog frames](interrupt25.md)
  and acknowledgements. No stroke receipt survived cancellation.

## Evidence boundary

The GM and driver came from `904df16f6508b450f2c5e6bef43fd2bcfb7ba799`.
Git reported first parent `8c4739ef` dirty during the jj join. Matched
278 input hashes to the jj tree, plus the driver, six binaries, release
manifest, 1,066 trace events and 57 screenshots in
`gm-qual25/build/evidence/native/run-45aBzyse`. Retain
`dec28/studio/gm-qualifying-904df16f` and
`inspect-focus25-{joined1,confirm1,docs1}.log`. The owner products
were from `26fee729`. Repeat with rebuilt products. Keep
[native visual, accessibility and hardware checks](../docs/architecture/gates.md)
open.
