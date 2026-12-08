# Native GM / Presenter workspace modes

The Rust/Rune window now has an explicit, local GM / Presenter mode
selector. GM mode keeps the record sidebar, persisted GM tabs, dockable
workspace and compact independent Presenter controls (explicit Stage saved
current record, Blank, Play/Pause/Resume/Stop). Presenter mode replaces
the GM workspace with a saved-cue sidebar and its own tabs, navigation,
framing and one explicitly labeled Live or Next preview. Source names,
tab identities and navigation metadata are GM-only, not fields in the
player window. Neither mode transition stages, selects a public cue,
starts/stops output, changes campaign records, or changes persisted GM
workspace history. Entering Presenter may refresh its separate read-only
navigation query; it performs no workspace preflush.

The saved cue catalog uses acknowledged saved NPC/location/faction,
explicitly revealed item/thread card, Scene and map identities. No
unsaved record is inferred to be an eligible saved source. Ordinary
GM edits do not mirror to the player. Stage intents bind exact package,
host generation, campaign/presentation revision, local mode generation
and selected identity. Explicit mode changes are guarded while a local
draft, IME composition, pending operation, modal or map gesture is
present; late private editor input returns to GM rather than losing or
stranding that draft.

Presenter Back/Forward/Reopen uses v25 `presentation.tabs.navigation`
and guarded `presentation.tabs.apply`. Current status and metadata are
independently verified before the action, and exact acknowledged status
and fresh navigation verified afterwards. Reopening an exact recent
destination allocates a fresh monotonic tab ID, retaining its framing.
History cursor direction, unrelated tab order and metadata are checked;
v25 deliberately does not expose a complete hidden visit list, so the
core remains authoritative for selection of the nearest eligible saved
visit. While Pause holds Live, navigation changes only Next; the
independent player endpoint is still required before publication. A
mismatched or uncertain acknowledgement cannot replay or publish a
candidate, and sticky Stop remains available independently of mode,
draft, and accepted typed checkpoint state.

## Keyboard and accessibility

The late GM key router has mode-specific tab close/reopen and visit
Back/Forward, a local mode toggle, and keyboard help generated from the
same implemented bindings. Text/IME focus, repeated keys, AltGraph,
modal/draft/busy conditions suppress shell commands. Ctrl/Cmd+W is a
tab command, not a main window close. Mode and preview choices expose
pressed toggle-button semantics; unavailable playback and stage
actions use genuine disabled buttons before build. Stop remains
available for an owned saved/uncertain output even while normal
actions are blocked. Help does not advertise unimplemented search or
layout palettes. Cross-pane pointer docking, launcher integration,
additional palettes and comprehensive accessibility certification
remain distinct work.

## Verification

Run `apps/campaign-native/scripts/verify-shell-modes-x11.py <new-output>`
with a built native application and compatible campaign host. It uses
an isolated Xvfb display, X11 window manager and dedicated AT-SPI
session/accessibility bus. Requires system Python with Gio/GLib
(python3-gi), Xvfb, xfwm4, xdotool, xprop and ImageMagick. Override
CAMPAIGN_HOST, CAMPAIGN_NATIVE_BIN, CAMPAIGN_XVFB and CAMPAIGN_XDOTOOL
when needed.

The synthetic journey checks real disabled controls, actual focused
editable field suppression, F1 Help and Escape, pressed mode controls
and explicit AT-SPI actions, no implicit mutation on either mode
transition, real keyboard Back, accessible Forward and Reopen, fresh
tab ID, exact paused Live pixels, Resume and Stop, and independent
CLI reopen of the exact saved checkpoint. This is strictly a Linux
X11 per-window accessibility proof, not a screen-reader or OS-level
isolation guarantee. OS accessibility clients able to access the GM
window can inspect GM content.

- [GM workspace](../apps/campaign-native/evidence/shell-gm-mode.png)
- [Presenter workspace](../apps/campaign-native/evidence/shell-presenter-mode.png)
- [Presenter independent history](../apps/campaign-native/evidence/shell-presenter-history.png)
- [Held player](../apps/campaign-native/evidence/shell-held-player.png)
- [Resumed player](../apps/campaign-native/evidence/shell-resumed-player.png)
