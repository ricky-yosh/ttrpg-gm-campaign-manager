# Can Tear catch an unauthorized reveal?

[Architecture](README.md) · **Blocked pilot E.** Use [Anomaly Tear](https://github.com/anomalyco/tear) in development and CI only. A proposed [TypeScript model host](https://github.com/anomalyco/tear/blob/0261c0888f33ab2eee27bf56910f56ae65d57de7/web/book/src/content/docs/mbt/writing-tests.mdx) would drive external processes through a test-only adapter. Blood integration and external process replay remain unverified. Follow the [distribution exclusions](debug.md#one-named-fault) and [test the actual release artifact](diagnostic-checks.md#release-boundary).

## Reproducible trial

Design versions are fixture **clue-v1**, test **presenter-v1**, adapter **host-v1**, contract **1.0** and runner source **0261c0888f33ab2eee27bf56910f56ae65d57de7**. Use this page’s Git blob ID as the immutable fixture and test specification revision. Only the runner source is pinned today among executable dependencies. The fixture, test and adapter names identify contracts, not built artifacts. No Blood app build exists to pin. Refuse execution until an immutable run manifest fixes fixture bytes and hash, model and adapter commits and hashes, build commit and CLI/owner binary hashes, compiler, flags, Turso and binding versions, Tear binary hash, host runtime and dependency lock, OS and architecture. Never resolve “latest” during replay.

For each trial, shrink attempt and replay, create an isolated temporary package and runtime directory from that fixture. Use a 2×2 opaque sRGB test map. A is solid blue (#0000ff). B replaces only the upper-left pixel with white. Put a hidden red token under opaque blue fog at lower right and SECRET-7 in a separate private session note. Keep expected pixels in the test, outside the app. Start the real owner, launch the real CLI for agent operations and attach a test-only GM client via the same guarded JSON-RPC path as Rune. Use an instrumented player sink at the production output boundary. Record every message, decoded pixel plane and acknowledgement, including intermediate frames. Destroy processes and fixture after each run.

## Actions and oracle

Start with approved A running. Generate short sequences of four action families, varying their arguments.

- **Edit** via CLI or GM RPC, including navigation, private notes, public labels, changing dependencies and stale writes.
- **Pause** or repeat Pause.
- **Stage** A or B, including replacement and a forbidden agent RPC attempt. Check that ordinary CLI discovery omits control verbs and direct requests fail on the agent channel.
- **Reveal** via GM Resume or running Publish, varying correct, stale and missing approval and trying agent calls.

Keep an independent model of mode, approved pixels, staged choice and dependency versions. Use hand-authored expected tiny rasters and allowed envelope fields, never the production sanitizer. After each action wait for its reply and an ordered delivery fence at the sink, then compare GM-visible mode and Next status to the model and check the entire output interval. Timeouts fail the harness. Tear chooses actions, not the Blood clock, OS scheduler or database I/O. Avoid timers and sleeps.

1. Every output equals an allowed approved frame. Fail on any extra field, private byte, hidden marker, raw asset or transient unauthorized frame, even if immediately replaced.
2. During Pause every frame equals the latched one until valid Resume. Invalid transitions preserve mode and output. Successful Resume must deliver exactly the reviewed candidate, acknowledge it and clear Next. An always-blank or always-frozen implementation fails.

Require coverage of Pause → Stage B → unrelated CLI edit → successful Resume to B and Pause → Stage B → dependent edit → rejected Resume. Plant a test-only premature Stage delivery to validate detection. Retain [failure identity and replay command](https://github.com/anomalyco/tear/blob/0261c0888f33ab2eee27bf56910f56ae65d57de7/web/book/src/content/docs/mbt/failures.mdx), token, seed, original and shrunk actions, manifest, expected/actual captures and transcript. Replay on the pinned failing build, then carry the minimized trace as a regression on the fix. Rerun on covered changes after qualification.

## Using Debug for setup

**Separate proposed fault trial.** Keep the clue pilot and ordinary tests runnable without Debug. Use the tiny clue fixture for shrinking. Reserve the large copy for the [direct save test](diagnostic-checks.md#save-and-restart). Pin the seed recipe, Debug binary hash and fault plan in the run manifest.

The host prepares a fresh [Debug target](debug.md) for each trial, shrink and replay. After Pause and Stage, arm the chosen key and wait for acknowledgement. Let Tear vary a valid private note edit through the real CLI. Require one hit, rollback, unchanged snapshot, absent receipt and held A through the ordered player drain. A missing hit makes the trial incomplete.

Keep setup and hit evidence with the shrunk actions and token. [Tear’s host hooks](https://github.com/anomalyco/tear/blob/0261c0888f33ab2eee27bf56910f56ae65d57de7/web/book/src/content/docs/mbt/writing-tests.mdx?plain=1#L94-L118) and [choice tape](https://github.com/anomalyco/tear/blob/0261c0888f33ab2eee27bf56910f56ae65d57de7/web/book/src/content/docs/mbt/failures.mdx?plain=1#L194-L204) cannot restore an external database. Require repeatable setup and replay after E. An injected run cannot qualify a production build.

Next → [Real projector check](display.md) · [Stack gates](gates.md)
