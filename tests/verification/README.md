# Presenter model checks

Use focused privacy regressions for routine changes. Preparation supplies the [Blood v0.0.23 source](https://github.com/anomalyco/blood/tree/f3fc22cb0beab5bef698feaf274a7d472deb61af).

```sh
scripts/verify-models.sh --focused
```

This is the [PR selection](../../docs/builds.md#choose-a-run) after preparation.
It runs the two-order schedules, bounded model walks and strict shrink/replay
control. Omit `--focused` for all seven native checks, including exact
exploration and implementation conformance on the small fixture.

The script uses `build/blood-src` unless `BLOOD_SRC` selects another copy of
the same release. It checks the [pinned compiler](../../scripts/blood) and the SHA-256
of every copied upstream file, disables verdict caches and runs a temporary
workspace. Production manifests have no dependency on the tests or
`pkg/verify`. Retain its output with the commit under test.

## Evidence boundary

The finite still model does not cover public drag or reveal samples, deliberate
Blank, portrait return or native display loss. Keep these fixtures and tapes
reproducible. Use a separately pinned extension for [J3-T.5](../../docs/architecture/presenter-checks.md#qualification-and-replay)
and [check physical output](../../docs/architecture/display.md) independently.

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
- [Walks](walk_tests.blood) supplement 128 model trials of at most 64 steps
  with 1,024 in-memory trials from seeds 0 through 1,023, each with at most
  16 actions after an acknowledged A. Every accepted promotion waits for
  its ACK. Coverage sites are predeclared. The negative control corrupts a
  Stage interval, allows 128 shrink attempts and repeats the reduced tape
  twice on fresh instances. These tests do not qualify gate E.

Save failing graph paths, schedule choices and events, or the exact
`bt1_` token, action list and observed difference. Replay walk tokens with
the [local decoder](walk.blood) for this suite and seed. The Blood runner's
`--replay` flag applies to runner-generated properties.

See the [verification plan](../../docs/architecture/verification.md) for
real-process, display and release checks.
