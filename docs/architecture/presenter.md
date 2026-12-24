# What may reach the projector?

[Architecture](README.md) · **The GM alone publishes.** The [Blood player](../../cmd/player/main.blood) receives flattened frames matching the reviewed preview. It runs in a separate process with no database access, campaign feed or GM window capture. Check the [headless results](../../PROGRESS/log.md#beta-integration) separately from [physical display QA](display.md).

## Private construction

The owner builds **Next** from explicitly chosen public fields and bounded media. Resolve links individually. Omit unknown fields, private names, notes, paths, identifiers, hidden tokens, pins and overlays. Rasterize with opaque fog and remove underlying pixels and metadata before encoding. Deny unsafe or missing inputs. Never send original images, hidden layers, control labels, developer errors or staged payloads. A generic blank is the only fallback. Require GM visual review because a public image or caption can itself disclose a secret.

The [prior Presenter](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/player-presentation.md) described automatic refresh of displayed public fields. Here even those edits require fresh approval. Filtering a shared GM tree at render time would give the player surface private data and let bindings mutate held content.

## Editable maps

**Accepted layers and terrain.** [GM visibility and locks](map-layers.md#keep-player-output-separate)
never authorize output. Construct from the explicitly chosen eligible
placements and [painted leaves](terrain.md#player-boundary) alone, in their
relative order. Keep uncovered ground opaque unless independently cleared.
Apply opaque fog. Require fresh review on any captured row change, even a
lock toggle or an Undo to identical pixels. Changes to unconsulted private
inputs leave approval intact. Compare [paired public frames](map-art-checks.md#player-pixels).

**Proposed construction.** Build player artwork and every player-facing preview from permitted inputs **before** fitting curbs, placing details, clipping, casting shadows or choosing bounds. A hidden route must not change the public layout, spacing, random choices, crop or metadata. Never flatten the GM composite and then hide its markers. Keep [private authoring previews](map-apply.md), overlays and asset searches out of Next.

If a private cellar caused a missing bush or lowered curb, use an independently authored public frontage or refit from public inputs alone. Keep newly uncovered ground opaque until explicitly included. A scan can contain printed secrets. Refuse unsafe candidates and offer a clean tracing. Only the GM can deliberately include a clue and review its exact pixels.

Track the public parts, joins, media, coverage and collection versions used by Next. Recheck them on promotion. Apply, Undo or Redo can stale the review but never refresh Live. Compare [two maps differing only in a hidden route](map-authoring-checks.md#player-artwork) before claiming safety.

## Serialized transitions

| GM action | Owner and output |
| --- | --- |
| Start | Confirm a distinct extended display. Arm a fresh generation blank. Only Publish can show its first frame. |
| Stage | Freeze bytes, digest and dependency versions in private Next. Staging alone grants no approval. Bind the GM’s review to this instance. Replacement invalidates prior approval even when pixels match. |
| Publish while running | Require the [GM channel](owner.md#lifetime-and-authority), current generation, current approval, matching preview digest and still-eligible dependencies. Promote exactly that candidate to Live and clear Next. |
| Pause | Require an acknowledged Live in this generation and latch its exact pixels. Repeated Pause is idempotent. No running Publish while paused. |
| Edit, navigate, undo, follow or stage while paused | Hold Live including viewport, overlays and puzzle pixels. Changed dependencies invalidate Next until rebuilt and reviewed. |
| Resume | Reject Resume while running. Require the same checks as Publish plus paused state. Atomically promote the reviewed Next and leave Pause. Rejection before promotion holds Pause. Uncertain delivery after promotion forces a safety stop. |
| Continue current | Only the GM on the trusted channel can confirm the exact paused Live by generation and digest. Discard Next and return to running with the same pixels and zero deliveries. |
| Stop, lost control, unsafe display change or restart | Blank, revoke generation and require a fresh Start. Discard transient frames. Safety stop supersedes Pause. |

Capture only the versions consulted to build Next, including referenced records, visibility rules, collection membership, map transforms, mask and media digests. A change to any captured record, even a private field on it, marks Next stale. Keep the stale preview private until replaced or discarded. An unrelated session edit leaves approval valid. Never compare the global head alone.

Eligibility check, promotion and enqueue of the immutable frame are one owner queue operation. A dependency edit ordered first blocks promotion. One ordered later cannot alter Live, even before acknowledgement. Block voluntary transitions pending delivery. A safety stop always preempts the wait. Give each delivery a generation and increasing frame number. Reject stale deliveries. Swap only a complete decoded frame, acknowledge its digest and show pending until confirmed. On incomplete decode, ambiguous delivery or acknowledgement timeout, stop output and require re-arming. Control acknowledgements carry no campaign authority.

Unlike a saved show checkpoint, volatile Live and Next cost restaging after restart but avoid accidental relaunch. Campaign saves persist source material. The OS can mirror a GM desktop outside app control. Require extended mode and physical preflight before connecting an audience.

## Independent blanking

**Beta mechanism, physical qualification open.** Keep the retained surface in a [separate read-only Blood UI process](../../cmd/player/main.blood) with a dedicated channel for frames, acknowledgements and safety signals only. The owner controls publication. On loss, the receiver must clear its surface without waiting for another owner message. An in-process window costs less coordination but cannot independently handle owner exit. Only the two endpoints may hold the channel. A stray inherited handle could mask loss.

Watch for [channel closure](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/kqueue.2.html) and [display reconfiguration](https://developer.apple.com/documentation/coregraphics/cgdisplayreconfigurationcallback). On loss or routing uncertainty, revoke the generation locally, discard buffered work and blank before accepting more pixels. Close the channel so the owner also stops. On control loss the owner closes the player channel immediately, even during delivery. A pending delivery has a bounded acknowledgement deadline.

An open channel can outlive a responsive owner. The [receiver](../../pkg/presenter/receiver.blood) uses a short, renewable display lease even during Pause. The [timing values](display.md#loss-and-timing) remain trials. While armed, the responsive GM window periodically confirms control to the owner with a short expiry. The owner sends the receiver only the generation and a bounded absolute deadline on a shared monotonic clock, never later than that GM expiry. If confirmation lapses, revoke control. Use a fixed cadence independent of edits. The receiver arms its own expiry timer and checks expiry before each swap or renewal. Expiry blanks and revokes locally. No delayed signal may revive an expired generation.

A **delivery** is a player frame. Safety signals carry no campaign content, grant no approval and cause no redraw. Count their bytes and [wakeups](https://developer.apple.com/library/archive/documentation/Performance/Conceptual/power_efficiency_guidelines_osx/Timers.html) separately. Qualify [blanking and timing](display.md#loss-and-timing) with real hardware. The app cannot control a frozen OS or a projector retaining its last input.

## Idle and reconnect

Retain the approved surface while the generation and route are safe. Idle, private edits and staging cause no player polling, Live rebuild or player delivery. Stage builds only private Next. [GM head checks](sync.md#subscribe-without-a-gap) are independent. Unchanged player pixels require zero app redraws or presents. Count OS compositing on exposure separately. Keep safety monitoring active. If integrity is lost, blank.

A new Publish or Resume with identical pixels still requires approval, delivery and acknowledgement. Reuse the retained surface without drawing only within the same valid generation. Never reconstruct Live from the current map or Next.

| Event | Only safe outcome |
| --- | --- |
| GM data subscription reconnects, control and player channels intact | [Catch up privately](sync.md#subscribe-without-a-gap). Keep Live unchanged. A committed dependency change still invalidates Next. |
| Player or trusted control channel lost, ambiguous acknowledgement, lost frame integrity, unsafe routing or restart | Blank and revoke even during Pause or pending delivery. Drop Live, Next and approvals. Reject old controls, frames and acknowledgements. Transport recovery alone leaves the player blank. |
| GM re-arms on a confirmed route | Require a [fresh trusted attach](owner.md#lifetime-and-authority) if control was lost. Fresh Start blank. For the first frame stage, review and explicitly Publish one complete player-safe snapshot. No missed-scene replay or automatic restore. Normal Pause and Resume rules then apply. |

Next → [Reveal checks](journeys.md#j3-reveal-a-clue) · [Reconnect alternatives](../research/live-map-updates.md#what-should-a-projector-recover) · [Puzzles](puzzles.md) · [Privacy pilot](presenter-checks.md) · [Mac display](display.md)
