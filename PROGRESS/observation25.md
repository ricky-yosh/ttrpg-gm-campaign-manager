# Can the open GM keep working through an ordinary CLI edit?

[Progress](README.md) · [Run the trial](../tests/native/README.md#private-editing-on-linux) · [Journey](../docs/architecture/journeys.md#j2-observe-an-agent)

**Yes for the private paths below on Debian 13.** These synthetic
Blood 0.0.25 runs used offscreen Rune at 1× and real processes.
The Mac, accessibility and projector gates remain open.
Use `dev-evidence/dec28/` beside the checkout for the logs and media.

## Note beside a Map

Q03, Q16–17, Q36 and Q59. The [GM](../tests/gm/window.blood)
types in the session, observes a [CLI pin move](../tests/native/mac.blood)
at revision 2 and keeps the draft, focus and caret. No highlight replaces
the quiet cue. The note detaches, returns and saves at 3. A new release
owner reopens both edits. The GM has closed before this reopen.
This is separate from reconnecting a running window or moving the pin
during composition with an approved Live frame.

## Watermill

Q54. In the [fixture](../tests/native/mill_window.blood) the ordinary
CLI cannot move locked artwork. Reorder, Undo and Redo change the
stack and advance the moved identity’s version. Compare the full snapshot
on each step and again after release reopen. In the [readback](../tests/gm/mill.blood)
the overlap at (10,13) goes red, blue, red, blue at revisions 10–13.
The road, upper red sample and base keep their colors. The unsent note,
caret, focus and camera stay fixed. The player is off.

See `visual/sheets/mill-25a-{order,undo}.jpg` from `run-6466SABB`
and the four original PNGs in each run. The images have matching
hashes across the reruns. Keep the remaining [layer cases](../docs/architecture/map-art-checks.md)
open, including gestures, nested groups and the audience.
See [scoped grants and terrain](joined25.md#evidence-by-requirement)
for their separate process evidence.

## Stop with a pane menu open

Q26 and Q59. The later `run-3dgHvHK3` starts a blank lab session
after the pin and note saves. The [mounted test](../tests/gm/window.blood)
opens Tools, presses Stop, observes the pending stop and requires
stopped status and no route. The [receiver check](../tests/native/mac.blood)
matched an initial lease, Ready without redraw, frame-zero acknowledgement,
one content-free renewal and final blank. The receiver alone cannot
distinguish Stop from a safety stop. No published frame was involved.

## Pin edit during Pause

Q16–17, Q26 and Q36. The [mounted GM](../tests/gm/held.blood) explicitly
published A and paused. With B reviewed as Next it typed an unsent note
and followed the [CLI move](../tests/native/held_window.blood) on a third
map from revision 2 to 3. Both uploaded images retained their fixture
digests. Input, focus, draft and camera survived. Blank kept the session
and cleared both images. Only a new stage, review and Publish sent B.

A final preview read had raced the window upload. The owner refused
the out-of-range request and the session stopped. At `05cd5df6`
the [reader](../pkg/desktop/table.blood) waits for upload at the exact
length. See `studio/preview25-{red,green,wide}.log` for two failures
before the fix, then 18 focused and 66 related native passes.

In `gm-upgrade`, `run-YtkC6B16` at `62ac59ed` passed this case.
The same tree at `e9df35dc` passed all three cases in `run-gQ7uotHI`.
`studio/held25-{process5,confirm5}.log` binds 235 source hashes, the
driver, six binaries, the manifest and 287 events. Of the 21 receiver
events in this case, only A and B swapped. Pause requested no redraw.
Five renewals carried no content. Stop ended blank. The release owner
reopened only the saved pin change. This Linux dev GM and lab receiver
supply no visible Mac, projector, gesture, Resume or reconnect result.

## Stop during a dirty close

**Q16, Q26, Q59.** The [mounted GM](../tests/gm/held.blood) opens
the decision while B is live. Stop must clear the route and end blank
without dismissing the question or changing the draft. Cancel returns
to that editor. `run-9LjkG4uz` on `b1880f09` passed this extension
before the [caption correction](choices25.md#docked-close). See
`studio/close25-{mounted1,mount-check}.log` for the 72-event trace,
including 20 receiver events and two swaps.

In `gm-qual25`, `run-9WaKWPi8` on the joined `8e64151c` passed all
three cases after the caption and [short pane](choices25.md#short-split-panes)
changes. `studio/panes25-{mounted,confirm}.log` checks 236 source hashes,
six binaries, the driver, manifest and 287 events. The held case had
21 receiver events with five content-free renewals and exactly two
swaps. The release owner reopened the saved change after Stop and
Cancel. The lab session ended blank. It did not restart.

## Build and trace

- `run-6466SABB` used `2cdb8d20`, the source tree of `f6e2ea2e`.
- `run-9Qiek3Ow` used `86530b49`, the joined tree of `6266028a`.
  `studio/window25-{joined,confirm}.log` checks 233 source hashes, the
  driver, six binaries, release manifest, 210 events and four captures.
- `run-3dgHvHK3` used `3ffc5584`, the tree of `053c97d1`.
  `studio/stop25-{process1,confirm}.log` records both cases, 215 events
  and four matching captures. `studio/stop25-driver.log` passed ten
  tests and checked the Mac-only guards on Linux.
- After [tab search](choices25.md#find-an-existing-tab), `run-Jn3fkbyR`
  used `266152d5` in `gm-qual25`. `studio/tabs25-{process,confirm}.log`
  checks the two cases, 233 source files, six binaries, driver,
  manifest, 214 events and matching Watermill pixels. Stop beat
  the first renewal. There were no content packets.

The runs used `scripts/test.sh --trial gm-offscreen --dev ../gm-join25/build/dev --release ../gm-join25/build/release`
from `gm-upgrade` or `gm-qual25` as indicated with the [matched processes](joined25.md) at `26fee729`.
Find each manifest under the running workspace’s `build/evidence/native/`. The wrapper
records either the clean revision or the Git parent plus `dirty` before
commit. The source checks and equal jj trees bind these results to the
revisions above.

Next → [Paired styling](style25.md) · [Workspace choices](choices25.md) · [GM window comparisons](windows25.md)
