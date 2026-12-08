# Native record artwork and party knowledge

> Follow-up: NPC artwork now participates in the [page-wide NPC artwork draft](native-npc-dossier-art-page-proof.md). The original milestone and its evidence below are historical. Location, faction and item artwork retain their independent transactions.

This increment exposes seven independent existing record artwork slots in the
Rust/Rune GM workspace: NPC GM banner, NPC player-card portrait, NPC token
artwork, location GM banner, location player-card image, faction player-card
image, and item GM image. There is no separate faction GM banner in the current
domain schema. Item artwork does not become an item public card, and no artwork
slot implicitly stages a Presenter selection.

Open an explicit slot, enter a literal path or choose a supported still image
using the native file picker, and Prepare. Preparation uses the shared bounded
media library on the serial worker and produces an untampered WebP candidate;
it makes no record or campaign mutation. Canceling a pending preparation
ignores its eventual result. Apply or Remove is a separate guarded working
record mutation, and Save is separate again. The existing record and untouched
slots/fields are exactly preserved, including notes, statblock and item-field
catalogue. Public-capable slots require clean prepared still media. Unchanged
legacy references are retained. The artwork editor currently reports accepted
or prepared state and dimensions rather than rendering full GM dossier
banner/portrait art or offering crop/fit authoring.

The adapter verifies the exact focused record, host generation, package path,
campaign identity and revision; it compares the complete immutable mutation
candidate against the typed acknowledgement and independently refreshed
record/catalogue. Uncertain or mismatched responses require reconciliation,
not replay. Dirty paths, IME composition and late detached input remain
copyable/discardable; Save and navigation cannot implicitly apply an artwork
draft. Elapsed-only heartbeat preserves valid local text focus while action
callbacks remain blocked.

NPC, location and faction dossiers also expose an explicit read of current
party classification and deliberate Mark known/unknown actions; locations
add Mark visited. Classification is distinct from map movement, actual session
visits, public content, and temporary Presenter presence. No navigation,
staging or selection implicitly classifies a record. The worker verifies exact
classification identity and revision with fresh campaign and knowledge
readbacks, compares a canonical digest of every unrelated campaign field, and
requires explicit Save. Existing saved-only Presenter behavior is unchanged.

## Reproducible verification

* `apps/campaign-native/scripts/verify-artwork-knowledge.py <new-output-dir>`:
  actual Rune GUI/file-dialog events against a real stable campaign host,
  seven independent synthetic still image fixtures, three classification
  changes, forbidden Save while prepared, explicit separate Apply and Save,
  independent CLI reopen, whole owner records, exact public projection
  allowlists. No stage/play/layer/tab mutation in the journey.
* `apps/campaign-native/scripts/verify-artwork-knowledge-x11.py <new-output-dir>`:
  actual X11 isolated virtual desktop with a window manager and pointer/type
  input. NPC private banner path, Prepare, blocked Save before Apply, explicit
  Apply and Mark known, separate Save. Independent CLI reopen confirms exact
  private notes, no portrait fallback, and stopped Live. Requires Xvfb,
  xfwm4, xdotool, ImageMagick import and native graphics support; set
  CAMPAIGN_HOST, CAMPAIGN_NATIVE_BIN, CAMPAIGN_XVFB, CAMPAIGN_XDOTOOL and
  CAMPAIGN_X11_TEST_DISPLAY as necessary.
* Native tests cover immutable editor candidates and malformed acknowledgement,
  supported slots, exact field preservation, dirty navigation/Save, stale
  host/package/target/input actions, copyable recovery, and exact retained
  session link IDs and labels (no trimming historical identity).

Evidence (synthetic only):

- [Prepared private banner](../apps/campaign-native/evidence/artwork-x11-prepared.png)
- [Explicit party classification](../apps/campaign-native/evidence/artwork-x11-knowledge-working.png)
- [Saved working record](../apps/campaign-native/evidence/artwork-x11-saved.png)
