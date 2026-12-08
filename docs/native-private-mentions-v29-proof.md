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
