# Native private literal NPC metadata

This extends the existing [private NPC reference](native-npc-private-reference-proof.md) and
[read/Edit dossier page](native-npc-dossier-page-proof.md), without introducing
a new schema, another owner transaction, or changes to the player projection.

## Behavior and scope

- The NPC's own exact `dnd-5.5e` v1 tag selects the fixed legacy leaf paths;
  the campaign's default never retags old records. The supported manual
  descriptive fields now include identity, armor class, hit points, speed,
  the six named ability-score leaves, saving throws, skills, resistances,
  damage/condition immunities, senses, languages, and challenge description.
  These are human-authored fictional reference literals, not a rules engine.
  No weapon, attack/action group, calculation, adjudication, targeting, or
  automated combat functionality is introduced.
- Existing strings remain strings; an absent supported field explicitly
  entered by the GM starts as a legacy string. An existing numeric tagged
  leaf can be edited as a JSON number, retaining the JSON number kind
  within the existing `serde_json` numeric representation (not arbitrary
  precision or lexeme preservation). Invalid numeric replacements reject
  the entire candidate without changing any accepted data. Existing numeric
  literals that are not edited are not rewritten.
- Only fixed paths can be patched. An absent `abilityScores` object may be
  initialized on an explicit leaf edit, but a null/array/non-object ancestor
  or non-literal leaf is read-only. Opaque siblings, unknown fields, tags and
  groups remain the exact stored JSON values. No raw JSON editor, inferred
  conversion, or automatic insertion of empty fields is added.
- The existing optional-empty-field toggle exposes absent supported fields
  only in Edit mode. The GM must explicitly apply the entire NPC draft;
  cancel and campaign Undo/Redo retain semantic owner boundaries. Save is
  still separate. IME, stale mount/revision, archive, busy and detached-input
  admission and bounded accepted-section/changed-value guards are shared
  with the existing private-reference workflow.
- The selected NPC's saved public card remains portrait plus its explicitly
  authored player description. Private reference fields are not player
  knowledge or projection data; no public permission, schema, or behavior
  changes.

## Reproducible verification

The disposable Linux X11 mode
`apps/campaign-native/scripts/verify-dossier-art-x11.py <new-output-dir> --npc-metadata`
uses independent CLI fixture creation, a private X11 display/session bus, an
actual native GM window and separate paused player window, accessibility
focus/controls and native text input. It verifies local cancel, optional
field visibility, a mixed typed-leaf edit in one owner transaction,
Undo/Redo, explicit Save, exact persisted whole-campaign and owner equality
after independent CLI reopen, and unchanged held player pixels and public
payloads. Unrecognized nested siblings, arrays, feature groups, another NPC
and all artwork remain untouched.

Focused tests cover exact changed JSON leaves, unchanged opaque siblings,
absent nested-object initialization only on explicit optional-field edit,
opaque ancestor/leaf preservation, and atomic rejection of malformed numeric
input even when another local narrative value is pending. Existing scope,
composition, unknown-tag and bounded-section tests remain passing.

## Exact verification

- Native locked default build, formatting, default/all-feature test suites
  (**383 passed each, one existing opt-in ignored**) and both strict
  all-target Clippy configurations passed. Root format, locked all-feature
  tests (**299 passed including 64 real CLI journeys**) and strict
  all-target/all-feature Clippy passed. The existing verifier-runner unit
  tests (4/4), Python syntax checks and scoped diff checks passed.
- Independent source and verifier review approved. The exact native
  binary SHA-256 is
  `a3830bf4ead1bb2712de16a4f2ed51e2ce62da2026408e12434f13107477f495`;
  the pinned v27 host executable SHA-256 is
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
- Final **PASS**, actual private X11 and exact tracked verifier
  `/tmp/native-literal-stat-x11-final4`, script SHA-256
  `27ce541a5bc6c297fb313055df4b46e7f97164777a4db4f356afb4b22565049c`;
  wire SHA-256
  `fd580d6cf004603241f18cd3a66c6b169e35843bb822930a3627a8ac38759c60`;
  measurement SHA-256
  `00cc1bea68877d0a7edf02f7f7d6c14a9dc1f180f84bbf62732ff357a1033053`.
  All 70 matched request/reply pairs succeeded; exactly one mixed
  `npc.update`, one Undo, one Redo and one explicit Save in that order.
  No asset mutation, workspace mutation or other record write occurred;
  all four independent workspace statuses were equal. The first local
  edit/cancel had no owner mutation. The final fixture changed one
  ordinary numeric top-level field, one nested numeric field, one nested
  string and one absent optional text field, with all other raw values
  exact. Actual Undo and Redo returned whole original/edited owner values
  by independent host readback; actual post-Save editing displayed the
  saved values again. Independent fresh CLI Open/Inspect and public card
  query confirmed the complete saved campaign, original JSON types,
  all eight managed assets, exact unchanged card and stopped/null Live.
  Held player PNG SHA-256
  `94598fe75f236d6c31e900737504397b84778f3c6118f7f76658895956283e6f`
  is identical before and after the edit. Every observed paused Live
  and Next payload was the exact unchanged public card.
- Earlier exact actual `/tmp/native-literal-stat-x11-3` also passed the
  full mixed Cancel/Apply/Undo/Redo/Save/held-player/CLI journey on the
  same pinned binaries, with 77 successful matching replies and two
  incidental focused private scroll position writes (y24 then y0).
  Later stricter verifier `...-final2` completed the entire GUI and
  owner/privacy journey with 68 matching replies but its script
  incorrectly required incidental workspace writes; none occurred.
  The corrected final postconditions were reapplied independently to
  both captured traces with fresh CLI reads (not a claim those earlier
  strict scripts passed end-to-end): both retrospective checks passed,
  including exact status/action/status brackets for the first and
  equality of every workspace status for the second. Retrospective
  report `/tmp/native-literal-stat-retrospective.jsonl` SHA-256
  `4f263c9ee45f6a1446420965ca781078912d846ffbce1c64505e1eed047c6eab`.
  Earlier strict `...-final` and `...-final3` attempts stopped at
  local Undo and Apply actions respectively, before those host requests
  were issued; the latter diagnostic showed the retained local draft.
  These are preserved failures, not product changes or rejected/failed
  host mutations. Final proof waits for an observed elapsed Presenter
  heartbeat acknowledgement and enabled live control before a single
  actual pointer action, with no action or host retry. The intermittent
  input/heartbeat interaction remains a broader native interaction
  robustness gate; this is not a general click-reliability or release
  qualification.

## Actual synthetic screenshots

- [Cancel trial, local uncommitted values](../apps/campaign-native/evidence/npc-literal-metadata-cancel.png)
- [Expanded optional private literal field editor](../apps/campaign-native/evidence/npc-literal-metadata-edit.png)
- [Separate held player window](../apps/campaign-native/evidence/npc-literal-metadata-held.png)

This is focused synthetic Linux X11 proof, not physical projector, Wayland,
Windows/macOS, entire statblock feature-group, or complete NPC/rich-note
parity. No real campaign data was used.
