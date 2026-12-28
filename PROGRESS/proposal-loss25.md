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

Check the [public label](../docs/architecture/record-checks.md#player-isolation)
separately. Mac and [physical routing](../docs/architecture/display.md) remain open.
