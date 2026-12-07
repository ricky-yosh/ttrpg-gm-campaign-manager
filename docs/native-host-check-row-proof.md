# Stable native GM host-check row

Keep the ordinary **Check host state** row mounted once a verified host
baseline exists, rather than mount/unmount it on every availability change.
The button still uses the exact prior `can_check_host()` admission and the
handler rechecks the same guard. It is disabled during worker activity,
dialogs, failures, reconciliation and other existing blocked circumstances.
Before initial host-baseline validation the row is absent, preserving the
previous readiness signal. Actual recovery, reconciliation and error banners
remain independent and conditional. No new host request or background
polling, changed presenter semantics, schema, map camera or workspace
transaction behavior is introduced.

## Cause and locked source evidence

Earlier exact comparison screenshots in
`/tmp/comparison-scroll-selected-corrected-final/comparison-record-positions/evidence`
showed the row visible at idle and removed while blocked. At x=0 the
workspace toolbar began at y=257, the body at y=376; during worker activity
they began at y=221 and y=340 respectively. The 36 px difference matches
the button's 24 px height plus 6 px vertical padding on each side.
The prior camera-focused attempt
`/tmp/location-atlas-camera-focused` similarly failed its strict unshifted
before/after ACK crop; translated overlap at 36 px was identical. Those
original failures are retained and are not retrospectively marked passing.

Exact default-feature locked native SHA-256:
`bdb50de13ca73dd8f1acdb039ff040f2b96e424b046e37532b07bcf1e1e45399`.
Stable v27 CLI host SHA-256:
`cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
Independent source review approved. The new unit checks unverified startup,
accepted baseline idle, busy, failed/recovery and exact readmission;
unavailable handler calls return before host access. Native default/all
features each 411 passed, one existing opt-in test ignored; that explicit
owned-host image-job test passed separately against the stable CLI.
Both native strict all-target Clippy, native fmt and locked build passed.
Root compact fmt, strict all-target Clippy and all-feature workspace tests
(299 including 64 real CLI journeys) passed.

## Exact synthetic X11 position evidence

The final clean comparison proof
`/tmp/stable-host-row-comparison-clean` passed all original assertions plus
the new actual availability/geometry checks. Its real CLI proxy held the
first position ACK until explicit release after a second real wheel
gesture, bounded by 15 seconds. Before, during and after that hold, the
native AT-SPI button rect was (6,163,128,24) and the three pane-tab y
coordinates were 390, 1028, 1028. In all screenshots the toolbar/body
start remained exactly 257/376. The button was disabled during the held
receipt and re-enabled after verified worker quiescence; no additional
state.subscribe occurred. The focused NPC private draft retained focus and
accepted continued typing. Both long comparison positions changed exactly
to y=240 and y=480, with original respective x=17 and x=23, while the
short clamped record kept x=31/y=10000 across no-op scrolling and remount.
All original comparison crops matched exactly across role, mode, named
layout save and fresh reopen; held player was unchanged (PNG SHA
`b5120dadb6ee1c87912869155ba14d30a15228762d20a29c14ffabfa98994dbf`),
whole campaign unchanged, fresh CLI exact positions and stopped/null Live.
The 87 paired successful requests include exactly seven typed workspace
actions (four focus, two position, one save-layout).
Measurements SHA-256
`61cc9c57e731ca971ba284903efa277124f4adfef30aa9855e1c234571f78675`.

Screenshots (fresh synthetic campaign only):
- [Before delayed position](../apps/campaign-native/evidence/host-check-position-before.png)
- [Disabled row during delayed position](../apps/campaign-native/evidence/host-check-position-held.png)
- [Restored row after exact position receipts](../apps/campaign-native/evidence/host-check-position-restored.png)

## Exact elapsed-only heartbeat and host recovery evidence

In the clean command-palette proof
`/tmp/stable-host-row-palette-clean`, the actual held heartbeat under the
synthetic proxy maintained button bounds (6,163,128,24), shell-mode
control y=199 and workspace-reopen control y=267; all three screenshots
also show toolbar/body starts y=257/376. The button was disabled while
the receipt was withheld and readmitted following the receipt; the
state.subscribe count remained exactly two. The original exclusive
Search focus was preserved across the hold and release, and local palette
text entry remained available without premature query/write authority.
The full original palette/layout regression also passed (82 paired successful
requests, exactly 13 workspace actions, 17 exclusive-focus observations),
including held privacy and independent exact layout readback. The held
player before/after PNG SHA was
`0ed5a045be223ed8466ab28e2503a77069ee8119c63bfc167eead665e54c0de7`.

- [Idle heartbeat geometry](../apps/campaign-native/evidence/host-check-heartbeat-before.png)
- [Held heartbeat disabled row](../apps/campaign-native/evidence/host-check-heartbeat-held.png)
- [Restored heartbeat geometry](../apps/campaign-native/evidence/host-check-heartbeat-restored.png)

The unchanged native real-time Rune host-restart verifier passed
`/tmp/stable-host-row-restart-mesa` with the environment's explicitly
selected existing Mesa lavapipe driver. It exercised exact retained
unsubmitted draft, owned-host failure and explicit restart,
cursor-gap/read-only refresh and saved package verification. A first
attempt without a Vulkan driver could not create the renderer and did
not execute the scenario. This is native replay, distinct from the
physical X11 proofs above.

## Exact GM canvas continuity regression

The final direct clean camera verifier
`/tmp/stable-host-row-camera-clean` passed all original assertions.
Only harness coordinates were updated for the actual current 1500 × 1260
GM window: crop (282,695,1480,965), center (881,830), and current Play.
The Live Stop button's unique text was measured from the actual rendered
current shell before its timed hold using OCR (point 1440,212); this avoids
using the historical stopped-shell position for a Live control. The real
pointer wheel and middle-pan behavior and the original strict comparison,
rejection, queue ordering and independent public/private state assertions
were unchanged. The before/after old ACK crops were byte-identical (PNG
SHA `096196926e88a2d9046107312278c591e810266a1ac509d6625e142fd918dac7`).
The unchanged validation rejection restored the last accepted view;
the later real Stop closed the player in 260 ms, 3885 ms before the held
camera ACK. Exactly the newest pending camera checkpoint was sent only
after the authoritative Stop; independent fresh CLI state matched and
the stopped Live endpoint returned null.

- [During real active pan before ACK](../apps/campaign-native/evidence/host-check-camera-before-ack.png)
- [Same real active pan after ACK](../apps/campaign-native/evidence/host-check-camera-after-ack.png)
- [Current Live shell geometry](../apps/campaign-native/evidence/host-check-camera-live.png)
- [Local player closed before held camera ACK](../apps/campaign-native/evidence/host-check-camera-stop.png)

## Reproduce

Using explicit compatible stable native/CLI paths and isolated X11
dependencies (system Python with Gio/GLib/Pillow, Xvfb, xdotool, xfwm4,
ImageMagick; the camera verifier additionally uses Tesseract for a
single actual Live Stop label position):

```sh
export CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native
export CAMPAIGN_HOST=/absolute/path/to/campaign
/usr/bin/python3 apps/campaign-native/scripts/verify-comparison-record-positions-x11.py /tmp/new-position-proof
/usr/bin/python3 apps/campaign-native/scripts/verify-command-palette-x11.py /tmp/new-heartbeat-proof
/usr/bin/python3 apps/campaign-native/scripts/verify-camera-coalescing-x11.py /tmp/new-camera-proof
```

Prior instrumentation attempts are not counted as full passes: one launch
omitted the private Xvfb path, one immediate position AX sample raced the
redraw, a fixed four-second added instrumentation interval exhausted the
old hold, one baseline enabled assertion raced another heartbeat, and an
extra physical click on the disabled button during palette focus tests
cleared Rune focus (it sent no host request). The final deterministic
proof waits for exact admission and holds the first position response
until the second real gesture (15 s bounded); there is no physical click
inserted into the pre-existing exclusive-focus tests. One camera run
passed strict pan continuity and rejection but misclicked the subsequent
Live Stop due to historical coordinates. The final clean camera proof
measured the exact actual Live Stop before the hold and passed unchanged
semantic assertions. Original evidence and failure traces were preserved.

This is a narrow removal of a busy-only 36 px reflow, not a guarantee of
identical geometry across genuine modal/confirmation/recovery panels or
all window widths/font scaling/status strings. No release optimization,
physical displays, other operating systems or other shell redesign claims.
