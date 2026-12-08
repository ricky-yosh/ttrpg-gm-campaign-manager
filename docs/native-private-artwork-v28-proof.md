# Native private artwork metadata (v28)

Owner-approved separate GM-only faction banner and GM-only NPC crop
positions. Both are optional and default omitted. New artwork uses the
same managed immutable image assets. Normalized source-space anchors are
validated and require their corresponding image. The original pixels are
never recompressed or cropped on disk. NPC GM banner crop is 4:1; the
explicit GM portrait crop uses a square. The player frame uses its existing
portrait or faction image and does not receive focal coordinates or the
private faction banner.

The old native/legacy client omission preserves private metadata for an
unchanged exact image and resets the corresponding NPC anchor when the
image changes. A v28 writer may explicitly clear an anchor or private
banner with null; output omits cleared fields. An older database version
with even an explicit-null new field is rejected. Legacy adapter
reconciliation protects the stored metadata, including exact asset
identity; existing packages are only upgraded on explicit writes. Originals
and the React/Tauri reference remain untouched.

## Verification

- Root full all-feature tests: 304 (212 core, 66 public CLI journeys,
  21 media, 3 CLI, 2 diagnostic); locked format and strict Clippy passed.
  CLI confirms exact player projections unchanged, validation atomicity,
  session history and save/copy/fresh reopen; storage tests cover old
  version rejection, legacy adapter preservation/reset and historical
  copies 1–28.
- Nested native 442 default/all-feature tests each (+ one ignored), both
  strict Clippy configurations and fmt passed. Independent reviews fixed
  pre-v28 raw null presence validation and direct legacy write checks.
- Actual private virtual X11 normal sibling host, no proxy: default NPC
  center crop, canceled local crop, applied top anchor with contrasting
  pixel canaries, explicit Save, separately prepared private faction
  banner through whole-dossier Apply and Save, exact held player image
  unchanged, and fresh CLI and native readback of persisted source and
  cropped GM pixels. Synthetic packages and private XDG state only.
- Host SHA-256
  `9f7e704bee1936f2cef0b56746a2237d4bd209090201b819c3c050ddc458f196`;
  Native SHA-256
  `2d4f95644decda311205920aadb49d26bec0d4d571f1ff09bfe6bbb638855fb8`.
  Evidence: `/tmp/v28-private-artwork-proof/report.json`, SHA-256
  `8bd7ae5000781725083669a48e087c1b8098e21de3064d78f992c53151cf111d`, and screenshots
  `npc-center-default.png`, `npc-top-crop.png`,
  `faction-banner-applied.png`, `faction-held-before.png`,
  `faction-held-after.png`, `faction-fresh.png`, `npc-fresh.png`.
  Repeatable verifier: `apps/campaign-native/scripts/verify-private-artwork-x11.py`.

No physical-display, Windows/macOS, original owner-package, or optimized
release qualification is inferred from this isolated workflow.
