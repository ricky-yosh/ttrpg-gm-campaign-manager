# Which workspace ideas still need a decision?

[Architecture](../architecture/README.md) · **Research only.** [PR #6](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/6) recorded top command search, a quiet offscreen cue, live pinned Activity and explicit Show on Map. [Follow](../architecture/follow.md) owns that workflow and [J2-L](../architecture/journeys.md#j2-live-comparisons) checks it. Persistence across launches is still open.

The standalone panel brief and zoom addendum proposed three trials. They have no implementation or acceptance credit. Preserve the [GM boundary](../architecture/follow.md#gm-only) for any prototype.

- Compare Quiet with optional Prep and Live Session. Pin Live Session, visit Prep, then reopen. Trial restoring the chosen tool, width, visibility and filter only for that GM, Mac, campaign and epoch. Revalidate the document and pick the session afresh. Check narrow windows, Hide and Unpin. Never restore a player window or approval.
- Try one explicitly requested read-only result in space already reserved in Activity. Refuse stale results after clear, access loss or disconnect. A reply must not open a panel, reflow notes, change focus or move the camera.
- Trial **Zoom Panel / Restore Layout** by command search and shortcut. Zoom the existing Map while writing notes. Restore the same tabs, splits and unsaved sizes in that window. Verify draft, caret, selection, focus and saved layout. Check unchanged Next and projector pixels while running and paused. Pop Out creates a separate window. OS full screen changes the window itself.

[tmux](https://github.com/tmux/tmux/blob/264e7494e6f23d155054c492d4eb662b1cee8988/tmux.1#L4086-L4089) and [WezTerm](https://github.com/wezterm/wezterm/blob/e404ea204a8094a27deae186d66c922ba6bb1b72/docs/config/lua/keyassignment/TogglePaneZoomState.md?plain=1#L5-L7) provide precedents for reversible zoom. Ichor’s separate Scene focus and camera trial cannot establish Map draft or projector safety.

Source record for the standalone research outside Git, by SHA-256 prefix — `brief.md` `d10ca41e316ffe24`, `layouts.md` `1380dffd2029e6e0`, `feedback.md` `71223b9ebaac75ee`, `checks.md` `6724ece0b075c964`.

Next → [Milestones](../architecture/milestones.md) · [Physical checks](../architecture/display.md)
