# Native process trials

[Build both configurations](../../docs/builds.md) · [Model checks](../verification/README.md) · [Case names and dispatch](main.blood)

Run the suite closest to the boundary you changed. Use a prepared checkout
and the [pinned compiler](../../scripts/blood); build matching development
and release binaries before app trials. Drivers create disposable synthetic
fixtures. Never supply a real campaign. Run one build at a time in a checkout.

```sh
scripts/test.sh pkg/presenter
scripts/test.sh --trial reveal --case J3.1 --case J3.5-paused
scripts/test.sh --trial render --case portraits
scripts/test.sh --trial proposals --case recovery
scripts/test.sh --trial service --case access-cut --case read-cut
scripts/test.sh --trial generated --case watermill
scripts/test-debug.sh --case one-write
scripts/test.sh --smoke
scripts/test.sh --integration
```

`--trial SUITE` builds and runs the native driver and required probe; omit
`--case` to run every case in that suite. `--smoke` uses existing binaries.
Integration includes smoke plus extended storage crash, terrain fill and cold
fog reopen checks. `scripts/test.sh` also runs application tests and driver
checks in separate Blood workspaces. See [the dispatcher](main.blood) for
available suites and [the launcher](../../scripts/trial.sh) for selection.
For trusted alternate app builds, pass `--dev DIR --release DIR` before
`--case`; smoke and distribution checks stay pinned to this checkout.

## Platform checks

Most process trials run on Linux and Mac. The suites cover real CLI/runtime
and private channels ([cli](cli.blood), [runtime](runtime.blood), [ipc](ipc.blood));
storage and recovery ([storage](storage.blood), [vault](vault.blood),
[recovery](recovery.blood)); and campaign, history and media
([campaign](campaign.blood), [history](history.blood), [media](media.blood)).
The [service](service.blood), [proposals](proposals.blood), [audit](authority.blood),
[debug](debug.blood), [diagnostics](diagnostics.blood) and [collection](collection.blood)
suites cover their named boundaries. [Reveal](reveal.blood) checks ordered
receiver events; [render](render.blood) checks pixels. The [generated witness](../verification/README.md#process-witness)
adds bounded walks, planted receiver faults and strict replay. The
[driver tests](process.blood) exercise pipes, sockets and process lifetime.

Authored map planes and matched public-text cards check player privacy.
`render --large` adds 2048² fog and 960×540 card delivery. Redraw intent,
ACK timing and headless output do not prove physical display behavior or power use.

### Hidden Mac windows

On a Mac with Metal, run `gm`, `player` or `gate-r` from [mac.blood](mac.blood).
The hidden GM route uses synthetic screen geometry from [route.m](../gm/route.m)
in a disposable build. It walks setup, play, Stage, Review, Publish, Pause,
Resume and Stop; the receiver checks only approved frames and final blank.
Use [mac-comparison.md](mac-comparison.md) before retiring paired Python
references. Keep manual gates open. The [incident trial](mac_incident.blood)
needs an unprivileged user. Run `--trial puzzle` for [Nine Lanterns](lanterns.blood),
[Rune Pairs](puzzles.blood), [helper faults](puzzle_loss.blood) and
[release protocol](puzzle_helper.blood). Run [gate-h](sandbox.blood) separately
under the shipping `sandbox-exec` profile.

### GM editing and manual qualification

For Linux offscreen Rune, run `scripts/test.sh --trial gm-offscreen` after
building both profiles. Set `VK_DRIVER_FILES` only to a trusted Vulkan
installation outside the system search path. The fixture uses synthetic
display facts; it cannot qualify an open window across restart, the Mac helper,
VoiceOver or projection. The [GM driver](mac.blood) closes the window before
reopen. Start blank and Stop above an open pane menu; the lab receiver must see
content-free Ready leases and final blank.

Focus routine private editing with `--case private-editing`, combat prep with
`--case statblock --case stat-instances --case initiative`, or choose focused
cases from [main.blood](main.blood). Detailed walks link from [workspace](../gm/workspace_walk.blood),
[map setup](../gm/map_setup.blood), [Watermill](../gm/mill.blood),
[portrait](../gm/portrait.blood), [held editing](../gm/held.blood),
[watch/reconnect](../gm/disconnect.blood), [artwork](../gm/artwork.blood),
[initiative](../gm/initiative_walk.blood) and [reversals](../gm/reversals.blood).
The [visible driver](visible.blood) defines the shared private-editing walk.

On an isolated Mac with one private built-in display and no audience, run
`scripts/test.sh --trial gm-visible` explicitly after building both profiles.
It opens and resizes a synthetic GM window; leave it alone until the trial exits.
This trial is excluded from smoke, integration and hidden comparisons. Check
draft/caret through resize and 125% zoom, Follow hold/expiry, filtered Activity,
Show on Map/Back, conflict resolution, Save, canceled close and reopen. For
combat prep use `--trial gm-visible --case statblock --case stat-instances --case initiative`.
Compare focus on Edit/Cancel, return to Read, reopened HP and separate combatant
values. Ricky owns visual approval against issue references.

For [record fields](record_review.blood), check Tab, Shift+Tab, Escape and
focus return in both one- and two-unit comparisons. With VoiceOver, verify
Keep and Restore labels, exclusions, disabled Accept, selection and save
feedback. Check hover and reconnect in `record-review`, selection and drop
targets in [workspace paths](../gm/workspace_walk.blood), and native
fullscreen separately from [maximize](../gm/maximize_walk.blood).
Rune PNGs cannot prove OS capture, hardware input or physical player routing.

### Live and receiver checks

Use `gm-offscreen` for private edge-fit/zoom cases; use `live-*` cases to compare
the ordered receiver. [Gesture trials](../gm/gesture.blood) cover Move, Escape,
lost replies and Reveal boundaries. [Receiver barriers](gesture_window.blood)
and [capture](capture.blood) check ordered public pixels. Pair `watch-pressure`
with `watch-overflow`; only the latter uses a disposable owner to prove refused
append. For a lost commit reply, pair `watch-save` with `watch-sibling` and
check receipt recovery against the second draft.

Keep the [clue cases](reveal.blood), [lease](lease.blood), [card/map pixels](render.blood)
and [hidden puzzle sequence](mac.blood) as controls. Watermill publication,
tile-edge delivery, motion and delivery races are selected in [reveal.blood](reveal.blood).
In `live-reveal-pause`, the last published frame holds. In
`live-reveal-blank`, the frame clears in-session. Neither
interrupted stroke may commit. Compare private owner state and receiver evidence
separately. Headless delivery cannot establish physical display behavior.

Large render trials keep validated wire/swap records until Stop and receiver
shutdown, then seal compressed event captures. An interrupted run has no
complete archive and cannot pass. The driver checks decoded pixels, barriers,
status and hashes; timing observations cannot establish hardware ACK or physical
display latency. See [screen timing](screen.blood), [receiver](capture.blood)
and [RPC mismatch recording](rpc.blood) for details.

## Evidence

The wrapper stops if it cannot fingerprint the [reveal](reveal.blood) or
[puzzle](puzzles.blood) contract, compiler or host. A Git checkout must record
revision and dirty state; source archives are labeled `archive`. Require exit
zero, `complete: true`, and every requested case in
`build/evidence/native/run-*/manifest.json`. Check `inputs.json`, `events.jsonl`
and compressed player captures against recorded hashes. Fingerprints include
application and driver locks; GM probes also record staged `pkg/`, while storage,
player and Gate R use reviewed dependency graphs from [builds.md](../../docs/builds.md).

Status 125 means shutdown is uncertain and the isolated directory may remain.
Do not attach trial artifacts to Copy Diagnostics. Keep private traces local.
For replay and qualification evidence, see the [process witness](../verification/README.md#process-witness).
