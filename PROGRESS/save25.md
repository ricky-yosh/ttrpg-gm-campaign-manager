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
The [runner](../tests/gm/window.blood) selected 1×. The final
1180 × 760 image shows a dirty tab and an ambiguous
“Saved” footer. Keep that message open for correction. The trial does
not cover losing the GM process or stopping the owner during submission.
[Native input and accessibility](../docs/architecture/verification.md#ui-completion)
remain open.
