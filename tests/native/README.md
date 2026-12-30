# Which process trial should I run?

[Linux runs and open failures](../../PROGRESS/dev-linux.md)

[Build both configurations](../../docs/builds.md#build-and-run) · [Verification](../../docs/architecture/verification.md)

**Run one suite for the boundary you changed.** Use a prepared checkout
and the [pinned compiler](../../scripts/blood). Build dev and release first
for app trials. The [driver](main.blood) creates its own private fixtures.
Never supply a campaign. Run one build at a time in the same checkout.

```sh
scripts/test.sh pkg/presenter
scripts/test.sh --trial reveal --case J3.1 --case J3.5-paused
scripts/test.sh --trial reveal --case J3-V.4
scripts/test.sh --trial render --case portraits
scripts/test.sh --trial render --case offer-label
scripts/test.sh --trial proposals --case recovery
scripts/test.sh --trial service --case fog-pages
scripts/test.sh --trial service --case read-cut --case access-cut --case access
scripts/test.sh --trial service --case placement-cut --case source-cut --case raster-cut --case access-cut --case map-art --case read-cut
scripts/test.sh --trial service --case stroke-pixels
scripts/test.sh --trial service --case stroke-fork
scripts/test.sh --trial service --case preview
scripts/test.sh --trial generated --case watermill
scripts/test-debug.sh --case one-write
scripts/test.sh --smoke
```

`scripts/test.sh` runs the application tests and [driver checks](driver_tests.blood)
in separate Blood workspaces. `--smoke` runs the [short selection](../../scripts/trial.sh)
against existing binaries. `--trial SUITE` builds the driver and any necessary
[test probe](../../scripts/trial-probe.sh). Omit `--case` to run that suite.
See [case names](main.blood) and the linked sources below. For a
[full integration run](../../docs/builds.md#reproduce-the-checks), use
`scripts/test.sh --integration`. It runs the smoke cases within the full suites. It also runs the extended
[storage crash simulation](../../pkg/storage/write_tests.blood),
[terrain fill](../../pkg/engine/terrain_fill_tests.blood) and
[cold fog reopen](../../pkg/engine/stream_tests.blood) separately from
the process cases. For just the fog run use the [original timeout](../../PROGRESS/beta-audit.md)
with `BLOOD_NO_VERDICT_CACHE=1 scripts/blood test --engine native --tag extended pkg/engine/stream_tests.blood --timeout 120`.

For comparisons such as `--trial history`, put `--dev DIR` and `--release DIR`
before `--case` to select trusted alternate binary directories. Paths resolve
from the repository root. The [launcher](../../scripts/trial.sh) fixes the
smoke and distribution checks to this checkout’s own builds.

## Linux and Mac

| Suite | Observed boundary |
| --- | --- |
| [cli](cli.blood), [runtime](runtime.blood), [ipc](ipc.blood) | Real CLI, stdio, election, private channels and restart |
| [storage](storage.blood), [vault](vault.blood), [recovery](recovery.blood) | Kill barriers, file races, WAL and package refusal |
| [campaign](campaign.blood), [history](history.blood), [media](media.blood) | Reopen, guarded edits, reversal limits, [image transfers and backup locks](../media/README.md), [PNG identity and receipt retries](png_identity.blood), [independent uses](asset_uses.blood) |
| [proposals](proposals.blood) | [Scoped offers and direct edits](../../PROGRESS/offer-rights25.md), trusted field decisions, [control loss](../../PROGRESS/proposal-loss25.md), owner restart, rollback and lost replies |
| [service](service.blood) | Schemas, reconnects, [access](access.blood), [pin revocation](../../PROGRESS/pin-revoke25.md), [independent readers](read_cut.blood), [placement retries](../../PROGRESS/placement-cut25.md), [upload revocation](source_cut.blood), [worker revocation](raster_cut.blood), [guarded map art and terrain](map_art.blood), [saved stroke bytes](stroke_pixels.blood), [independent copies and Undo](stroke_fork.blood), [GM link previews](preview.blood) and a separate [GM cache process](subscriber.blood) |
| [audit](authority.blood), [debug](debug.blood) | Access scope, grants, disposable setup, failed writes and release denial |
| [diagnostics](diagnostics.blood), [collection](collection.blood) | Offline records and partial artwork cleanup |
| [reveal](reveal.blood), [render](render.blood) | Ordered [receiver](capture.blood) events and public pixels |
| [generated](../verification/README.md#process-witness) | Ferry, Watermill and Live traces, Stage and receiver faults, shrinking and strict replay |
| [driver](process.blood) | Pipes, sockets, process lifetime and private fixtures |

`render --large` covers 2048² fog and adds delivery of 960×540 cards.
Authored map planes and matched public-text cards check privacy. Redraw
intent and ACK timing cannot establish physical output or power use.

## Mac comparisons

For visible changes, follow [UI completion](../../docs/architecture/verification.md#ui-completion)
alongside these hidden-window trials.

Use [gm, player or gate-r](mac.blood) for hidden windows on a Mac with Metal.
[incident](mac_incident.blood) needs an unprivileged user. Run `--trial puzzle`
for [Nine Lanterns](lanterns.blood), [Rune Pairs and setup reuse](puzzles.blood),
[loss and helper faults](puzzle_loss.blood) and [release protocol checks](puzzle_helper.blood).
Run [gate-h](sandbox.blood) separately for development probes under the
shipping `sandbox-exec` profile. The [hidden GM window](../gm/window.blood)
uses [synthetic screen geometry](../gm/route.m) only in its disposable build.
It clicks through setup, play, Stage, Review, Publish, Pause, Resume and Stop.
The lab receiver must show only the amber cross and the dark board, each
after the observed post-review lease, then blank. A concurrent CLI edit
revokes play before a fresh game and a separate private note save.
Use the [paired Mac checks](mac-comparison.md) before retiring their Python
references. Keep the [manual gates](../../docs/architecture/gates.md) open.

### Private editing on Linux

Use `scripts/test.sh --trial gm-offscreen --case statblock --case stat-instances --case initiative`
for private combat prep. The [statblock walk](../gm/statblock_walk.blood)
adds size and HP, saves once, edits, cancels, switches NPCs and opens a
fresh GM. The [driver](statblock_walk.blood) checks the entire saved row,
revision, private history, fresh binding and release CLI read after reopen.
In `stat-instances`, edit one of two Watchmen, advance and save. Change
the template from 16 HP to 99 via the CLI, then reopen both 16 HP starting
copies with independent HP, initiative and conditions. The
[full case](../../docs/architecture/journeys.md#j1-mac-editing) also needs
adding the copies in Records, linked tokens, conflicts and visual review.

With [offscreen Rune](../../PROGRESS/rune-linux.md) available, run
`scripts/test.sh --trial gm-offscreen` after building both profiles.
Use `VK_DRIVER_FILES` only for a trusted local Vulkan installation outside
the system search path. The hidden GM receives synthetic display facts.
Type an unsaved note, move the pin through the ordinary CLI, detach and
return the note, save and check both records with a fresh release owner.
Before reopening, start blank and press Stop above an open pane menu.
The lab receiver must see only Ready, content-free leases and a final blank.
The [trial](mac.blood) closes the GM before reopening. It cannot qualify
an open window across a restart, the Mac helper, VoiceOver or projection.

Use `--case private-editing` for the [shared editing walk](../../PROGRESS/private-edit25.md).
Check both searches, pinned filters, repeat replay, Back, all three
conflict values, explicit Save and release reopen with player output off.

Use `--case record-fields` for [two keyboard choices and a restart](../../PROGRESS/fields26.md).
Use `--case record-review` to [walk Records](#visible-private-editing)
through the release owner on Linux. The test-only window runs headless.
Use `--case workspace-path` for [Prep and the four navigation edges](../../PROGRESS/workspace-path25.md),
then [nested moves and focus after close](../../PROGRESS/nested26.md),
[drag, release and overflow](../../PROGRESS/docking26.md).
Use `--case link-return` for [two unsaved drafts and Back](../../PROGRESS/read-card25.md#open-the-parked-draft).
Use `--case maximize` for [the split and CLI move](../../PROGRESS/maximize25.md).
Use `--case map-note` for [one draft beside Map and in Records](../../PROGRESS/map-note26.md).
Use `--case linked-save` for the [grouped Save](../../PROGRESS/linked-save25.md).
Use `--case history-window` for [Undo and Redo races](../../PROGRESS/reversal-window25.md)
and `--case plan-history` for [Plans and clearing both stacks](../../PROGRESS/plan-reversal25.md).

Use `--case initiative` for [the encounter picker and Save](../../PROGRESS/initiative25.md).
Use `--case artwork-clean --case artwork-loss` for [Settings cleanup](../../PROGRESS/cleanup25.md).

Use `--case map-setup` on Linux for [J1-G.3](../../docs/architecture/journeys.md#j1-mac-editing).
[Import, calibrate and place markers](../gm/map_setup.blood). Check the
[owner snapshot](map_setup.blood) including three reverse links. Switch the
unsent note to Records, save it and compare source bytes after reopen.
Check visible alignment separately on Mac.

For [Watermill](mill_window.blood), compare the 13 `mill-*.png` files
with `gm-interaction` hashes under the run directory. The CLI must refuse
a locked move. Reorder, Undo and Redo must change exactly the expected
overlap on the [private canvas](../gm/mill.blood), preserving the unsaved
note, focus, caret and camera. Also check canceled drag, both drop directions,
hide and show, lock refusal, unlock and movement. Check the complete snapshot through
release reopen. This covers part of [J1-M.10 and J2-M.7](../../docs/architecture/map-art-checks.md).
[Scoped grants](map_art.blood), native layer gestures and player output
need separate trials.

Use `--case portrait-private` to [inspect an NPC](portrait_window.blood)
with output off. Compare all three private preview resets, explicit
alias and name, Escape and keyboard reopening. The [GM](../gm/portrait.blood)
samples the rendered card at 1×. See [the evidence](../../PROGRESS/portrait25.md)
and run [portrait publication](portrait.blood) separately.

Run `scripts/test.sh --trial gm-offscreen --case portrait-live --case portrait-caption`
to [open Records over Live](../gm/introduce.blood). Traverse the options,
choose the public name privately, dismiss and reopen image-only.
The second case selects Alias, Image and Alias again by keyboard.
Require a fresh choice, explicit review and publication. The
[driver](introduce.blood) checks every swap, Pause, reviewed Return via
Resume and a final blank. See [the paired run](../../PROGRESS/frames26.md#portrait-opt-in-and-return)
for the Linux receiver and offscreen GM scope.

For [held-edit](held_window.blood), use the [mounted GM](../gm/held.blood)
to publish A, pause, review B and keep typing while the CLI moves a pin
on another map. Check draft, focus, both image digests and receiver silence.
Blank must clear both views while keeping the generation. Require a new
review and Publish for B. Verify exactly two swaps, both fence replies,
the final blank and a release reopen. See [evidence](../../PROGRESS/observation25.md#pin-edit-during-pause).

For [held-style](../gm/style.blood), mount Records beside Map. Change
one shared radius from 6 to 10. Override only the collapsed Compare
action to 4. Expand it, then remove the override for the pin step.
Require the
expected styles, roles and selection in the mounted scene and capture
the private pixels before and after the real CLI move. Repeat the same
receiver and release checks as `held-edit`. End each case with Stop
while the dirty close question is open, then Cancel. Compare
the [frame and trace results](../../PROGRESS/style25.md).

Run `watch-idle watch-idle-loss watch-control watch-race` together.
Compare the `watch-input` digest across all four traces. Each compares
against its own initial state too. Both [no-edit controls](../../PROGRESS/reconnect25.md#no-edit-controls)
must keep 34 rows at 20 with Oak and Mill at B3. Only the loss variant
replaces its subscription. Neither should add a cue.

For [watch schedules with edits](watch.blood), type in session notes at
20, observe a CLI rename and move a pin twice. Keep the marked input
and paused player intact. The [staged data worker](../gm/disconnect.blood)
disconnects only the GM subscription. Check both orders of the fresh
edit relative to the watch, dropped and duplicate hints, Follow off
and the continuous control. For `watch-gap` hold the new hello at
cursor 21 through 1,001 commits. Lose the fixed-head snapshot, recover
at 1,022 and deliver the old reply after 1,023. Require one gap notice,
the latest 500 Activity groups and only the new cue.
Inspect the [captures and limits](../../PROGRESS/reconnect25.md)
before claiming any [J2 coverage](../../docs/architecture/journeys.md#j2-observe-an-agent).

Pair `--case watch-pressure --case watch-overflow`. The first uses the
development owner. The second builds a [disposable owner](../../scripts/trial-probe.sh)
with a [single queue observation](../gm/queue_witness.blood). Demand over
3 MiB of replies on the active data socket without reading. Drain the
buffered prefix, require peer closure and check the worker reports loss.
Only the second case can attribute that loss to an actual refused append.
Compare the [counter evidence](../../PROGRESS/reconnect25.md#queue-pressure)
and the same input and receiver checks as the watch race.

For [`watch-save`](../../PROGRESS/save25.md), submit at 20 and interrupt
the data subscription after commit. Keep typing, confirm the exact
receipt on rewatch and challenge the owner with one identical retry.
Pair it with [`watch-sibling`](../../PROGRESS/detached-save25.md) for
a second, detached draft of the same record and a guarded conflict resolution.

### Visible private editing

Run `scripts/test.sh --trial gm-visible --case statblock --case stat-instances --case initiative`
for the [same combat prep](#private-editing-on-linux) in the Mac window.
Keep evidence of focus on Edit and Cancel, the return to Read, reopened HP
and distinct current values for the two combatants.

On an isolated Mac with one private built-in display and no audience, run
`scripts/test.sh --trial gm-visible` explicitly. It opens and resizes the
synthetic GM window. Leave that window alone until the trial exits. The trial
does not run in smoke, integration or the [hidden comparison](mac-comparison.md).
It needs the matching dev and release builds.

The [private-editing driver](visible.blood) makes a fresh Briar Glen campaign and a private
map. The [probe](../gm/visible.blood) uses the regular Mac window, display
guard, inherited GM channel and data worker. It posts pointer, key, text,
accessibility and close events only to that window. The driver edits Mill
and Mara through the ordinary CLI. Check draft and caret preservation during
resize and 125% UI zoom, Follow hold and expiry, filtered Activity, repeated Show on Map
and Back, three-way conflict, explicit resolution, Save, canceled close and
reopen. Compare [UX-29](../../docs/design/ux-editors.md#ux29),
[UX-40/41](../../docs/design/ux-activity.md#ux40),
[UX-45](../../docs/design/ux-activity.md#ux45) and
[25](../../docs/design/README.md#d25) against each applicable state.

Use `--case record-fields` for the [two-unit comparison](../../PROGRESS/fields26.md).
Check Tab and Shift+Tab across the form and sheet, Escape and return,
each Keep and Restore label, both exclusions,
disabled Accept, the selected result and saved feedback with VoiceOver.
Watch focus during each comparison and when moving away. Check the
[one-unit decision](../../docs/design/README.md#d16) separately.

Use `--case record-review` for the [second campaign](record_review.blood).
Compare [the linked card](../../docs/design/ux-editors.md#ux33) with
[the proposal](../../docs/design/README.md#d16). The [window](../gm/records.blood)
keeps a dirty session, its selection and focus across pointer preview,
Escape and an incoming offer. [Lose the subscription](../../PROGRESS/read-card25.md#lose-the-subscription)
with Mara’s reply held. Require a fresh pointer entry after reconnect.
[Cross the gap](../../PROGRESS/link25.md),
linger on the card, then dismiss. Move away and Tab to the link.
Check the [label](../../PROGRESS/link25.md#keyboard-contrast) and
[keyboard outline](../../PROGRESS/link25.md#keyboard-outline).
Verify that Escape removes the description and card without moving keyboard
focus. [Prove the linked draft blocks review](../../PROGRESS/review25.md).
Save that note explicitly, type in an unrelated session and review again.
Accept once, then return to the second draft and check its caret.
Read [The Last Ferry](../../PROGRESS/ferry25.md), cross onto the mill card,
leave, preview the thread and dismiss. Return to the draft again.
Reopen with a fresh owner and retry. The same inputs run on Linux with
`scripts/test.sh --trial gm-offscreen --case record-review`. Use
`scripts/test.sh --trial proposals --case record-review` on either host
for the owner-only missing guard, receipt and duplicate decision.
Keep [native keyboard, VoiceOver and other conflict paths](../../docs/architecture/record-checks.md)
separate.

Use `--case workspace-path` for the [same World and Prep walk](../gm/workspace_walk.blood).
Check [selection on move and close](../../PROGRESS/nested26.md) and the
[drop target before and after Escape](../../PROGRESS/docking26.md) in the visible window.
Use `--case maximize` for [Maximize and Restore Layout](../gm/maximize_walk.blood).
Compare the Map, notes, zoom focus and quiet cue with [UX-13](../../docs/design/ux-workspaces.md#ux13).
Repeat [independently with native fullscreen](../../docs/architecture/workspace-checks.md#workspace-changes).

Use `--case history-window` to [review a reversal](../gm/reversals.blood)
before the [regular CLI](reversals.blood) changes the head. Confirm
while the window still shows the old revision. Inspect cancellation,
the conflict, fresh review, the draft and the reopened owner separately.

Use `--case plan-history` for the [Plans route](../gm/plan_history.blood).
The [driver](plan_history.blood) races both confirmations and checks the
two populated stacks before cleaning up in Settings.

Use `--case artwork-clean --case artwork-loss` to [cancel and confirm
removal](../gm/artwork.blood). The [driver](artwork_settings.blood)
checks the inventory after a changed head, removal and release reopen.
Only the loss case launches the separately built collection fault owner.

Use `--case initiative` for [reorder, token and conditions](../gm/initiative_walk.blood).
Check the private draft and disabled Save after a concurrent [actor
rename](initiative_walk.blood), then reopen the saved encounter.

Use `--case link-return` to edit an NPC, then a linked session.
Select the note. Tab onto the link. Return opens the NPC with Back
focused. Shift-Tab away, Tab back once and press Return. Repeat with
clicks, checking for no keyboard focus on Open. The description uses
only saved text, both drafts survive, focus returns to the initiating
control and no Save occurred. Inspect VoiceOver separately.

Use `--case map-note` to [switch views, resize and explicitly save one note](../../PROGRESS/map-note26.md).
Use `--case linked-save` to [reject an incomplete group](linked_save.blood).
[Open the unsaved item](../gm/linked_save.blood) and return to the note.
Include a membership, Save once, rename via the regular CLI, follow all
five links, then verify records and membership after restart.

Inspect `gm-interaction` events in `events.jsonl` and the corresponding
PNG files in the printed private evidence directory. The trace includes
monotonic sample times, accessibility names and focus IDs, viewport and
pixel sizes, editor state, revisions and SHA-256 for each required frame.
Rune replays the window’s last Metal submission for each PNG. This observes
content inside the app, excluding other apps and the desktop. The event
trace and key frames do not establish animation timing, hardware input,
VoiceOver speech, player delivery or physical routing. Follow the separate
[UI completion](../../docs/architecture/verification.md#ui-completion)
procedure. Keep these captures out of distribution and diagnostics.

## Live trials

For the [private snap and brush comparison](../../PROGRESS/edge25.md),
first run `--trial gm-offscreen --case edge-fit --case edge-fit-burst
--case edge-zoom --case edge-zoom-burst`. The [driver](edge.blood)
checks each change and inverse, then reopens in release. This walk
has no audience. For the [same path with approval](../../PROGRESS/edge-mounted25.md)
run `live-move-snap-fit`, `live-move-snap-zoom`, `live-reveal-snap-fit`
and `live-reveal-snap-zoom` with `--case`. Append `-burst` to each
case name for queued input. Compare the ordered receiver separately.

On [offscreen Rune](#private-editing-on-linux), select `live-move` or
`live-escape`. The [mounted GM](../gm/gesture.blood) reviews a frozen
Move scope and holds twice before release or Escape. Verify each
[receiver barrier](gesture_window.blood), one saved GM receipt or
its absence, Stop and release reopen. Compare the [private and receiver
evidence](../../PROGRESS/motion25.md) separately.

For [`live-lost`](../../PROGRESS/release25.md), hold back the real
terminal reply. Check the final swap and receipt key digest, sever
control, then reattach a fresh GM and receiver. Require saved revision
3 without any new public frame. Reopen with the release owner.

For [Reveal](../../PROGRESS/reveal25.md), run `live-reveal`,
`live-reveal-escape` and `live-reveal-lost`. Authorize fog alone.
Compare each held sample, the cancel fence and the release with
the exact public cell mask. Recheck both terminal receipts through
the original GM binding or a fresh trusted GM after loss.

For [`live-reveal-edge`](../../PROGRESS/scope25.md), refit after a
limited review. Queue a point and release outside the approved area.
Verify that the cancel ACK preserves the reason and the player sees
only the reviewed intermediate frames and the restored basis.

Run [`live-reveal-pause` and `live-reveal-blank`](../../PROGRESS/interrupt25.md)
to interrupt the captured stroke. Distinguish the previous publication
from a confirmed blank in the same session. Neither may commit.

Keep the [clue cases](reveal.blood), [lease](lease.blood), [card and map
pixels](render.blood) and [hidden puzzle sequence](mac.blood) as controls.
Use `reveal --case J3.6-ack` for [a replacement display](replacement_ack.blood)
with the same frame number and digest. Check [both ACK orders](../../PROGRESS/replacement25.md).
Use `reveal --case J3-M.3` for [Watermill publication](../../PROGRESS/layers25.md)
and compare [layer order and Undo](mill_public.blood) while running and paused.
Use `reveal --case J3-M.4` for [tile-edge delivery](../../PROGRESS/seam25.md),
[overpaint, ineligible ground](seam_public.blood) and [publication races](seam_order.blood).
Use `reveal --case J3-V.1` through `--case J3-V.5` to select [motion](motion.blood)
and [delivery races](fences.blood) by journey. The [ordered receiver](capture.blood)
checks each update against expected public pixels. The regular `render`
suite checks [portraits](portrait.blood) against matched private variants
and [offer-label](offer_label.blood) through the ordinary CLI. Require
[one approved label](../../PROGRESS/proposal-loss25.md#identical-public-pixels)
after a stale review. All six captures must match their recorded hashes.
The [manifest](repro.blood) binds the Live contracts when these cases run.

Keep [J3-V.1–6](../../docs/architecture/live-checks.md) open for any missing
receiver cases, GM interactions and visible comparisons. Headless delivery
cannot establish physical display behavior.

## Large render captures

[The lab receiver](../../cmd/labowner/receiver.blood) emits inline pixels
through one chunk. Above that threshold it hashes the decoded RGB bytes.
It checks the earlier frame and lease limit across the simulated swap.
The [driver](capture.blood) drains the observer while awaiting a Publish,
Resume or renewal reply, including a split control line. It reads ahead
at most one bounded frame of full chunk pairs. It checks every line in
order, reconstructs the pixels and independently verifies the decoded
hash. An unexpected blank, lost acknowledgement or missing barrier fails.

The [screen](screen.blood) starts a delivery timer just before the GM call,
after preparing the expected plane. `promotionReplyNs` ends when the driver
has checked the reply. `ackCaptureNs` ends when it reads the observer’s
ACK, which can happen first. Capture timestamps mark channel reads.
The driver checks pixels, barriers and status while connected. For
each fixed fixture it keeps the validated wire and swap records in order
until Stop and receiver shutdown. Only then does it encode the JSONL,
gzip each interval and seal the capture hash. A run interrupted before
sealing has no complete archive and cannot pass.

The lab receiver samples the clock in both modes. For render trials
only, the driver gives it an append-only log handle separate from
the observation socket. The receiver appends
`render-receiver` on ACK handoff and exit, with the last step, message and
byte counts since the prior ACK. Counts include leases. `readMs` for the
last packet, `observedMs`, `decodedMs`, `readyMs`, `swappedMs` and `ackMs` are
absolute monotonic timestamps in milliseconds. `firstChunkMs` records the
read of the first pixel packet. `wireTotalMs` and `decodeTotalMs` sum the
successful read-to-observation and observation-to-decode intervals across
all messages since the prior ACK. Zero marks a missing step or a duration
below clock resolution.
`deadlineMs` is the last verified absolute safety bound. `slowestWriteMs`
is a duration in milliseconds for the longest successful wire observation,
including encoding. It excludes other writes and failures. The receiver’s
`timeNs` has millisecond precision. The driver’s `render-delivery.leaseMs` is an absolute
monotonic deadline.
The mismatch [recorder](rpc.blood) keeps only known Presenter methods and
error kinds. A short observation at EOF still fails the trial. `render-truncated`
records only line and byte counts while awaiting the GM reply. A partial trace
gives no passing credit. No observation here can establish physical display
latency or a hardware ACK.

## Evidence

The driver wrapper stops if it cannot fingerprint either specification, the compiler or the host. In a Git checkout it must also establish the revision and whether the source is dirty. A source archive is labeled `archive`.

Require exit zero, `complete: true` and every requested case in the run’s
`manifest.json` under `build/evidence/native/run-*`. Check `inputs.json`,
`events.jsonl` and any compressed player captures against their hashes.
The driver fingerprints the application and driver locks. The GM probes
also record the complete staged `pkg/` tree. Storage, player and Gate R use
their own [reviewed dependency graphs](../../docs/builds.md#what-the-dependency-checks-cover). The service probe records the subscriber and its nine
staged packages. Check [the source comparison](../../PROGRESS/trial-inputs25.md)
before reusing a result outside its exact build.
Each supervisor checks fixture locks. Status 125 means shutdown is uncertain
and the isolated directory may remain. Never attach trial artifacts to
[Copy Diagnostics](../../docs/architecture/diagnostics.md).

Next → [Progress](../../PROGRESS/README.md) · [Presenter qualification](../../docs/architecture/presenter-checks.md#qualification-and-replay)
