# Native NPC dossier read/edit page proof

This focused milestone changes the native Rune GM NPC page, not the legacy
React/Tauri app, campaign schema, or Presenter projection allowlist.

> Follow-up: [page-wide NPC artwork draft](native-npc-dossier-art-page-proof.md) supersedes this milestone’s separate NPC-artwork transaction limitation. The historical evidence below remains unchanged.

## Behavior

- Opening/focusing a current active accepted NPC starts in read mode. Explicit
  **Edit NPC** enters the local combined owner draft; ordinary description,
  private rich notes, private narrative and supported tagged descriptive
  reference fields are editable only in that mode. **Apply to campaign**
  commits the exact combined candidate once and returns to read mode only
  after verified acknowledgement/readback. **Cancel** explicitly discards and
  returns to the accepted read view. Optional empty descriptive fields are
  available through separate reveal buttons in Edit; populated/changed values
  remain inline, and unknown or opaque data is retained losslessly.
- Page scope is the exact accepted campaign/host/package/revision, focused
  layout/pane/tab and NPC epoch. Lifecycle/specialized modes, dirty navigation,
  IME composition, stale callbacks and uncertainty retain the existing
  fail-closed behavior. Separate artwork, affiliation, knowledge and
  relationship transactions cannot run beneath the ordinary page edit.
- The active pane's measured logical width, not the whole window, selects the
  two independent columns at 900 px or above. At smaller widths, a single
  natural scroll orders portrait, distinct token/tagged reference/linked-record
  controls, **Description for Players**, private narrative and rich notes.
  The NPC banner fills the available content width with centered, aspect-
  preserving Rune cover crop and max 180 logical px height, without altering
  the accepted image bytes. Portrait and token remain separate private GM
  display slots; only the explicit eligible portrait and public description
  can appear in the typed player-safe NPC snapshot.
- Separate campaign Save remains the existing publication boundary. Saved
  changes can update Next while Paused, but do not change held Live. Campaign
  Undo/Redo controls in the read page use the existing authoritative campaign
  history. No change to party knowledge, Presenter selection or historical
  relationship data is implicit in applying an NPC page draft.

## Evidence

The optional private X11 `verify-dossier-art-x11.py <out> --npc-page` journey
uses a disposable synthetic campaign, actual native pointer/text input,
AT-SPI, screenshots, real host calls and an independent CLI reopen. It
asserts absence of input controls in read mode; edits public description,
private narrative and private rich notes then explicitly cancels with no
record write; edits the three fields again, applies once, saves, performs one
campaign Undo, saves, and independently compares every other raw campaign
value. Only the explicitly advanced `updatedAt` is normalized, with its
monotonic increase verified. The separate player window's held image is
pixel-identical across both Saves, while exact paused Live/Next snapshots
prove the original public frame held, new public description appearing only
in Next after Save, and Next restored after Undo/Save. Actual resize and
horizontal split of a wide window prove the relative positions of portrait
and token and full-width cover banner per measured pane. The action audit
permits exactly the intended horizontal split and only incidental exact
owner scroll-position checkpoints, no navigation or unrelated mutation.

The existing three-case `verify-npc-private-reference.py` was adapted to
explicit Edit and the inline sections. Its exact combined known field-set/
image insertion and save/reopen, unknown field-set retention and malformed
accepted acknowledgement recovery cases retain the original raw candidate,
wire count, readback and privacy assertions. Older GUI verifiers entering NPC
text input or switching from focused NPC to read mode now explicitly enter
Edit when actually authoring. The selected runner exposes `npc-dossier-page`.

The milestone does not claim a complete editable combat/statblock engine,
new reference fields, adjustable focal-position persistence, editable identity
fields, full rich-editor formatting parity, or one transaction spanning
artwork/relationships/faction/knowledge. Those dedicated existing controls
retain their own explicit commit boundary. No mechanical calculations,
targeting or gameplay adjudication behavior is introduced. No original
campaign, release artifact, or physical-monitor qualification is implied.

## Final verification

- Root compact format, locked all-feature tests (299 including 64 actual
  CLI journeys), and denied-warning all-target/all-feature Clippy passed.
  Exact final nested GUI format, locked default build, default and all-feature
  test suites (377 passed each; one existing opt-in ignored) and both strict
  all-target Clippy configurations passed. Fixed-runner unit tests 4/4 and
  Python syntax/diff checks passed. Independent source review approved the
  exact lifecycle/page and optional-field controls, stale scope/IME admission,
  raw owner apply/ack and aspect-preserving cover crop; independent harness
  review approved original raw/privacy/readback assertions.
- Actual X11 page proof: initial full successful tracked run
  `/tmp/native-npc-page-proof-final`, native SHA-256
  `7414a5c7186e6104110aa8ce378451c3be46d28d2d3db5871757829956697641`.
  After a Clippy-only redundant-closure cleanup, final native SHA-256
  `2b0844482323229a1916cf100c79a3fa8769e6e5ccf7c024e9ac3d8203ce8c63`
  and stable v27 host SHA-256
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
  The first exact-final tracked rerun timed out on the Cancel transition;
  it is not counted as a pass. The exact-final diagnostic run
  `/tmp/native-npc-page-diagnostic` added only an exception screenshot/AX
  capture around the same original Cancel wait, with no change to the
  passing branch or other assertions. It passed all assertions including
  the tightened exact workspace action audit: 69 paired successful
  authoritative replies, one horizontal split, one NPC apply, one Undo,
  two Saves, exact original records and assets after explicit Undo/Save.
  Measurements SHA-256
  `6bc0133a4a78863f93b7f2a1bf502eb6b9e6348da9458da81f30dc77c9d1e47e`;
  all three actual held-player PNG SHA-256 values identical
  `94598fe75f236d6c31e900737504397b84778f3c6118f7f76658895956283e6f`.
  The passing path used actual local pointer/keyboard/AT-SPI input and
  independent fresh CLI reopen, not a mock. Prior transient X11 input timing
  failures remain preserved; this is selected verification, not a claim
  of full harness reliability or release readiness.
- Exact pre-Clippy-cleanup (same behavior) native/host pair passed the three
  updated private reference cases at `/tmp/native-npc-reference-inline-proof`
  (combined known, unknown field-set and malformed-ack recovery). The
  story-editors case also passed its original combined NPC/session/thread
  assertions; its aggregate runner stopped after detecting a changed
  unrelated verifier file, so the containing report is not a pass.
  Exact-final rich-structure selected case passed. A wider selected
  regression run is separate evidence; no whole-regression or unrun-case
  pass is claimed.

### Actual final synthetic screenshots

- [Wide read-only view](../apps/campaign-native/evidence/npc-dossier-page-wide-read.png)
- [Wide combined Edit draft](../apps/campaign-native/evidence/npc-dossier-page-wide-edit.png)
- [Narrow resized pane](../apps/campaign-native/evidence/npc-dossier-page-narrow.png)
- [Narrow split pane in wide actual window](../apps/campaign-native/evidence/npc-dossier-page-split.png)
- [Held player image after saved update](../apps/campaign-native/evidence/npc-dossier-page-held-player.png)
