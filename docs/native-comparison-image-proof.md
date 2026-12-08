# Native private comparison artwork camera

This selected E1/E2 increment provides a bounded decorative image viewer in
an active nonfocused GM comparison pane. It is not a second map editor or
tactical canvas, and it introduces no campaign schema or public projection
change.

## Behavior and boundary

- The prior independently verified immutable comparison cache must
  contain the exact active, nonarchived map record in the current GM
  layout. Its existing bounded private artwork decoder permits at most
  1,000,000 decoded pixels. A missing/over-limit/unavailable or invalid
  camera falls back to the existing static comparison treatment; it
  cannot create an interactive camera checkpoint.
- The active image renderer receives only the already-decoded immutable
  artwork pixels, finite viewport dimensions, and generic normalized
  image center/zoom. It does not receive a map record, actor/marker,
  grid/fog/route/tool/authoring or player state. The comparison card
  contains the accepted title, private image viewer, and simple wheel
  zoom / middle-drag pan instruction; no map overlay or authoring
  interaction is mounted.
- Ordinary mouse wheel zoom and middle drag move the displayed private
  image. The actual measured viewport is clipped. A local preview pan
  uses an exact down baseline and pointer claim; no-movement or canceled
  release writes nothing. Geometry change, vanished comparison or a
  stale mount invalidates the claim. An incomplete pan is canceled on
  another verified ordinary position revision; a completed released
  camera intent may survive the exact revision rebase.
- The currently focused ordinary editor/directory remains the sole
  owner. The same bounded ordinary position queue used by background
  directory/record scrolling serializes camera and scroll intents.
  Dedicated focused map/catalog queues are deliberately not mixed with
  this scope. The exact host/mode/mount/pane/layout/tab/destination/path
  and campaign/workspace revisions plus cache admission gate each
  gesture. Only `ViewPosition.camera` is changed; all other fields and
  existing focus/layout/history behavior are retained.
- Each checkpoint reconstructs the entire expected raw workspace
  transition, including matching existing history/closed visits and
  unchanged saved layout, from the independent prior status; exact
  acknowledgement and independent post-write status are required.
  Existing explicit Save Layout persists the camera for future reopen.
  A known rejection restores accepted position; an uncertain or stale
  receipt uses the existing fail-closed recovery and does not retry.
  Focused text draft, campaign authoring, player output and navigation
  remain separate.

## Verification

`apps/campaign-native/scripts/verify-comparison-image-x11.py <new-evidence-dir>`
uses only freshly generated abstract colorful rectangular artwork, two
distinct accepted same-name source records, a separate long Sessions
directory, a private focused NPC note and a held public NPC card.
It uses a private Linux Xvfb/accessibility bus, actual wheel and
middle-button pointer events, a deliberately bounded acknowledgement
hold after genuine host acceptance of the first camera request, actual
image-region screenshot comparison, and independent full raw CLI
readback. The fixed runner case is `comparison-image`.

Focused tests cover generic bounded camera math/invalid dimensions and
pointer coordinates. A real Rune runtime/host test mounts the exact
accepted image cache, exercises middle no-motion, wheel and middle pan,
then verifies exact camera-only workspace write and full independent
readback, preserving all other position fields and focus. A stale
scope or cleared comparison cache cannot remain interactive. Existing
ordinary position, stale remount, known rejection, revision rebase,
focused draft and exact raw acknowledgement tests remain passing.

## Exact verification

- Final nested native locked default build, formatting, default/all-feature
  test suites (**414 passed each, one existing opt-in ignored**) and both
  strict all-target Clippy configurations passed. Root compact format,
  locked all-feature tests (**299 including 64 actual CLI journeys**) and
  strict all-target/all-feature Clippy passed. Runner unit tests 4/4,
  Python syntax and scoped diff checks passed. Independent source,
  verifier and actual evidence reviews approved.
- Exact final immutable native SHA-256
  `d3c7b8d94e1f35cab4759d0ef31beb6ae536e8cb262c4eb71e940f7724589a1d`;
  exact stable v27 host
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
  Actual private X11 **PASS** `/tmp/native-comparison-image-x11-final2`;
  verifier SHA-256
  `918da09629908fdf612ba88aaa752e8c0660aa6b1968a79aadc7b9c8bc8ac7b5`;
  wire SHA-256
  `3891a8f585a79478fc198bf6003391a8724f4e8864ffdc0c1b04e4402fe798e1`;
  measurements SHA-256
  `3192a96e6eeadf23c37a63d4756e0cfedf9722fade5bd05ecb70f29a8f33d911`.
  All 49 paired request/reply envelopes succeeded.
- The selected private image contains the exact four decoded source
  colors; no hidden same-name full map record is fetched with map.get,
  and its distinct raster colors are not rendered. Actual no-motion and Escape-canceled middle
  drag restore initial pixels with no position request. The real wheel
  zoom changes only the private artwork placement while a focused NPC
  note is locally dirty. The first camera acknowledgement is held after
  genuine host acceptance, with no retry. A second pane directory wheel
  and completed middle drag both occur while it is held. After release,
  exactly three position-only requests succeed in order:
  image tab camera `(0.530156932428034,0.4728587608147694,2.0736)`,
  directory scroll `(0,480)`, same image tab camera
  `(0.48210903142054784,0.4314636461006275,2.0736)`.
  Both image requests retain prior scroll X17/Y39 and exact remaining
  position fields/filter; all raw expected history/layout/position
  transitions are checked against acknowledgement and independent status.
  The original focused text accessibility object remains focused,
  accepts further typing, and the explicit Cancel leaves the complete
  campaign untouched.
- The accepted image crop is identical to the final locally displayed
  pre-acknowledgement crop; after GM/Presenter mode return and explicit
  confirmed Save Layout, a separate normal native app fresh reopen
  restores the same actual image crop. Mode-restored and fresh-reopened
  image PNG SHA-256
  `1623e3cff2bd0e86f9f77d6f241f270a626a19cf7b8526e79e0b84d47b690380`
  is identical. Independent CLI fresh Open confirms exact whole
  campaign, exact saved/working layout and all intended tab positions,
  unchanged duplicate map tab, stopped/null Live. The separate held
  player PNG SHA-256
  `0a681a3dd100338897627b7aadf12578f8faeb8f2607c26bd4e5131083ca635a`
  is identical before and after. No record/asset or implicit
  presentation mutation, map-authoring controls, or token/grid/fog/
  creature queries enter this viewer journey.
- Historical attempts are retained rather than represented as passes.
  `/tmp/native-comparison-image-x11` on preliminary native
  `7bae9044e0b1b28e8f0110e886ee7d6bc40b400734a7cd2ba8e11029ab0dd887`
  passed initial image, no-motion/cancel, focused local text and first
  exact camera request; repeated full accessibility-tree traversal
  during the deliberately held ACK exceeded the bounded release
  deadline. Host closure left the draft retained/fail-closed with no
  automatic retry. Cleanup grouped viewer context arguments for strict
  Clippy and collapsed a nested conditional, without changing behavior.
  Next exact final pin `/tmp/native-comparison-image-x11-final` completed
  all three mixed effective gestures and exact position ACKs, but its
  full-tree readiness lookup timed out on the visible enabled stable
  Check Host State row. Final verifier measures exact actual bounds
  before the held interval (then independently rechecks them after),
  and uses short-circuit exact accessibility key lookup instead of
  repeatedly scanning every long directory row. Final full run passed;
  neither historical failed invocation is counted as acceptance.
  The fixed runner case is provided for subsequent selected regression
  batches.

## Actual synthetic screenshots

- [Initial bounded decorative artwork](../apps/campaign-native/evidence/comparison-image-initial.png)
- [Canceled gesture image crop](../apps/campaign-native/evidence/comparison-image-cancelled.png)
- [Actual wheel zoom during held ACK](../apps/campaign-native/evidence/comparison-image-wheel-inflight.png)
- [Mixed pan and directory scroll while ACK held](../apps/campaign-native/evidence/comparison-image-mixed-inflight.png)
- [Accepted positions with retained focused draft](../apps/campaign-native/evidence/comparison-image-accepted-dirty.png)
- [Fresh normal native reopen](../apps/campaign-native/evidence/comparison-image-fresh-reopened.png)
- [Separate unchanged held player view](../apps/campaign-native/evidence/comparison-image-held.png)

This focused synthetic Linux X11 proof is for private decorative artwork
comparison only, not nonfocused map authoring, specialized focused camera/
catalog concurrency, large-image parity, Wayland, physical display or
Windows/macOS/release qualification.

## Selected exact-pin regression follow-up

The committed `ba03d235117ee72408eb311ac1d5a0e64e7f598f` selected six-case
report `/tmp/comparison-image-selected-regressions/report.json`, SHA-256
`9be3271aa4237d35e853fce491e0b1efee89333f23c7eb43cc7fd1a612e96ec2`,
completed with three passes and three failures on the same exact
native `d3c7b8d94e1f35cab4759d0ef31beb6ae536e8cb262c4eb71e940f7724589a1d`
and v27 host `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
Visible records 86.64s, comparison record positions 43.75s and docking
35.92s passed. The original failed cases and evidence are retained:

- **Nonfocused-directory-positions, 14.64s:** the harness latched the
  first positive Session horizontal acknowledgement X235/Y240 before
  the final momentum acknowledgement X240/Y240. Independent audit
  reconstructed all four exact raw position-only transitions and
  status brackets, including Session (0,240), Characters (480,480),
  Session (235,240), Session (240,240). Original overlap failed at
  X235. At the actual final X240, independent image comparison
  showed exact translated pixels except one session-row hover fade
  (y594–617 in the representative 1900×1700 screenshot; dominant
  background color delta only two per channel), and exact unchanged
  neighboring Characters region. The original invocation did not
  finish its full workflow.
- **Comparison-image, 25.84s:** all three expected exact camera/scroll
  transitions succeeded with the same numeric camera values as the
  direct successful proof; mode-restored and accepted-read art crops
  had identical dimensions (770×401), but differed in 5,402 pixels
  with maximum one channel step and best alignment at zero pixel
  shift. This exact-pixel intermittent remount/rounding failure is
  not counted as a pass or silently converted to a tolerance.
- **Record-editor-view-positions, 27.04s:** earlier exact saved offsets
  and Back/Forward operations had succeeded; the purported after-mode
  screenshot was actually still Presenter mode. The harness had
  used one fixed sleep after its GM mode click and had not observed
  the selected control or returned focused pane. No record-position
  crop could legitimately be compared in that screenshot.

A scoped **verifier-only** correction retained strict raw and pixel
assertions. Directory verification now waits for the latest completed
independent status/acknowledgement and a bounded quiet interval, permits
only bounded monotonically advancing intermediate horizontal writes to
the same exact Session tab and independently audits each complete raw
transition. It moves the pointer outside the pane and compares complete
translated overlap and other-pane pixels without RGB tolerance.
Record-editor mode gestures synchronize just after a real elapsed
checkpoint acknowledgement and require actual selected-state and returned
focused NPC controls, one admitted action each. Decorative art remount
and fresh-reopen comparisons permit bounded repeat captures but require
the exact same full RGB crop (no tolerance). These capture helpers retain
later named retries; if a later attempt is selected, it replaces the
canonical screenshot. No repeat captures were needed by either corrected
directory or image direct exact comparison in the final report.

The corrected focused report
`/tmp/comparison-image-focused-strict-rerun/report.json`, SHA-256
`d5321e055ebeeceedc7aca794d8a8dd34e000c3ca8e2eadb797d582e7bdb6f92`,
completed **3/3 PASS**, same immutable binary pair and dirty verifier
checkout based on `ba03d23`, with no pinned binary/tracked-verifier
drift:

- Nonfocused-directory-positions 26.44s, 40/40 paired successful replies,
  final Session (240,240), Characters (480,480), three exact positions
  plus confirmed SaveLayout. Full translated overlap, unaffected other
  pane, mode/fresh reopen and held player pixels all exact.
- Comparison-image 38.38s, 48/48 paired successful replies, exact
  three mixed camera/scroll position transitions and one confirmed
  SaveLayout, preserved focused draft and held player, exact first
  sampled mode-restored and fresh-reopened artwork crops.
- Record-editor-view-positions 51.03s, 93/93 paired successful replies,
  16 workspace actions; actual selected Presenter/GM mode return,
  exact NPC/session/thread offsets and mode/history/reopen/dock/layout
  restoration, retained actual dirty draft, unchanged held player
  pixels, full fresh CLI and position transition assertions.

Independent source/verifier/evidence review approved the scoped correction.
The original historical six-case batch was not rerun as a whole. The
focused pass on the same pins resolves the three selected follow-up
checks, not all platform rendering reproducibility or release gates.
No native source changed in the verifier-only follow-up.
