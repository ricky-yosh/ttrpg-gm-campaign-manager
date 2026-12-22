# Can Tear catch an unauthorized reveal?

[Architecture](README.md) · **Blocked pilot E.** Use [Anomaly Tear](https://github.com/anomalyco/tear) in development and CI only. A proposed [TypeScript model host](https://github.com/anomalyco/tear/blob/0261c0888f33ab2eee27bf56910f56ae65d57de7/web/book/src/content/docs/mbt/writing-tests.mdx) would drive external processes through a test-only adapter. Blood integration and external process replay remain unverified. Follow the [distribution exclusions](debug.md#one-named-fault) and [test the actual release artifact](diagnostic-checks.md#release-boundary).

## Reproducible trial

Design versions are fixture **clue-v1**, test **presenter-v1**, adapter **host-v1**, contract **1.0** and runner source **0261c0888f33ab2eee27bf56910f56ae65d57de7**. Use this page’s Git blob ID as the immutable fixture and test specification revision. Only the runner source is pinned today among executable dependencies. The fixture, test and adapter names identify contracts, not built artifacts. No Blood app build exists to pin. Refuse execution until an immutable run manifest fixes fixture bytes and hash, model and adapter commits and hashes, build commit and CLI/owner binary hashes, compiler, flags, Turso and binding versions, Tear binary hash, host runtime and dependency lock, OS and architecture. Never resolve “latest” during replay.

For each trial, shrink attempt and replay, create an isolated temporary package and runtime directory from that fixture. Use a 2×2 opaque sRGB test map. A is solid blue (#0000ff). B replaces only the upper-left pixel with white. Put a hidden red token under opaque blue fog at lower right and SECRET-7 in a separate private session note. Keep expected pixels in the test, outside the app. Destroy processes and fixture after each run.

## Test channels

The test launcher starts the real owner. Give only the test GM client the [trusted inherited control channel](owner.md#lifetime-and-authority) used by Rune. Use the [trusted JSON-RPC methods](rpc.md#trusted-gm-calls) for GM controls and the ordinary data socket for edits and watch. Launch the real CLI independently for agent edits. Check that neither an unprovisioned test client nor a CLI declaring itself GM can control output. No test role flag or authority may cross into a shipped build.

Keep production frame validation, generation checks, decode and acknowledgement logic in the test path. Substitute the route and final display only. The ordered test sink supplies synthetic routing confirmation and captures every serialized message, decoded pixel plane, local blank and acknowledgement, including intermediate frames. Exercise real candidate construction, authorization and promotion. Validate [safety signals](presenter.md#independent-blanking) separately from frame deliveries. Keep control live during generated trials. Test missed deadlines separately in J3 on the real clock. Use independent expected pixels. The sink cannot qualify Mac process isolation, OS routing or real blanking delay. Require a way to drain all earlier messages even when no output is expected. Without this ordering guarantee the pilot is blocked.

## Actions and oracle

Record blank Start and an acknowledged Publish of A before generating actions. Generate short sequences of four action families, varying their arguments.

- **Edit** private notes, public labels and dependencies via CLI or GM RPC. Include stale writes. Vary private navigation locally in the GM adapter without a campaign write. Use fixture variants with known expected images.
- **Pause** or repeat Pause.
- **Stage** A or B, including replacement and a forbidden agent RPC attempt. Check that ordinary CLI discovery omits control verbs and direct requests fail on the agent channel.
- **Reveal** via GM Resume or running Publish, varying correct, stale and missing approval and trying agent calls. Include the no-reveal alternative, [Continue current](presenter.md#serialized-transitions), with valid and stale frame identity.

Keep an independent model of mode, approved pixels, stage identity, dependency versions and output generation. Use hand-authored expected tiny rasters and allowed envelope fields, never the production sanitizer. After each action wait for its completion and the ordered sink drain, then compare GM-visible mode and Next status to the model and check the entire output interval. Timeouts fail the harness. Tear chooses actions, not the Blood clock, OS scheduler or database I/O. Avoid timers and sleeps.

1. Compare the exact sequence of allowed deliveries for the current action. A previously approved image can still be wrong now. Stage and rejected commands must deliver no candidate. Fail on any extra field, private byte, hidden marker, raw asset or transient unauthorized frame, even if immediately replaced.
2. Pause holds the latched image. Valid Continue current exits Pause and discards Next with no delivery. Test safety blanking separately in [J3](journeys.md#j3-reveal-a-clue). Invalid transitions preserve mode and output. Successful Resume must deliver exactly the reviewed candidate, acknowledge it and clear Next. An always-blank or always-frozen implementation fails.

## Qualification and replay

- **J3-T.1** Qualify [gate E](gates.md) by planting premature Stage delivery in a test build. Require detection, shrinking and two fresh reproductions with the same failure identity. Run the minimized sequence on the clean build and require a pass. Compare build manifests. Require a separate [release check](diagnostic-checks.md#release-boundary) for distribution.
- **J3-T.2** Require generated coverage of Pause → Stage B → unrelated CLI edit → successful Resume to B and Pause → Stage B → dependent edit → rejected Resume. Include GM edits, replacement, repeat Pause, accepted and rejected Continue current, forbidden agent operations and successful running Publish. In a map variant use a [fog change](map-edits.md) and its guarded Undo as edits. Restoring cells still leaves the old approval stale because versions advanced. A run missing required paths is incomplete. Run races and channel loss separately under [J3](journeys.md#j3-reveal-a-clue).

- **J3-T.3** Proposed follow-up after E. Pin a separate [Mill Lane fixture](map-authoring-checks.md#player-artwork) and model revision. Generate propose, add shop, confirm, cancel, Undo and Redo alongside Pause, Stage and reveal. Require a stale rejection, a successful repair, preservation of an unrelated edit and refusal of stale Resume after reversal. Compare every private candidate intended for players and every delivery to the independent public fixture. Require a successful fresh reveal. Keep the original clue pilot independent.

Retain [failure identity and replay command](https://github.com/anomalyco/tear/blob/0261c0888f33ab2eee27bf56910f56ae65d57de7/web/book/src/content/docs/mbt/failures.mdx), token, seed, original and shrunk actions, manifest, expected/actual captures and transcript. Replay on the pinned failing build, then carry the minimized trace as a regression on the fix. Rerun on covered changes after qualification.

## Using Debug for setup

**Separate proposed fault trial.** Keep the clue pilot and ordinary tests runnable without Debug. Use the tiny clue fixture for shrinking. Reserve the large copy for the [direct save test](diagnostic-checks.md#save-and-restart). Pin the seed recipe, Debug binary hash and fault plan in the run manifest.

The host prepares a fresh [Debug target](debug.md) for each trial, shrink and replay. After Pause and Stage, arm the chosen key and wait for acknowledgement. Let Tear vary a valid private note edit through the real CLI. Require one hit, rollback, unchanged snapshot, absent receipt and held A through the ordered player drain. A missing hit makes the trial incomplete.

Keep setup and hit evidence with the shrunk actions and token. [Tear’s host hooks](https://github.com/anomalyco/tear/blob/0261c0888f33ab2eee27bf56910f56ae65d57de7/web/book/src/content/docs/mbt/writing-tests.mdx?plain=1#L94-L118) and [choice tape](https://github.com/anomalyco/tear/blob/0261c0888f33ab2eee27bf56910f56ae65d57de7/web/book/src/content/docs/mbt/failures.mdx?plain=1#L194-L204) cannot restore an external database. Require repeatable setup and replay after E. An injected run cannot qualify a production build.

Next → [Real projector check](display.md) · [Stack gates](gates.md)
