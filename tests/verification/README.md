# Presenter model checks

Use focused privacy regressions for routine changes. Preparation supplies the [Blood v0.0.26 source](https://github.com/anomalyco/blood/tree/5e39bf1df33b6f948a10ad29dc8060682bf0233d).

```sh
scripts/verify-models.sh --focused
```

This is the [PR selection](../../docs/builds.md#choose-a-run) after preparation.
It runs the two-order schedules, bounded model walks and strict shrink/replay
control. Omit `--focused` for all eight native checks, including exact
exploration and implementation conformance on the small fixture.

The script uses `build/blood-src` unless `BLOOD_SRC` selects another copy of
the same release. It checks the [pinned compiler](../../scripts/blood) and the SHA-256
of every copied upstream file, disables verdict caches and runs a temporary
workspace. The [pin list](verify.sha256) includes the SDK test sources
required by the native `pkg/verify` batch. Keep `internal/lib.blood` under
`internal/` when copying the package. Only `pkg/verification` supplies
Campaign GM model cases. Production manifests have no dependency on the tests or
`pkg/verify`. Retain its output with the commit under test.

## Process witness

Run `scripts/test.sh --trial generated` after building both variants.
Full integration includes it. The [driver profile](process/profile.blood)
combines the fixed socket adapter and this model only in a disposable
workspace. The fixed trials still build without the generator.

The [probe](probe.py) builds an unmodified laboratory control and three
separately pinned faults in disposable copies. The first plants a
premature Stage delivery. The [walk](process/pilot.blood)
compares owner state and receiver bytes after each action. The
[witness](process/witness.blood) saves the first mismatch, original and
reduced tapes, actions and replay tokens alongside the native run.
Use `scripts/test.sh --trial generated --replay run-XXXXXXXX` with the
original local run name, matching builds and unchanged inputs. Keep
`build/trials` with the [native evidence](../native/README.md). A single
counterexample qualifies neither general exploration nor physical output.

The separate [coverage case](process/coverage.blood) scans up to 1,024 seeds
for new named sites. Its manifest fixes the complete plan before launch.
Each selected seed runs to completion on a clean owner. A map variant
repeats the dependent path with a private fog edit and guarded Undo.
Count only checked traces. Keep filtered seeds separate from failed trials
and expected RPC denials. A skipped site or mismatch fails the run.

The [Ferry variant](process/ferry.blood) pins its own [action tape](process/private_walk.blood).
It requires six checked traces. In each output mode, generate replacement
and stale decisions followed by acceptance or rejection. Check the direct
write after rejection and the reversal after each changed record. Separately
[remove a link and revoke a reader](process/reader.blood). The private card
and scoped field read use different grants. Retry both. Drain the receiver
after each step and compare the final publication with the hand-authored plane.

The [Watermill variant](process/mill_walk.blood) pairs private underlays
for opaque, alpha and uncovered alpha strokes in both modes. Each
[trial](process/mill_trial.blood) sends only IDs to Stage. Compare every
owner preview chunk and delivered plane against the [independent pixels](process/mill_fixture.blood).
The private placement may move without staling review. Reordering the
included leaves invalidates it even after Undo restores the stack. Reverse
the erasure, renew eligibility, review again and deliver exactly once.

The [Live walk](process/live_walk.blood) adds bounded movement,
fog, fences, Blank, fresh publication and [portrait pixels](../native/portrait_oracle.blood).
The [two receiver faults](process/fault_trial.blood) change one pixel
outside the approved movement or swap a held packet after Pause. For
each failure [shrink](process/fault_witness.blood) to the same signature,
repeat twice on fresh copies and require a clean control. Reject changed
inputs and invalid tokens before running the adapter.

Filter with `--case` and one of `stage-leak`, `coverage`, `ferry`, `watermill`,
`live`, `outside` or `retired`. Repeat the same selection after
`--replay run-XXXXXXXX`. See the [process criteria](../../docs/architecture/presenter-checks.md#qualification-and-replay).

## Evidence boundary

The [Live extension](core/live.blood) leaves the finite still model and
its tape domain intact. Count only the generated actions and orders
observed on the named build. Check [physical output](../../docs/architecture/display.md)
and timing independently.

- [The model](model.blood) uses the two opaque 2×2 images from
  [clue-v1](../../docs/architecture/presenter-checks.md). A generation and a
  stage can be absent, current or stale. Dependencies can match or have
  advanced. Exact exploration must exhaust 188 states and 3,958 edges.
  Both deliveries must be reachable. No progress or timing guarantee follows.
- [Conformance](adapter.blood) resets the actual Presenter owner and receiver
  and follows one shortest prefix per edge. It compares mode, review,
  dependencies, identities, reply, complete player interval, decoded pixels,
  redraw and acknowledgement. CLI and GM edits here advance synthetic rows.
  Navigation is a local no-op. Candidate construction and real channels need
  [separate integration checks](../../docs/architecture/presenter-checks.md#test-channels).
- [Schedules](schedules_tests.blood) check both orders of each two-step race
  with zero preemptions. All events conflict on one owner queue. Canceled
  acknowledgements take a final guard step. The pair-specific helper reruns
  the recognized conflict in reverse and prunes nothing. Each trace must
  also match hand-written expectations for both events, including actor,
  action, cancellation, reply, delivery and post-state. Check both planted
  failures. `verify.shrink` locks each failure ID and drops the forced second
  choice. Replay must match the enabled actors and every event. These
  are pure schedules. See the [migration comparison](../../docs/audit/concurrency.md)
  for the retained assertions and loss of independent scheduler coverage.
- [Replacement orders](replacement_tests.blood) enumerate both slot
  choices around loss, re-arm, Stage, Review, Publish and confirmation.
  The private note and old ACK may each run once anywhere. Finish both
  and the six ordered actions. No other terminal prefix is legal.
  Check the [counts and swapped ACK controls](../../PROGRESS/replacement25.md).
- [Walks](walk_tests.blood) supplement 128 model trials of at most 64 steps
  with 1,024 in-memory trials from seeds 0 through 1,023, each with at most
  16 actions after an acknowledged A. Every accepted promotion waits for
  its ACK. Coverage sites are predeclared. The negative control corrupts a
  Stage interval, allows 128 shrink attempts and repeats the reduced tape
  twice on fresh instances. These tests do not qualify gate E.

Save failing graph paths, schedule choices and events, or the exact
`bt1_` token, action list and observed difference. Replay walk tokens with
the [local decoder](core/walk.blood) for this suite and seed. The Blood runner's
`--replay` flag applies to runner-generated properties.

See the [verification plan](../../docs/architecture/verification.md) for
real-process, display and release checks.
