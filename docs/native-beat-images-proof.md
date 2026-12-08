# Selected session beat private images

## Implemented boundary

In an active GM session **Edit** draft, explicitly select one ordered beat,
open its **Structure & format** controls, and select an exact root or recognized
column block. The existing private note image path/picker, Prepare, Insert
before/after and URL-only Replace operations now work on that selected beat.
Captions remain editable private text leaves. Inserting or replacing adds one
existing local structural history entry; local Undo/Redo restores the note.
Preparing an image itself changes neither the note nor host state.

The image owner is the exact composite session and beat ID (including literal
historical ID bytes), selection nonce, current mounted editor/structure epochs,
host generation, package path, campaign identity and revision. Only the
selected beat receives image bindings in the current GM editor. Changing the
beat generation immediately invalidates old bindings; unrelated, stale, hidden
mode, modal, and recovery callbacks cannot install an image or rebind the old
raster to another beat. Incomplete image work blocks beat actions and whole
session submission until explicitly inserted/replaced or discarded. Retained
recovery presents private content and filename/preedit for copying, without
rendering its local raster or submitting an image mutation.

The worker still uses the private existing bounded media preparation and
renderer. There is no filesystem or arbitrary URL resolution in the renderer:
saved managed assets are hydrated and validated by the core. The focused
session batch now permits its four top-level note documents **and at most one
selected beat**. Its total 32 descriptor slots, 24 MiB encoded input, 16 million
decoded pixels, per-image and document limits are unchanged; no Presenter
render path or public asset endpoint uses this cache. Session Read mode
continues to show beat summaries; this milestone does not add a mounted beat
note image view to Read mode.

Before installing a beat image patch, the adapter materializes the exact
prepared note candidate and verifies the **whole** current session candidate
with that one note substituted, including metadata, other beats, all four
top-level note documents, links and visits. Its serialized size must fit the
16 MiB transport limit with a conservative 1 KiB envelope reserve. The owner
submission checks this limit again. Existing imported values are not silently
trimmed, rewritten, or dropped. To avoid accumulating large new local image
histories across many mounted beats, at most four beat note editors can retain
image-authoring histories within one whole-session draft (even when undone and
redo is available). A fifth explicit image Apply is refused, retaining the
prepared draft for explicit discard. No history is silently cleared merely by
selecting another beat; use the ordinary whole-session Apply or Discard
boundary. Existing per-field bounded structural history (24 MiB / 32 entries)
and unrelated note operations are not redesigned by this limit.

The entire session remains one existing `session.update` followed by explicit
campaign Save. Campaign undo/redo applies to the whole accepted session;
there is no separate beat image mutation or auto-publication. Recorded visits,
plans, exact preserved historical thread origins and unrelated sessions remain
intact, including an identical beat ID owned by a different session.

## Reproduce synthetic verification

With locked native debug build and a compatible general CLI, use new synthetic
output directories:

```sh
CAMPAIGN_HOST=/absolute/path/to/campaign \
CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native \
python apps/campaign-native/scripts/verify-beat-images.py /tmp/beat-image-normal

CAMPAIGN_HOST=/absolute/path/to/campaign \
CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native \
python apps/campaign-native/scripts/verify-beat-images.py /tmp/beat-image-recovery --recovery
```

The verifier creates a fresh synthetic package and three synthetic PNGs. Actual
Rune pointer/text input prepares a replacement, attempts the blocked other-beat
selection and owner Apply, explicitly replaces the cyan raster, verifies local
Undo (cyan) and Redo (magenta), edits the existing marked caption, inserts a
second image and edits its caption. Actual pixel samples distinguish the
different beat's green image from the selected magenta image after switching
back; no cross-owner cache is accepted. After removing only the three generated synthetic source PNGs, a fresh
native process selects the saved beat and independently renders both images
at their expected pixels. CLI
readback proves exact whole campaign (including opaque values and the other
session's identical beat ID), exact one session update, one save, and SHA-256
managed file name/content. The normal run has one campaign Undo and Redo;
the recovery run alters only the already-accepted session update response
through a test-only proxy, explicitly refreshes, shows the retained copy-only
draft, explicitly discards recovery, and saves the accepted record. Wire checks
allow discovered read-only methods and the intended owner/history/save actions,
not asset mutation, replay, visibility, navigation, or publication. The saved
paused Presenter checkpoint remains semantically unchanged and stopped with
null actual Live; stateless public NPC projection and checkpoint exclude
private text and image bytes. This is not a physical portal or live player
monitor proof.

## Verified Linux synthetic build

Exact locked default native binary and independent v26 general host held in
`apps/campaign-native/target/native-regression-beat-images/`:

- Native SHA-256: `8ef67abead0c39aa061ff71d623edaa48865811f113f380ec2456c44fc384843`
- Host SHA-256: `bc504398a4a64ac68e2d3dfbe7c71c7f9806327472e00b448982ccb19cbd5713`
- Verifier SHA-256: `e523ee0215adfbac8f2cb72673c47d889d48a2ed44db55faae42259263497a00`
- Native locked default and all-feature test configurations: 349 passed,
  zero failures, one pre-existing opt-in real-host image-job test ignored
  in each configuration. Focused actual Rune tests cover pending image
  selection/removal and owner admission, local history, stale selection
  nonce, independent fields/cache, exact compound candidate size refusal,
  and four retained (including undone) beat image histories with explicit
  fifth refusal and no lost draft. Shared State scope tests cover modal
  invalidation.
- Native locked build, format and strict all-target Clippy in default and
  all-feature configurations passed. Root headless source is unchanged
  by this native slice; the separate v27 core verification is coordinated
  independently (no concurrent root check claimed here).

Screenshots are actual synthetic Rune captures, not mockups:

- [Prepared replacement; original cyan raster and guarded beat actions](../apps/campaign-native/evidence/beat-image-prepared.png)
- [Local Undo restores original cyan raster](../apps/campaign-native/evidence/beat-image-undo.png)
- [Other beat renders independent green raster](../apps/campaign-native/evidence/beat-image-other-beat.png)
- [Back to selected beat: two magenta images and retained captions](../apps/campaign-native/evidence/beat-image-selected-back.png)
- [Fresh reopened saved package, after synthetic PNG removal](../apps/campaign-native/evidence/beat-image-reopened.png)
- [Malformed-acknowledgement retained copy-only preview](../apps/campaign-native/evidence/beat-image-recovery.png)

Both exact standalone verifier modes exited zero with complete independent CLI
readback and fresh native raster assertions:

- `/tmp/native-beat-images-exact-normal/` (1 session update, 1 campaign
  Undo, 1 Redo, 1 Save).
- `/tmp/native-beat-images-exact-recovery/` (1 accepted session update
  with synthetic malformed acknowledgement, checked refresh and explicit
  retained-draft discard, 0 campaign Undo/Redo, 1 Save). No retry or
  automatic publication.

An independent reviewer approved the implementation, scope and budget
hardening, exact normal and recovery wire/readback behavior and actual
screenshots. These are synthetic Linux development-build verification
artifacts; not full editor/widget parity, full regression batch, an optimized
release, or physical platform acceptance.
