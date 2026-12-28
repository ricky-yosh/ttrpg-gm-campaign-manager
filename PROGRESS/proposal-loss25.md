# Can an old proposal review survive loss of GM control?

[Progress](README.md) · [Q57](../docs/architecture/matrix.md#q57) · [J3-R.1](../docs/architecture/record-checks.md#player-isolation)

**The offer survives. Its approval and the player session do not.** The
[process trial](../tests/native/proposals.blood) starts a disposable owner,
pauses a published map, reviews a different Next and opens a private offer.
Closing the GM control socket must blank the receiver.

## Reattach without restarting the owner

Run `scripts/test.sh --trial proposals --case control-loss` with
[matched products](joined25.md). Only the test fixture gets the
[private launch sibling](../tests/native/lease.blood). Keep the package,
epoch and owner, require a new control proof and deny the old binding.

- Require stopped output, unchanged records, Activity and history, and
  the undecided offer. Deny both decisions on the ordinary channel.
- Start blank with a different generation. Refuse stale Review, Publish
  and Resume. Refuse the stale acceptance before and after fresh review.
- Accept the new review and retry. Require one receipt at revision 3,
  “Head miller” on Mara, no pending offer and no new player frame.

## Evidence

Debian 13 x86-64, Blood 0.0.25, build `81286858`, synthetic fixtures.
`5161ea94` stopped at `gm.launch` because the test sibling was absent.
Shared the existing reveal setup. Independent review requested the
positive acceptance after reattachment. Added it and checked the retry.

On `525e7bf4`, `gm-qual25/build/evidence/native/run-2FQaTH83` passed
eight cases in `proposals` (all except the separate capacity test).
`run-Nrkiv5b1` passed the five shared `reveal` cases for Pause, pending,
expiry, lease loss and control loss. Matched 77 and 81 source inputs,
respectively, the driver, five binaries, manifests and 1,206 and 1,420
events. Driver 10/10 and clean native check and lint. See
`dec28/studio/offer-loss25-` logs `run1`, `proposals3`, `reveal3`,
`confirm5`, `confirm6` and `driver2`.

## Identical public pixels

Use `scripts/test.sh --trial render --case offer-label` for the other
[J3-R.1](../docs/architecture/record-checks.md#player-isolation) path.
The [ordinary CLI](../tests/native/offer_label.blood) submits a private
edit to Mara and replaces it. Keep the public approval through inspection,
replacement, rejection and accepting an unrelated offer. Accepting an
edit on Mara must invalidate that approval even with the same public
label. Deny Publish. Restage, review and explicitly publish once.

Compare every pixel with a reference bearing the same label and different
private contents. Use a second, distinct label as a negative control.
Linux also checks an [independent mask](../tests/native/portrait_oracle.blood).
On Mac compare CoreText output on that host.

On the same Debian host, `run-ojRJXTxK` passed all five default render
cases. The wrapper recorded dirty parent `a2fbb1fb`. Matched all 81
source inputs to `6732cbd5`, the driver, five binary hashes, release
manifest and 245 trace events. Reconstructed all 518,400 pixels from
16 chunks. One swap, matching ACK and final blank in 39 observations.
The [CI checks](../scripts/ci/test_integration.py) rejected missing and
altered captures. See `dec28/studio/offer-label25-` logs `render3`,
`confirm1`, `driver2` and `ci1`. This supplies Linux receiver evidence
with the [matched build](joined25.md). Mac and physical output remain open.
