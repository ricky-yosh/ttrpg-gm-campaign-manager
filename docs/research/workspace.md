# Which workspace ideas still need a decision?

[Architecture](../architecture/README.md) · **Research only.** [PR #6](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/6) recorded top command search, a quiet offscreen cue, live pinned Activity and explicit Show on Map. [Follow](../architecture/follow.md) owns that workflow and [J2-L](../architecture/journeys.md#j2-live-comparisons) checks it. Persistence across launches is still open.

The [beta starts with Follow off](../architecture/follow.md#follow-controls). The standalone brief proposed trying it on first. Compare both while typing in [J2-L.2 and J2-L.5](../architecture/journeys.md#j2-live-comparisons). The long-term default and timing remain open. Keep the following trials inside the [GM boundary](../architecture/follow.md#gm-only).

- Start Quiet. Try one optional side panel for Prep, Live Session or Activity. Pin Live Session, visit Prep temporarily, quit cleanly and reopen. Revalidate the document. Recall only the pinned tool, width, visibility and filter for that GM, Mac, campaign and epoch. Choose the session afresh. Hide and narrow windows collapse the panel. Unpin removes recall. No restored cues, player window or approvals.
- Try one explicitly requested read-only result in space already reserved in Activity. Cancel the invitation on Hide, tool switch, clear, access loss or disconnect. Never fill a hidden panel. A reply must not open a panel, reflow notes, change focus or move the camera.
- Trial **Zoom Panel / Restore Layout** via command search and a shortcut (proposed Command-Shift-Return). Only the GM can toggle the selected panel to fill the current window’s workspace. Zoom the existing Map mid-note. Restore the same tabs, splits and unsaved sizes in that window. Verify draft, caret, selection, focus and saved layout. Check unchanged Next and projector pixels while running and paused. Pop Out creates a separate window. OS full screen changes the window itself.

[tmux](https://github.com/tmux/tmux/blob/264e7494e6f23d155054c492d4eb662b1cee8988/tmux.1#L4086-L4089) and [WezTerm](https://github.com/wezterm/wezterm/blob/e404ea204a8094a27deae186d66c922ba6bb1b72/docs/config/lua/keyassignment/TogglePaneZoomState.md?plain=1#L5-L7) provide precedents for reversible zoom. Ichor’s separate Scene focus and camera trial cannot establish Map draft or projector safety.

## Standalone sources

The [audit](architecture-audit.md) used the separate `campaign-gm-panels/` folder in the shared workspace. A Git checkout alone lacks those files. To identify the same copies, run `sha256sum *.md` in that folder.

| File and passage | SHA-256 |
| --- | --- |
| `brief.md` · Zoom Panel / Restore Layout | `d10ca41e316ffe24846bed67cc549e8449935830be1e581196481fe1e75e7aca` |
| `layouts.md` · Restore safely | `1380dffd2029e6e00dd089915ef6f5ef3cf3a44a5665811598ee8719689f3f2f` |
| `feedback.md` · While the GM writes | `71223b9ebaac75eeb2636dc5b3743f6fcb7d16e97ecedfe110044401077994bd` |
| `checks.md` · Restore before the session | `6724ece0b075c9647797812fc2c435ff9a56439c7e72c9665d22fe51f19d60ca` |

Next → [Milestones](../architecture/milestones.md) · [Physical checks](../architecture/display.md)
