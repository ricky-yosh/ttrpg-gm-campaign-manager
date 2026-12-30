# What happens when the Save reply disappears?

[Progress](README.md) · [Q18](../docs/architecture/matrix.md#q18) · [J2.3](../docs/architecture/journeys.md#j2-observe-an-agent)

**The stored edit and later typing stayed distinct after rewatch.**
On Debian 13 x86-64 with Blood 0.0.25, run
[gm-offscreen](../tests/native/README.md#private-editing-on-linux)
with `--case watch-save` and [paired profiles](joined25.md).
The [mounted GM](../tests/gm/uncertain.blood) shares a synthetic session
with the owner, ordinary CLI and receiver.

## Distinguish three outcomes

1. At revision 20 use Command-S to submit “Unsent”. At the worker
   mailbox, [withhold the authenticated receipt](../tests/gm/lost_ack.blood)
   for revision 21 and interrupt the data subscription. Append “ later”.
   The unsent body still has base 20 while offline.
2. The replacement watch installs 21. Inspect the real receipt lookup
   before foreground delivery. Require the same key, versions and result.
   The draft now has base 21, text “Unsent later” and no conflict.
3. Only the fixture then retries the identical edit. The owner returns the
   original receipt. Compare all 34 rows, the journal, the draft serial
   and a [release reopen](../tests/native/watch.blood). There is one new
   journal group. The published A and reviewed B stay intact until the GM
   explicitly blanks, stages, reviews and publishes B.

## Evidence and limits

Tree `26c5478d` passed in `gm-upgrade/build/evidence/native/run-KE2OJYgk`.
See `dev-evidence/dec28/studio/save25-{mounted2,proof1}.log` for 247
source hashes, six binaries and driver, 137 events and three captures.
The receiver trace contains five renewals and two deliberate swaps.
The final frame showed a dirty tab beside an ambiguous “Saved”.

At `8ae57444` the [runner](../tests/gm/window.blood) repeated the trial
in `run-QHXkhaL5`. It required the focused field and “Edit saved ·
Unsaved changes remain” after rewatch. `save25-{fixed1,confirm2}.log`
records 248 source hashes, six binaries and driver, 140 events and
three 1180 × 760 captures at 1×. The receiver had eight renewals and
only the two deliberate swaps. The [two-host check](../pkg/desktop/save_feedback_tests.blood)
also covers later typing, lost authority, shielding and the failure notice.
`cedb02fe` passed 163 desktop tests in `save25-feedback-wide2.log`.

Compare `dev-evidence/dec28/visual/sheets/save25-{during,before-after,resolved}.jpg`.
The status correction does not qualify the [notes layout](../docs/design/ux-editors.md#ux29),
[native input or accessibility](../docs/architecture/verification.md#ui-completion).
See [Save during a Live check](release25.md#save-during-a-live-check).
Loss of the GM process or owner during Save remains separate.
