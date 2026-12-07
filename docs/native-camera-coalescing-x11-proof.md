# Native GM camera coalescing: actual X11 observation

Map camera input is a local, optimistic GM workspace preference. A 150 ms
quiet period coalesces the latest desired normalized camera; at most one
immutable camera checkpoint can be outstanding on the owned serial worker.
The compact worker request is `workspace.apply` with an exact focused tab
position (only its camera changes). Its validated acknowledgement merges only
accepted workspace metadata and never replaces the live canvas, raster, record
editor, or Presenter model. A newer local desire remains queued, including an
explicit reversal. The renderer mount is scoped by host generation, package,
campaign/revision, active layout, tab, map and unique mount epoch.

While this compact request is outstanding, the same focused map retains
wheel, magnify, middle-pan and local zoom/fit input; primary marker/placement
and display-tool gestures, other pane controls and authoritative commands are
not admitted. The next checkpoint waits until an active local gesture releases.
A known unchanged rejection restores the last accepted camera and discards
queued speculative desires without replay. An unexpected acknowledgement or
revision conflict requires explicit reconciliation and suppresses output;
transport uncertainty follows the existing fail-closed owned-host path.
Ordinary navigation/save/close may preflush the exact latest view using the
same validated write, with its own receipt. Separate recovery/pure operations
never implicitly preflush camera preferences, and sticky Stop never waits for
an unsubmitted camera checkpoint. Stop clears the local player immediately;
if a camera write was already sent, its receipt precedes authoritative Stop
and any newer camera remains queued until after Stop.

## Reproduce

```sh
CAMPAIGN_HOST=/path/to/compatible/campaign \
CAMPAIGN_NATIVE_BIN=/path/to/campaign-native \
python apps/campaign-native/scripts/verify-camera-coalescing-x11.py /tmp/new-camera-proof
```

Requires Python 3.11+, Pillow/XCB, Xvfb, xdotool and a working Rune graphics
backend. `CAMPAIGN_XVFB` and `CAMPAIGN_XDOTOOL` can select nonstandard paths.
The verifier allocates an isolated X11 display with TCP disabled and creates
only a new synthetic 400×300 atlas package. Its proxy forwards real CLI
requests/replies and deliberately delays two accepted camera receipts by
4.5 seconds. One additional camera request is rejected by the synthetic
proxy before dispatch with the known validation error shape. The trace
contains only action/timing/revision metadata for this synthetic fixture.

## Observed result

The verified native binary SHA-256 was
`ffa5966ec1ce3b185208c8320946516a5d65d3b9c493a7c47f4c40cbe81ecbc1`;
the stable v25 relationship-era CLI SHA-256 was
`60b1556d0ddc605c1c8a72acab81bcc884f090765868226e72d7d17602178880`.

- One actual wheel gesture reached 1.44× and the first real acknowledgement
  was temporarily withheld. Three additional rapid wheel gestures while that
  reply was outstanding accumulated to 4.29981696×. A real middle-button pan
  remained held across receipt adoption; the actual cropped GM atlas pixels
  before and after that receipt were byte-identical (SHA-256
  `6f3293376a681f9f916daaf49774220e425a691b1e24d6f926af788f890d39e9`).
- The completed pan submitted exactly one additional latest camera checkpoint,
  with center `(0.461238660106437, 0.4827727378250831)`. Between the first
  request and final receipt, the only host requests were those two
  `workspace.apply` operations; no map or Presenter refresh was issued.
- The speculative zoom was visibly rendered before an injected known unchanged
  rejection, then identical accepted atlas pixels were restored without a replay.
- With a real separate Player window showing the saved public view, a second
  accepted camera checkpoint reply was withheld. Actual Stop input closed
  the player in **277.79 ms**, **3,847.64 ms** before the pending camera reply.
  The player stayed absent through authoritative Stop. The latest remaining
  camera checkpoint was sent only after that Stop receipt.
- A fresh real CLI reopened the exact package: the final normalized camera
  was persisted at 2.985984×, campaign authoring and history were unchanged,
  the public checkpoint was retained unchanged and playback was stopped with
  a null independent `presentation.live` endpoint.

[Report](../apps/campaign-native/evidence/native-camera-coalescing-report.json),
[mid-pan before old receipt](../apps/campaign-native/evidence/native-camera-mid-pan-before-ack.png),
[mid-pan after old receipt](../apps/campaign-native/evidence/native-camera-mid-pan-after-ack.png),
and [GM Stop while camera reply was pending](../apps/campaign-native/evidence/native-camera-stop-before-ack.png)
are from the same actual private X11 run. The latter screenshot is GM-only
synthetic test evidence. These are pointer/ordering and correctness
observations, not a universal frame-rate, hardware or release-performance
guarantee. The separate [large-atlas run](native-large-atlas-x11-proof.md)
exercises 4096×3072 artwork and public raster validation.
