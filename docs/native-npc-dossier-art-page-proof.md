# Native NPC page-wide artwork draft

This increment is a continuation of the [native NPC read/Edit page](native-npc-dossier-page-proof.md).
It uses the existing three NPC artwork fields and the existing standalone Rust host;
there is no storage migration, new faction banner, crop authoring, or change to
the player projection schema.

## Behavior

- In read mode, NPC artwork is read-only. **Edit NPC** is the sole entry to the
  combined owner draft. The banner, portrait and token artwork controls open an
  isolated sub-editor for the exact slot within that draft.
- Choose a local artwork file or type its literal path; explicitly Prepare using
  the existing bounded shared media worker. **Remove artwork** only stages a
  candidate; **Apply artwork** explicitly confirms the replacement/removal and
  returns to the local NPC page. **Discard** returns without changing that
  slot or any other local edit. Staged replacements/removals have explicit
  private labels rather than displaying a stale accepted raster as if it were
  the candidate. No asset write, record mutation, or publication occurs in
  those sub-editor transitions.
- The page accumulates at most one candidate per existing slot, preserving
  untouched values and opaque presentation/private-reference data. Page
  **Apply to campaign** submits one whole `npc.update` with the staged slots,
  description, notes, and private reference; exact acknowledgement and
  independent full record/campaign readback are required. **Cancel** restores
  all accepted values. Save while artwork is pending remains guarded; Save
  after applying the page is explicit, separate, and uses the existing
  saved-only Presenter policy. Existing campaign history can undo/redo that
  one combined working edit.
- Exact host generation, package, revision, active layout/pane/tab, NPC page
  incarnation, GM mode, lifecycle and modal/confirmation guards protect slot
  input, picker and preparation results. Opening the slot editor is refused
  while a description, note or private reference is composing, or a private
  note image operation/confirmation is pending. Late detached artwork paths
  and retained page inputs require explicit recovery review/discard. Uncertain
  acknowledgement is never automatically retried.
- The location, faction and item artwork workflows retain their independent
  existing owner transactions; NPC relationships, affiliations and knowledge
  remain separate explicit actions. No public preview, automatic fallback,
  remote URL resolution, implicit publication or asset unlink was added.

## Reproducible verification

`apps/campaign-native/scripts/verify-dossier-art-x11.py <new-output-dir> --npc-art-page`
uses a disposable seeded campaign and private Linux X11 desktop, real native
pointer/text and accessibility actions, synthetic distinct rasters, raw
host wire logging and an independent CLI package reopen. The existing fixed
runner additionally offers `npc-dossier-art-page`. The seven-slot
`verify-artwork-knowledge.py` journey now stages all NPC slots in one local
Edit before its single combined owner mutation, keeping all other independent
art and classification assertions.

Focused Rune tests verify page-bound combined exact candidate/Cancel/Save
guard, stale mount/confirmation/Stop rejection and late path retention, and
actual IME/pending private note image admission. The expected managed bytes are
independently prepared by the host's same media service, not inferred from
the submitted candidate.

## Exact verification and evidence

- Native source: final compact locked default build, default/all-feature
  tests **380 passed each, one existing opt-in ignored**, both strict
  all-target Clippy configurations and format checks pass. Root compact
  format, locked all-feature tests **299 including 64 actual CLI journeys**,
  and strict all-target/all-feature Clippy pass. Fixed-runner unit tests 4/4,
  Python syntax checks, and scoped diff checks pass.
- Immutable native executable SHA-256
  `d79e500f7da6a0e294cb128e21fc8fc16992d3858ab99d83361d65a705027765`;
  stable v27 CLI host SHA-256
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
- Actual final private X11 run **PASS**
  `/tmp/npc-art-page-final-3`; measurements SHA-256
  `b6f11026898ee8549592c521796a186b757f44c0d74276384b7b6a8a7bcd1dc9`;
  wire SHA-256 `dfde45cd7e53297074007de1e6eb13a337cff6d7beeeefb7b9fdd4198c32917f`.
  Exactly 97 successful paired wire replies: one mixed NPC mutation,
  two Undo, one Redo, three explicit Saves, one requested workspace split,
  and one each stage/play/pause/stop. First trial stages banner and token
  removal, discards a prepared portrait, edits text/notes/reference, then
  cancels the whole page with **no** record write or Save. Second trial
  stages two distinct replacements and explicitly confirmed token removal;
  attempted Save is blocked both while preparing and with local staged art.
  One exact owner update includes changed description, private background,
  private note, banner, portrait and null token; all other raw values
  equal the accepted record. Working, Undo and Redo rasters are independently
  checked. The explicitly saved edited package is copied and independently
  reopened with exact raw edited records and exact content-addressed WebP
  bytes. Final Undo/Save/reopen restores all original raw campaign values
  (only monotonic updatedAt normalized) and original assets; newly prepared
  managed bytes still exist, not destructively unlinked.
- Separate player screenshots before and after Save, after Redo/Save and
  final Undo/Save all have identical PNG SHA-256
  `94598fe75f236d6c31e900737504397b84778f3c6118f7f76658895956283e6f`
  (pixel AE0). Actual GM Presenter View Next before Save has original
  cyan portrait and original public text; after explicit Save it has the
  distinct green portrait and updated public text, with no private banner,
  token, note or narrative. Exact typed paused Live remains the original
  public frame; Next and final saved Undo readbacks independently match.
- The provisional older executable completed the mixed input/undo/redo
  journey but lacked an actual paused status query before Save; the
  strengthened final verifier captures actual Next before and after Save.
  First and second exact-pin attempts
  `/tmp/npc-art-page-final` and `/tmp/npc-art-page-final-2` timed out
  during locally staged token removal/opening respectively (elapsed-only
  checkpoint inert-frame timing). Neither counts as a pass. The final
  verifier permits a single repeat of these idempotent **local** actions
  only while the exact enabled control remains current, the intended
  transition is absent and no authoritative NPC mutation has been sent.
  No confirmed host operation is retried, all original assertions retained.
- Updated isolated X11 single-banner/knowledge verifier **PASS**
  `/tmp/npc-art-page-knowledge-x11-3`. Actual keyboard path and AT-SPI
  actions verify local stage, guarded Save, one explicit page Apply,
  separate Mark known and explicit Save, independently reopened banner,
  no portrait fallback/private notes leaked and stopped Live. Earlier two
  harness attempts failed accessibility registration (non-private XDG
  directories) and keyboard focus timing respectively; both are preserved
  as failures and not counted as passes.

- Fixed selected runner `artwork-knowledge` **PASS** in 64.33 seconds
  against the same immutable executables: report
  `/tmp/npc-art-page-artwork-regression/report.json` SHA-256
  `be4f681191b5be189fa585c628d4ab7f75b76edfe766ad3e9a6e0586ba98b3f5`.
  All seven distinct prepared slots, one whole NPC update, two location
  updates, one faction and one item update, three knowledge actions, one
  explicit Save, exact CLI reopen and existing public allowlists verified.
  Dirty verifier source checkout `2edb04e`, no drift (not build provenance).

Synthetic screenshots:
- [All slots staged with text](../apps/campaign-native/evidence/npc-art-page-npc-page-wide-edit.png)
- [Accepted working replacement artwork](../apps/campaign-native/evidence/npc-art-page-npc-page-working-art.png)
- [Actual Next before Save, old portrait/text](../apps/campaign-native/evidence/npc-art-page-next-before-save.png)
- [Actual Next after Save, new portrait/text](../apps/campaign-native/evidence/npc-art-page-next-after-save.png)
- [Identical held player image across Saves](../apps/campaign-native/evidence/npc-art-page-held-before.png)

No adjustable crop/focal persistence, new faction artwork schema, public
preview changes, combat calculations, full release, Windows/macOS or physical
monitor acceptance are claimed.
