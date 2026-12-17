# How can TypeScript puzzles stay temporary?

[Architecture](README.md) · **Accepted scope, runtime blocked.** Only the GM operates a short-lived TypeScript puzzle plugin. Opening a campaign cannot run a plugin. Propose reviewed offline bundles compiled to JavaScript before play.

## Candidate runtime

Test a dedicated sandboxed macOS helper with [WKWebView](https://github.com/WebKit/WebKit/blob/main/Source/WebKit/UIProcess/API/Cocoa/WKWebView.h) and a nonpersistent data store. The system engine limits distribution work. A bundled [Electron offscreen renderer](https://github.com/electron/electron/blob/main/docs/tutorial/offscreen-rendering.md) offers bitmap output but adds a browser distribution, Node isolation and update burden. The [legacy feasibility study](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/puzzle-runtime-feasibility.md) distinguishes native surfaces from a web runtime. Neither route demonstrates a Blood bridge. Bundle trust, quotas and helper selection remain open.

## Private play

Give the helper a disposable profile, bundled assets, public puzzle inputs and bounded GM actions only. Deny network, package paths, file pickers, navigation, clipboard, inherited handles and campaign RPC. No secret answers in the public renderer. Accept only bounded typed scene values from the private game into a trusted public template. Only the GM may stage a sanitized still for [review and publication](presenter.md#serialized-transitions). No helper or player controls Presenter. Never mirror controls or stream an advancing canvas. Pause holds output independently of game time. On exit, timeout or crash, terminate remaining helper processes and discard the profile and game state. Results require a separate GM edit. Output safety is independent of helper lifetime. [Presenter Stop](presenter.md#serialized-transitions) independently blanks player output.

## Puzzle checks

- **J3-P.1** Qualify helper confinement on a Mac with a disposable offline bundle. Keep a known private answer in the GM harness and a public clue in the template. Try each forbidden resource, direct staging and publication, malformed and oversized values, timeout and crash. Require denials, bounded failure, process and profile cleanup, and no answer or control handle in helper inputs or public output. Record bundle and helper hashes, limits, OS, permissions, attempted operations and observations. A browser API alone proves no isolation.
- **J3-P.2** With [D and H](gates.md) qualified, start with approved A paused on a [physical projector](display.md). Operate the puzzle privately. Stage one sanitized clue still. Continue the game. Require unchanged Next bytes and A until explicit reviewed Resume, then the exact reviewed still. Repeat with failure before staging, a helper crash while A is held and normal puzzle exit. Require exact A throughout those trials with the route intact, no unsolicited stage, publication, playback or campaign write. Lose display during play and require [blank recovery](presenter.md#idle-and-reconnect). Capture player video, messages, GM actions and revisions. Reopen and verify no puzzle state, auto-launch or restored player content.

If confinement or safe capture fails, block puzzles. Continuous player animation is outside this trial.

Next → [Presenter rules](presenter.md)
