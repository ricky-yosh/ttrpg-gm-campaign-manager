# Integration log

[Queue](queue.md) · [Requirements](../docs/architecture/matrix.md) · [Evidence rules](../docs/architecture/verification.md#what-counts)

## Resume on the local dev branch

Use `git status -sb`, `git rev-parse HEAD` and `git worktree list`. The integration
branch is `codex/dev`, based on personal origin/main at `56e826a`. The original
worker transfer was a local fast-forward to `0f605be`. Subsequent integration
keeps the reviewed worker commits as ancestors. No remote publication is part
of these steps.

## Tested tools and targets

Pinned release v0.0.19, standard library vintage `c0ae8ad1`, package source
`2d107f137191b2c89b36998034017627a48fbf34`. The [bootstrap](../scripts/bootstrap-blood.sh)
checks platform archives. [Preparation](../scripts/prepare.sh) verifies sources
and stages `bsqlite`, `verify`, `abi`, `image` and `ui` under ignored package paths.
The [launcher](../scripts/blood) checks the exact compiler identity.

The Mac results below use Apple Silicon, macOS 27.3.1 (26C91), APFS and
Blood build `54f5e63e` with `BLOOD_NO_VERDICT_CACHE=1 BLOOD_JOBS=1`.
They concern disposable synthetic fixtures. Recheck on Linux before claiming
either cross-platform gate. Avoid user campaigns and connected audience screens.

## Native package and owner

- At `f54e7c8`, a fresh Git archive passed 111 native tests, type/effect
  checks and lint with one argument-order advisory for `maps.envelope`.
  These included five sampled properties with eight cases each. This was
  a package suite before integrating storage.
- `7b8f691` adds [Blood storage](../pkg/storage/write.blood) and
  [the process check](../tests/storage/check.py). The native suite passed
  12/12, including simulated write and sync cuts. An independent SQLite
  3.50.4 reader observed the old tuple before COMMIT and the new tuple
  after COMMIT on SIGKILL. WAL sizes were 70,072 and 103,032 bytes.
  A future schema visible only through a WAL was rejected without an
  inventory change. These observations do not qualify physical power loss.
- `48a1866` adds lock-bound campaign admission and offline copies.
  On `78abe9e`, the integrated storage, vault and lifecycle packages passed
  22/22 native tests. Lint reported the argument-order advisory on
  `storage.restore`. Run the commands below from a prepared checkout.
- `4f909c8` connects commands, durable key reconciliation, bounded history,
  access projection, subscriber state and explicit Presenter controls.
  Before the commit, a combined native suite passed 34/34 across engine,
  lifecycle, vault and sync. It covered rollback, retry authority, a restored
  epoch with an image and tombstone, and checkpoint invalidation on ID reuse.
- `41b6067` integrates the ordinary and Debug CLIs, owner and
  [campaign journeys](../tests/campaign/run.py). See the targeted results below.

```sh
export BLOOD_NO_VERDICT_CACHE=1 BLOOD_JOBS=1
scripts/blood check pkg/storage pkg/lifecycle pkg/vault
scripts/blood test --engine native pkg/storage pkg/lifecycle pkg/vault
python3 tests/storage/check.py
scripts/blood test --engine native pkg/engine pkg/lifecycle pkg/vault pkg/sync
```

## Separate evidence streams

[Presenter verification](../scripts/verify-models.sh) at `40e9355` uses
Blood's verification library only in a disposable workspace. The finite model
reported 188 states and 3,958 edges on the worker. Repeat its conformance and
generated cases separately from deterministic process trials. Its planted
early-delivery counterexample used an in-memory test implementation, so gate E
still requires real process reproduction and the clean control.

[Native UI probe](../scripts/check-ui.py) at `d32d0aa` ran with hidden
windows on the Mac in development and release modes. The isolated probe used
a synthetic owner, preserved text composition over three socket updates,
acknowledged two deliveries with one image redraw and blanked after owner
loss. It does not establish physical routing, human input, a production
window or a complete privacy claim. Gate D requires a separate Mac and
projector observation with an independent audience observer.

## CLI and owner integration

The current package format uses [Blood bsqlite](../pkg/storage/admission.blood).
The [regular CLI](../cmd/campaign/README.md), GM and lab use the same typed
operations against [one owner](../pkg/runtime/owner.blood). Each package is
independent. The [lab](../tests/lab/host.py) starts fresh synthetic data and
supplies the inherited test channel. Neither Debug nor test fixtures ship.

- `41b6067` passed the Linux ARM64 bsqlite crash/reopen and WAL-only future
  schema cases and the vault checks in a Debian 13.8 guest on ext4. The IPC
  probe stopped before execution because it inherited missing UI workspace
  paths. `2d1698d` gives that probe its own package list. A new Linux run is pending.
- `0c02275` includes [the audit cases](../tests/audit/run.py) and corrections
  for a replaced record identity and a delayed acknowledgement. On the Mac,
  14 scoped history observations and 28 headless reveal cases passed using
  development binaries. Earlier worker runs covered seven campaign trials,
  34 recovery trials and seven Debug checks. These apply to the tested builds.
- `9c63f2d` protects map bytes during transfer, Undo/Redo, plan review and
  presentation. The integration candidate passed 55 native tests and
  [four media trials](../tests/media/trial.py), including a 97-part transfer.
  `f0744c3` adds bounded local PNG, JPEG and P6 import and verified P6 export.
  The combined CLI trial passed against the development owner.
- `d769a61` reports a missing receipt as `storage.corrupt` through automatic
  owner launch and preserves the package inventory. The runtime trial checked
  that a player receives no diagnostics environment. A disposable owner paused
  for 100 ms after bind reproduced a discovery failure while the mode changed
  from 0755 to 0600. The same check passed after the fix. The [regression](../tests/ipc/run.py)
  distinguishes an in-progress bind from an unsafe socket without a lock holder.
- `bf1f1c1` combines worker I/O with proof binding and correlated media replies.
  A focused native run passed 19 tests across IPC, the remote client and the
  GM data worker, including eight samples for the fragmented frame property.
- `2d1698d` separates the fast checks and periodic process suite. On the Mac,
  `scripts/test.sh pkg/storage` passed 11 tests and reported the existing
  argument-order advisory on `storage.restore`. The extended fault sweep is opt-in.

Run on synthetic packages from a prepared checkout. The full smoke check
expects both dev and release binaries built from the same sources.

```sh
scripts/test.sh pkg/remote pkg/gmdata pkg/ipc
python3 -B tests/cli/run.py build/release/campaign
python3 -B tests/recovery/run.py build/release --case J1-S.6-missing-receipt
python3 -B tests/runtime/run.py build/release
scripts/test.sh --smoke
```

## Native desktop and authoring

- `1ce2593` added the [read-only player](../cmd/player/main.blood) and the
  [Mac routing guard](../pkg/routing/routing.blood). The worker used a release
  build, four routing tests and three hidden Metal checks. No real audience
  display was activated. Private work requires a confirmed main display.
  Start requires one additional independent external display.
- `ba826c1` added [linked GM forms](../pkg/gmforms/state.blood). `a2a5e3b`
  includes the [map canvas](../pkg/gmmap/draw.blood), gesture release and
  [proposal review](../pkg/gmauthor/panel.blood). Worker tests passed for
  five form, eight canvas and six authoring cases. The Mill Lane design
  remains a proposed workflow. Apply stays with the GM.
- `4a8c50a` added [Finder launch](../cmd/launcher/main.blood), the shared
  private browser, [Activity and Settings](../pkg/gmactivity/view.blood) and
  [Nine Lanterns](../cmd/puzzle/lanterns.ts). The launcher passed a synthetic
  Finder event check and an offscreen chooser check on the Mac. The initial
  puzzle smoke started a confined helper, played one turn and returned a
  24 by 24 RGB still. `332b57b` connects [game lifetime](../pkg/engine/puzzles.blood)
  to the owner's private Next. `a4fd9c2` uses retained, authorized Activity for
  Undo labels. Review and Publish remain separate GM actions.
- A worker smoke with an earlier owner followed a GM save and concurrent CLI
  rename without replacing a composing draft. Offscreen GM scenes show forms,
  map editing, Settings and the Presenter controls. These results concern
  synthetic input. Visible Finder launches, real input and projection remain manual.

## Deferred and manual checks

Keep the [acceptance procedures](../docs/architecture/journeys.md) for
exploratory beta testing. Real macOS keyboard, IME, clipboard, Finder and
accessibility behavior need human use. Physical D includes display switching,
independent video, timing, blanking, idle redraw and sustained play.
Power interruption, extensive fault sweeps, energy and performance measurements
need dedicated fixtures. A loaded 2048-square synthetic transfer once timed
out before acknowledgement. The receiver stayed blank. The Darwin owner now
requests a larger socket send buffer without extending the safety deadlines.
This is no performance or hardware guarantee.

Extended model, schedule and replay work stays outside the routine beta loop.
The finite Blood model is independent of OS behavior. Generated external
process replay, real leak shrinking and the clean control on both systems have
no passing claim. Retain a separate process driver only for behavior that
cannot be observed inside the model. Hosted CI has not run locally.

No legacy dialect is admitted. The retired v30 format is a research candidate.
An existing campaign needs prior permission, an agreed inventory and an
independent backup. Development uses only disposable fixtures.

## Beta integration

- `18fdfc4` adds the [CLI record walkthrough](../cmd/campaign/README.md) and
  guarded `put`, `delete` and `--prepare`. The worker passed 21 native tests.
  `dec09f6` adds a contrasting background to map labels. Offscreen inspection
  of the preceding GM view had shown white text over light artwork.
- `fd0f2db` connects [the GM window](../pkg/desktop/window.blood) to
  [the data worker](../pkg/gmdata/worker.blood), [trusted controls](../pkg/desktop/control.blood)
  and [Undo/Redo confirmation](../pkg/desktop/history.blood). The worker
  exercised synthetic offscreen input. A safe-route change stops output and
  closes the helper. Loss of the control connection revokes the GM grant.
- A Mac development run with the integrated lab owner at `332b57b` hit the
  750 ms cold-start limit in `puzzle.start`. The owner returned
  `puzzle.unavailable`. No new puzzle frame was published. Startup needs to
  proceed without blocking the owner queue.

## Open work

Finish asynchronous helper startup, build both configurations and run the
focused CLI, native GM and privacy smoke checks. Keep the branch local.
