# Can the GM read both links in The Last Ferry?

[Progress](README.md) · [Q56](../docs/architecture/matrix.md#q56) · [J2-C.2](../docs/architecture/record-checks.md#preview-a-saved-link)

**The mounted Linux window kept the session in place.** Reuse the
[record-review walk](../tests/native/README.md#visible-private-editing)
with Blood 0.0.25 on Debian 13 x86-64. Select The Last Ferry after
the [proposal decision](review25.md). Choose Read session. Hover the
name and ID in prose, then the two [actual links](../tests/gm/records.blood).

- Prose opened nothing. Both cards appeared beside their links in
  Read mode, clear of the source text and the other link. Old Watermill
  stayed open for 546 ms on its card. Moving away dismissed it.
  The missing apprentice opened separately. Escape kept it closed.
- The revision and draft count held. Returning to Morning passage
  restored the dirty field with caret and anchor at 16. The [driver](../tests/native/record_review.blood)
  checked the saved state and proposal receipt again.
- Compare [29](../docs/design/README.md#d29) at 3 s and 6 s with
  `dec28/visual/sheets/ferry-{mill,thread}25d.jpg` at 1180 × 760, 1×.
  A narrow card now [stays inside the split](../pkg/gmforms/link_card.blood).
  The separate Edit view still lets a preview overlap an unfocused
  Public field. It leaves the link, focus and caret clear. Repeat with
  enlarged text, screen edges, pointer, keyboard and VoiceOver on Mac.
  The full Session prep design needs its own comparison.

## Trace

The original walk in `gm-prep25/build/evidence/native/run-LEYIFJS2`
checked the mill’s incoming link from Mara. Independent reviews found
the first card covered prose and a second placement covered a sibling.
Keep `dec28/studio/ferry-read25-` and `ferry-space25-` logs, including
`trace1.trace` and `red3`. At 1× the old vertical fallback
ran 186 points outside the editor. The [split tests](../pkg/gmforms/preview_tests.blood)
cover 1× and 1.8×. Check, lint and all 82 focused tests passed in `wrapped3`.

For the corrected `window3` run `run-RiyLp1Gs`, `confirm3` checked
196 events and 21 captures. The manifest records `53c05cef-dirty`.
All 273 source hashes match jj snapshot `ea93933e`. The driver, six
binaries and release manifest matched, with owner products from
[26fee729](joined25.md). The Mac-only commands refused this host.

After joining [Watermill](layers25.md), repeat the same walk.
`run-yFpQmYNS` passed at `f9367376-dirty`. The 276 recorded source
hashes match `e513204c`. See `ferry-scope25-window1` and `confirm1`
for the 196 events, 21 screens, six binaries, driver, release manifest
and return to the same dirty selection. The mill stayed open for 455 ms.
