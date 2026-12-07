# Native available-views hint fade

This D6 increment completes the selected visual animation of the already
implemented four-second available-views cue. It does not change core
Presenter semantics, checkpoint format, public ViewHint DTO, RPC
discovery, or the enabled category list.

## Behavior

- The independently queried `presentation.live` frame must still exactly
  match the accepted authoritative Live payload before publication. Only
  the existing closed public frame, derived public rasters/card images,
  and a reduced local visual target (no hint, monotonic deadline, or
  bounded held milliseconds) cross the typed window handle. No GM status,
  private names, IDs, fields, selectors, or host client enter the player
  window.
- A running hint stays fully visible until the last 480 ms of its existing
  roughly four-second lifetime, then fades the cue's own panel and text
  linearly. The original guarded host `TickHint` deadline and request
  remain unchanged; the display timer never writes or sends an RPC.
  It sleeps until fade start, requests bounded ~24 ms repaint cadence
  while fading, and stops requesting repaint at zero, absent or held.
- An accepted explicit Show, Resume or different Live base selection may
  renew the animation. Ordinary same-base status, composition/presence
  changes, or saved public refreshes cannot extend the earlier visual
  deadline. The default hold and render paths never invent a hint without
  one in the verified public frame.
- Accepting Pause freezes the last actually drawn cue opacity in the
  already visible player window; a repeated held receipt does not
  recompute or renew it. Staged Next remains independent. A newly opened
  paused checkpoint has no prior drawn pixels; it derives its initial
  static opacity from the existing accepted held remaining milliseconds.
  This does not claim cross-process bit-identical mid-fade checkpoint
  restoration.
- The player root applies authoritative content updates atomically; only
  the deliberate cue alpha changes gradually. There is no inherited
  default Rune entry/exit ghost when the host removes/dismisses a hint.
  Revocation/Stop, clear, placement loss and close cannot restart a queued
  local animation. The current independent player window's actually
  drawn scalar is mirrored into the GM Live preview when available, with
  no additional host request. Next and a stopped preview remain static;
  the separate actual pixel sequence below measures the player window,
  not GM preview fade pixels.

## Verification

`apps/campaign-native/scripts/verify-hint-fade-x11.py <new-evidence-dir>`
uses a fresh synthetic campaign, private Linux Xvfb/WM and accessibility
bus, real native buttons and pointer input, passive monotonic request and
acknowledgement logging, actual X11 screen-pixel sampling of the player
window and independent CLI readback. The fixed runner offers `hint-fade`.

Focused deterministic tests cover the last-480 ms timing, bounded wakes
and terminal idleness, no extension on repeated receipts, explicit
renewal, exact held prior opacity and restored hold, clear, expired/late
receipt and actual Rune render-tree inherited alpha of the cue text
without changing the base, non-focusability, held repeated receipt and
immediate removal. The actual render test initially exposed default
parent exit motion; the authoritative player root now snaps those
updates, and its final test passed.

- Exact native locked default build, format, default/all-feature suites
  **391 passed each, one existing opt-in ignored**, and both strict
  all-target Clippy passed. Root format, locked all-feature tests
  **299 including 64 real CLI journeys**, strict Clippy passed.
  Independent source and verifier review approved.
- Exact immutable native SHA-256
  `7d1a14ad831a799ce02d7f03db750d95889f74e9425763d72fcad1be1b20b6f3`;
  pinned v27 host
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
  Actual **PASS** in `/tmp/native-hint-fade-x11`; verifier SHA-256
  `79865d7e14be6a88be7b9f6b9eb702e6a5cc58857c3bfaf8f3f83bdd6dfccab0`.
  Wire SHA-256
  `558540e18c7bf00c350bb794664f9edf974a26d1861c612ecf9f3add05f9d6d5`;
  measurements SHA-256
  `be0aa4dcdc342101559926524a44df285439f70537020a1c6d89aed8fb468ffc`.
  All 57 paired request/acknowledgements succeeded.
- 45 actual RGB player-window samples at measured monotonic
  times relative to the first Show acknowledgement. The full cue's changed
  region was exactly `[566,85,952,181]` in the 1000×850 player content.
  RGB difference distance normalized to the fully displayed cue was 1.0
  through 3.446 s; 0.976 @3.546 s, 0.792 @3.631 s, 0.689 @3.702 s,
  0.488 @3.781 s, and exactly 0 @4.033 s and later. All changed pixels
  stayed in the hint region, preserving the public directory and NPC
  presence outside it. Final screenshot was pixel-identical to the
  pre-hint baseline. These are measured image distances, not claims
  about linear RGB compositing or exactly sampled animation alpha.
- Second explicit Show followed by actual Pause during the fade retained
  a partially faded cue (measured normalized pixel distance 0.05998).
  After staging Inventory as Next and waiting more than four seconds,
  held player PNGs are byte-identical SHA-256
  `d91e9df4df6d3daf5be451bbfb8126a633c816724adf0a821572e5031b91a35d`.
  Authoritative paused Live payload stayed exact, no expiry tick while
  held. Actual Resume showed fresh Inventory-emphasized cue and expired
  normally. Actual explicit Dismiss restored baseline pixels with no
  residual ghost; subsequent Show then Stop closed the independent
  window. Wire had exactly four Show, two Tick and one Dismiss layer
  requests, one Play/Pause/Next stage/Resume/Stop each plus elapsed
  heartbeats. No owner or workspace mutation occurred. Public tree and
  live endpoint excluded private canaries and identifiers; fresh CLI
  reopen read whole campaign unchanged with stopped/null Live.

- Prior composition journey `verify-presenter-layers.py` ran all five
  existing held, resumed, expired, stopped and delayed-Stop cases
  directly against the same exact immutable native/host pair and passed
  (`/tmp/native-hint-fade-prior-layers`). Runner unit tests 4/4 and
  Python syntax/scoped diff checks also passed.

## Actual synthetic screenshots

- [Full cue](../apps/campaign-native/evidence/hint-fade-full.png)
- [Fading cue](../apps/campaign-native/evidence/hint-fade-mid.png)
- [Later fade](../apps/campaign-native/evidence/hint-fade-late.png)
- [Expired cue](../apps/campaign-native/evidence/hint-fade-expired.png)
- [Held partial cue](../apps/campaign-native/evidence/hint-fade-held.png)
- [Fresh Resume cue](../apps/campaign-native/evidence/hint-fade-resumed.png)

Focused private Linux X11 window proof, not physical projector, Wayland,
Windows/macOS, entire Presenter or release qualification. No real campaign
data was used.
