# Temporary saved note-image spotlight (v30)

The private GM review selects one exact saved note image; typed source and
current campaign/Presenter revisions guard preview and confirmation. The
preview is a metadata-free still WebP under the actual player decoder limit
(4096 dimension / four million pixels); opaque sources and metadata-bearing
WebP are rejected. A separate explicit confirmation binds the exact source
and reviewed raster digest. Only the image bytes and dimensions enter the
public spotlight variant, not owner IDs/path/caption/alt/note text. No
permanent Scene, authoring edit or history operation is created.

The temporary image is independently owned in the checkpoint. Later source
changes do not rewrite or revoke it: explicitly Clear or New Presentation
to remove it. Pause holds exact Live while confirmation or Clear changes
Next; Resume publishes Next. Stop blanks the player window but retains the
checkpoint. Reopen is stopped; explicit Play restores exact frozen held
image/Next; Resume publishes cleared Next. This is not automatic publication
on startup. Base, presence and hint layers are retained separately.

## Evidence

- Root 309 tests (214 core, 69 public CLI journeys, 21 media, 3 CLI,
  2 diagnostic), format/strict Clippy. Exact source and digest,
  rejection of opaque paths/unconfirmed or forged digest, unchanged
  authoring/history, exact held/Next/Clear and restart, no Scenes, bounded
  pre-v30 raw checkpoint validation including null and legacy write/read,
  and player raster bounds verified. Independent review fixed decoder
  mismatch, version parse bounds/legacy path, and exact Live/Next/held
  acknowledgement checks.
- Native 444 default/all-feature tests each (+ one ignored), format and
  strict Clippy. Actual normal sibling host, private X11 no proxy.
  Explicit review rendered an image while player was blank/held; Confirm
  staged Next while held player pixels remained identical; Resume showed
  image, Clear while paused preserved exact held pixels, Stop/reopen/Play
  restored held image, Resume cleared. Fresh independent CLI package and
  checkpoint readbacks prove original synthetic authoring unchanged.
- Initial actual capture exposed fixed-size overflow; corrected responsive
  contained image layout, then reran with distinct four-edge border canary.
  Actual rendered image bounds were [264,93,664,393] in the player window,
  400×300 with all edges inside the viewport, exact 4:3 source aspect,
  held and restored bounds identical.
- Exact host SHA-256
  `bdcb57f4221db9cbc774899cac760e2c95850242ffb659bfe2e3f46359fcee01`;
  native SHA-256
  `a2d31773518bd1798f410cfe64ded7b1613de2806f6fbfcada9dcfc27b438598`.
  Final `/tmp/v30-note-spotlight-proof-fit/report.json` SHA-256
  `2f15caa761b9784a573e471ec24778488bed8588fc22e6ead7b5d72e980eaaba`.
  Screenshots explicit-review, confirmed-next, player-image,
  held-image-before-clear/after-clear, restored-held-image and resume-cleared.
  Initial no-fit report retained separately at `/tmp/v30-note-spotlight-proof`.
  Repeatable verifier `apps/campaign-native/scripts/verify-note-spotlight-x11.py`.

Physical projector, Wayland, original owner data and final optimized
distribution are not inferred from virtual X11 acceptance.
