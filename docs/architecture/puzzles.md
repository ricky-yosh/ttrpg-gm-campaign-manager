# How do Blood puzzles stay private and temporary?

[Architecture](README.md) · [Author a package](../puzzle-authoring.md) · [GM workflow](../beta.md#run-a-private-puzzle)

**The GM chooses a puzzle and operates it privately.** The Mac helper runs one game per process. Only a separate explicit [Presenter action](presenter.md#serialized-transitions) can deliver a reviewed board. A campaign can store setups and private results. It never stores executable code or game progress.

## Beta runtime

[Nine Lanterns](../../pkg/gamelanterns/game.blood) toggles neighboring lights. [Rune Pairs](../../pkg/gamepairs/game.blood) keeps a hidden deck and reveals matching cards. Each implements [API v1](../../pkg/puzzlekit/game.blood) with its own state, a preset, typed cell presses and a public tile board. Palette colors, glyphs and grid dimensions are data. The owner and GM link the [display catalog](../../pkg/puzzle/catalog.blood). Only the [helper](../../cmd/puzzle/main.blood) and the [test probe](../../cmd/puzzleprobe/helper.blood) link the games through the [registry](../../pkg/puzzlehost/registry.blood).

Blood v0.0.19 supports workspace dependencies. Its `build --help` and `guide ffi` describe C ABI library output and a host-dependent hot-reload image. Campaign GM uses static selection at build time. It has no general plugin loader or sandbox for unreviewed source. [Registration](../../scripts/puzzles.py) checks the source layout, pins each ID and version to a namespace and digest, and generates the two sides of the catalog. A new version uses a fresh namespace, leaving earlier pins intact. Builds and tests check for drift. Reinstallation and refresh operate only on source files.

The [owner launcher](../../pkg/puzzlerun/process.c) starts the fixed `campaign-puzzle` sibling under `/usr/bin/sandbox-exec` before any game runs. Default deny limits file access to the executable, system libraries and null device. It denies dynamic code generation, arbitrary executables, forking, campaign access, network and GUI services. The helper gets an empty environment, root working directory, a dedicated socket pair on stdin/stdout and null stderr. [Startup checks](../../cmd/puzzle/darwin.c) require OS denial, parent peer identity and exactly those descriptors. Fail closed if the Mac facility, executable or checks are unavailable. No fallback runs game code in the owner. Linux supports headless campaign editing and rule tests only.

| Boundary | Enforcement |
| --- | --- |
| Startup | [Nonblocking session](../../pkg/puzzlerun/session.blood), five seconds to acknowledge the preset. Cancel works during startup. No move or Stage until ready. |
| Turns | One outstanding move, 100 ms per reply, at most 256 turns and 30 minutes of wall time. |
| Process | Four seconds of CPU time, no core or file growth. The owner samples resident memory during exchanges and ticks. The helper checks peak RSS at startup and before replies. The 96 MiB threshold is sampled, so it cannot guarantee a hard ceiling. |
| Exit | Close the private channel, terminate a remaining child and reap that PID. There is no writable game profile or resumable state. |

## Private play

1. The GM starts a preset directly or saves a [private setup](../../pkg/model/records.blood) with a local ID, name, package ID, release version, digest, preset index, clue and answer. The ordinary guarded campaign edit is available to authorized local editors. No public or shared fields are accepted. The same release can back several setups in one campaign or in separate campaigns.
2. Only the [inherited GM channel](rpc.md#trusted-gm-calls) accepts `puzzle.start`, `puzzle.press`, `puzzle.status` and `puzzle.finish`. Start accepts `{}` for classic Nine Lanterns, an installed digest and setting, or a setup ID and expected row version. The [owner](../../pkg/engine/puzzles.blood) resolves that version in its own campaign and checks the complete release pin. Unavailable setups remain readable. No implicit upgrade or launch occurs.
3. Only the digest and zero-based preset index cross the [helper boundary](../../pkg/puzzlehost/runner.blood). The [protocol](../../pkg/puzzle/game.blood) requires canonical UTF-8 JSON plus LF, with 96 bytes for initialization and 48 per move or scene, including LF. After `ready` and LF, a center press `{"turn":1,"cell":4}` returns `{"turn":1,"lights":186}` in Classic. The legacy `lights` field encodes a public board in palette order. Both peers validate bounds and sequence. A bad helper frame ends play. The GM channel separately checks the session token and previous turn.
4. **Stage puzzle still** names an exact session and turn. The owner paints a flattened RGB8 still using the trusted palette. A helper can never supply text, pixels, paths, control methods, campaign identifiers or player credentials. Local clue and answer text stay in the [GM pane](../../pkg/gmpuzzle/board.blood). Later moves cannot alter the staged pixels or Live. Review those exact pixels and explicitly Publish or Resume.
5. Finish, cancel, timeout, crash and a change to the selected setup revoke its unpromoted [Next and approval](../../pkg/presenter/owner.blood). Other setups remain independent. On a safe route the last published still stays frozen. [Safety stops](presenter.md#idle-and-reconnect) blank the player independently. Control or player loss also ends the game. Reconnecting cannot restore a frame or a game.
6. After a played turn, a deliberate Finish offers an editable result. **Save note** is a separate guarded private session edit. Discarding, closing or failing never writes a result. Reopening restores saved records only.

## Candidate runtime

A [legacy feasibility study](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/puzzle-runtime-feasibility.md) discusses browser surfaces. WKWebView and Electron remain research alternatives for browser content. Changing the runtime or admitting untrusted games would require a new isolation decision.

## Puzzle checks

- **J3-P.1** On Mac, run [resource denials](../../tests/native/sandbox.blood) under the shipping profile and [direct checks](../../tests/native/puzzle_helper.blood) against the optimized helper. Try campaign and profile files, network, RPC, extra handles, ambient state, GUI service lookup, fork, exec, direct Stage and Publish, invalid pins, malformed frames and replay. Require bounded failure, no private answer in inputs or output, clean process exit and no profile left behind. Record OS, binary and profile hashes, permissions and limits. Distinguish development probe denials from direct release checks and sampled memory from hard limits.
- **J3-P.2** Run [Classic](../../tests/native/lanterns.blood), [Rune Pairs, setup reuse and refresh](../../tests/native/puzzles.blood), [helper faults and loss](../../tests/native/puzzle_loss.blood) and the [hidden GM workflow](../../tests/gm/window.blood). Check two instances plus another campaign, exact pixels, rejection of an unreviewed or stale proof, pause, continued play, explicit Publish and Resume, revocation on setup changes, restart and an isolated private result. In the hidden GM build, [synthetic display facts](../../tests/gm/route.m) allow the mounted controls to operate a lab receiver. Check that a lease after each Review precedes the corresponding frame. Repeat Finish, timeout and crash before Stage and after Review. A healthy route holds Live without a new delivery. Player or control loss must blank.
- After [D and H](gates.md), repeat the paused reveal on a [physical projector](display.md). Film the distribution build, including route loss and rearming. Compare against separate lab captures of player messages, actions and revisions. A headless receiver or hidden Metal window cannot qualify audience safety. A failed confinement or safe-capture check blocks that configuration.

Next → [Presenter rules](presenter.md) · [Process checks](../../tests/native/README.md#mac-comparisons)
