# Native synthetic large-atlas X11 acceptance observation

This companion to [the headless baseline](native-large-map-baseline.md) tests
real native-window input and rendering, not merely JSON-RPC. It is **not** a
physical projector test, optimized current-branch native release, frame-rate
benchmark, agreed latency budget, or smooth sustained-gesture guarantee.

Run the scripted proof against explicit stable binaries, with a fresh output
directory (it refuses to overwrite one):

```sh
CAMPAIGN_HOST=/path/to/stable/campaign \
CAMPAIGN_NATIVE_BIN=/path/to/stable/campaign-native \
python apps/campaign-native/scripts/verify-large-atlas-x11.py /tmp/new-atlas-proof
```

Requires Python 3.11+, Pillow with XCB screenshot support, Xvfb, and xdotool.
Set `CAMPAIGN_XVFB` and `CAMPAIGN_XDOTOOL` for nonstandard binary paths. The
observed cloud run used software Vulkan (Mesa lavapipe), a private 2400×1400
Xvfb screen with no window manager, 1500×1260 GM and separate 820×800 Player
windows. Screen coordinates and a rendered ready-state color are tied to
this fixed native layout/theme. Inherited Wayland/X11 display and authorization settings are cleared before
starting and selecting the private Xvfb display. The probe creates only a private temporary
synthetic package, never opens a user-supplied package, and launches actual
native and host processes. Assertions must be enabled.

## Sources

The stable copied debug native executable came from final native source
`846c112` (session-places integration; linked the fixed pending media effort
variant, matching the eventual `42dc171` media behavior). SHA-256:
`c239e85faea5b55c8fb5b0a32cec21b156a051cb655ffa2b6c150e1de572354a`.

The main final run uses a historical optimized general-purpose CLI from exact
source `4606265caf565b13e3830faee5804d873547ebc6`, with only the media change
documented in the headless baseline (locked/offline release build, default
features disabled). SHA-256:
`decdd0d4a619a252765bb57c69b9caa23f240529c64bebfe6d21348aa707e0bf`.
This is a compatible historical host, **not** current-branch release parity.

## Observed native journey

- Use the identical 4,096 × 3,072 synthetic patterned atlas artwork from the
  headless fixture, with 256 private named landmark pins and 32 explicitly
  public labels. The headless CLI seeds and saves the fixture before the
  native application opens it; no original packages are accepted.
- Actual X11 mouse wheel input and middle-button pan change the visible GM
  canvas. Four paced wheel gestures in the final run all advanced an accepted
  camera checkpoint (an earlier rapid burst did not). The accepted camera is
  zoom 4.29981696, normalized center (0.4612386601, 0.4827727378).
- Click the actual rendered private pin 119, click its linked-location
  button, and observe the exact unique linked location ID in the real
  workspace request/ack. Back restores the map and persisted camera. No
  campaign or presentation edit occurs during the navigation.
- Stage and Play the saved atlas. The separately rendered Player window has
  16 allowed landmarks, the left terrain is visible, and the right terrain
  is fog-colored (no magenta canary). The actual WebP decoded through
  Pillow has the complete concealed half exactly opaque fog RGB
  (20, 22, 27), with the private identities and labels absent in public DTOs.
- Pause, explicitly reveal the right half and Save: the public frame
  and entire captured Player client area remain exactly held. The half
  screenshot and held-after-Save screenshot are byte-identical (SHA-256
  `71eeb9a5c1e4445e54ed1ce47c6b2f424ceec7d1fb80d208d654766e3e2af40d`).
  Next gains the full terrain and the 32 allowed markers; Resume explicitly
  displays the magenta canary and the newly allowed label in the real
  separate Player window.
- Test a second Stage and then a second Resume. A synthetic-only pass-through
  proxy forwards each request/response unmodified and delays the respective
  successful real reply by eight seconds. Stop is clicked while the reply
  is still pending. The locally visible Player window disappears before the
  delayed reply; repeated X11 visibility polls until the real queued Stop
  acknowledgement and after native ready-state adoption observe no visible
  reopening. Each path does have one internal GM-host `presentation.live`
  reply between the delayed acknowledgement and Stop; this is not a separate
  Player output. The host then acknowledges Stop and the public endpoint
  returns null. A fresh direct CLI open confirms the saved full Live/Next
  hashes and exact camera, no unintended landmark edits, and stopped/null
  public output.
- The proxy logs timings, exact synthetic workspace actions and public
  frame summaries/hashes, not image bytes. The proof explicitly distinguishes
  the host acknowledgement from native rendering/worker adoption, and does
  not automatically retry presenter commands, Save or other authoring edits.

Read the [machine-generated report](../apps/campaign-native/evidence/native-large-atlas-report.json)
from this final unassisted run. Selected actual X11 screenshots:

- [Fit GM atlas (all 256 pins)](../apps/campaign-native/evidence/native-large-atlas-gm-fit.png)
- [Zoomed/panned GM atlas, exact private pin 119 selected](../apps/campaign-native/evidence/native-large-atlas-gm-selected.png)
- [Separate Player, fog half](../apps/campaign-native/evidence/native-large-atlas-player-half.png)
- [Exact held Player after Save](../apps/campaign-native/evidence/native-large-atlas-player-held-after-save.png)
- [Separate Player, full saved atlas after Resume](../apps/campaign-native/evidence/native-large-atlas-player-full.png)
- [Local Stop while Stage reply delayed](../apps/campaign-native/evidence/native-large-atlas-stage-stop-before-ack.png)
- [Local Stop while Resume reply delayed](../apps/campaign-native/evidence/native-large-atlas-resume-stop-before-ack.png)
- [Authoritative stopped after Resume acknowledgement](../apps/campaign-native/evidence/native-large-atlas-resume-stopped-after-ack.png)

## Measured observations (one unassisted run)

Wall-clock measurements include X11 input delivery, polling and screenshot
cost; proxy wire time includes pipe and probe processing. These are single
observations in a shared, uncontrolled cloud workload, with a dev native app
and historical optimized host, **not** isolated renderer timings, percentiles,
FPS, measured physical display latency or commitments.

| Observation | Wall time |
| --- | ---: |
| Open clicked to large GM canvas observed | 6,513.43 ms |
| First wheel gesture to changed canvas | 1,131.08 ms |
| Middle-button pan (including timed pointer movements) to changed canvas | 584.67 ms |
| Pin selection to changed selection ring pixels | 426.79 ms |
| Initial Stage proxy sent→ack | 3,294.71 ms |
| Stage click to native ready-state observed | 17,150.00 ms |
| Play click to visible left player raster observed | 7,984.34 ms |
| Save proxy sent→ack | 2,241.77 ms |
| Save click to native ready-state observed | 7,796.34 ms |
| Initial Resume proxy sent→ack | 2,259.31 ms |
| Resume click to visible full player raster observed | 12,340.39 ms |
| Stop click during delayed Stage to window absence | 538.99 ms |
| Window absent before delayed Stage ack | 7,475.15 ms |
| Stop click during delayed Resume to window absence | 522.14 ms |
| Window absent before delayed Resume ack | 7,421.01 ms |

Linux `/proc/<pid>/status` process-lifetime VmHWM: native 766,292 KiB;
real CLI child 280,344 KiB. These are individual process high-water marks,
not simultaneous aggregate RSS and not GPU, Xvfb, Python or software
renderer system-memory usage.

## Separate debug timeout observation and remaining acceptance

An exploratory run used the same stable native binary but the previous
v24 dev headless host, SHA-256
`76f2af6770736b4cfc31b0c955a57338ba90da30682fc32c4f16fb4af790eb9a`
(the pre-lossless-effort optimization host used in the headless baseline).
The real second Stage itself took roughly 26.7 seconds; adding the injected
8-second reply delay exceeded the native transport's 30-second deadline.
Stop closed the Player window locally; the host response was not received,
so this run did **not** prove authoritative Stop. The native UI explicitly
retained “Output cleared • Stop unconfirmed”, blanked its preview and showed
“Host outcome uncertain … Host request timed out … No automatic retry.”
See the [debug timeout screenshot](../apps/campaign-native/evidence/native-large-atlas-debug-timeout.png).
This is a distinct assisted exploratory scenario, not the final successful
late-ack run.

The native renderer and worker adoption remain expensive at this scale even
with the optimized host, and fitted labels overlap substantially. Earlier
rapid wheel inputs did not consistently advance the camera while a workspace
checkpoint was pending; the final paced-gesture proof is functional, not a
smooth continuous-input benchmark. Current-branch optimized native+host
measurements, representative diverse images and hardware, explicit latency
and memory budgets, dense landmark label usability, sustained canvas movement
and rendering frame-time instrumentation, bounded method-specific transport
deadlines for legitimate long operations, and physical projector tests remain
open release acceptance. The proof must not be read as a blanket large-map
performance or no-timeout guarantee.

## Single-pass public raster follow-up (isolated decode probe)

The native public map decoder previously ran the strict media checkpoint
validator, then decoded the same base64 WebP a second time to obtain Rune
RGBA pixels. It now takes ownership of the checked opaque RGBA8 buffer
returned by `campaign_media::decode_player_map_raster_base64`; the previous
validation-only API delegates to that same decoder. All existing bounded
container, clean lossless WebP, actual dimensions, orientation, and opacity
checks remain. The GM source image decoder and scene validation rules are
unchanged, and the player map decoder never accepts an asset path,
original artwork or lossy/metadata fallback.

A separate pure public raster slot helper checks each frame's title and
marker metadata **before** checking its own or another already validated
slot. Reuse requires the exact data URL string, declared dimensions, map
versus scene kind, and unchanged static Rune pixel signature and size.
The helper retains no global cache; malformed/incompatible input clears
the destination or requires a new strict decode. Its reference-counted
URL and Rune pixels are intended only for fixed, nonstreaming decoded
images, never mutated in place. Rune `Pixels` itself is replaceable, so an
altered candidate's signature is defensively rejected; this is not a
license to mutate a shared handle after acceptance. The helper is isolated
and **not yet wired** into the three GM Live/Next/Player slots. The
existing renderer gets single-pass decoding per map slot; cross-slot Player
reuse must additionally wait for the independently fetched full player
endpoint to equal the accepted public Live frame.

An isolated native compact-dev test probe (immutable source `718dd4b`
with the media/maps change) used the actual half-revealed **public** synthetic
4096 × 3072 raster from the same historical optimized host and fixture as
the X11 proof. The lossless data URL is 1,274,575 bytes, SHA-256
`0b4fc392c2b7ace2b8ed6798d236ef82a797b0a0220b39b3b9a98d08d9c006e1`.
It re-created the old native double-decode path for three independent
slots, compared three independent single-pass decodes, then used one
strict decode with two exact helper reuses. The complete opaque decoded
RGBA buffers in all paths had identical SHA-256
`57564193e651471b9491f1cc2ef3bc529db16dbc6f3ae6800775cde213640015`;
both reused handles had exactly the first slot's pixel signature and
shared immutable URL reference. Hash checks were outside the timed regions.

| Three requested slots, same public raster | Decode/setup wall time |
| --- | ---: |
| Previous independent validator + second image decode per slot (six decodes) | 15,379.72 ms |
| Independent single-pass per slot (three decodes) | 6,795.01 ms |
| One strict decode, two exact slot reuses (one decode) | 1,960.20 ms |

This is one isolated synthetic software decode observation under
uncontrolled concurrent load, not a frame rendering or user-facing
latency guarantee. The reused handles share one 48 MiB RGBA8 buffer
instead of three; aggregate process/GPU memory and the benefit after
actual application integration are not established by this probe.

## Native cross-slot public raster reuse regression

The later native integration reuses static, already validated public Live/Next
pixels only for exact raster URL, dimensions, base kind and unchanged pixel
signature. It still validates every frame's metadata. The independent
`presentation.live` endpoint is queried and its complete public DTO must equal
the accepted Live frame before a player projection can reuse those pixels.
The actual player receives that endpoint, not GM status or original map art.
A mismatched endpoint or invalid raster clears output; no reuse can bypass
public validation or a held-Live boundary. Unit tests cover swapped slots,
metadata changes with identical raster bytes, and shared held pixel handles.

An actual rerun of the existing large-atlas X11 verifier against the current
stable relationship-era CLI and native reuse build passed:

- Native SHA-256 `34795c642e8fd256fb95dc708a631c03b6399d33b90fca467766de5e3eecd524`.
- CLI SHA-256 `60b1556d0ddc605c1c8a72acab81bcc884f090765868226e72d7d17602178880`.
- The initial half-revealed and paused-after-Save player screenshots were
  byte-identical, SHA-256 `71eeb9a5c1e4445e54ed1ce47c6b2f424ceec7d1fb80d208d654766e3e2af40d`.
  The held map retained 16 markers and the resumed map showed exactly 32.
- During the deliberately delayed Stage and Resume acknowledgements, actual
  local Stop closed the separate player window in 535.39 ms and 536.98 ms
  respectively, approximately 7.46 seconds before each acknowledgement.
  Both authoritative Stops were accepted, no window resurrection was
  observed, and independent fresh host readback was stopped with null live
  output.

[Report](../apps/campaign-native/evidence/native-public-raster-reuse-report.json),
[held player](../apps/campaign-native/evidence/native-public-raster-reuse-held.png),
and [GM after authoritative Stop](../apps/campaign-native/evidence/native-public-raster-reuse-stopped.png)
are from this synthetic rerun. These are actual behavioral observations on the
private X11/software-rendering environment, **not** a controlled comparison
with the earlier historical optimized CLI or a release performance guarantee.
