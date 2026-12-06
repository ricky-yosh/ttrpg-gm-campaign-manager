# Campaign Native — Rune feasibility proof

This is the first bounded native GUI slice, **not a replacement campaign
manager yet**. The app creates an in-memory synthetic campaign through an
exclusive `campaign serve` child process. It cannot open, save or modify
an existing campaign package.

- Select either synthetic NPC via `npc.get` and `presentation.npc`.
- Edit the public description locally and explicitly Apply it through
  `npc.update` with the expected revision. A draft does not change the
  committed preview; discard or apply it before switching characters.
- Open an independent native player window containing an owned, strictly
  decoded public card. Its snapshot stays unchanged while editing the GM
  selection; close it before opening another snapshot. GM-only notes are
  never supplied to that window.

The host is the only authoritative source of domain state and validation;
the proof client defines typed JSON-RPC envelopes and selected method DTOs.
The nested workspace isolates Rune and graphics dependencies from ordinary
headless core builds.

## Run and verify

From the repository root:

```sh
cargo build -p campaign-cli --locked
cargo build --manifest-path apps/campaign-native/Cargo.toml --locked
cargo test --manifest-path apps/campaign-native/Cargo.toml --locked
cargo clippy --manifest-path apps/campaign-native/Cargo.toml --locked --all-targets -- -D warnings
apps/campaign-native/target/debug/campaign-native
apps/campaign-native/scripts/verify-headless.sh
```

Set `CAMPAIGN_HOST` to the exact `campaign` executable if the root host uses
a different build directory. Set `CAMPAIGN_NATIVE_BIN` for the verification
script if the GUI uses a different target directory. The script requires
Python 3 and a functioning Rune graphics adapter (a Linux Mesa software
Vulkan ICD is sufficient). It captures screenshots and accessibility/element
trees to a temporary directory by default; pass an output directory as its
first argument to retain the artifacts somewhere specific.

Actual captured synthetic screenshots:
[GM after scripted edit](evidence/gm-edited.png),
[independent player window after scripted edit](evidence/player-edited.png),
and [actual X11 player window after pointer/keyboard edit](evidence/x11-player-edited.png).

## Explicit limits

This proof uses synchronous local IPC for small fixture operations only; the
production GUI must move potentially slow host requests and initialization off
the UI thread and handle disconnection/timeouts. The player window displays
the selected NPC's name and description, not portrait images yet. There is no
persistent workspace, rich-note editor, map UI, live presenter lifecycle,
campaign package open/save workflow or monitor-targeting proof here.
The full player publication rules must subsequently use the core's presenter
contract, not these local snapshot controls. Do not retire the existing
reference frontend on the strength of this slice.

See the [native feasibility plan](../../docs/rune-native-feasibility.md)
for subsequent acceptance gates and dependency pinning.
