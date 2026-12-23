# What would count as a win on an older Mac?

[Codec research](rpc-codecs.md) · **Test plan, unverified.** Measure useful work and whole-machine energy on battery. Linux can qualify the service after [B and T](../architecture/gates.md). It cannot establish Mac responsiveness or power.

## Hold the session constant

Start with an [8 GB M1 MacBook Air](https://support.apple.com/en-us/111883) as a trial baseline. Repeat on the slowest supported Mac if different. Pin macOS, battery health, starting charge (70 ± 2%), thermal state, ambient temperature, power mode, sleep policy, brightness, display scale, adapter and extended 1080p60 projector. Power the projector separately. Verify discharge, no dock charging, fixed background load and no mirroring.

Archive the [replay](session-replay.md), fixture and binary hashes, driver, Blood compiler, flags, codecs, bsqlite and storage adapter revisions, native Blood UI package and host revisions, OS and instrument versions. Vary only the [profile](codec-wire.md) in one optimized lab build. Match auth, validation, commands, chunk boundaries, queue limits, durable flushes, journal accounting, event delivery, polling, invalidations and redraw policy. Disable compression. Treat 60 moves as a repeatable stress case. Check actual play cadence in a separate synthetic session before generalizing.

## Run separate passes

| Pass | Record per phase, direction and message class |
| --- | --- |
| Service | Count frames and socket bytes including headers, hello, replies, hints, checks, chunks and retries. Split out CLI stdout. Replay one frozen typed corpus in Blood with identical buffer reuse, 10 warm passes then 100 measured passes. Verify values. Report encode and decode separately in thread CPU µs/op including copies, allocations/op, allocated bytes and peak buffers. |
| Responsiveness | On one monotonic timeline mark actual input, CLI launch, send, validation, transaction, flush, reply, hint, pull, cache apply and first **presented** cue. Report launch → cue, commit → cue and key → text p50/p95/max, reconnect → usable editor and Resume → visible B. Split out offline and lost-hint trials. Align with external video. Retain timing error, missed cues and dropped frames. |
| Attribution | Use [intervals](https://developer.apple.com/documentation/os/ossignposter), CPU samples and [Allocations](https://developer.apple.com/videos/play/wwdc2024/10173/) outside energy runs. Split owner, CLI, GM and player CPU from wall waits. Per idle minute record scheduled polls, actual wakeups by cause, database reads/writes, invalidations, app draws and presents per window, and GPU busy time. Count display refresh separately. |
| Energy | Repeat without debugger or heavy tracing. With calibrated, synchronized lab instrumentation rated for the Mac, [integrate over time](https://docs.joulescope.com/en/products/js220/guide/theory.html) by summing measured voltage × discharge current × sample interval at the battery output over 0–1200 s. Include Mac and bus-powered loads. Report joules, Wh (J / 3,600), sample rate, calibration, gaps and uncertainty. |

**Energy gate, blocked.** Section 7.4 of the JS220 guide supplies the math only. No safe measurement point on this sealed Mac has been qualified. Require a lab to document the model-specific connection, instrument, rating, calibration and effect on discharge before selecting this endpoint. Otherwise leave energy unverified. Report telemetry estimates separately. Charge percentage, [Energy Impact](https://support.apple.com/guide/activity-monitor/view-energy-consumption-actmntr43697/mac), chip power estimates, CPU and wakeups are proxies. Never extrapolate play hours.

Compare F–J for framing, C–F for encoding and S–F for selective work. Report codec CPU as a share of app CPU per phase. Compare time saved on the critical path with launch, poll, database, flush and painting time without summing overlapping waits. In diagnostic replays alone omit idle checks, replay commits without disk or skip redundant paint, one change per run. These altered workloads help locate cost but cannot qualify a win.

## Decision rule

Freeze one primary endpoint, comparison and margins first. Pilot 12 matched blocks per decision pass (48 runs, 16 timed hours). Each block runs every profile once. Use orders 1–4 = `JFSC`, `FCJS`, `CSFJ`, `SJCF` in sequence 1324 / 4213 / 2341 (seed 17). Recharge, cool and restore each run.

Keep all failures. Unequal work, lost cues, safety or compatibility failures disqualify a candidate. Replace an entire block only for documented external disruption or instrument failure. Require 12 complete blocks. For each run use the 57th fastest of 60 live cues for p95. Bootstrap mean paired latency differences and percentage energy changes across blocks (10,000 resamples, seed 17, 95% percentile intervals). Confirm on fresh blocks.

Proposed margins require the interval plus measurement error to support at least one frame (16.7 ms) less p95 launch-to-cue latency or 5% less session energy versus J, whichever was preselected. For S, test the same frame margin on mean resync time in the separate snapshot trial and establish how often that recovery happens in play. Rule out harm above one frame on any interactive path or 2% on energy. Check against F. Inconclusive results leave J in place.

Next → [Recommendation](rpc-codecs.md#what-would-change-the-recommendation) · [Real display checks](../architecture/display.md)
