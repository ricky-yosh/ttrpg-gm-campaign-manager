# Can a lost Live reply restore the player?

[Progress](README.md) · [Q60](../docs/architecture/matrix.md#q60) · [J3-V.1](../docs/architecture/live-checks.md#approved-motion)

**A new GM recovered the edit and kept the player blank.** This result
covers a committed Move and a lost control reply on Linux. Repeat with
[Reveal](reveal25.md) for the fog receipt. The
[receipt](../pkg/gmdata/release.blood) reports a private saved revision.
Only a fresh authorized session and explicit publication can show content
after control loss.

## Recovery contract

Reserve a [private marker](../pkg/desktop/release_store.blood) before
sending a terminal release. It contains a key and scope bound to this
package, campaign, epoch, OS account and installation. It carries no
gesture, image, grant or review. Block new gestures if it cannot be
reserved or a previous result remains unresolved.

A missing receipt can race a commit. [Wait](../pkg/desktop/release_session.blood)
for the correlated answer or a fresh trusted GM with a completed watch.
A data reconnect alone cannot clear an outstanding release. Read back
the key and catch up before clearing the matching marker. Never resubmit
the gesture. A queued Stop does not grant permission to settle the
display from a late answer.

## Witness

Use [gm-offscreen](../tests/native/README.md#live-trials) with
`--case live-move --case live-escape --case live-lost` on Debian 13
x86-64, Blood 0.0.25 and the [paired builds](joined25.md). Each
disposable 4 × 4 bridge starts at revision 2.

- Duplicate Up. Require one guarded move, revision 3, one Undo unit and
  frame 4. Compare the exact UTF-8 GM status. The earlier instruction
  incorrectly persisted after release.
- Escape. Require cancellation, the original pixels and no receipt.
- [Withhold the reply](../tests/gm/gesture_restart.blood) after a second
  hold. Observe the commit and ACK, then lose control. Check the shield
  and marker. A fresh [GM and owner](../tests/native/gesture_window.blood)
  read the same receipt. The cold observer gets only blank. Reopen again
  with the release owner and compare durable rows, Activity and empty stacks.

Tree `a5655238` passed 3/3 in `gm-qual25/build/evidence/native/run-hVBZsJ95`.
Under `dev-evidence/dec28`, see `studio/release25-{lost3,confirm3,driver3}.log`
for 256 source hashes, six binaries and driver, 522 events, 23 GM captures
and 10 driver tests. `visual/sheets/release25-status.jpg` compares
`ff5ec763` with the corrected private status. The earlier verifier in
`studio/release25-confirm2.log` expected a different case order.
The rerun checks the exact selected order.

## Save during a Live check

Tree `853c97f3` passed the 18 mounted cases together (`run-03kqZmW3`,
4,763 events, 84 captures). Review found an uncovered interaction.
[Ordinary Save](save25.md) could replace the unresolved release warning.
A mounted regression first saw an empty status during submission.

The [private status](../pkg/desktop/view.blood) now derives progress from
the session. Dismiss can clear a notification but cannot clear a pending
check or an instruction to reopen. A separate failure takes priority.
The [two-host regression](../pkg/desktop/save_feedback_tests.blood)
checks the warning, drafts, protected view and unchanged paused frame.

On the same target, `fc79b3fc` passed 39 focused checks and all four
`watch-save live-move live-escape live-lost` cases in `run-DgfjiNnC`
under `gm-qual25/build/evidence/native/`. The [paired profiles](joined25.md)
were unchanged. Compare `visual/release-status-red25.log` with
`studio/release-status25-focused2.log` and
`studio/receipt25-{joined1,confirm1,status2,confirm2}.log`.
The rerun bound 259 source files, 665 events and 26 captures.
The overlapping Save and release used mounted Rune tests. The process
cases exercised each operation independently.

Keep [held motion](motion25.md), lost-before-submit, duplicate protocol
release, delayed settlement, fog, [physical routing](../docs/architecture/display.md)
and VoiceOver as separate observations.
