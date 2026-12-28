# Can the GM read both links in The Last Ferry?

[Progress](README.md) · [Q56](../docs/architecture/matrix.md#q56) · [J2-C.2](../docs/architecture/record-checks.md#preview-a-saved-link)

**The mounted Linux window kept the session in place.** Reuse the
[record-review walk](../tests/native/README.md#visible-private-editing)
with Blood 0.0.25 on Debian 13 x86-64. Select The Last Ferry after
the [proposal decision](review25.md). Choose Read session. Hover the
name and ID in prose, then the two [actual links](../tests/gm/records.blood).

- Prose opened nothing. Old Watermill stayed open for 567 ms on its
  card. Moving away dismissed it. The missing apprentice opened a
  separate card. Escape kept it closed through the next observation.
- The revision and draft count held. Returning to Morning passage
  restored the dirty field with caret and anchor at 16. The [driver](../tests/native/record_review.blood)
  checked the saved state and proposal receipt again.
- Compare [29](../docs/design/README.md#d29) at 3 s and 6 s with
  `dec28/visual/sheets/ferry-{mill,thread}25a.jpg`. Both 1180 × 760
  captures at 1× show the trigger. Independent review found the card
  overlaps other read-only text. Repeat placement, enlarged text,
  keyboard, edges and VoiceOver on Mac. This checks two typed links,
  with no claim for the entire Session prep design.

## Trace

The first expectation missed Mara’s saved incoming link to the mill.
Keep that relationship in the expected summary. See
`dec28/studio/ferry-read25-` logs `window1`, `trace1.trace`, `window2`
and `confirm1`. The repeat in `gm-prep25/build/evidence/native/run-LEYIFJS2`
passed with 196 events and 21 captures. The manifest records
`c83a3821-dirty`. All 273 source hashes match jj snapshot `823c7d69`.
The driver, six binaries and release manifest matched, with owner
products from [26fee729](joined25.md). The owner-only case passed
in `run-STh4ZfP4`. See `owner1` and `driver1` for the separate check,
lint and ten driver tests. The Mac-only commands refused this host.
