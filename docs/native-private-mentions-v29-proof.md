# Native private rich-note mentions (v29)

Exact kind-qualified record mentions are private note nodes, not ordinary
URLs. Authoring appends one canonical mention paragraph to a selected
private note document (NPC, session main/selected beat or Thread note).
The marker label is historical and not a loose editable text leaf.
The structured editor preserves unrelated opaque nodes and generic links.
When a target is active, inline read-view buttons on NPC/session main/thread
notes resolve the current name and open that exact record; archived/missing
targets remain historical and disabled. The GM note mentions panel also
exposes accepted links on the selected beat. Beat notes are not yet inline
read-view content outside the selected beat editor.

The computed backlink view is loaded in the GM dossier on demand, filters
mention edges before pagination and carries exact document/beat context.
It has no separate persisted list. Owner Apply then explicit Save remain
separate; Undo/Redo are session-local. Player projections do not read any
of this content. Legacy writes containing recognized mentions fail safely
rather than dropping data.

## Evidence

- Root 306 all-feature tests (212 core, 68 real CLI journeys, 21 media,
  3 CLI, 2 diagnostic), strict format/Clippy. Journeys cover same-name
  exact identity, duplicate occurrence dedup, inactive duplication rejection,
  rename/archive/permanent deletion, history, separate session/beat/thread
  contexts, filtered backlinks, opaque nodes and public privacy.
- Native 443 default/all-feature tests each (+ one ignored); structural
  append preserves unknown nodes and marker label is read-only. Independent
  review corrected inactive occurrence validation, legacy known-node
  traversal, stale panel epochs and strict backlink context validation.
- Actual no-proxy ordinary virtual X11: selected exact ID among two
  same-name factions, local append, Apply, Save, physically rendered inline
  clickable mention, exact target dossier, computed backlink opened exact
  source, and fresh reopen with original opaque/generic note content and
  player canaries absent. Exact saved source verified independently.
- Host SHA-256 `a2fb2447580d27cc4d7a6ea667422a7839bf3fbaf34e235c1a40abdde7d1ff2d`;
  native SHA-256 `23e20bc858f20a635b8519b6eadd3997b163b4fa5d6605bee19755bc521a2d24`.
  Report `/tmp/v29-private-mentions-proof/report.json`, SHA-256
  `88f4fc097565fa9566e62d7769fb0d7ee4050bbd3b1d8b0f4cb11b736d34a600`.
  Screenshots include exact-target-picker, local-private-mention,
  inline-mention, computed-backlink and fresh-inline-mention. Repeatable
  verifier: `apps/campaign-native/scripts/verify-private-mentions-x11.py`.
  Actual binary preceded a type-alias-only Clippy correction; no behavior change.

This is bounded mention authoring, not arbitrary inline range insertion or
full Plate editing parity. Native inventories display a bounded first 256
distinct links per document; all headless backlinks paginate. Physical
hardware, originals and optimized release qualification remain separate.

## Exact canonical mention block removal and held privacy

The existing generic rich-note structural editor already supports
removing a canonical mention-only paragraph; it does not need a
duplicate mention-specific deletion implementation. Select the
exact existing block, arm removal, and either Reselect (which
cancels the armed local confirmation) or explicitly confirm.
The guarded local history supports Undo and preserves other exact
siblings, including opaque content. Arbitrary inline relocation
remains outside this bounded proof.

The extended actual private-X11 verifier retained the original
positive saved mention, exact duplicate-name target identity,
clickable inline navigation and backlink count 1. It then
staged and paused the saved NPC, returned once to the GM,
witnessed the exact accepted block confirmation, used Reselect
to cancel without dirtying the owner, removed and undid the
exact mention, removed again, and separately chose owner Apply
and campaign Save. Independent fresh host readback equals the
original base notes including the generic external URL and
untouched opaque futureWidget sibling, with backlink count 0.
Player output remained unchanged across the mode switch,
local removal, Apply and Save, with no private canaries; explicit
Stop closed the independent Player window.

The exact actual pair was the sidebar working product's pinned
default-off debug native
`9afd9cf494c1a04c3ff4e49225e1720f93285ab399414a3ae1d50164bacf85de`
and host
`a5e6dc61e44f3137d15c2e8b2532f61586dbbeba3e8d245ce3033dacd6375ea4`;
independent audit verified the three touched sidebar product
source hashes and candidate hashes before/after, all five held
Player PNGs byte-identical and the exact full Player tree.
This no-proxy verifier uses actual UI dispatch/ack and complete
independent package readback, not captured JSON-RPC wire.
Evidence `/tmp/native-parity-private-mentions-removal-v4-actual/evidence`;
report `a60c3142d467e43f09c89c2031fa9b49ac36d7c904fa6b79f1fdfc180c8d93ff`;
fresh removal raw `2a4649ba643243c2fe104c4d924b65fc8120dc2e33e15c4c648c40bcf50284e3`;
held PNG `e5de68ae60fc3c5f699d3e183b8a0c02676df0a0cac45584455902b53fc6aef4`;
verifier `eada8b1b6208ca6e7108a2beae74c3323cfd4c76bd1bf853b9edab4e60ac3015`.
Earlier isolated syntax/import and admission failures remain retained.
This synthetic actual proof is not optimized or physical display
qualification.
