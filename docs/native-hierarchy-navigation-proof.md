# Native Location/Faction hierarchy browsing and Location linked navigation

This native Rune B2/B3 workspace slice operates on the already accepted private
campaign registry and the exact accepted focused Location dossier. It changes
neither storage/schema nor relationship, party-knowledge or Presenter policy.

- Locations and Factions expose expandable accepted geographic/canonical-parent
  trees. Faction nesting is **only** the persisted canonical `structure.parentId`;
  no prototype subgroup/banner schema or inferred relationship is introduced.
  Default branches expand (within a bounded visible row budget), and local
  collapse/expand and path/name/ID search change only session browsing input.
  Query and branch state are per kind and campaign/package/host, retained when
  switching ordinary tabs/sections during the session; no implicit Save or
  campaign/workspace mutation is triggered by filtering/collapsing.
- Active descendants retain their actual ancestry. Archived ancestors needed
  to understand an active child's path appear as disabled historical context,
  and missing ancestor IDs appear as explicit disabled unavailable context,
  not silently reparented to root. Archive-only leaves stay out of the active
  directory. Duplicate record labels are disambiguated by exact stable IDs
  and accepted paths; search examines full accepted names/paths (display text
  alone is bounded). Invalid/cyclic/over-budget registries fail closed with a
  referral to record Search rather than invent hierarchy.
- The local registry is bounded to 4096 records, 64 ancestry steps per path,
  65,536 cumulative steps, 8 MiB accepted registry bytes and 32 MiB cumulative
  ancestry bytes; rendered tree rows are bounded to 240 with explicit refine
  guidance. Existing direct directory row identities keep their original
  active-registry index for compatibility. The hierarchy mount is independent
  of the scroll checkpoint policy, so visible background ordinary directory
  controls remain available beside a catalog; exact host/mode/campaign/
  package/revision/layout/pane/tab/focus, local query and collapse incarnation
  guard a row action. Only an actual explicit active row open uses the
  typed workspace destination, with normal draft/navigation checks.
- Read-only Location dossiers expose clickable accepted ancestry breadcrumbs,
  direct children, and explicit Location-owned associated NPC/faction rows
  with bounded exact IDs/labels. Archived/missing rows stay visibly disabled
  and preserved. The exact raw owner and registry membership, section, mount
  and revision are checked again in the model before the explicit workspace
  open. No names substitute for IDs; no relationship or knowledge edit is
  inferred. The authoring page retains its existing separate parent selector
  and relationship controls; contextual navigation does not run beneath
  Edit or a dirty local draft. Branch/association cards show a bounded initial
  32 child/association rows with explicit Search guidance on additional rows.
  NPC-owned reciprocal summaries remain read-only. Maps-of/appears-on
  contextual navigation is a separate unclaimed requirement; no new map
  inference or link authoring was introduced in this milestone.
- Existing verified explicit workspace scroll-position checkpoints, focus,
  Back/Forward and layout/tab persistence are reused. Filtering/collapsing
  does not checkpoint a programmatic scroll clamp. No record write or public
  cue update is associated with local browsing/navigation.

## Verification

The private Linux X11 proof
`apps/campaign-native/scripts/verify-hierarchy-navigation-x11.py <new-output-dir>`
uses a real immutable v27 campaign host and a synthetic campaign with duplicate
location/faction labels under distinct parents, archived parent context with
active descendant, retained missing associated NPC, and enough accepted
locations for actual wheel navigation. It exercises local expansion and path
search, exact read-only linked destination opening, Back/Forward, dirty draft
rejection and Cancel, remembered local search, direct scrolling and restored
directory position, native and fresh CLI workspace/campaign readback, and
byte-identical held player pixels.

The normal host deliberately detaches children when a parent is permanently
deleted. A dangling historical parent is therefore verified by an accepted-
registry unit fixture rather than manufacturing an invalid real package.
The actual proof verifies archived ancestor and missing historical association
behavior through ordinary typed synthetic host actions.


## Exact evidence

- Final compact Linux native default and all-feature tests **403 passed each,
  one existing opt-in ignored**, both strict all-target Clippy configurations,
  locked default build and formatting PASS. Root compact 299 all-feature tests
  including 64 actual CLI journeys, strict Clippy and format PASS
  (`/tmp/root-hierarchy-directory-gates-1796642561.log`). Fixed runner 4/4,
  Python syntax and scoped diff checks pass. Independent source review
  approved the separate background hierarchy mount and bounded full-name
  search, with focused unit tests for archive/missing ancestry, exact
  association and active neighbor identities, long-name suffix lookup,
  local query scope, and background navigation beside an Item catalog.
- Exact native SHA-256
  `07adf41542fe7d8c879a8d4ea86cdcfc3b1823584169d0e3f691b392e3b04354`;
  stable v27 host SHA-256
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
- Exact actual private X11 journey `/tmp/hierarchy-directory-final-4`
  completed the full native UI interaction sequence, including real wheel
  checkpoint (y=757.75), pointer click on a visible lower row, Back with
  exact lower-row accessibility extent ±2 px and the same stored position,
  independent Faction path search, and return to the still-restored Location
  directory. All nine exact record opens, seven Back/Forward actions, five
  directory focuses and one position-only checkpoint are present among 87
  successful paired raw wire replies; no record/knowledge/relationship
  mutation or campaign Save. Actual disabled archived ancestor breadcrumb,
  retained unavailable associated NPC and active duplicate-path IDs are
  visible. Dirty Edit removes contextual navigation and attempted navigation
  sends no workspace action; exact local name retained until Cancel.
  Explicit stage/play/pause/Stop only, both held player PNGs byte-identical
  SHA-256 `9c693bb0086a5bc5d360292284aec85f3ee0085682b5d028006c89c89a260370`.
- The actual #4 script process exited 1 at its last independent workspace
  comparison: a fresh host starts a new workspace revision stream at 1,
  while the live final accepted revision was 23. Recursive comparison found
  **only** that revision token differed; all persisted history, focus,
  tab positions, layout and flags were equal. The same exact binary pair
  performed a strict **PASS retrospective audit** with the corrected
  verifier, without repeating UI operations:
  `verify-hierarchy-navigation-x11.py /tmp/hierarchy-directory-final-4 --audit-existing`.
  This independently compares the complete raw saved campaign with the
  original accepted campaign.open response, verifies every paired raw
  ACK/expected workspace revision and exact typed action list, asserts both
  fresh revision 1 and live revision 23, and compares every other raw
  persisted workspace value exactly. It independently checks both exact
  held PNG bytes and all typed paused Live/Next frames, with no private
  data leakage. The original process failure is retained; this is not
  evidence of an unfailed full UI verifier invocation. Independent evidence
  review approved this precisely distinguished completed actual UI sequence
  and corrected retrospective audit, including exact raw before-to-accepted
  workspace history and scroll progression.
- Measurements SHA-256
  `1976bdbb32d0005c78e253b406b285a9baf0772a8978c72e37cdc73ed90be428`;
  wire SHA-256 `4163eb7e76b4d8d4c79c8ccb3b326bf561b4c59c26a3c66031728bbee8fa0744`.
  Earlier actual attempts are preserved as failures: provisional
  `/tmp/hierarchy-directory-provisional` first breadcrumb click had no
  emitted host request (elapsed-only inert-frame race); exact
  `/tmp/hierarchy-directory-final` reached all linked navigation and
  dirty guard but failed at empty filter input timing; exact
  `/tmp/hierarchy-directory-final-2` reached actual direct scroll then
  attempted a clipped last row; exact `/tmp/hierarchy-directory-final-3`
  completed all destination/scroll interactions but expected a Text
  interface for an empty clipped search field. The final harness uses a
  genuinely visible lower row, verifies its restored extent, and checks
  both duplicate branches and lower row mounted if a clipped empty field
  has no Text interface. A fresh explicit click may be attempted once only
  after proving that the prior action sent no workspace request, the
  accepted source destination remains exact and the current control is
  enabled. The existing elapsed-only checkpoint inert-frame timing can
  occasionally consume a single click; this milestone does not claim that
  separate single-action UX limitation is resolved. No uncertain host
  mutation is replayed.

- Scoped six-case selected regression on the same pinned binary pair started
  at `/tmp/hierarchy-directory-selected/report.json` (search,
  dossiers-inventory, faction-membership, artwork-knowledge, dossier-art,
  location-faction-dossier-page). It is pending at the milestone commit;
  final results will be reported separately. No whole-batch pass is claimed.

Synthetic actual screenshots:
- [Location tree and archived context](../apps/campaign-native/evidence/hierarchy-location-tree.png)
- [Locally collapsed branch](../apps/campaign-native/evidence/hierarchy-location-collapsed.png)
- [Exact duplicate location path search](../apps/campaign-native/evidence/hierarchy-location-path-search.png)
- [Archived ancestor breadcrumb disabled](../apps/campaign-native/evidence/hierarchy-archived-ancestor-breadcrumb.png)
- [Exact Location links including unavailable association](../apps/campaign-native/evidence/hierarchy-location-exact-links.png)
- [Dirty navigation guard](../apps/campaign-native/evidence/hierarchy-dirty-navigation-guard.png)
- [Actual direct wheel position](../apps/campaign-native/evidence/hierarchy-location-directory-scrolled.png)
- [Same lower row after history navigation](../apps/campaign-native/evidence/hierarchy-location-directory-restored.png)
- [Canonical faction path search](../apps/campaign-native/evidence/hierarchy-faction-path-search.png)

No full release, physical display, Windows/macOS, maps-of/appears-on controls,
additional association pagination, or prototype faction subgroup persistence
is claimed.

## Selected regression follow-up (same immutable binary pair)

The original completed selected run, `/tmp/hierarchy-directory-selected/report.json`
(SHA-256 `d489dcd16407119383c9a62160fb45e5daeff9b8e4fb7946810ca49554c10ea4`),
was **4/6 PASS**: search (45.05s), dossiers-inventory (58.92s), dossier-art
(22.09s), location-faction-dossier-page (86.28s). Faction-membership
(9.09s) and artwork-knowledge (26.11s) failed before hierarchy actions:
existing NPC controls were clipped below the test GM viewport (`faction-open`
y1529.25 vs bottom1449; `party-knowledge-known` y1681.25 vs bottom1649).
The original failures remain recorded.

Only the scripted GM viewport heights were increased (membership 1500→1800,
knowledge 1700→1900; membership player viewport remains 1500). All semantic
assertions are unchanged (independent verifier/evidence review approved). The focused completed rerun
`/tmp/hierarchy-directory-focused-rerun/report.json` (SHA-256
`23b8025357ff24a3091ad8577aec816a4798df06839ca9d7c92640a274bfc2c5`)
was **2/2 PASS**: faction-membership 113.07s, artwork-knowledge 125.55s.
Both reports pin identical native `07adf41542fe7d8c879a8d4ea86cdcfc3b1823584169d0e3f691b392e3b04354`
and host `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`
SHA-256; the checkout field records verifier execution context, not a new
binary build. This is a verifier-only follow-up, not an original six-case pass
or a narrow-window interaction claim.
