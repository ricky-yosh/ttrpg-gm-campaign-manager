# Can a saved preview follow an obsolete connection?

[Progress](README.md) · [Q56](../docs/architecture/matrix.md#q56) · [J2-C.1](../docs/architecture/record-checks.md#preview-a-saved-link)

**Recheck the reader, source link and target on each request.** The
[owner tests](../pkg/engine/preview_tests.blood) use two GM data channels
on disposable campaigns with identical record IDs and different private
notes. Drop the source identity, link, endpoint identity, name or preview
right one at a time. Each reduced request gets the unavailable result.
The stale session, lost control and former campaign receive access denials.

## Debian 13 x86-64, Blood 0.0.25

- `c9fae9b3` passed eight focused resolver and owner tests. The
  `scripts/test.sh pkg/engine pkg/gmdata` run passed all 81 standard
  checks. The [data worker](../pkg/gmdata/preview_tests.blood) separately
  rejects a denied, uncorrelated or newer reply. See
  `dec28/studio/link-authority25-{run1,wrap1,names1}.log`.
- With matched `849ba037` binaries (release 63790566), run
  `scripts/test.sh --trial service --case preview`. The
  [process trial](../tests/native/preview.blood) compares all eight
  saved shapes, watch state, receipt and history around each read.
  `gm-flow25/build/evidence/native/run-JZh43L7L` passed. Rechecked 184
  source hashes, both builds, driver and all 386 request/reply pairs.
  Of 31 preview attempts, one ordinary request was denied and one
  malformed request refused. No fixture summary appeared in the trace.
- The receiver saw one explicit 2 × 2 publication, no swaps for the
  running or paused inspections, then blank. The GM separately checked
  the held Next pixels. See `link-authority25-{service1,wire1}.log`.

The simulated grant cuts are engine checks. See [mounted card behavior](ferry25.md)
and this separate [J2-C.3](../docs/architecture/record-checks.md#preview-a-saved-link) check.

## Lose the subscription

At revision 1 [hold a genuine preview reply](../tests/gm/disconnect.blood)
in the foreground mailbox. Close the worker’s data socket before
the window can install the reply. Wait for the actual loss and replacement
watch. Deliver the old event through normal receive. The editor must
reject it, keep text, selection, focus and drafts, and show neither
a card nor its accessible description. Leave the pointer still for
another 350 ms. Move off the link and back to request a fresh summary.

On the same Linux profiles, `5d0ad1f7` passed `scripts/test.sh --trial gm-offscreen --case record-review`.
In `run-O5lhKFTL` the note held anchor and caret 22 throughout
the interruption. Only re-entry showed Mara’s card. The remaining
walk saved the note, accepted one offer and reopened at 3. Checked
1,537 inputs, six binaries, driver, 22 captures and 62 interaction
records. Ten driver checks passed. Inspect
`dec28/studio/card-rejoin25-{walk1,check1,driver1}.log` and
`dec28/visual/sheets/card-rejoin25a.jpg`.

This cuts the connection **after** the response reached the worker.
Keep expired journals, simultaneous mutations, permission loss, input
composition and [Mac and VoiceOver](../tests/native/mac-comparison.md) open.

## Visible fixture

The visible probe copied the walk but omitted its disconnect gate.
The [staging script](../scripts/trial-probe.sh) now includes the
gate in both GM variants and [fingerprints](../tests/native/repro.blood)
its source. The gate lives only in the disposable probe tree.

At `ba538890` on Debian, staging the visible probe progressed from
missing WatchGate symbols to passing Blood check and lint. Linux
cannot link the 14 macOS routing symbols. Both Mac entry points
correctly refused this host. Run `scripts/test.sh --trial gm-visible`
on an awake Mac before crediting that path.

The paired Linux run `9umJAXVb` passed `record-review` and
`watch-race` with 1,537 source hashes, six binaries, the driver and
both traces checked. The saved-link walk reopened at 3. The second walk
installed revision 24 on generation 2 after the edit at the revision 23
reply barrier. Only approved A and B swapped. Ten driver checks passed.
See `dec28/studio/visible-data25-{before,after,offscreen,check2,driver1}.log`.

## Open the parked draft

With [two unsaved edits](../tests/gm/records.blood), the focused link
described the **Saved version** of Mara. Return opened her parked draft
with no preview card. Back restored the grouped session selection
(0 to 10) and link focus. Clicking returned to the note field with the
same pixels as before the visit. The [release owner](../tests/native/record_review.blood)
saw only the seed edit. Output stayed off. Cold reopen was at 1.

On Debian 13 x86-64 with Blood 0.0.25, build `63790566`,
`scripts/test.sh --trial gm-offscreen --case link-return` passed at
`3ac9430f`. `gm-flow25/build/evidence/native/run-CcoEjKj4` matched
1,537 inputs, six binaries and driver. Checked 50 actions and nine
images. Ten driver checks passed. See
`dec28/studio/link-route25-{walk3,check3,driver3}.log`.

In that build keyboard Open left no focused node. Reaching Back took
22 Tabs, including the empty search field. The first test had invoked
Back via an accessibility action. The keyboard run at `c16d075f` then
expected the note selection inside Search. Check the empty filter
there and the **original** selection after Back.

[Design 30](../docs/design/README.md#d30) illustrates explicit visits.
This check covers one return point. Keep scrolled text, detached
editors, native keyboard and VoiceOver open under
[J2-C.2](../docs/architecture/record-checks.md#preview-a-saved-link).

## Join with scoped export

On the same target and build, the joined `3053d791` passed
`gm-offscreen` cases `link-return` and [`maximize`](maximize25.md)
together. Checked 1,540 inputs, six binaries and driver, 168 actions
and 36 images in `gm-join25/build/evidence/native/run-trPXN95N`.
The 22 Tabs reproduced. Ten driver checks passed.

The identical tree at `7683f4f8` passed [`service`](read-cut25.md#export-one-attachment)
cases `read-cut`, `access-cut` and `access`. Checked 186 inputs, six
binaries and driver in `gm-prep25/build/evidence/native/run-erSW0lTs`.
Only two of eleven exports succeeded. One had no raw read grant.
See `dec28/studio/join-visit-export25-{check1,bound1,driver1}.log`.
Concurrent export from the window was outside this run.
