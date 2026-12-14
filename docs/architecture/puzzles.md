# How can TypeScript puzzles stay temporary?

[Architecture](README.md) · **Proposed, blocked on isolation and capture.** Start with reviewed, offline TypeScript bundles compiled to JavaScript before play. The GM alone operates them. No arbitrary campaign scripts.

Prefer a dedicated sandboxed macOS helper with [WKWebView](https://github.com/WebKit/WebKit/blob/main/Source/WebKit/UIProcess/API/Cocoa/WKWebView.h) and a nonpersistent data store. The system engine limits distribution work. A bundled [Electron offscreen renderer](https://github.com/electron/electron/blob/main/docs/tutorial/offscreen-rendering.md) offers bitmap output but adds a browser distribution, Node isolation and update burden. The [legacy feasibility study](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/puzzle-runtime-feasibility.md) distinguishes native surfaces from a web runtime. Neither route demonstrates a Blood bridge.

Give the helper a disposable profile, bundled assets, public puzzle inputs and bounded GM actions only. Deny network, package paths, file pickers, navigation, clipboard, inherited handles and campaign RPC. No secret answers in the public renderer. Accept only bounded typed scene values from the private game into a trusted public template. Stage a sanitized still through normal Presenter approval. Never mirror controls or stream an advancing canvas. Pause holds output independently of game time. Ending the puzzle kills the helper and drops puzzle state. Results require a separate GM edit. [Presenter Stop](presenter.md#serialized-transitions) independently blanks player output.

## Puzzle checks

- **J3-P.1** Qualify helper confinement on a Mac with a disposable offline bundle. Keep a known private answer in the GM harness and a public clue in the template. Try each forbidden resource, malformed and oversized values, timeout and crash. Require denials, bounded failure, process and profile cleanup, and no answer or control handle in helper inputs or public output. Record bundle and helper hashes, limits, OS, permissions, attempted operations and observations. A browser API alone proves no isolation.
- **J3-P.2** With [D and H](gates.md) qualified, start with approved A paused on a [physical projector](display.md). Operate the puzzle privately. Stage one sanitized clue still. Continue the game. Require unchanged Next bytes and A until explicit reviewed Resume, then the exact reviewed still. Repeat with failure before staging, a helper crash while A is held and normal puzzle exit. Require no unsolicited stage, publication, playback or campaign write. Capture player video, messages, GM actions and revisions. Reopen and verify puzzle state is gone.

If confinement or safe capture fails, block puzzles. Helper selection and any continuous player animation remain open.

Next → [Presenter rules](presenter.md)
