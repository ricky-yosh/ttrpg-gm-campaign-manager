# Which checks belong in Blood?

[Architecture](README.md) · **Keep beta checks focused.** Test changed behavior and protect core workflows, data integrity, permissions and player privacy. Use the [pinned compiler](../../scripts/blood) and existing tests.

- Start with [focused package or file checks](../builds.md#focused-checks). For approval or blanking use `scripts/test.sh pkg/presenter`.
- With dev and release built, use `scripts/test.sh --smoke` periodically or select one [process suite](../../tests/native/README.md) such as `scripts/test.sh --trial campaign` or `scripts/test.sh --trial reveal --case J3.1`. Keep CLI edits, GM controls and ordered player observations separate. Use disposable synthetic data. See [Linux comparisons and Mac limits](../../PROGRESS/native-tests.md).
- Run the [documentation checks](../builds.md#reproduce-the-checks) separately. [CI](../../.github/workflows/campaign.yml) checks links and coverage before the native tests.
- Follow the [implementer and parent workflow](../../AGENTS.md#development-loop). For authority, storage, concurrency and private output, ask Luna to review the affected boundaries explicitly.

[CI profiles](../builds.md#choose-a-run) select existing checks. The full profile includes the [bounded Presenter suite](../../tests/verification/README.md), automated process trials and verification of downloaded packages. It does not settle the [stack gates](gates.md).

Defer exhaustive models, extra permutations, power-loss simulations, projector and hardware qualification, extended benchmarks and repeat qualification. Avoid redundant harnesses. Record manual QA gaps without passing credit. Continue beta features while these checks remain open.

## UI completion

Start with the approved scope of one [matrix row](matrix.md) and its
[journey](journeys.md). Review and link the relevant [stills and clips](../design/README.md)
by ID and timestamp where available. List exploratory ideas and unsupported
controls separately. If a reference is missing, flag the gap, leave that
comparison open and still test the approved behavior.

For every affected state, record expected initial, intermediate and final
observations. Include a failing or denied path and recovery. Vary pointer and
keyboard input, width, scale, reduced motion and permission during use.
Check focus, drafts, caret, selection and camera. For durable changes add
reopen, lost reply, Undo and Redo. Explain inapplicable checks. Capture
private and audience states separately. No screenshot proves silence between
frames. Use the [delivery oracle](live-checks.md) for active public input.

1. **Compare screenshots.** Capture the running Mac app in each approved
   state. Match each reference’s exact state at a comparable viewport.
   Record the build, OS, viewport dimensions, scale, disposable synthetic
   fixture and steps to reproduce each capture. Compare layout, text,
   controls and feedback side by side.
2. **Test behavior.** Add and run state and interaction tests for the inputs,
   transitions, failures and recovery. Assert the saved state and any effects
   on drafts, focus and player delivery independently of the screenshot.
   Retain an input and state trace or a recording of the running interaction
   alongside the assertions. Include keyboard and assistive access, interrupted
   actions and the first frame after recovery. Check the
   [future UI foundation](milestones.md#native-ui-foundation) across screens
   when that work lands.
3. **Record both results.** In the [run log](../../PROGRESS/log.md), give
   commands, expected and actual observations, and links to screenshots
   and test results. Explain deviations and link outstanding work. Update
   the [queue](../../PROGRESS/queue.md) with the run link under the
   [evidence rules](matrix.md#evidence-rules).

Mockups, clips and screenshots alone earn no verification credit. Keep GM
captures private and observe [player deliveries](presenter-checks.md#test-channels)
independently. Retain the [paired Mac checks](../../tests/native/mac-comparison.md)
and separate [physical display checks](display.md#physical-checks).

### Q18 draft conflict

1. Open [Q18 in the queue](../../PROGRESS/queue.md#q18) and its [matrix row](matrix.md#q18)
   or run `python3 scripts/check-coverage.py --focus Q18`. Follow the
   [draft contract](sync.md#protect-the-draft) and [J2.4](journeys.md#j2-observe-an-agent).
2. In a disposable campaign, leave NPC n7 dirty. Commit an overlapping edit
   with the ordinary CLI. Capture the unresolved comparison in [25](../design/README.md#d25)
   before choosing a resolution. The still shows only two values. Keep the
   base, local and incoming values distinct. Record the missing base as a
   reference gap. Block Save until explicit resolution. Require no automatic
   save, staging or player delivery.
3. Trace [draft state](../../pkg/client/drafts.blood) to the [comparison](../../pkg/gmforms/conflicts.blood).
   Run `scripts/test.sh pkg/client/drafts_tests.blood` and
   `scripts/test.sh pkg/gmforms/forms_tests.blood`. Exercise the visible
   resolution, deleted record and changed epoch separately. Preserve unrelated
   drafts and caret and reject stale writes.
4. The [paired Mac run at `2b90e2f`](../../PROGRESS/log.md#paired-mac-builds)
   moved an unrelated pin while typing in a hidden window. It never armed
   the player. The visible overlapping conflict, matching captures and
   independent player observations still need evidence.

## Properties and models

The following criteria apply to **full qualification**. The [Presenter model](../../tests/verification/model.blood), [adapter](../../tests/verification/adapter.blood) and [schedules](../../tests/verification/schedules_tests.blood) are test sources. Keep one independent model per contract and `pkg/verify` test-only. No separate Tear suite.

Start with [Presenter](presenter-checks.md#actions-and-oracle). Share the
test model, action vocabulary and expected results across these checks.
Keep them independent of app transitions, serializers and sanitizers.

- Use `scripts/test.sh` for application examples and generated inputs. Compare [framing and cursors](service-checks.md) against explicit protocol rules and [fog strokes](map-checks.md) against an independent cell grid. Use
  `verify.compare` when two pure implementations share an input. Retain
  hand-picked boundaries, malformed inputs and actual CLI trials.
- Enumerate the tiny fixture’s states with `Spec.explore`. Declare finite
  domains for identities, version relations and generations. Include both
  delivery and acknowledgement phases. Check privacy at each transition,
  including silence, and ensure an approved reveal can succeed. State
  progress assumptions explicitly for any liveness claim. Require a complete
  exact graph and `assert_proved` for exhaustive claims. A model proof
  covers only its declared abstraction.
- Run `Spec.conform` against a resettable in-memory implementation with
  one initial state per fixture. It takes one shortest path to each edge.
  Exercise alternate histories with generated sequences. Offer
  stale and forbidden requests explicitly. Model a denial as a valid input
  with an expected error, unchanged protected state and no delivery. Record
  the reply separately because `Sut.apply` returns no value. Check it against
  the expected denial. Returning `verify.Refused` here would signal a model
  mismatch. Use `refine_out` only with faithful snapshot restore. Always inspect [every output interval](presenter-checks.md#test-channels),
  including intermediate and rejected steps.
- For longer walks, use `Spec.walk` or `Spec.campaign` over the same model.
  Track mandatory paths before generation and check hits after observation.
  A pure walk establishes model reachability. Only generated trials on the
  real system count for [J3-T.2–5](presenter-checks.md#qualification-and-replay).
  Keep the proposed structural case separate from the accepted ones.

## Concurrency

The [v0.0.23 audit](../audit/concurrency.md) bounds the original result to two
one-shot pairs. Explore both orders of dependency edit and Resume, and loss racing an
acknowledgement. Enumerate the [two possible serializations](../../tests/verification/schedules_tests.blood)
of each pair. Both actors conflict on the owner queue. Compare the pair-specific
rerun with the two explicit orders, including planted faults. Independently
specify each step’s actor, action, cancellation, reply, delivery and post-state.
An extra delivery must fail even when final state agrees. Neither order may be pruned. Validate any future reduction
against exhaustive runs before relying on it. Retain the failure identity
through shrinking and replay. Declare conflicts,
blocked and cancelled actions, deadlock detection and all bounds. Repeat
the actual queue orders, loss and deadlines in [J3](journeys.md#j3-reveal-a-clue).

For a replacement display, keep the [same number and digest](../../PROGRESS/replacement25.md)
across generations. Vary the order of the old ACK and an unrelated private
edit. Only the new ACK may confirm the replacement. Check the
[process interval](../../tests/native/replacement_ack.blood) separately.

For [owner races](storage-checks.md#one-owner) record client, invocation and
return order on a common clock, request, answer and operation key. Use
`Spec.linearizable` to ask whether the observed history admits a legal
serial order. Keep coupled campaign operations under one model key. Check
actual answers against the spec. Mark uncertain calls indeterminate and
resolve them through receipts and reopen. Still test exclusion, crashes,
sidecars, rollback and durability on the actual storage stack.

## What counts

For a qualification claim, rerun affected checks on the exact build in development and CI.
Record target, engine, source and build hashes, inputs, bounds and actual
counts. Bypass verdict caches for qualification and replay. Reject missing
cases, skips, refusals, drift and empty coverage. `Sampled` supports only
the declared sample. `Bounded` and `Unknown` leave a proof open.
A violation fails unless it is the exact expected negative control.
An unexpected timeout fails the harness even when the history admits
an indeterminate operation.

| Failure | Retain and rerun |
| --- | --- |
| Runner-generated property | Seed, original and reduced tokens, engine and exact `blood test --replay` command for each. Check which token the runner printed. |
| Library model or property | Suite, failure identity, inputs and graph path or cycle. For tape witnesses use the owning library’s replay option. Preserve the history for linearizability. |
| Schedule | Harness, bounds, tag, events, enabled sets and original and reduced choices. Replay through the deterministic harness and compare the actual failure. |
| Real process | [Manifest and replay contract](presenter-checks.md#qualification-and-replay) including fresh state, originals, shrunk actions and ordered observations. |

Keep failing cases as regressions. Store synthetic failure captures outside
[support diagnostics](diagnostics.md). Run direct integration without the
generator, including [Debug denial](diagnostic-checks.md#release-boundary).
Generated replay, deterministic J3 and [physical output](display.md) each
require their own evidence. Only test builds may include verification tools.

Next → [Gate E](gates.md) · [Evidence rules](matrix.md#evidence-rules)
