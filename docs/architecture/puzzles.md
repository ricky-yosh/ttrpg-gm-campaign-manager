# How can TypeScript puzzles stay temporary?

[Architecture](README.md) · **Proposed, blocked on isolation and capture.** Start with reviewed, offline TypeScript bundles compiled to JavaScript before play. The GM alone operates them. No arbitrary campaign scripts.

Prefer a dedicated sandboxed macOS helper with [WKWebView](https://github.com/WebKit/WebKit/blob/main/Source/WebKit/UIProcess/API/Cocoa/WKWebView.h) and a nonpersistent data store. The system engine limits distribution work. A bundled [Electron offscreen renderer](https://github.com/electron/electron/blob/main/docs/tutorial/offscreen-rendering.md) offers bitmap output but adds a browser distribution, Node isolation and update burden. The [legacy feasibility study](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/puzzle-runtime-feasibility.md) distinguishes native surfaces from a web runtime. Neither route demonstrates a Blood bridge.

Give the helper a disposable profile, bundled assets, public puzzle inputs and bounded GM actions only. Deny network, package paths, file pickers, navigation, clipboard, inherited handles and campaign RPC. No secret answers in the public renderer. Accept only bounded typed scene values from the private game into a trusted public template. Stage a sanitized still through normal Presenter approval. Never mirror controls or stream an advancing canvas. Pause holds output independently of game time. Stop kills the helper and drops state. Results require a separate GM edit.

Probe one clue and one private answer offline. Attempt forbidden access, oversize output, timeout and crash. Require denial, cleanup, no leaked answer and no Live mutation. WebKit alone does not establish confinement. If isolation fails, block puzzles. Continuous player animation would require a separate publication decision.

Next → [Presenter rules](presenter.md)
