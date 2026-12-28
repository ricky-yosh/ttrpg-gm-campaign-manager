# What survived a lost GM subscription?

[Progress](README.md) · [Q17](../docs/architecture/matrix.md#q17) · [Q18](../docs/architecture/matrix.md#q18) · [Q36](../docs/architecture/matrix.md#q36)

**The private split stayed in place through both watch orders on Linux.**
The [mounted GM](../tests/gm/reconnect.blood) kept its unsent session,
selection, marked input, camera and exact paused A and reviewed B. While
offline it showed Reconnecting and refused both Save and Command-S. A
previous build treated data loss as lost authority. [Editor access](../pkg/client/drafts.blood)
now distinguishes the two. Lost trust still disables the editor.

## What crossed the boundary

Starting at 20, the [ordinary CLI](../tests/native/watch.blood) renamed
Oak to Willow at 21 and moved Mill from B3 through D4 to E5 at 22–23.
The link label and actual map pixels updated. Revision 24 added a location.
The driver compared all cached rows to the owner at installation and
catch-up, then reopened the saved result with the release owner. Only the
row counts remain in the trace. The digest comparison ran in memory.

| Schedule | Observed |
| --- | --- |
| Continuous | Same connection, no recovery notice |
| Before watch | 24 landed before the request. Quiet through 24. |
| After watch | Held the actual reply at 23. The pending hint led to 24 and one quiet command cue. |
| Lost final hint | Head checks on injected focus and on the real timer at 334 and 5,018 ms respectively, measured from the previous check |
| Duplicate final hint | One new cue with Follow on, none with it off. No extra head check. |

After reattach the [private Activity status](../pkg/gmactivity/view.blood)
appeared on request and dismissed once. A stale dismissal cannot cover a
newer range. The receiver stayed on A through recovery. Only fresh review
and explicit Publish after Blank put B on the receiver.

## Expired history

At cursor 21, add the two pin moves, then 999 note edits through the
persistent ordinary CLI. Forty bounded checkpoints keep the foreground
servicing the real lease. At 1,022 only 23–1,022 remain. Cursor 22 still
replays 1,000 groups. Cursor 21 requires a snapshot.

The [worker](../tests/gm/disconnect.blood) held the actual replacement
snapshot and lost its socket before installation. Generation three
installed 34 rows at 1,022 with a gap notice, 500 Activity entries
and no replay cues. Adding the location gave one fresh cue and 35 rows.
The delayed snapshot could not replace 1,023. Both heads matched the
owner. Only the two deliberate publications reached the receiver.

Run `gm-offscreen --case watch-gap`. On the host below tree `a3d3b7b6`
passed in `gm-upgrade/build/evidence/native/run-E4jnXCF8`. See
`studio/watch25-gap{1,-confirm1}.log` for 241 source hashes, the paired
binaries and driver, 2,269 events, six frames and 17 lease renewals.

## Reproduce and challenge

Debian 13 x86-64, Blood 0.0.25, [paired binaries](joined25.md), Rune
1180 × 760 at 1×. Run [gm-offscreen](../tests/native/README.md#private-editing-on-linux)
with the synthetic fixture. Tree `9bb2c139`, run `run-is3JTqnH` in
`gm-qual25/build/evidence/native/`, passed 11/11 including seven watch
cases. Under `dev-evidence/dec28/`, `studio/watch25-{joined3,confirm1}.log`
covers 241 source hashes, six binaries, driver, 1,549 events and 47 PNGs.
`visual/sheets/watch25-first-{caught,activity}.jpg` shows a clipped
second row of conflict actions with Activity open. Japanese composition
bytes survived. This host drew missing-glyph boxes.

## Combined run

Tree `98971a05` passed all 14 mounted cases on the same target, eight
watch schedules and both [Live inputs](motion25.md#held-ruler) included.
In the same paths, see `run-1RUghorU` and
`studio/holds25-{joined2,confirm2,driver}.log`. The check covered 248
source files, six binaries and driver, 4,145 events and 69 captures.
The native driver passed 10/10. Both Mac commands refused Linux.

`visual/sheets/holds25-final-{caught,activity}.jpg` shows the
[wrapped actions](../pkg/gmforms/layout.blood) after recovery. Review
confirmed the controls fit alongside Activity. More fields require
scrolling. The draft still has missing glyphs here. Compare UX-40/41
for control placement only, since the fixture uses a grid and three
private panes with the session paused.

## No-edit controls

On the same host and profiles, tree `af3bd88b` passed
`watch-idle watch-idle-loss watch-control watch-race` together. The first
pair stayed at 20 with 34 rows, once connected and once after data
reconnect. The second pair reached 24. All four matched the initial
draft, base, input, composition, selection and camera digest
(`39eaf618…`). Each held A until deliberate Blank and reviewed
publication of B. Inspect `gm-upgrade/build/evidence/native/run-WnG5j6rV`
and `studio/idle25-{paired1,confirm1}.log` for the 248 inputs, binary
identities, 595 events and [comparison procedure](../tests/native/README.md#private-editing-on-linux).

[Lost Save reply](save25.md) uses a different foreground schedule.

## Queue pressure

Run `gm-offscreen --case watch-pressure --case watch-overflow` on the
above target. At 21 the [worker](../tests/gm/pressure.blood) validates
four replies, then writes 467 requests without reading. A synthetic
32 KiB private location note makes each snapshot reply 39,508 bytes.
Both sockets delivered five complete replies before EOF. The ordinary
development owner took 105 ms to hang up. A separately built owner
took 100 ms. Only that twin [reports a refused append](../tests/gm/queue_witness.blood).
It rejected zero-based index 59 with 2,096,888 bytes queued against 2,097,154.
The index includes the unsent suffix of a partially flushed frame.

Both rejoined through the same 23 → 24 race with the same input digest
as the [controls](#no-edit-controls). The marker moved, the draft and
review survived and only A and B reached the receiver. All fixture
bodies stayed out of the counter trace.

- `431af1d6` passed 2/2 in `gm-upgrade/build/evidence/native/run-XuffE0D2`.
  See `studio/pressure25-{window4,confirm4,driver4}.log`. Checked 1,489
  source files including 929 pinned SDK files, seven binaries, driver,
  352 events and twelve GM images. Driver tests passed 10/10.
- Earlier `f98e65ac` used 6,739-byte replies. `run-nA90vmbq` lost the
  second window reply. A traced diagnostic hit `pressure.hangup`.
  Reusing the same binaries passed in `run-tkMXmDrP`. The original
  EOF cause remains uncertain. The larger record isolates byte pressure
  from the cost of rebuilding hundreds of tiny snapshots. Request count,
  queue, 750 ms poll and 1 s worker limits remain fixed.
- Repeating the revised binaries under stderr tracing passed in
  `run-GNvx3rol` (240 and 642 ms, `pressure25-{trace4,confirm-trace4}.log`).
  This is diagnostic evidence only. It supplies no normal latency budget.

## Joined pressure and reading

With [session reading](reading25.md) and [release recovery](release25.md)
joined, tree `68de9214` passed the default 20 `gm-offscreen` cases in
`gm-upgrade/build/evidence/native/run-g524GBzf`. The Git label names
the dirty first parent `f1e9e8d6`. The staged inputs match the exact
joined tree and SDK. See `studio/pressure-reading25-{joined1,confirm1}.log`
for 1,500 source hashes, seven binaries and driver, 5,118 events and 96 GM
captures. Control and witness hung up at 266 and 118 ms. Both drained
five replies. The witness again refused index 59. All twelve watch-input
digests agree, including the separate gap case. These times include concurrent work.

Deletion, epoch isolation, Mac input, VoiceOver and
physical routing still need separate [J2 evidence](../docs/architecture/journeys.md#j2-observe-an-agent).
