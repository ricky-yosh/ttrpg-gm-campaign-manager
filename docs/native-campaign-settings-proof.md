# Native campaign Settings v1 — Linux interaction proof

The native GM shell now has an accessible **Settings** button adjacent to
keyboard help. It opens a local, read-only display of the accepted campaign
statblock field-set identity, not the selected NPC's statblock identity.
For exactly `dnd-5.5e` version `1`, the display names D&D 5.5e; any other
accepted ID/version is shown verbatim as unrecognized and retained. A
missing field identity is identified as unavailable, not silently defaulted.
V1 has no selector, reset, migration, custom field editor or mechanical rule
authoring. The typed DTO consumes the existing campaign inspection field;
there is no new core schema or host operation.

The settings surface is GM-only and scoped to the exact accepted host
generation, campaign/path, revision and workspace/mode generation. Explicit
Close and Escape return focus to the trigger; old callbacks and invalidated
scopes cannot open or close another surface. Dirty editor input, including
NPC description composition and map label draft/composition, takes priority.
Other local commands and stale ordinary submissions are suppressed while
open. Stop still clears the player surface immediately and takes authoritative
priority. Native window close dismisses the transient surface before its
normal dirty/Stop/deferred exit policy. Autonomous elapsed checkpoint and
existing hint timing are not intentionally stopped by reading settings.

## Verified evidence

Both independent private Linux X11/AT-SPI runs against the actual standalone
host passed with the same exact native binary:

- host SHA-256:
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`
- native SHA-256:
  `0be7ea77895e5eee21706cd482c75bcb52b5b8f965c22d9b8345bee23ab8bfaa`
- synthetic known case: `/tmp/native-settings-known`
- synthetic unknown case: `/tmp/native-settings-unknown`

Both cases seed a fresh package with an NPC tagged differently from the
campaign. The unknown case sets an explicitly synthetic already-imported
field-set tag, `PRIVATE_SETTINGS_FUTURE_DEFAULT` version 42, in the closed
temporary package's `campaign_settings` row. The ordinary host opens it
and independent CLI reads back that exact identity; no host response is
mocked. No real campaign or profile is accessed.

The actual verifier uses a private Xvfb display, private XDG/DBus/AT-SPI
session and owned host relay. It verifies:

1. F1 help opens and Escape closes independently of Settings.
2. A real typed dirty NPC description disables Settings and can be discarded
   locally; no authoring request is sent.
3. Stage, Play and Pause a separate player window; capture held pixels.
4. Open Settings through its accessible button. Assert exact label, ID and
   version, only Close and Stop action controls, no editable controls or
   selected NPC's other tag.
5. Ctrl+W, Ctrl+K, F1 and Alt+Left do not perform background commands.
   Escape and explicit Close each restore actual keyboard focus to Settings.
6. Recapture the held player: ImageMagick absolute-error pixel metric is
   exactly zero; its accessibility tree excludes private canaries, campaign
   ID/path, and the selected record's tag.
7. Stop directly from inside Settings, confirm player window is gone and one
   Stop acknowledgement, reopen Settings, and perform actual native window
   manager close (Alt+F4). The application exits normally.
8. The exact serialized campaign, workspace status and fresh-open edit history
   from independent CLI are identical before/after; stopped Presenter Live
   returns null. Each relay sent request has one successful acknowledgement.
   Only ordinary queries and setup/teardown transport (Open, Stage, Play,
   Pause, elapsed heartbeat, Stop) are present. No Settings-specific host
   command, workspace navigation or campaign authoring is sent.

The verifier is registered in the fixed regression runner as
`campaign-settings-known` and `campaign-settings-unknown`. Its two actual
direct case runs completed with exit 0. Runtime tests exercise exact identity,
stale host and modal epoch, changed accepted tag, dirty draft, mode, keyboard
focus and ordinary submission isolation plus native exit. Root compact locked
gates: fmt, all-feature tests (299 including 64 CLI journeys), strict Clippy
all passed. Nested native compact locked gates: fmt, build, default and
all-feature tests (366 passed, one opt-in ignored each), strict Clippy in
both configurations passed. Independent source review approved the completed
changes.

## Actual screenshots

- [Known D&D 5.5e display](../apps/campaign-native/evidence/settings-known.png)
- [Unrecognized imported default](../apps/campaign-native/evidence/settings-unknown.png)
- [Unchanged paused player preview](../apps/campaign-native/evidence/settings-held-player.png)

This is the Settings v1 read-only requirement, not complete compact sidebar
or mechanical statblock editor parity, physical projector, release package,
macOS or Windows verification.
