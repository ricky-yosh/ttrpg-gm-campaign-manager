# Native Location and Faction dossier drafts

This B2/B3/B10 slice follows the [explicit NPC dossier page](native-npc-dossier-page-proof.md)
and [page-wide NPC artwork draft](native-npc-dossier-art-page-proof.md) without
altering campaign storage, record schemas, or player projection policy.

- Location and Faction dossiers default to accepted read mode. **Edit** opens
  a local owner draft, **Apply to campaign** submits one whole exact owner
  update, and **Cancel** restores every accepted field. Name, the existing
  public description, private GM notes, and supported Location type/tags,
  parent and narrative reference leaves are retained/editable in the draft.
  Only the actual existing fields are offered. Over-budget accepted text is
  retained unchanged with bounded read display and no editable replacement.
- The actual focused pane width (900 logical px breakpoint) selects two
  columns or a natural single-column stack. Existing private banner/scene
  artwork and faction image render independently. The Location banner uses
  the existing static aspect-preserving 4:1 cover presentation; no adjustable
  focal point or separate Faction banner is introduced.
- From the local Edit page, open an existing artwork slot, explicitly choose
  and Prepare an image, or stage removal and explicitly confirm it with
  **Apply artwork**. The slot returns to the same local draft and can be
  discarded without changing the other draft values. Both Location art slots
  and the existing single Faction image slot share their owner candidate.
  No standalone authoritative artwork-update path exists for these dossiers;
  the Item artwork workflow remains independent.
- The scoped owner draft preserves untouched fields, relationships, historical
  labels and opaque JSON. Apply checks exact host/package/campaign identity,
  revision, mode, focus mount and editor incarnation, verifies the current
  raw original owner before mutation, the whole acknowledgement at the
  exact revision, then an independent owner and complete campaign readback.
  Uncertain results remain in explicit reconciliation; no automatic retry.
- Actual IME composition (including parent-search composition), stale input,
  pending Stop/confirmation, mode/lifecycle/modal guards, and separate
  relationship, knowledge, player-link permission and canonical faction
  membership actions cannot cross the ordinary page-draft boundary. The
  existing hierarchy parent cycle/active-target guard remains. Local fields
  and staged artwork paths remain copyable in recovery, not automatically
  rebound. Read-page Undo/Redo actions capture the exact current owner scope.
- Explicit campaign Save is separate after page Apply, with attempted Save
  refused while the local page is dirty. Saved-only public preview remains
  existing policy; held Live remains old while Paused. No automatic image
  fallback, asset unlink, remote image loading or publication is added.

## Verification

The disposable private Linux X11 proof
`apps/campaign-native/scripts/verify-location-faction-page-x11.py <new-output-dir>`
uses actual native Rune keyboard input and pointer/accessibility actions with
a real v27 host; the selected runner offers `location-faction-dossier-page`.
It verifies both exact owner drafts with prepared image and private/public
text, local slot discard, whole-page Cancel with no write, exact one Apply,
Undo, Redo, explicit Save, private read/working rasters, actual wide/narrow
pane reflow, and saved-only Next versus held old player pixels. Independent
fresh CLI readback checks exact whole records, complete campaign fields,
and managed image bytes while preserving unrelated records and associations.

Focused native tests verify whole raw mixed candidate and exact next/no-op
revision behavior, stale callbacks and retained detached input, pending Close
and Stop guards, actual Rune IME preedit/commit with artwork-opening refusal,
and scope-bound history callbacks. Existing story, dossier and relationship
journeys continue to exercise their independent actions.

## Exact evidence

- Native final compact format, locked default build, default/all-feature
  tests **387 passed each + one pre-existing opt-in ignored**, both strict
  all-target Clippy configurations PASS. Root compact fmt, workspace
  all-feature 299 including 64 actual CLI journeys, strict Clippy PASS
  (`/tmp/root-location-faction-gates-1796639122.log`). Fixed-runner tests 4/4,
  Python syntax and scoped diff checks pass. Independent source and
  actual evidence reviews approved the final result.
- Exact native SHA-256
  `e2322131bcb09f659f7471221b73f9d92f7fc6a523cdceeb15d6e63e9d214a39`
  and stable v27 host SHA-256
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
- Actual X11 **PASS** `/tmp/location-faction-page-final`: 118 successful
  paired raw wire replies, exactly one location.update (combined description,
  note, reference, confirmed banner removal and prepared scene image), one
  faction.update (combined description, private note and prepared image),
  two Undo, two Redo, two separate Saves. First local page trials edit
  narrative and discard individual prepared images, then Cancel the whole
  page with no record mutation; later staged art Save guarded. No link,
  knowledge, unrelated record or unexpected campaign mutation is admitted.
  Exact initial parent, tags, historical association IDs/labels and all
  other raw fields remain unchanged. Fresh CLI reopen compares the entire
  campaign after the two expected record changes and monotonic updatedAt
  (value normalized only for comparison). Old managed image bytes remain
  present, including the removed banner; two distinct newly prepared
  content-addressed WebP bytes are exact.
- Two actual public snapshots: location and then faction. The second Play
  restores the previous paused checkpoint after Stop; one explicit Resume
  publishes the separately staged faction before pausing it. Each owner
  has actual View Next before and after Save with distinct old/new text
  and color; typed paused frames remain the exact old Live and old Next
  until Save, then old Live and updated Next. Two separate player windows'
  before/after-save images are byte-identical within each held frame:
  location SHA-256 `cc7c334d3bb8f14936975fe76f6627c95f0294e6f26f54ed7117bac29dcfedf7`;
  faction SHA-256 `0dac5435412feb01f4ced4a44dbe3d1f01231cd05d4a6e39741a7cf0c34b52e1`.
  No private note, relationship or GM-banner data appears in typed public
  frames. Actual resize on both pages and faction horizontal split prove
  measured narrow pane behavior. Exactly two workspace operations in this
  run: focus exact faction tab then split that tab horizontally.
- Measurements SHA-256
  `d32c2b1ca3f33e96048cb0d6eb994ca1430956ad56b93ff9054d744f61b2df55`,
  wire SHA-256
  `8ca3f63ef11f10002432cedb50840645654bb1596c4c6f8bc7d8c8497f7bda46`.
  Earlier provisional executable `aeebe4a6…` completed the location
  journey but timed out on second Pause because second Play restored an
  already-paused checkpoint; final proof explicitly resumes the staged
  faction then pauses. The provisional failure is not counted as a pass.
  Local idempotent slot transitions may repeat once only when exact prior
  state is still mounted, requested transition is absent, and no owner
  update has been sent. Authoritative operations are never retried.

- Scoped selected regression batch started on the same exact immutable
  executables: `/tmp/location-faction-page-regression/report.json`. At
  milestone commit the search case had passed (44.82s) and the remaining
  seven cases were pending; this is **not** a completed batch claim.
  Any final report will be recorded separately.

Synthetic screenshots:
- [Accepted Location, wide](../apps/campaign-native/evidence/dossier-page-location-read.png)
- [Local combined Location draft](../apps/campaign-native/evidence/dossier-page-location-whole-draft.png)
- [Location Next before Save](../apps/campaign-native/evidence/dossier-page-location-next-before-save.png)
- [Location Next after Save](../apps/campaign-native/evidence/dossier-page-location-next-after-save.png)
- [Local combined Faction draft](../apps/campaign-native/evidence/dossier-page-faction-whole-draft.png)
- [Faction Next before Save](../apps/campaign-native/evidence/dossier-page-faction-next-before-save.png)
- [Faction Next after Save](../apps/campaign-native/evidence/dossier-page-faction-next-after-save.png)
- [Faction narrow pane in wide split window](../apps/campaign-native/evidence/dossier-page-faction-split-narrow.png)

No new durable Faction banner, focal persistence, relationship/card navigation
schema, broader map-linked controls, full release, physical monitor or Windows/
macOS qualification is claimed.

## Selected regression follow-up (same immutable binary pair)

The original selected report `/tmp/location-faction-page-regression/report.json`,
SHA-256 `e126b8db3098cb8903543752529233997697bd00f1d27a416a096104b2005268`,
is retained as a **completed six-pass/two-fail** run, not a whole-batch pass.
Search (44.82s), relationships (116.73s), faction-membership (93.41s),
dossier-art (22.31s), map-authoring (63.75s) and player-links (45.33s)
passed. Dossiers-inventory (26.67s) reached a rejected Open with its explicit
confirmation prompt still pending; the new page guard correctly displayed
the accepted read-only owner beneath the modal, while the old verifier
expected the local editing field to stay mounted. Artwork-knowledge
(30.57s) reached the NPC Knowledge read, but the Mark known key was clipped
at y=1449.25 by the 1449px drawn viewport bottom, before any Location/Faction
artwork action.

Two narrow verifier-only corrections were made after that batch completed:
explicitly Cancel the still-pending rejected Open, then verify the exact
retained local description `A calm harbor. revised`, canceled status, dirty
indicator and independently unchanged saved owner/package; expand the
artwork-knowledge GM runtime viewport from 1600×1500 to 1600×1700, keeping
the same exact key-driven actions, raw readback and wire/allowlist assertions.

The focused selected rerun
`/tmp/location-faction-page-focused-rerun/report.json`, SHA-256
`8af33320ec7d3f79060759471ab868dadfba76182321e3366ec8a5af9e74099e`,
completed **2/2 PASS** (dossiers-inventory 62.22s; artwork-knowledge 113.38s)
on the same immutable native/host pair. The dossier verifier confirms the
failed-switch draft remained exactly available after canceling the prompt
and the save/player inventory journey still passes. The artwork verifier
confirms one whole NPC, one Location, one Faction, and one Item update for
all seven distinct images, three explicit knowledge changes, one explicit
Save, exact persisted readback and no public mutation or private projection.
The original eight-case batch was not rerun as a whole. No native source or
release-qualification change occurred in this verifier-only follow-up.
