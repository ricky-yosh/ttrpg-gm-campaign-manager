# Should Campaign GM change its local RPC encoding?

[Architecture](../architecture/README.md) · **[JSON-RPC](../architecture/rpc.md#wire-contract) is the accepted default.** Binary profiles remain experiments. On an older Mac running on battery, measure how promptly the GM can type and see edits while projecting a static map. Try binary for one demonstrated bottleneck before taking on a second protocol across the app.

| Option | What the GM might gain | Cost to justify |
| --- | --- | --- |
| **J** · Compact UTF-8 JSON-RPC, one LF per frame | One inspectable format from the CLI to the owner and GM client. | Text escaping, repeated names and parsing can cost time on large pulls. |
| **S** · Selective binary | Target one expensive response, such as snapshot parts on a full reconnect. Ordinary commands stay JSON. | Two readers and a framing change. A normal journal catch-up may use zero binary frames. |
| **C** · Versioned internal CBOR | Smaller envelopes could help across many calls. | Every private data client needs negotiation, bounded decoding, compatibility tests and inspection tools. Text keys still repeat. |

## What evidence do we have?

In the [Linux size probe](codec-bytes.md), C saved 50 of 179 bytes on an illustrative pin move and 120 of 424 bytes on a two-move journal reply. S added four bytes to that reply. Both saved only 0.30% on the 103-part note-heavy snapshot. None of this measures CPU or battery use.

In [Lenders et al., §III.C and Fig. 6](https://arxiv.org/pdf/2512.12067v3#page=6), Python CBOR had lower mean encode time and higher mean decode time than JSON on GitHub data, with wide dispersion. That experiment used a Cortex-A53 and different libraries.

Ten quiet minutes allow about 120 scheduled [head checks](../architecture/sync.md#subscribe-without-a-gap). A hypothetical continuous 60 Hz loop schedules 36,000 frames per window. Counts alone cannot rank their cost. [Apple documents timer wakeups](https://developer.apple.com/library/archive/documentation/Performance/Conceptual/power_efficiency_guidelines_osx/Timers.html) and [invalidation-driven drawing](https://developer.apple.com/documentation/metalkit/mtkview). Measure the native Blood GUI, including when the projected pixels never change.

**Historical baseline.** The inspected [Blood source tree](https://github.com/anomalyco/blood/tree/5a34411bb54248d821159028fedd37de91f726ec) predates the [pinned toolchain](../architecture/gates.md). That Linux study had no qualified Blood codec pair or Mac display setup. It established no app timing, privacy, energy or battery-life result.

## What would change the recommendation?

Profile J first. If encoding, decoding or copying is material, run the [same projected session](session-replay.md) through the [wire trials](codec-wire.md). Keep J if storage, polling, framing or drawing explains the difference. Prefer S if one common path accounts for a material win. Consider C only for repeatable gains across ordinary paths beyond S. Require the [Mac decision checks](session-measurement.md#decision-rule) and veto any safety or compatibility regression. Byte savings alone never qualify.

Next → [Live map workloads](live-map-updates.md) · [Size calculation](codec-bytes.md) · [Compatibility tests](codec-wire.md) · [Mac measurements](session-measurement.md)
