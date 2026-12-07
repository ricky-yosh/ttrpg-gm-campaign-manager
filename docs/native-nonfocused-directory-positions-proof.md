# Native independent background directory positions

The ordinary GM directory viewport now has a private position-only checkpoint
for each admitted visible active pane, without promoting the pane or mounting
a second editable record. The existing ordinary focused record editor retains
its vertical-only wrapped layout; ordinary directories use Rune's two-axis
scroll viewport. The current increment admits Characters, Sessions, Threads,
Locations, Factions and Maps directories when the focused pane itself is an
ordinary admitted directory or record editor. Up to eight mounts total
(one focused, at most seven background) are retained. This does **not** extend
to nonfocused record comparisons, the focused map camera, item catalog,
creature catalog, or other dedicated mode/viewport. Those queues need explicit
shared workspace-revision coordination before broadening this scope.

Independent per-pane latest intents retain exact host generation, campaign,
package path, campaign revision, workspace revision, GM mode, exact active
layout/pane/tab/destination, focused role and mount incarnations. Real direct
or momentum input only is admitted; restore/programmatic/clamped content
measurements cannot overwrite remembered offsets. Each queued intent is
bounded and serialized through the existing owned worker. An exact
position-only acknowledgement and independent raw readback rebase only
still-current queued scopes from its accepted prior revision; callbacks
capturing that old revision are immediately retired. No position update
changes focus, creates a navigation visit, changes saved layout, record data,
or Presenter content. An ordinary command preflushes current queued scopes
in stable order, validating each separately before its position mutation.
Known rejection restores just the rejected pane; stale scopes are explicitly
rejected, and uncertain acknowledgement fails closed without retry. Stop
retains its existing priority.

## Actual Linux X11 acceptance

`apps/campaign-native/scripts/verify-nonfocused-directory-positions-x11.py`
or the selected runner case `nonfocused-directory-positions` uses only a
synthetic private Xvfb/accessibility bus and an explicitly selected stable
native and general CLI pair. The fixture has 36 long-label Sessions and
36 long-label Characters, split into right-hand panes next to one focused
NPC. It starts a separate real player window on an explicit saved NPC card
and pauses it. The GM enters actual NPC edit mode, types a private local
note, and uses real pointer wheel input without clicking or promoting
either background pane.

- Session vertical wheel enters a deliberately delayed two-second serial
  position acknowledgement. Character vertical and Shift+wheel horizontal
  gestures both occur before that ACK arrives; they are not lost.
- The exact same original focused note accessibility object remains focused
  and accepts continued keyboard typing without reacquiring focus.
- Session remains at y240, Characters at x480/y480. A second actual
  Session Shift+wheel sets x240 independently. The measured Session image
  crop translates left by exactly 240 pixels (overlap AE0) and differs
  from the prior unshifted crop; the Character pane crop is byte-identical.
- Cancel only the private draft. GM/Presenter/GM mode transitions restore
  both background pane crops exactly (AE0). Confirm Save Layout, then
  Stop the output. A separate normal application launch with no test proxy
  restores both exact background crops again (AE0).
- Held player screenshots are pixel-identical (AE0). An independently
  reopened CLI sees unchanged whole campaign, exact saved and working
  arrangements with both positions and focus preserved, stopped Presenter
  and null Live.

The proof reconstructs the complete expected raw workspace status from the
independently read baseline for each of the three position-only writes:
one active target tab position changes, matching semantic history and
recently closed visits update their snapshots, workspace revision advances
exactly one, layoutDirty reflects the unchanged named saved arrangement.
The complete acknowledgement and independent status readback match exactly.
No record or campaign Save is sent. Other host mutations are limited to
explicit stage/play/pause/Stop, elapsed heartbeat, and the confirmed layout
Save. Actual horizontal overflow is proven for these background directory
panes, not a new record-editor horizontal layout or general camera capability.

The final strengthened verifier passed in `/tmp/nonfocus-dir-proof-final`,
with 39 successful paired host acknowledgements and measurements SHA-256
`8a703199087c58826a4827c30d7845f150044f482eb79ad55941fddeea7ac0f3`. Independently reviewed source and the actual equivalent earlier
run on the same native binary were approved; the final run additionally
asserts both gestures explicitly before the first ACK and reconstructs the
complete raw workspace transition.

Exact native SHA-256
`833a8fdb821156626404a677e4365979c89115f9c3f83957852e58dff561bedd`,
v27 host SHA-256
`cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
Root fmt, 299 locked all-feature tests (including 64 real CLI journeys)
and strict Clippy passed. Native locked default/all-feature each 384
passed plus one pre-existing opt-in ignored, strict Clippy both
configurations, fmt and locked default build all passed. Selected runner
unit tests 4/4 passed.

Actual synthetic screenshots:

- [Original split-pane directory labels](../apps/campaign-native/evidence/nonfocused-directory-initial.png)
- [Independent scrolled panes with continued dirty private note](../apps/campaign-native/evidence/nonfocused-directory-dirty.png)
- [Both actual horizontal positions](../apps/campaign-native/evidence/nonfocused-directory-horizontal.png)
- [Restored GM mode](../apps/campaign-native/evidence/nonfocused-directory-mode-restored.png)
- [Separate fresh native reopen](../apps/campaign-native/evidence/nonfocused-directory-fresh.png)
- [Unchanged held player](../apps/campaign-native/evidence/nonfocused-directory-held-player.png)

Other focused specialized queue combinations, nonfocused record comparisons
and interactive nonfocused private map camera remain separate milestones.
Physical/mixed-DPI/Wayland/other-platform acceptance is not claimed.

## Current v30 follow-up (owner draft and mode decisions)

The strict current workflow passed on the independently reviewed
`9a72789` development candidate after passive local mode/Cancel admission,
exact read-only accessibility resolution, explicit physical reveal of the
off-clip Cancel header, and one-shot physically visible mode/layout
confirmation gestures. A programmatic focus reveal had visually scrolled
the focused NPC while leaving its accepted position at zero; scrolling
back to zero before Cancel was physically verified and left the entire
accepted workspace unchanged. Dirty scroll/input assertions remain;
clean mode/reopen comparison uses identical clean paint, exact crop
geometry and zero pixel difference, not a comparison of dirty disabled
text versus clean enabled text.

Evidence: `/tmp/v30-nonfocused-layout-confirm`. Measurements SHA-256
`164225ee97da788fe050496a5987f37ffcb22042c46ed6fd735df22f455c1f40`,
raw wire SHA-256
`9b477f70b5af00879c73469641daf17d7e528bcf09277da70d6d08529f9d5174`;
native SHA-256
`5f3ff9b2594f99603c823e99d1c5e582e1cdea1e3a31b48c54a75f0b373db6f6`,
host SHA-256
`bdcb57f4221db9cbc774899cac760e2c95850242ffb659bfe2e3f46359fcee01`.
Recorded session x/y 240/240, Characters x/y 480/480, focused NPC/pane
unchanged, exact retained input, translated overlap and unaffected pane
AE=0, held player AE=0, clean mode and fresh saved-layout reopening
AE=0. Raw audit independently verifies each full status/position
transition and no unrelated mutation; actual trace has four workspace
actions (session vertical, Characters dual-axis, session horizontal,
explicit saveLayout). Bounded monotonic intermediate wheel momentum
checkpoints are permitted only with the same complete raw-state audit.

Earlier v30 failures remain preserved in `/tmp/v30-nonfocused-current`
(momentum count), `/tmp/v30-nonfocused-current-final`
and `/tmp/v30-nonfocused-cancel` (off-clip Cancel), and
`/tmp/v30-nonfocused-cancel-reveal` (instantaneous enabled assertion
during heartbeat). The final exact workflow passed; this is not a
replacement for the historical broad suite or physical platform gate.
