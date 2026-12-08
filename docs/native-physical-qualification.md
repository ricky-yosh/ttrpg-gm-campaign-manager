# Native release qualification on the actual presentation host

**Status: NOT-TESTABLE in the current cloud workspace.** A private X11
virtual display validates actual Rune input, rendering and process/window
behavior, but is not evidence of a physically connected projector, mixed-DPI
monitor, unplug/reconnect, or the user's Linux desktop configuration. The
owner has selected Linux first; Windows and macOS are separate later gates.
The [macOS engineering build preparation](native-macos-preparation.md)
requires a native host and is not platform qualification.

## Preparation and preservation

- Identify the exact approved optimized native/host executable pair and
  staged manifest; verify checksums before and after the run. Do not install
  a development diagnostics binary or point the GUI at a development fixture.
- Use a new synthetic campaign package with distinct private GM canaries,
  public cue artwork, two fictional character records, and a neutral map.
- For representative original-package compatibility, obtain an independently
  backed-up **copy** from the owner. Compare initial and final raw records,
  managed asset hashes, workspaces and held presentation checkpoints. Never
  open or migrate the sole original package, or overwrite the backup.
- Record distribution/version, desktop/compositor, display server (X11 or
  Wayland), GPU/driver, screen count, resolutions and scale factors; record
  intended projector identity without exposing private campaign data.

### Copy-only backend compatibility check

On a closed independently verified backup, use the exact optimized staged
host and a scratch parent outside every campaign package:

```sh
python scripts/verify-campaign-backup-copy.py \
  --host /path/to/approved/stage/campaign \
  --verified-backup /path/to/verified-copy.campaign \
  --confirm-verified-backup
```

The source package is never opened by the host. The verifier copies its tree,
hashes every original file and relative path, opens only the disposable
working copy, explicitly saves (including migration), performs Save Copy,
moves that copy and independently reopens it. It compares complete typed
campaign, workspace and stopped Presenter state digests, referenced managed
asset bytes and unchanged source bytes/paths before and after. Evidence
contains only digests/counts, not private records. It fails closed on links,
unexpected source changes or host failures. These typed comparisons cannot
detect unknown legacy raw database fields omitted by the model before the
initial read; independently inspect legacy raw fields/records where needed,
compare actual GUI workflows on copies, and retain the backup. A synthetic
asset-bearing v30 package passed using the consolidation stage; no
representative owner campaign has been supplied or qualified.

## Required physical acceptance

| Check | Pass criterion | Current evidence |
|---|---|---|
| Separate GM and player windows | Real independent OS windows; exact target projector selection; no GM panels or private canaries on player display. | Virtual Linux X11 only; physical open. |
| Fullscreen and monitor placement | Actual output fills selected physical projector, not an adjacent display; changing mixed DPI does not crop or relocate the held cue. | Open. |
| Disconnect / reconnect / placement loss | Physical projector disconnect does not accidentally publish onto unrelated monitor; sticky Stop or indicated safe placement failure; explicit re-selection required. | Virtual-placement proof only; physical open. |
| Live / Next / Pause / Resume | Stage a different public cue; Pause holds the exact old visual while Next is reviewed; Resume publishes deliberately; GM edits and ordinary navigation do not change held output. | Current synthetic exact held pixel evidence; hardware open. |
| Temporary note-image spotlight | Saved image selected privately and previewed/confirmed; held frame unchanged while paused; Resume displays reviewed image; Clear and Resume restore base; no permanent Scene, source caption or private ID exposed. | Current exact synthetic spotlight proof; hardware open. |
| Stop, OS window close and restart | Stop clears player output immediately, physical window close ends presentation, reopen restores stopped checkpoint without automatic public output; explicit Play restores authorized held cue. | Current synthetic lifecycle proofs; physical open. |
| Keyboard and accessibility | Actual keyboard routing, local text Undo, deliberate Save and record navigation; screen reader announces controls and valid focus; verify representative IME composition and scaling. | Native AT-SPI/keyboard synthetic scope; physical host and real IME open. |
| Native dialogs and associations | Open/Save/Save Copy/Image picker and cancellation on selected desktop; installer/default association and package launch verified only on copies. | Historical Linux virtual/dialog proofs; final installation/Wayland open. |
| Large neutral artwork and UI responsiveness | Observe loading, pan/zoom, visible grid, private marker selection and bounded image preparation on actual target GPU/driver; record timing and memory against documented budgets. | Bounded synthetic proofs; representative release hardware open. |

Before running the checklist, record candidate source revision, exact
host/native SHA-256 hashes, package-copy identity, tester, date, OS, GPU/driver,
monitor identities and scale factors. For each row record PASS / FAIL /
NOT-TESTABLE, exact steps, screenshot/log references and measured values if
applicable. Keep owner records and any private canaries out of shared evidence;
use synthetic content for screenshots.

Capture timestamped screenshots or a recording of synthetic player frames,
log exact relevant receipts and saved readbacks, and mark each check PASS,
FAIL or NOT-TESTABLE. Do not infer platform qualification from the staged
binary's existence or from virtual screenshots.

This does not authorize public distribution. Third-party notices, exact
source obligations, installation/signing/update policy, representative data
compatibility, current optimized packaging and all approved functional gaps
remain separate gates in [cutover readiness](native-cutover-readiness.md).
