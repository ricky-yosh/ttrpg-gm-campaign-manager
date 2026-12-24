# What should a live map cost on battery?

[Live map research](live-map-updates.md) · **Measurement plan only.** These [J3-M.1 trials](../architecture/map-checks.md#workload-budget) extend the [20-minute replay](session-replay.md). Report each separately. Existing [process and hidden-window checks](../../PROGRESS/README.md#find-a-run) establish no physical timing or battery result.

## Matched trials

Use the [unplugged Mac setup](session-measurement.md#hold-the-session-constant), including the 8 GB M1 Air, separately powered extended 1080p60 projector and slowest supported Mac. Pin the build, fixture, driver, output hashes, controls and measurement versions. Start each event on a fresh clone with warm image and watch. Replay identical timed inputs and controlled channel faults in one optimized lab build. Separately run [physical checks](../architecture/display.md#live-map-checks) with real GM controls and no test hooks.

| Trial | Fixed input and timing boundaries |
| --- | --- |
| Large reveal | Use the [256² fog fixture](fog-payloads.md#reproduce-the-size-comparison) on 2048² artwork. Place a public clue on the right and a private token over it. Pause on left-only A. Move a 128 × 128 brush's top-left corner from (x=128, y=0) to (128,128) in one second. Verify exactly 32,768 changes. Time sample → preview, release → receipt and committed GM pixels, Stage → ready preview and approved Resume → acknowledgement and audience pixels separately. Exclude human review. Repeat with fragmented fog as a stress case. |
| GM reconnect | With dirty notes, interrupt only GM data. Use the [two missed moves and timings](session-replay.md#replay-by-elapsed-seconds). Time watch request → current, editable view for journal and [forced resync](session-replay.md#keep-exceptional-paths-separate) separately. Require zero player deliveries. Separately drop the last hint and interrupt a multipart snapshot. |
| Player reconnect | Lose the player channel while paused, then in a separate run during delivery before acknowledgement. Time loss → detection → visible blank, confirmed Start → blank and new Publish → visible approved frame. Use the [loss protocol](../architecture/display.md#loss-and-timing). Separate cable and operator delays. Require fresh approval even after restart. |
| Idle | For 1,800 seconds hold static A, first running and separately paused with private B staged. GM window open, no animation, focus changes or input. Keep safety monitoring and [normal GM head polling](../architecture/sync.md#subscribe-without-a-gap) (~360 scheduled checks, no harness polling). After the interval, exercise private edits and safe exposure of the retained surface before the next explicit reveal. |

## Capture each trial

- Trace the [GM data worker](../../pkg/gmdata/worker.blood) waiting up to 16 ms for a hint, the [desktop loop](../../pkg/desktop/window.blood) requesting 40 ms idle waits or 4 ms during a control call, and the [player redraw guard](../../cmd/player/receiver.blood) separately. Distinguish timeout returns, real input, lease checks and head polls. A wait setting gives neither a wakeup count nor an energy measurement. Keep the player safety deadlines fixed.
- Count messages and framed bytes by direction for GM requests, receipts, hints, polls, pull parts, player frames, acknowledgements and [lease renewals](../architecture/presenter.md#independent-blanking). Keep safety work identical in every arm. Record retries, decoded cells, allocations, CPU time, transaction and flush time, journal and reversal bytes. Compare ordered revisions and expected pixels before speed.
- On a common monotonic timeline count scheduled [timers and actual CPU wakeups](https://developer.apple.com/library/archive/documentation/Performance/Conceptual/power_efficiency_guidelines_osx/Timers.html) by cause, invalidations, draws, GPU submissions and presents per window. Count GPU idle-to-active transitions only if exposed. Otherwise mark wakeups unavailable and report [GPU activity](https://developer.apple.com/documentation/xcode/monitoring-your-metal-apps-graphics-performance/) separately. Distinguish hardware refresh from application work.
- Align app timestamps to high-speed audience video. Report p50/p95/max and missing frames. Use separate low-overhead discharge runs over equal durations, repeating short scenarios on a fixed schedule. Record calibrated whole-Mac J or Wh and uncertainty only after meter qualification. Energy Impact, battery percentage and CPU/GPU activity remain proxies.

## Decision rule

Proposed screening budgets at 60 Hz are p95 ≤33 ms for local preview, 100 ms from release to applied GM pixels, 500 ms to stage, 250 ms from approval to audience pixels and 250 ms / 1 s for retained / full GM recovery. The [unchanged frame rule](../architecture/presenter.md#idle-and-reconnect) requires zero idle player frame builds, frame sends, app draws or presents even on safe exposure. Count compositor work separately. Test an explicit same-image publication outside the interval. A disclosure, failed blank, missing work, disturbed draft or partial Undo vetoes any win.

Start with JSON spans. Compare one change at a time with equal validation, persistence, delivery and paint policy. Pilot 12 matched pairs per case, alternating AB/BA. Each run has 60 events of one kind or one 30-minute idle interval. Preselect per-run p95 (57th fastest) or metered energy. Bootstrap paired differences with the [existing 95% interval and margins](session-measurement.md#decision-rule). Confirm on fresh pairs before adoption.

Rejection shows a capacity problem only. Require representative demand, safe completion and no regressions for a dense mask. Claim speed or energy gains only on equivalent successful work.

Next → [Payload comparison](fog-payloads.md) · [Acceptance matrix](../architecture/matrix.md#live-maps)
