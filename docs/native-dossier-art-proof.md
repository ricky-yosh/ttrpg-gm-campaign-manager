# Native focused private dossier artwork proof

The focused ordinary GM editor shows existing accepted artwork for the
seven established slots: separate NPC banner, artistic portrait and token
artwork; location banner and scene image; faction public-card-eligible
image; item GM artwork. Each image has an accessible labelled image role.
The private display never obtains its bytes from a public card, opens a
path or fetches a remote URL. An absent image is omitted; an unsupported,
malformed or over-budget image shows an unavailable preview, without a
fallback to another slot.

The host already hydrates hash-verified managed assets into the exact
accepted owner. A bounded immutable snapshot admits only the exact two-key
still-image descriptor in each established slot and a maximum of 24 MiB
aggregate encoded input (10 MiB decoded source bytes per raster). The
shared private note decoder validates MIME and physical container, rejects
animation, bounds decoder allocation, limits dimension to 4096 and source
pixels to 4 million per image (16 million aggregate), and respects
orientation. The single owner cache retains exact slot/source equality,
host generation, campaign, package path, revision, GM mode and focused
layout/pane/tab/mount. The worker returns only private raster cache results
and never refreshes or mutates the host. An explicit asynchronous note clipboard selection takes
priority over background dossier decoding; a real serial-worker regression
ensures the callback retains admission. Focus/owner/package/mount changes
cannot display another owner's cached pixels.

The banners use a non-destructive central 4:1 crop for ordinary source
sizes, capped at 720 × 180 layout pixels. Portrait, token and other record
images preserve their intrinsic aspect ratio; none is re-encoded,
modified, or assigned as a fallback. This is static focused-editor art
display, not the full dossier layout. Adjustable stored focal positions,
persistent distinct faction GM banner and richer art layout remain
separate. No schema or public projection changes.

## Actual Linux X11 acceptance

Run `apps/campaign-native/scripts/verify-dossier-art-x11.py <output-dir>`
against explicitly selected locked native and stable general CLI binaries
using `CAMPAIGN_NATIVE_BIN` and `CAMPAIGN_HOST`. The script uses a private
Xvfb, private AT-SPI bus/config, actual labelled accessibility actions and
real X11 screenshots, synthetic fixtures only. It uses the public CLI
shared media preparer to seed eight distinct managed files and then
selects actual Rune record tabs. It checks real raster colors and banner
image accessible bounds (4:1), center-region pixels excluding border
canaries, exact owner/slot selection and no other synthetic image colors.

- The first NPC displays its three separate rasters; the second NPC
  shows only its own banner, without portrait or token fallback.
- The location has two separate rasters; faction and item each display
  their established image.
- Repeated focus, tab close, tab reopen and GM/Presenter mode transitions
  restore the exact owner and invalidate stale displays.
- Explicitly stage and play the first NPC, pause and hold its public
  portrait. Across all GM owner/mode changes, the separate real player
  window has zero changed pixels (ImageMagick AE 0) and excludes all private
  banner, token, location, faction, and item canary colors.
- Stop closes the output. Fresh independent CLI inspection equals the
  original entire campaign snapshot, all eight canonical content-hashed
  bytes remain identical, fresh Presenter is stopped with null Live. The
  logged recognized mutations are limited to opening, seven workspace
  actions and explicit stage/play/pause/Stop plus elapsed heartbeat; zero
  record/artifact edits or implicit publishing.

Final evidence `/tmp/native-dossier-art-proof-final`: 57 paired successful
host replies; measurements SHA-256
`9d67055cc2a2b7f66d6caed0e27af87ee5bb68fe2fb44cbf6ea5080ab77dd359`.
Exact native binary SHA-256
`8b3741f82d933461afc253b82be011908b2720f92708883e15c89d3e5d1c0e8d`,
v27 host SHA-256
`cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
Independent source and final actual-evidence reviewers approved. Root format,
locked all-feature tests (299 including 64 real CLI journeys), and strict
all-target/all-feature Clippy passed. Native format, default locked build,
locked all-feature and default tests each passed 376 (+ one pre-existing
opt-in ignored), and both strict all-target Clippy configurations passed
with the stable host explicitly selected. The old scripted seven-slot
artwork preparation/classification/Save verifier also passed on the
pre-clipboard-priority static-art build (SHA-256 `8f4f7420ca1b3e5a25c1e88fe6b871d6389c67b19c9d3326f84b162f976ce124`)
using the local Mesa software ICD; the initial invocation without that
ICD could not establish an adapter. No legacy code or schema changed.

The optional actual clipboard regression
`verify-note-clipboard-x11.py <output-dir> --with-dossier-art` passed on the
same final binary (`/tmp/native-note-clipboard-dossier-art-final/report.json`,
SHA-256 `bdf4fcc1303c3e3d848c0bb6f70dd9193993c16d80710e8d79419c5031d20714`). Throughout real PNG clipboard preparation, discard before
callback, prepared-draft cancellation, insert/Undo/Redo, explicit image
removal confirmation/Cancel/Undo/Redo, Save and fresh reopen after deleting
the original source files, independently measured synthetic dossier-banner
pixels remained visible alongside the appropriate note raster. All three
canonical hashed assets and exact whole-owner/untouched-owner CLI readback
passed; 23 successful acknowledgements, one NPC update and one Save,
no asset import or Presenter mutations. The two actual verifiers are
available in the selected runner as `dossier-art` and
`note-clipboard-art-bearing`; its four unit tests passed.

Actual synthetic screenshots:

- [Three distinct NPC slots](../apps/campaign-native/evidence/dossier-art-npc.png)
- [Second owner without fallback](../apps/campaign-native/evidence/dossier-art-other-npc.png)
- [Location banner and scene image](../apps/campaign-native/evidence/dossier-art-location.png)
- [Faction image](../apps/campaign-native/evidence/dossier-art-faction.png)
- [Item GM art](../apps/campaign-native/evidence/dossier-art-item.png)
- [Reopened exact NPC owner](../apps/campaign-native/evidence/dossier-art-reopened.png)
- [Held player portrait only](../apps/campaign-native/evidence/dossier-art-held-player.png)
- [Fresh reopened GM dossier art plus independently edited note](../apps/campaign-native/evidence/dossier-art-clipboard-fresh.png)
