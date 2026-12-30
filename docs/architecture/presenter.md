# What may reach the projector?

[Architecture](README.md) · **The GM alone publishes.** Only the [player process](../../cmd/player/main.blood) owns the native fullscreen audience surface. It receives flattened approved results, with no database, campaign feed or GM window capture. See the [earlier still-only audit](../audit/presentation.md), [Live Play target](live-play.md) and [physical limits](display.md).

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

**Accepted target.** One owner orders commands and output. Bind every control to the [current GM](owner.md#lifetime-and-authority), campaign, owner lifetime, session and route. Start off with no audience session or inherited approvals. Allocate a fresh generation on Start. The UI distinguishes off, starting, blank, pending, running and paused. Never label a sent image confirmed. A private on-demand preview may open while off. It has no approval or delivery effect.

| Action | Required outcome |
| --- | --- |
| Start or re-arm | From off only, confirm [separate routes and black readiness](audience-route.md). Remain armed blank. Reject duplicate Start. Failure returns to off with no authority. |
| Stage and review | From armed blank, settled running or paused freeze private Next, dependencies, revision and digest. Show exact pixels and any [interaction scope](live-play.md#approve-a-bounded-scene). Require a separate GM decision bound to this candidate. Restaging replaces approval even if bytes match. Do not silently replace a pending decision. |
| Publish | From confirmed blank or settled running only, with no active gesture. Require this generation, matching stage, digest, live authority and eligible versions. Promote exactly the reviewed Next and clear it. Replace any earlier gesture scope. |
| Live | Show the confirmed result. Only [authorized gestures](live-play.md) on that basis may change pixels between deliberate publications. GM navigation and ordinary writes cannot mirror changes. |
| Pause | Hold the **last published frame**. Fence the gesture and pending swaps at the receiver. Confirm the held identity and digest. Repeat idempotently. Private edits, Undo and staging preserve the hold. No running Publish. |
| Resume | Only while paused. Use the same eligibility and approval checks as Publish. Promote the exact Next and leave Pause in one decision. A refused promotion preserves the hold. No queued gesture replay. |
| Continue current | Only from a settled, still-safe paused frame. Require GM confirmation of that generation, frame and digest. Discard Next and return to running with zero delivery. No new gesture authority. Never continue an unresolved hold or a blank surface. |
| Blank | Hide immediately and keep the trusted session open. Fence all pending output, end Pause and revoke gestures. After confirmed black stay armed in the same generation. No Pause, Resume, Continue or automatic return. |
| Stop | End the session, hide output, revoke the generation and discard frames, gesture grants, approvals, Next and portrait return. Start again from blank. Safety loss always takes priority. |

**Pause during motion.** The receiver retains the latest complete publication it applied (Publish, Resume or the settled result of an authorized Live release). A sample, a measurement, a save receipt or an unswapped image cannot replace it. On Pause remove any transient overlay or pose and hold those exact retained pixels. Resolve [which swap won](live-delivery.md#saved-and-visible-are-different-outcomes) before reporting success. If Pause fences the first swap, discard that pending grant and stay armed blank. If the held result differs from an interrupted commit, require reviewed Resume, Blank or Stop.

**After Blank.** Discard Live, Next, approvals, queued samples and portrait return, including during pending delivery. Reject [UX-51’s Show last](../design/ux-live.md#ux51). After black acknowledgement require fresh Stage, exact review and explicit Publish, even for identical pixels. No new Start is needed. [Fence old controls](rpc.md#trusted-gm-calls) so a delayed Blank cannot erase a new Next or publication. A missing or uncertain black acknowledgement is a safety stop.

Capture consulted versions including links, policy, visibility, membership, transforms, mask and media. A change to a captured row, even a private field, stales Next. An unrelated note does not. Keep stale previews private only while read rights remain. Reject stale approval even after Undo to identical bytes. Never use global head alone.

**Delivery.** Check eligibility, promote and enqueue a complete immutable candidate as one ordered operation. A dependent edit ordered first blocks promotion. One ordered later cannot replace the promoted bytes. Block competing publications while pending. Pause, Blank, Stop and safety events fence queued work before claiming success. If a hold cannot establish the last safe publication, stop safely. Require increasing frame numbers, complete decode, matching generation and digest acknowledgement. Reject late signals. Require an explicit fence result for a superseded delivery. An ambiguous swap or timeout revokes the generation. [Transient ordering](live-delivery.md) has separate checks.

## Independent blanking

**Beta mechanism, physical qualification open.** Keep the retained surface in a [separate read-only Blood UI process](../../cmd/player/main.blood) with a dedicated channel for frames, acknowledgements and safety signals only. The owner controls publication. On loss, the receiver must clear its surface without waiting for another owner message. An in-process window costs less coordination but cannot independently handle owner exit. Only the two endpoints may hold the channel. A stray inherited handle could mask loss.

Watch for [channel closure](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/kqueue.2.html) and [display reconfiguration](https://developer.apple.com/documentation/coregraphics/cgdisplayreconfigurationcallback). On loss or routing uncertainty, revoke the generation locally, discard buffered work and blank before accepting more pixels. Close the channel so the owner also stops. On control loss the owner closes the player channel immediately, even during delivery. A pending delivery has a bounded acknowledgement deadline.

An open channel can outlive a responsive owner. The [receiver](../../pkg/presenter/receiver.blood) uses a short, renewable display lease even during Pause. The [timing values](display.md#loss-and-timing) remain trials. While armed, the responsive GM window periodically confirms control to the owner with a short expiry. The owner sends the receiver only the generation and a bounded absolute deadline on a shared monotonic clock, never later than that GM expiry. If confirmation lapses, revoke control. Use a fixed cadence independent of edits. The receiver arms its own expiry timer and checks expiry before each swap or renewal. Expiry blanks and revokes locally. No delayed signal may revive an expired generation.

A **delivery** is a player image, including a transient result. Heartbeats carry no campaign content, grant no approval and cause no redraw. A blank or hold is a separately observed control effect. Count their bytes and [wakeups](https://developer.apple.com/library/archive/documentation/Performance/Conceptual/power_efficiency_guidelines_osx/Timers.html) separately. Qualify [blanking and timing](display.md#loss-and-timing) with real hardware. The app cannot control a frozen OS or a projector retaining its last input.

## Idle and reconnect

Retain settled or paused output while the generation, authority and route are safe. With no active gesture, idle, private edits and staging cause no player polling, Live rebuild or player delivery. Stage builds only private Next. [GM head checks](sync.md#subscribe-without-a-gap) are independent. Unchanged player pixels require zero app redraws or presents. Count OS compositing on exposure separately. Keep safety monitoring active. If integrity is lost, blank.

A new Publish or Resume with identical pixels still requires approval, delivery and acknowledgement. Reuse the retained surface without drawing only within the same valid generation. Never reconstruct Live from the current map or Next.

| Event | Only safe outcome |
| --- | --- |
| GM data subscription reconnects, control and player channels intact | [Catch up privately](sync.md#subscribe-without-a-gap). Keep a settled Live or safe paused frame unchanged. Suspend public input. Cancel an in-progress gesture to its safe start if running, preserve a paused latch, or blank on ambiguity. Reconnect grants no new authority. Invalidate Next on any captured dependency change. |
| Player or trusted control channel lost, ambiguous acknowledgement, lost frame integrity, lost display rights, unsafe routing or restart | Blank and revoke even during Pause or pending delivery. Drop Live, Next, portrait return, approvals, queued samples and gesture authority. Reject old controls, frames and acknowledgements. Transport recovery alone leaves the player blank. |
| GM re-arms on a confirmed route | Require a [fresh trusted attach](owner.md#lifetime-and-authority) if control was lost. Fresh Start blank. For the first frame stage, review and explicitly Publish one complete player-safe snapshot. No missed-scene replay or automatic restore. Normal Pause and Resume rules then apply. |

Next → [Reveal checks](journeys.md#j3-reveal-a-clue) · [Reconnect alternatives](../research/live-map-updates.md#what-should-a-projector-recover) · [Puzzles](puzzles.md) · [Privacy pilot](presenter-checks.md) · [Mac display](display.md)
