# How can a live session do less work?

[RPC research](rpc-codecs.md) · **Keep private gestures local.** Use JSON-RPC and one durable edit per changed gesture. [Authorized Live Play](../architecture/live-play.md) adds a separate transient path. Performance is unverified.

## Remove work before changing formats

| Situation | First design to test | Alternative and cost |
| --- | --- | --- |
| Private token drag | Preview locally. Validate one destination on release. | Streaming each sample turns pointer frequency into owner work and can expose intermediate positions to history. |
| Public movement or reveal | Validate the path against the reviewed basis. Bound the [complete frame stream](../architecture/live-delivery.md) and measure actual motion before release. | Sending only on release loses required feedback. Public image deltas would need base checks and proof of equivalent cancellation and privacy. |
| Fog commit | Batch changed cells as JSON row spans. One logical command keeps Undo atomic. | Per-cell requests multiply checks and receipts. Whole maps repeat unrelated records. A dense, fragmented stroke may justify a [packed mask](fog-payloads.md). |
| Move Mill through the CLI | Pull the committed change, repaint its old and new footprints and keep notes focused. | Replacing the workspace risks losing draft state. A revision hint alone lacks the committed coordinates. |
| Discuss a static map | Retain approved pixels with zero app redraws while unchanged. | A 60 Hz paint loop could schedule 108,000 callbacks in half an hour for one unchanged window. Measure their actual cost. |

In the [Linux size proxy](fog-payloads.md), a half-map reveal used 3,641 bytes as spans, 7,284 as a snapshot and 11,092 as a packed selection in JSON. These are private data messages. They exclude transient input, player pixels, acknowledgements and safety traffic. The spans fit the [64 KiB experiment](codec-wire.md#challenge-both-endpoints). A fragmented checkerboard exceeded it. See [beta transfer limits](../architecture/sync.md#large-replies) for current behavior. The [Mac budgets](live-map-benchmark.md#decision-rule) remain untested.

The old [token preview](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/maps.md#L67-L74) and [fog confirmation](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/native-map-display-tools-proof.md#L25-L35) support one history entry. Here release submits the edit. [Pointer Events §10](https://www.w3.org/TR/pointerevents3/#coalesced-and-predicted-events) illustrates why intermediate input can matter for drawing. [JSON-RPC §6](https://www.jsonrpc.org/specification#batch) allows concurrent batch calls, so use one typed edit.

## What should a projector recover?

Replaying a few small **published-only** patches could save bytes after a short gap. Like [incremental framebuffer updates](https://www.rfc-editor.org/rfc/rfc6143.html#section-7.5.3), it needs a known base. We would also need a separate retained stream, a valid generation, every patch in order and atomic reconstruction offscreen. Showing obsolete scenes could spoil a reveal. The private campaign journal is never a player source.

Choose the [Presenter recovery rule](../architecture/presenter.md#idle-and-reconnect). The OS may composite a retained surface without an app draw. A broken player session loses authority. Start blank and send one newly reviewed, explicitly published snapshot. This costs a full frame and GM action on re-arm, with no persistent player history.

[Apple documents invalidated regions](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/CocoaViewsGuide/Optimizing/Optimizing.html) and [on-demand drawing](https://developer.apple.com/documentation/metalkit/mtkview). Measure the native Blood UI’s behavior, including safety blanking without continuous painting.

Next → [Map contract](../architecture/map-edits.md) · [Payload evidence](fog-payloads.md) · [Mac benchmark](live-map-benchmark.md) · [Acceptance](../architecture/matrix.md#live-maps)
