# Which process trial should I run?

[Build both configurations](../../docs/builds.md#build-and-run) · [Verification](../../docs/architecture/verification.md)

**Run one suite for the boundary you changed.** Use a prepared checkout
and the [pinned compiler](../../scripts/blood). Build dev and release first
for app trials. The [driver](main.blood) creates its own private fixtures.
Never supply a campaign. Run one build at a time in the same checkout.

```sh
scripts/test.sh pkg/presenter
scripts/test.sh --trial reveal --case J3.1 --case J3.5-paused
scripts/test.sh --trial service --case fog-pages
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
[storage crash simulation](../../pkg/storage/write_tests.blood) and
[cold fog reopen](../../pkg/engine/stream_tests.blood) separately from
the process cases. For just the latter use the [original timeout](../../PROGRESS/beta-audit.md)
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
| [campaign](campaign.blood), [history](history.blood), [media](media.blood) | Reopen, guarded edits, reversal limits, [image transfers and backup locks](../media/README.md) |
| [service](service.blood) | Schemas, reconnects and a separate [GM cache process](subscriber.blood) |
| [audit](authority.blood), [debug](debug.blood) | Access scope, grants, disposable setup, failed writes and release denial |
| [diagnostics](diagnostics.blood), [collection](collection.blood) | Offline records and partial artwork cleanup |
| [reveal](reveal.blood), [render](render.blood) | Ordered [receiver](capture.blood) events and public pixels |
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

## Future Live trials

Keep the existing [clue cases](reveal.blood), [lease](lease.blood),
[card and map pixels](render.blood) and [hidden puzzle sequence](mac.blood)
as controls. The [ordered receiver](screen.blood) and [capture](capture.blood)
need independent observations of black readiness, sample sequence,
applied holds, cancellation and ambiguous swaps before
[J3-V.1–6](../../docs/architecture/live-checks.md) can run.
Preserve the seven still steps and their historical capture format.
Pin the new protocol, fixture, driver and build separately.
No existing manifest proves those additions.

## Large render captures

[The lab receiver](../../cmd/labowner/receiver.blood) emits inline pixels
through one chunk. Above that threshold it hashes the decoded RGB bytes.
It checks the original frame and lease limit across the simulated swap.
[The driver](capture.blood) reads ahead at most one bounded frame of full
chunk pairs in render trials. It checks every line in order, reconstructs
the pixels and independently verifies the hash. A blank while waiting for
delivery still fails. Timestamps mark reads on the observation channel.
`ackCaptureNs` starts just before Publish or Resume, after preparing the
expected plane, and ends when the driver reads the ACK. A mismatched
Presenter reply records a timestamp and allowlisted method and error kind
before the assertion. Unknown values stay private. These observations
cannot establish physical display latency or a hardware ACK.

## Evidence

The driver wrapper stops if it cannot fingerprint either specification, the compiler or the host. In a Git checkout it must also establish the revision and whether the source is dirty. A source archive is labeled `archive`.

Require exit zero, `complete: true` and every requested case in the run’s
`manifest.json` under `build/evidence/native/run-*`. Check `inputs.json`,
`events.jsonl` and any compressed player captures against their hashes.
Each supervisor checks fixture locks. Status 125 means shutdown is uncertain
and the isolated directory may remain. Never attach trial artifacts to
[Copy Diagnostics](../../docs/architecture/diagnostics.md).

Next → [Progress](../../PROGRESS/README.md) · [Presenter qualification](../../docs/architecture/presenter-checks.md#qualification-and-replay)
