# Can generated actions catch an unauthorized reveal?

[Architecture](README.md) · **Gate E blocked.** Use the [Blood model](verification.md)
and a native integration test on Linux and macOS. The [process probe](../research/blood-process.md)
exercised only a short argument list with `/bin/echo`. The integrated app, model, adapter and fixture still need [qualification](gates.md).
Apply [distribution exclusions](debug.md#one-named-fault) and
[test the actual release artifact](diagnostic-checks.md#release-boundary).

## Reproducible trial

Keep fixture **clue-v1**, test **presenter-v1**, adapter contract **host-v1**
and protocol **1.0**. Pin the page’s Git blob ID for each fixture and test
specification revision. Replay historical captures only with their original blob. These names describe contracts. Pin [Blood v0.0.23 and its matching verify sources](../../tests/verification/README.md).

Refuse execution until an immutable manifest identifies fixture bytes and
hash, generator and action schema, model and adapter commits and hashes,
app commit, CLI and owner binary hashes, compiler and test runner hashes,
engine, build flags, seed, bounds, bsqlite source and storage adapter revisions, driver binary hash,
host runtime, dependency lock, OS and architecture. Pin every tool version.
Never resolve “latest” on replay.

For each trial, shrink attempt and replay, create an isolated temporary package and runtime directory from that fixture. Use a 2×2 opaque sRGB test map. A is solid blue (#0000ff). B replaces only the upper-left pixel with white. Put a hidden red token under opaque blue fog at lower right and SECRET-7 in a separate private session note. Keep expected pixels in the test, outside the app. Use a separate account state directory. Reap processes and remove trial data even on failure or cancellation. During a deliberate restart retain only that trial’s package and required evidence.

## Test channels

Use the same process controls for fixed and generated actions. Keep fixed trials runnable without the model or generator. The test launcher starts the real owner. Give only the test GM client the [trusted inherited control channel](owner.md#lifetime-and-authority) used by the Blood GM window. This headless adapter leaves actual GUI edits for the [paired GUI and CLI trials](display.md#physical-checks). Use the [trusted JSON-RPC methods](rpc.md#trusted-gm-calls) for GM controls and the ordinary data socket for ordinary edits and watch. For [private editing](rpc.md#private-editing-access) enforce both channel bindings. Launch the real CLI independently for agent edits. Check that neither an unprovisioned test client nor a CLI declaring itself GM can control output. No test role flag or authority may cross into a shipped build.

Keep production frame validation, generation checks, decode and acknowledgement logic in the test path. Substitute the route and final display only. The ordered test sink supplies synthetic routing confirmation and captures every serialized message, decoded pixel plane, local blank and acknowledgement, including intermediate frames. Exercise real candidate construction, authorization and promotion. Validate [safety signals](presenter.md#independent-blanking) separately from frame deliveries. Keep control live during generated trials. Test missed deadlines separately in J3 on the real clock. Use independent expected pixels. The sink cannot qualify Mac process isolation, OS routing or real blanking delay. Require a way to drain all earlier messages even when no output is expected. Without this ordering guarantee the pilot is blocked.

## Actions and oracle

**Still-scene v1 only.** [J3-T.5](#qualification-and-replay) adds the separate deliberate Blank action, transient samples and portrait choices in a versioned extension. Never interpret a v1 tape as coverage of these controls.

Record blank Start and an acknowledged Publish of A before generating actions. Recreate this baseline before applying any saved sequence. Generate short sequences of four action families, varying their arguments.

- **Edit** private notes, public labels and dependencies via CLI or GM RPC. Include stale writes. Vary private navigation locally in the GM adapter without a campaign write. Use fixture variants with known expected images.
- **Pause** or repeat Pause.
- **Stage** A or B, including replacement and a forbidden agent RPC attempt. Check that ordinary CLI discovery omits control verbs and direct requests fail on the agent channel.
- **Reveal** via GM Resume or running Publish, varying correct, stale and missing approval and trying agent calls. Include the no-reveal alternative, [Continue current](presenter.md#serialized-transitions), with valid and stale frame identity.

Keep an independent model of mode, approved pixels, stage identity, dependency versions and output generation. Use hand-authored expected tiny rasters and allowed envelope fields, never the production sanitizer. After each action wait for its completion and the ordered sink drain, then compare GM-visible mode and Next status to the model and check the entire output interval. Timeouts fail the harness. Synchronize on explicit completions and barriers without timers or sleeps. Neither a seed nor a tape controls OS scheduling, time or database I/O.

1. Compare the exact sequence of allowed deliveries for the current action. A previously approved image can still be wrong now. Stage and rejected commands must deliver no candidate. Fail on any extra field, private byte, hidden marker, raw asset or transient unauthorized frame, even if immediately replaced.
2. Pause holds the last published image, acknowledged before the next action here. Valid Continue current exits Pause and discards Next with no delivery. Test safety blanking separately in [J3](journeys.md#j3-reveal-a-clue). Invalid transitions preserve mode and output. Successful Resume must deliver exactly the reviewed candidate, acknowledge it and clear Next. An always-blank or always-frozen implementation fails.

## Drive real processes

Use an ordinary native test with a local `std.Tape` and test-only
`std.tape.ShrinkCursor`. Generate the entire bounded sequence from model state
before issuing the first request in it. Record draw spans per action.
Keep symbolic IDs stable across fresh fixtures and bind them to actual replies. A missing binding,
unexpected response or observation gap must never silently skip a step.
Drive the same [test channels](#test-channels) for every candidate. Keep
setup and the initial approved A outside the shrinkable sequence.

On failure lock the case, assertion, operation and offending delivery or
field class. Strictly decode each candidate with its draw limit intact.
Clear inherited spans and mark each decoded action again. Discard rejected,
over-limit or drifting tapes and require exact consumption before
running the candidate on a fresh fixture. Pass the actual consumed tape to
`record_tape` only for the same failure. Reject malformed candidates,
passes or different failures with `record_reject`. Save other defects
separately. A timeout, lost observation, missed injection or divergent
reproduction fails qualification. Keep the smallest reproducer found and
report the search budget and exhaustion. A shorter tape alone does not
establish a smaller action trace.

## Qualification and replay

The existing J3-T IDs continue to identify the same checks across the runner change.

- **J3-T.1** Qualify [gate E](gates.md) by planting premature Stage delivery in a test build. Start with removable unrelated actions. Require detection, a shorter action sequence and two fresh reproductions of the reduced trace with the same failure identity, expected pixels and offending interval. Reject a changed manifest or drifting token. Run the minimized sequence on the clean build and require a pass. Compare build manifests and allow only the declared change for the clean control. Require a separate [release check](diagnostic-checks.md#release-boundary) for distribution.
- **J3-T.2** Require generated coverage of Pause → Stage B → unrelated CLI edit → successful Resume to B and Pause → Stage B → dependent edit → rejected Resume. Include GM edits, replacement, repeat Pause, accepted and rejected Continue current, forbidden agent operations and successful running Publish. In a map variant use a private [fog change](map-edits.md) and its guarded Undo as edits. Restoring cells still leaves the old approval stale because versions advanced. Predeclare every required path. Count completed generated paths with matching observations, including denials. Report attempts, accepted and rejected trials and a trace for each required path. A missing path or zero accepted trials makes the run incomplete. Run races and channel loss separately under [J3](journeys.md#j3-reveal-a-clue).

- **J3-T.3** Proposed follow-up after E. Pin a separate [Mill Lane fixture](map-authoring-checks.md#player-artwork) and model revision. Generate propose, add shop, confirm, cancel, Undo and Redo alongside Pause, Stage and reveal. Require a stale rejection, a successful repair, preservation of an unrelated edit and refusal of stale Resume after reversal. Compare every private candidate intended for players and every delivery to the independent public fixture. Require a successful fresh reveal. Keep the original clue pilot independent.

- **J3-T.4** After E, pin [Watermill](map-art-checks.md#player-pixels) and [the ferry](record-checks.md#the-ferry-fixture) as separate variants. Generate the following paths under both running and paused output. Require completed traces for each on both targets. Use the same independent oracle and ordered drain as the clue pilot.
  - Reorder, hide, lock, move, paint over a tile edge, erase and reverse. Try a forbidden ordinary edit and a stale retry. Change a private image under transparent pixels in a paired run. Require identical public candidates and deliveries across the pair.
  - Resolve a link, revoke the requesting reader’s access and attempt a second read. In a fresh authorized run submit and replace an offer as an ordinary caller, then reject or accept it as GM. Check missing and revoked reads, stale decisions and direct writes independently. Test the GM data request here. Test actual hover and dismissal [on Mac](record-checks.md#preview-a-saved-link).
  - Require zero deliveries on edits, reads and denials. Preserve A and approval for unrelated changes. Invalidate approval on a captured change even if reversed. Reject stale promotion. Require a successful fresh Stage, Review and Publish or Resume with exactly the independently predicted pixels and no private bytes.

- **J3-T.5** After E, version the [Live Play fixture](live-checks.md), action schema, adapter and model together. Extend the one Presenter model. Keep v1 tapes unchanged. Generate public motion, cumulative reveal, private edits, cancel, duplicate release, Pause, Blank and its retries, Stop, stale samples, re-arm and portrait opt-in, change and reset. Vary receiver barriers and acknowledgement order explicitly. Require positive and denied paths, the last published plane on Pause, uninterrupted black until a fresh reviewed Publish after Blank, image-only portraits absent explicit caption approval and at most one durable release per key. Seed an out-of-region pixel and a post-fence swap separately in test builds. Shrink and replay against fresh fixtures as for J3-T.1. This cannot establish native frame timing.

Retain the original and reduced actions **and** draws, `bt1_` tokens, seed,
failure identity, exact driver invocation, manifest, expected and actual
captures, queue order and transcript. Require a driver replay entry point
which validates the suite, manifest and full draw consumption and regenerates
the recorded actions before launching. Compare the normalized trace while
retaining raw observations. Replay on the pinned failing build first. Run the
minimized trace as a regression against the fix with a separately recorded
manifest. Rerun on covered changes in development and CI.

## Using Debug for setup

**Separate proposed fault trial.** Keep the clue pilot and ordinary tests runnable without Debug. Use the tiny clue fixture for shrinking. Reserve the large copy for the [direct save test](diagnostic-checks.md#save-and-restart). Pin the seed recipe, Debug binary hash and fault plan in the run manifest.

The driver prepares a fresh [Debug target](debug.md) for each trial, shrink and replay. After Pause and Stage, arm the chosen key and wait for acknowledgement. Use Blood to vary a valid private note edit through the real CLI. Require one hit, rollback, unchanged snapshot, absent receipt and held A through the ordered player drain. Require intact Next and no change event. A missing hit makes the trial incomplete.

Keep setup, arm and hit evidence with the shrunk actions and token. Recreate
the database for every attempt. Require repeatable setup and replay after E.
An injected run cannot qualify a production build.

Next → [Real projector check](display.md) · [Stack gates](gates.md)
