# Native GM command and layout palettes (E3)

The native GM shell now exposes **Search…** and a compact current-layout
button (with an unsaved-arrangement marker). They open a GM-only local
surface rather than a workspace record tab. `Ctrl+K` / `Cmd+K` opens global
search; `Ctrl+Shift+L` / `Cmd+Shift+L` opens the named-layout switcher outside
text editors. Both search fields receive focus on open. Up/Down moves the
highlight and scrolls it into view, Enter chooses the exact highlighted
result, and Escape closes the surface and hands focus back to its trigger.
The scoped key preview defers to an active IME composition, and existing
editor-owned shortcuts retain first refusal. Help is generated from the
implemented shell shortcut table.

The global command palette offers **Create new layout…** and debounces a
bounded read-only `record.search` against the current campaign revision. It
shows the first 100 active results, including typed record kinds, exact
location ancestry summaries, and truncation markers. It never opens a
record while typing; only explicit result selection invokes the existing
exact `workspace.apply` Open route. The separate Search directory retains
its richer kind/lifecycle filters and continuation controls. Palette paging
and archived results in the palette are not claimed by this slice.

The layout switcher filters saved names case-insensitively but chooses exact
layout IDs. The manager has New, separate Save changes / Save as new, Rename
active, Revert to saved, and Delete inactive layout controls. Duplicate
names fail locally with inline validation. Replacing, reverting, or deleting
names the affected layout and requires explicit confirmation. Switching away
from an unsaved named arrangement offers Save and switch, Discard and switch,
and Keep editing. Record drafts are never implicitly applied or discarded.
The manager uses existing typed workspace actions; no new core API, schema,
layout storage, or Presenter action is introduced.

The local surface is scoped to host generation, mode generation, active
package/campaign, campaign revision and workspace revision. Stale callbacks
carry exact surface epoch and query/name text; they cannot retarget a
record or layout after a change. A dismissed search result cannot remount
or navigate. Background host submissions are rejected while the palette is
active, except its own read-only query and independent existing autonomous
Presenter hint expiration/heartbeat. Stop is still available and remains
sticky; opening, filtering and closing a palette do not stage or publish.
The compact shared top-bar placement and independently persisted sidebar
mode controls remain a separate shell milestone.

## Reproduce

```sh
CAMPAIGN_HOST=/absolute/path/to/campaign \
CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native \
/usr/bin/python3 apps/campaign-native/scripts/verify-command-palette-x11.py /tmp/native-palette-proof
```

The verifier uses only a synthetic campaign and an owned host relay on
private Xvfb, private D-Bus/AT-SPI and isolated XDG directories. It invokes
actual keyboard chords, accessibility actions and focus inspection, and
captures real screenshots. It requires the Linux desktop verification
utilities described in the other native X11 proofs. The Rune Runtime unit
regression separately drives actual IME preedit/commit and Escape, verifies
presented focus, old control text isolation, and rejection of a background
submission. Unit tests cover exact duplicate-name validation, query bounds,
and stale search result handling.

## Exact final Linux evidence

Actual final private X11/AT-SPI run `/tmp/native-palette-final` passed on the
immutable default native binary SHA-256
`8bfced58e90574dcd466d3a61e39689dad8ea4dc2a714e62294921abbfa90478`
and stable v26 host
`bc504398a4a64ac68e2d3dfbe7c71c7f9806327472e00b448982ccb19cbd5713`.
The keyboard proof checks both global chords do not open a palette when
an editor has focus, help exposes implemented shortcuts, and the filtered
layout's Down/Enter chooses the exact Beta ID. Escape restores the sole
enabled, focused search trigger, with a separate sustained-focus check.
The duplicate search includes same-name NPC and North/South location
results; explicit South and North selection use their distinct exact IDs.

Thirteen exact workspace actions and their independently observed
working destination lists/dirty flags prove the Save/Discard/Keep editing
paths, saved Alpha restoration, inline duplicate Save As refusal, distinct
Gamma Save As, New Delta from the global command, Revert cancel/confirm,
Save replacement confirmation and inactive Gamma Delete cancel/confirm.
The final fresh package opens on saved Delta/North, with Default, Alpha,
Beta and Delta retained, and no record authoring mutation. Five bounded
read-only search requests and all acknowledged host methods matched the
explicit allowlist.

The actual paused player screenshot is pixel-identical through every
local palette and workspace operation (ImageMagick AE = 0). The public
AT-SPI tree excludes private GM canaries, campaign/record IDs and package
path. Sticky Stop is available from the open modal and removes the player
window. A fresh independent CLI opens the exact unchanged campaign with
stopped/null Live and exact paused Live/Next projections and selections.
The only presentation actions were the verifier's explicit Stage, Play,
Pause and Stop, plus the existing autonomous elapsed checkpoint heartbeat.

Screenshots:
- [Filtered named layouts](../apps/campaign-native/evidence/native-command-palette-layout-filter.png)
- [Duplicate-name global search and location ancestry](../apps/campaign-native/evidence/native-command-palette-duplicate-search.png)
- [Explicit unsaved-layout switch choices](../apps/campaign-native/evidence/native-command-palette-dirty-switch.png)
- [Inline duplicate layout name validation](../apps/campaign-native/evidence/native-command-palette-duplicate-name.png)
- [Unchanged held player view](../apps/campaign-native/evidence/native-command-palette-held-after.png)

This is development-build synthetic private X11 and Rune Runtime evidence,
not qualification of every command, complete screen-reader/IME platform
compatibility, an optimized release, or a physical projector.

Checks: both final native default/all-feature suites passed 346 tests with
one pre-existing opt-in test ignored in each; both denied-warning Clippy
configurations, formatting and locked default build passed. The unchanged
headless workspace passed formatting, all-feature 295 tests (including 63
CLI journeys) and strict Clippy with compact build/test profiles.

## Elapsed checkpoint focus regression

The independent-sidebar milestone introduced a genuine keyboard-focus
regression: after Escape restored Search, an ordinary elapsed checkpoint
temporarily disabled the local Search trigger while Stop remained available.
The actual diagnostic on the pinned sidebar binary observed Search as the
sole focus in frames 1–7, then Stop in frames 8–11 despite no new input.

The correction admits local palette controls only for the exact owned,
pending elapsed-only heartbeat: worker ticket, scheduler attempt, host,
campaign, path, workspace/presentation revision, and mode scope must still
match. Modal, recovery, dirty and Stop guards remain; authoritative query and
workspace actions remain blocked until the heartbeat is acknowledged. There
is no delayed refocus.

The strengthened actual X11/AT-SPI verifier deliberately holds a successful
real heartbeat acknowledgement. It observed 12 consecutive samples with
Search alone focused while the acknowledgement was withheld, local Search
and layout triggers enabled, strict GM mode control disabled and Stop
enabled. Ctrl+K reopened the palette; typing and pressing Return sent no
record search or workspace action. Escape restored Search, and all five
post-acknowledgement samples still had Search as the sole focus. The original
full 13-action workspace sequence and held-player isolation assertions passed
unchanged. All 24 heartbeat and 13 workspace acknowledgements succeeded;
the before/after held PNGs were byte-identical (SHA-256
`0ed5a045be223ed8466ab28e2503a77069ee8119c63bfc167eead665e54c0de7`).

- [Actual local palette while a heartbeat is withheld](../apps/campaign-native/evidence/native-command-palette-heartbeat.png)

Exact synthetic proof: `/tmp/palette-heartbeat-final-proof1`, native SHA-256
`d9adbe0d7e97f2842d3058808e17c81aece53167b6ea7991a6c5c2f8918d8c0d`,
v27 host SHA-256
`cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
Independent review approved source, wire, focus samples and actual pixels.
Both native suites passed 357 tests with one existing opt-in test ignored;
formatting, locked build and both strict Clippy configurations passed. The
root suite passed 299 tests including 64 CLI journeys, formatting and strict
Clippy. This individually supersedes the failed palette case from the earlier
sidebar batch; it is not a whole-batch rerun, current optimized release or
physical projector qualification.
