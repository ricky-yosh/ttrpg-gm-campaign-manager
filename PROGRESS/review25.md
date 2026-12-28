# Can a GM decide one offer while a note is open?

[Progress](README.md) · [Q56](../docs/architecture/matrix.md#q56) · [Q57](../docs/architecture/matrix.md#q57) · [Cases](../docs/architecture/record-checks.md)

**The draft’s links matter.** The first mounted comparison at
`b2dba13c` timed out after the owner replied. The note linked to
Mara and [guarded her version](../pkg/client/editors.blood). The GM
must resolve that draft separately. Keep the conflict check and timeout.

## Repeat with the window

Use the [native guide](../tests/native/README.md#visible-private-editing)
and [compiled inputs](../tests/gm/records.blood). The Debian 13 x86-64
offscreen probe uses the release owner. It checks the owner process and
binding on the inherited socket. The driver never receives GM proof.

1. Type into The Midnight Crossing. Hover Mara and dismiss with Escape.
   Submit a CLI offer while typing. Check the source focus, caret and
   selection. Tab to the link, verify the same private card and accessible
   description, then Escape. The link keeps focus.
2. Review. Expect an overlap notice and no comparison, receipt for a
   decision or content change. Save only the note at revision 2.
3. Start an unrelated draft in Morning passage. Review Mara again.
   Compare **Miller** and **Head miller**. Only **Accept edit** commits.
   Return to the unrelated note with its text and caret intact.
4. Reopen with a fresh release owner. Retry the original submission.
   Its receipt still reports the original submission as pending and the current outcome stays accepted.
   Expect one GM acceptance at revision 3 and no restart undo stack.

## Evidence

Blood 0.0.25, [paired products](joined25.md), 1180 × 760 at 1×.
`e8ed6291` passed the [mounted case](../tests/native/record_review.blood)
in `gm-window25/build/evidence/native/run-qWlZHmGx`. Checked 265
source files, driver, six binaries, 158 events and 13 PNGs. On that
tree the eight proposal cases passed (`run-V3HTc9Ry`) and the five
[reveal cases using reattachment](../tests/native/reveal.blood) passed
(`run-5waEddKP`). See
`dec28/studio/proposal-joined25-{run5,suite1,reattach1,confirm1,confirm2}.log`.

After tightening the input and focus assertions, `13a63801` passed
the same 1 + 8 + 5 cases in `run-VYrNESGP`, `run-p7YNJeOc` and
`run-pQ57B2sy`. The stored editor stayed on Morning passage. Both
selection endpoints stayed at 16 through the decision. All 10
driver tests passed. See
`proposal-joined25-{run6,confirm3,driver2,suite2,reattach2,confirm4}.log`.

Compare `dec28/visual/sheets/{preview29,proposal16}-before25a.jpg`.
The early panel placed decision buttons far below their values.
See the [comparison evidence](queue.md#q57) for design 16 and
[linked keyboard focus](link25.md#keyboard-outline) for design 29. These cases used stopped output. Keep [paused Live](../docs/architecture/record-checks.md#player-isolation),
visible Mac input, VoiceOver and projection separate.

## Focus after a decision

The original conflict and acceptance both cleared keyboard focus.
Requiring a visible return failed at the conflict on `ce3288d2`
(`run-Jsk4lSfZ`). Use `gm-qualifying-ce3288d2-full` for the matched
binaries. The shorter directory captured a build in progress.

On `38acb739`, `run-ct43xTVE` restored **Review agent proposal** at
the conflict, **Close** during comparison and **Proposals** after the
confirmed save. Both endpoints stayed at 16. All 18 proposal tests
passed, including cancellation on an intervening draft, composition,
loss of trust, window focus loss, remount or reconnect. See
`dec28/studio/proposal-focus25-tests1.log` and
`proposal-joined25-{run7,run8,confirm5}.log`.

`4512727e` added an outcome check in the [mounted walk](../tests/gm/walk.blood).
Rune’s speech test helper substitutes question marks for non-ASCII
bytes (`run9`). Read the semantic value as UTF-8 to check the full
conflict and “Change accepted · Saved” text. `run-xwDSSqMc` passed.
See `proposal-joined25-{run10,confirm6}.log`. Exercise the announcement
with VoiceOver separately.
