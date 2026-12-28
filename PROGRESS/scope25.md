# Can a camera change expand a reviewed reveal?

[Progress](README.md) · [Q60](../docs/architecture/matrix.md#q60) · [J3-V.2](../docs/architecture/live-checks.md#approved-motion)

**Refitting the private map leaves the reviewed cells fixed.** An
out-of-bounds release cancels the whole stroke, even with an eligible
sample waiting to send. The GM must still see the reason after the ACK.

## Repeat the boundary case

Run [`live-reveal-edge`](../tests/native/README.md#live-trials) on the
synthetic bridge. Zoom in. Stage the limited, whole and limited views.
Check both planes and the next action's accessible name at each step.
Only the four whole central cells qualify in the limited view.
The five previously open cells are outside it and must stay opaque.

Review, Publish and refit. Press (1,1), move to (2,1) and wait for
each [receiver ACK](../tests/native/gesture_window.blood). Queue (2,2),
then release on (3,1) before sending that point. Require the cancel
fence through frame 3 and an exact return to the fully covered frame 1.
Check revision 2 throughout, no Undo entry, no receipt and exact release
reopen. Compare [Escape and lost reply](reveal25.md) independently.

## Evidence

Debian 13 x86-64, Blood 0.0.25, [matched builds](joined25.md), private
Rune 1180 × 760 at 1×. Logs in `dev-evidence/dec28/studio/reveal-edge25-*`.

- `b92acfd5` lost the reason on cancel ACK. `fe936e4b` passed 19/19
  focused tests. See `signal1` and `signal2`.
- `db4f2123` failed `window2`. The test had expected already open
  cells outside the region to stay visible. `trace2` located the
  wrong expectation. Corrected the literal planes in the test only.
- `72998f2f`, `gm-qual25/build/evidence/native/run-OL8dbiKI` passed
  3/3 including Move and Reveal Escape, 541 events and 26 GM captures.
  `window3` and `confirm3` cover 266 source inputs, matched binaries,
  player bytes, ACKs and trace. `driver3` passed 10/10 with Linux host
  guards. Mac input, VoiceOver and physical projection remain open.
