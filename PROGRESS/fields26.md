# Does the GM keep the right field and save once?

[Progress](README.md) · [Q57](../docs/architecture/matrix.md#q57) · [J2-R.2](../docs/architecture/record-checks.md#authority-and-the-gm-window) · [Design 16](../docs/design/README.md#d16)

**Linux passed a two-field keyboard decision and a release reopen.**
A fresh comparison used to drop focus from the field the GM just chose.
[Return it](../pkg/desktop/proposal_focus.blood) only to that choice in
the same live editor and comparison. A different focus, preedit, expired
target or stale response cancels the return. Never queue a later focus
transfer for an absent button.

## Reproduce

Use the [Rune setup](rune-linux.md#reproduce) and matching owner and
release arguments. Run `scripts/test.sh --trial gm-offscreen --case record-fields`.
The [window](../tests/gm/records.blood) opens the private offer by keyboard,
escapes to Review, reopens, keeps the current name and text, checks that
Accept is disabled, restores just the proposed text and confirms once.
The [driver](../tests/native/record_review.blood) checks revision 2, Mara
Venn and “Head miller”, excludes the rejected name from the change,
reopens with another owner and checks the receipt and original submit retry.

## Evidence and limits

Debian 13 x86-64, Blood 0.0.26, source `44f023a5`, [products](joined26.md)
`d830f6f2`. The [focused tests](../pkg/desktop/proposals_tests.blood)
passed 22/22 including Tab during refresh and a missing control after
redraw. Run `run-YRl2MTDJ` passed this case, `record-review` and
`workspace-path` with 230 interactions and 66 PNGs. For this case alone
the trace recorded 69 interactions, nine frames, two owner sessions,
ten CLI calls, one Return to commit and a stopped player throughout.
See `dec29/blood26/joined/fields13*` and `dec29/visual/review26b/observed.mp4`
under `dev-evidence/` beside the checkout.

## Keyboard and visual retake

**Close to the first choice fell from 18 Tabs to two** at 1180 × 760, 1×.
The [sheet](../pkg/desktop/proposals_view.blood) declares the controls
together. Tab and Shift+Tab still reach the form. From the selected Mara
row, forward Tab still takes 30 steps to Review in this fixture. Reverse
takes four. The new heading says “Keeping current” beside each exclusion.
The tint follows the chosen value. The fixture now proposes “Mariel Venn”.

The bidirectional test failed on `19ff77ea` and passed on `c082c1f7`.
On `278ea0cc`, 25/25 native tests passed including pointer activation,
stale, deleted and submitting states. Run `run-HVQwkccQ` passed
`record-fields` and `record-review` against the same products. Of 123
interactions and 31 frames, 61 and nine cover the two-field case.
Compare `dec28/visual/sheets/review26c-confirm.jpg` with Design 16 and
`dec29/visual/review26c/observed.mp4` with `dec29/blood26/joined/fields19-order.log` under
the evidence root. The recording holds captured frames between observations.

Keep J2-R.2 pending for the complete conflict, acknowledgement, window
and Mac accessibility path. No projection credit. The
[held permission check](inspect29.md#what-remains) stays separate.
