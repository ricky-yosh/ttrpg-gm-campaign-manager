# How can TypeScript puzzles stay temporary?

[Architecture](README.md) · **Nine Lanterns is the bundled game in the Mac beta.** Only the GM can start or play it. Opening a campaign cannot run a plugin. Full helper qualification and physical projection remain open.

## Beta runtime

The [TypeScript source](../../cmd/puzzle/lanterns.ts) is compiled to a [checked-in script](../../cmd/puzzle/bundle.blood) before play. The [Blood helper](../../cmd/puzzle/main.blood) verifies its digest before evaluating it with JavaScriptCore. The [authoring script](../../cmd/puzzle/prepare.py) needs Node 24 only to update the bundle. Changes require reviewing the script and updating the pin. There is no campaign-provided script or arbitrary plugin loader.

The [launcher](../../pkg/puzzlerun/process.c) starts a dedicated helper with a restricted macOS profile, JIT disabled and a private socket pair for bounded turns. The helper refuses an unsupported environment. The implementation relies on `/usr/bin/sandbox-exec` being available. Its inputs are game moves. The owner constructs [public stills](../../pkg/engine/puzzles.blood) independently.

The [owner session](../../pkg/puzzlerun/session.blood) allows five seconds for a nonblocking startup handshake. **Cancel** is available during startup. The GM cannot play or stage before readiness. A turn has a 100 ms response budget. A game lasts up to 256 moves or 30 minutes. The process has a four-second CPU limit and checks peak resident memory against 96 MiB at startup and on each reply. A sampled limit cannot prove a hard memory ceiling.

The [headless J3-P.2 path](../../tests/native/lanterns.blood) uses the real helper, an inherited GM channel and an ordered test receiver. Keep the [earlier observations](../../PROGRESS/log.md#beta-integration) separate from the physical and confinement trials below.

## Candidate runtime

[WKWebView](https://github.com/WebKit/WebKit/blob/main/Source/WebKit/UIProcess/API/Cocoa/WKWebView.h) with a nonpersistent data store and an [Electron offscreen renderer](https://github.com/electron/electron/blob/main/docs/tutorial/offscreen-rendering.md) remain research alternatives for browser content. The [legacy feasibility study](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/puzzle-runtime-feasibility.md) distinguishes native surfaces from a web runtime. Neither browser is a beta dependency.

## Private play

Give the helper a disposable profile, bundled assets, public puzzle inputs and bounded GM actions only. Use a dedicated, bounded puzzle channel. Deny network, package paths, file pickers, navigation, clipboard, campaign RPC and inherited handles for other services. Keep secret answers outside the public renderer. Accept only bounded typed scene values from the private game into a trusted public template.

Only the GM may stage a sanitized still for [review and publication](presenter.md#serialized-transitions). Never mirror controls or stream an advancing canvas. Neither gameplay nor the helper can refresh Next or Live. Proposed default on exit, timeout or crash is to invalidate unpublished Next from that puzzle, terminate remaining helper processes and discard the profile and game state. An already published still stays frozen on a safe route. A late helper reply cannot stage or authorize anything. Saving a result requires a separate GM edit. [Safety stops](presenter.md#idle-and-reconnect) blank independently of helper lifetime.

## Puzzle checks

- **J3-P.1** Qualify helper confinement on a Mac with a disposable offline bundle. Keep a known private answer in the GM harness and a public clue in the template. Try each forbidden resource, direct staging and publication, malformed and oversized values, timeout and crash. Require denials, bounded failure, process and profile cleanup, and no answer or control handle in helper inputs or public output. Record bundle and helper hashes, limits, OS, permissions, attempted operations and observations. A browser API alone proves no isolation.
- **J3-P.2** After [D and H](gates.md), pause on approved A on a [physical projector](display.md). The GM starts the plugin and stages a sanitized clue still. Continue playing. Require unchanged Next bytes and A until reviewed Resume, then the exact still. Finish and close. With a safe route keep that still and require no campaign write. In a separate run explicitly save a result as one guarded GM edit with no new player delivery.
  - Start each trial paused on A with empty Next. Trigger normal exit, timeout and crash separately, both before Stage and after review but before Resume. Require no usable puzzle Next, reject Resume and ignore late helper replies. With healthy routing and GM control, require A throughout, no new delivery and no result write.
  - Lose the display during play and require [blank recovery](presenter.md#idle-and-reconnect). Capture video, messages, GM actions and revisions. Reopen and verify no transient puzzle state, auto-launch or restored output. In the saved-result trial require only the intended result to persist.

If confinement or safe capture fails, block puzzles. Continuous player animation is outside this trial.

Next → [Presenter rules](presenter.md)
