# What requires a real Mac and projector?

[Architecture](README.md) · **Gate D is reserved for manual Mac and projector QA.** The [routing guard](../../pkg/routing/routing.blood) and the [player window](../../cmd/player/main.blood) are implemented. Headless checks cannot establish physical window routing, screen transitions or audience pixels.

Use a disposable campaign and an observer at a physical projector. Record Mac model, OS, build, display topology, resolution, scale and observer notes with synchronized video of the audience output, GM controls and approved preview.

## Physical checks

Use real GM controls and a distribution build for audience observations. Pair each check needing internal evidence with the same actions and fixture in an instrumented lab build. In the lab capture deliveries, Next, approvals and timing with the [ordered sink](presenter-checks.md#test-channels) or instrumented receiver. Record each run against its own build hash. Lab observations apply only to that build. The distribution run must pass independently. Keep test hooks out of [distribution](debug.md#one-named-fault) and raw captures out of [diagnostics](diagnostics.md). A missing observation stays unverified.

- **J3-D.1** Start disconnected, then try mirroring. Require the app to refuse presentation. Establish extended mode with a neutral desktop and no notifications. Confirm the selected display is blank before introducing synthetic private content.
- **J3-D.2** Repeat the visible transitions of [J3](journeys.md#j3-reveal-a-clue) with a private sentinel, fog marker and public clue. Inspect Pause, focus changes, GM typing, map movement and approved Resume. While paused, make separate CLI and Blood GUI edits. Verify unrelated edits preserve the reviewed clue and dependent edits require fresh review before Resume. Compare the physical reveal with the approved preview. Check the corresponding delivery in the paired run. While paused, try the [forbidden Debug request](diagnostic-checks.md#release-boundary), use the [denied map write setup](diagnostic-checks.md#offline-report) and export via the regular CLI on the GM display with the owner running. Run this separately from the owner-down export in J2-S.7. Require uninterrupted A and unchanged Next. Verify no player controls, pointer editing, window chrome leaks or transient GM content.
- **J3-D.3** Change resolution, unplug, reconnect, close the GM window and interrupt the owner. Repeat with the player process terminated separately. Watch the exposed desktop and connected output throughout. Require [blank recovery](presenter.md#idle-and-reconnect). If control was lost, require fresh trusted attach. Keep the confirmed route blank through a new Start, Stage and review. Only explicit GM Publish can show the first frame. Reject stale Resume. Record OS-level exposure separately. If the GM desktop appears, fail the setup and revisit isolation before play.

For gate D run J3-D.1–6 and [J2-L.7 for Follow and any inspector routing](journeys.md#j2-live-comparisons). Check [puzzles](puzzles.md#puzzle-checks), [Copy](diagnostic-checks.md#copy-in-the-gm-window), proposed map authoring (J3-D.7) and [private editing](#private-editing) separately when available.

## Loss and timing

Pin the route, lease duration, renewal cadence, acknowledgement deadline, video rate and timing error. Trial **250 ms** from channel loss or timeout expiry to visible blank on a connected display. Treat this as an unverified screening budget. Record detection and deadline in the lab. Fail if the measured delay plus timing error exceeds the budget. No interval permits private pixels.

In distribution, measure total time from the observed trigger, including any wait for expiry. For a suspended owner, a total over the maximum lease duration plus the budget fails. To establish the tighter post-expiry bound, use the actual deadline or a conservative upper bound on that delay. If neither is observable, leave it unverified. Never substitute a deadline from another run.

Suspend the owner or GM control loop with sockets open, first running and then paused. Require blank by the last valid expiry plus the trial bound. Release queued renewals and require continued blank until fresh Start and Publish. Check a long healthy idle for false stops. A [delayed timer](https://developer.apple.com/documentation/dispatch/dispatchsourcetimer/schedule%28deadline%3Arepeating%3Aleeway%3A%29-24w9r) can miss the bound.

For cable loss record the projector’s own freeze or no-signal behavior separately. Inspect the first visible frame on reconnection. Require blank until fresh publication. If routing or audience isolation cannot be demonstrated, block that setup.

## Live map checks

Use the same [physical setup](#physical-checks) and [timed fixtures](../research/live-map-benchmark.md#matched-trials). Capture each interval end to end. Check audience pixels independently of app acknowledgements.

- **J3-D.4** Start with acknowledged A running, then repeat paused. Drag a token, paint the right half, Undo, Redo and move Mill by CLI while editing notes. Require exact A throughout. Stage, inspect and explicitly Publish while running or Resume while paused. Require the approved clue, no private token, brush path or draft, and no intermediate partially revealed frame.
- **J3-D.5** Repeat the player loss and restart cases of [J3](journeys.md#j3-reveal-a-clue) with a staged clue. Edit privately during disconnection. Inspect reconnection and fresh Start for flashes of prior, staged or edited content. Require blank through staging and review until a fresh GM Publish. Verify the resulting frame. Apply the [loss and timing checks](#loss-and-timing) while running and paused.
- **J3-D.6** Hold each static view for 30 minutes. Verify uninterrupted A. On a safe route, expose the retained surface and require identical pixels. Check zero app redraws separately in the instrumented build. Verify a subsequent approved change appears. Separately disrupt routing while idle and require safety blanking. Correlate with the [lab counters](map-checks.md#workload-budget) without adding test controls to distribution.

- **J3-D.7** Proposed authoring check. Film [Mill Lane](map-authoring.md) while running and paused. Require no flash of work, uncovered sites, hidden route hints, draft outlines or agent previews during Apply, Undo and Redo. Compare each explicit Publish or Resume with the reviewed pixels. Lose the display mid-edit. Require [blank recovery](presenter.md#idle-and-reconnect) until fresh Publish.

## Private editing

- **J3-D.8** After D, repeat the [Watermill](map-art-checks.md#visible-map-editing) and [ferry](record-checks.md#the-ferry-fixture) interactions with A running and paused on the distribution Mac. Record the GM view and projector continuously, including window changes, keyboard access and cancellation.
  - Show and reorder private artwork. Paint and erase along a revealed edge. Inspect a link by pointer and focus. Compare, reject, revise and accept separate offers. Require unchanged A with no glimpse of cards, private art, selections, comparisons, labels or draft text. Route VoiceOver to private headphones before introducing synthetic secrets. Record the setup separately from app behavior.
  - Try stale promotion, then stage fresh eligible inputs. Compare the explicit Publish or Resume with the reviewed pixels. Lose the display during a stroke and separately during record review. Require [independent blanking](#loss-and-timing) and no retained Next on reconnect. Confirm fresh Start, Stage and Review stay blank until Publish. No headless result replaces this observation.

Next → [Presenter](presenter.md) · [Evidence matrix](matrix.md)
