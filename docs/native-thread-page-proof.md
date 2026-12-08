# Native Story Thread read/edit dossier proof (B6)

Native Rune Story Threads now open in read-default mode for the existing
accepted focused owner. This milestone uses the existing typed campaign,
origin, rich-note and public-card contracts. No new schema/core, publication,
mechanics or legacy changes are introduced.

## Behavior and scope

- Read mode displays the accepted title, status, optional GM-only reference
  reminder, written origin/source label, exact historically resolved session
  and beat identity, private connection context and rich notes. Unknown
  nodes remain opaque/retained unchanged; image rendering uses the existing
  bounded private renderer. At a measured 900 px pane width both read and
  Edit use two independent narrative/connection stacks; narrower panes place
  reminder/origin before connections and longer notes.
- Explicit **Edit thread** enters a new owner incarnation. Text, status,
  written/source origin, exact typed session or beat origin, and both private
  rich-note documents are one local draft. Apply changes submits one
  whole-owner mutation; Cancel returns to the accepted read page. Campaign
  Save is separate and refuses a local draft until Apply or Cancel;
  confirmation Save likewise directs the GM to cancel the confirmation
  and resolve the dossier explicitly. Dirty navigation remains blocked;
  background drafts surviving tab closure are not introduced.
- Historical origin retains omission, unavailable/archived references and
  exact stable composite session/beat identity; duplicate titles and
  duplicate beat IDs in different sessions do not conflate provenance.
  Merely browsing a session is not a mutation. Existing private People/
  Locations/Factions relationships are a distinct authoring transaction:
  this page reads their accepted links and context, but does not silently
  alter or merge them. Connected sessions browsing and separate public
  cards remain independent; their controls are not admitted inside Edit.
- Exact owner scope is host generation, mode generation, package, campaign/
  revision, thread, focused layout/pane/tab and editor epoch. Direct editor
  transitions wait for pending view-position checkpoints. Transient modal/
  prompt remounts rotate the draft callback epochs while retaining valid
  local draft content; prior note copy/range/image leases are invalidated.
  Rich note mutation admission requires the exact ordinary Thread Edit, so
  read mode does not mount those controls. Metadata, origin-search and
  rich-note preedit are dirty and cannot submit before completion. Late
  detached metadata or origin/notes are retained for explicit copy/discard,
  and stale callbacks never write a new owner.
- Serial worker checks the complete independent raw pre-update campaign
  and accepted owner, then `thread.update`, exact acknowledgement and
  independent `thread.get`, then the complete independent raw post-update
  campaign. Only the expected owner and update timestamp may differ.
  Existing exact typed origin and explicit public-card inspections are
  refreshed. Any inconsistent acknowledged outcome requires reconciliation
  without automatic replay. Read-page Undo/Redo uses whole-campaign history.

## Actual Linux X11 acceptance

`apps/campaign-native/scripts/verify-thread-page-x11.py` uses actual Rune
controls, keyboard and pointer, private Xvfb/AT-SPI/DBus, a disposable synthetic
package, separate player window and passive real-host wire, plus a separate
fresh CLI process.

Passing evidence `/tmp/thread-page-proof1` uses exact native SHA-256
`833760795f2c293f3de99a3982bbafe810ff853c4db1311eaf431b16ad3c68b9`
and compatible v27 host
`cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.

- An original historical origin is an archived session and exact
  `same-beat` ID. Two active sessions have identical titles and identical
  beat IDs and titles. The original thread also has a same-title sibling,
  a private NPC relevance link, formatted note leaves and an opaque node.
  Actual read mode shows no title input, original reminder/origin/notes/link,
  historical archive state and exact session/beat identity. Actual window
  resize 1600→1080→1600 verifies wide/narrow/wide measured read stacks.
- Stage the separate saved explicit public thread card, Play and Pause.
  Enter Edit; separate card, private-link and Connected sessions controls
  are unavailable. Revise title/status, choose exact active session A by
  stable ID and select its same-title beat, revise a rich note; Cancel.
  No thread.update; original exact accepted historical read page returns.
- Re-enter Edit; revise title, status to On hold, private reminder, written
  origin and source label, select duplicate-titled active session B by
  exact ID and identical beat, revise both rich note leaves. Global Save
  explicitly refuses the local draft, dirty Inventory navigation dispatches
  no workspace change. Apply dispatches one thread.update at revision 1,
  exact raw owner with session B and not A. Existing note marks, opaque node,
  private link and public-card metadata all remain unchanged.
- Save at revision 2, Resume, one Undo at revision 3 and Save at revision
  4, Stop. All raw campaign data is independently restored except advanced
  timestamp, including both other sessions, archived original origin,
  identical-title sibling, marks, opaque node, private links and inventory.
  Fresh CLI exact thread and stopped/null projector checkpoint agree.
- All 87 sent/ACK pairs successful. No workspace changes, one thread.update,
  two Saves, one Undo, and stage/play/pause/resume/stop once each. Paused typed
  Live/Next remain the same separate card; actual player tree contains no
  private canary or editable input. Actual before/after Apply/after Save/
  Resume/restored player frames byte-identical SHA-256
  `696b46f3a171ee6d35215c5e0fb5a16213ff486f3c8c6cce5c289e4c4d74d66c`.
- Proof summary SHA-256
  `3a7f4c4a5aeb301459e98dc4f0a9d002c48a8b5e26ce70652e7cb2fd27bc453e`;
  raw wire SHA-256
  `48804ee8f99761fdd555a877e5c604ea0ad069808205af7c81ad272f81c3a8d7`.

Root compact locked all-feature tests 299 incl 64 real CLI journeys, format
and strict Clippy. Native default and all-feature locked tests 431 each
(+ one opt-in ignored), with separate actual owned host image job PASS;
locked default build, strict both all-target Clippy, format and diff checks
PASS. Independent source and actual evidence review APPROVE. Native unit
acceptance includes real Rune title IME,
exact page ownership, stale callback/lease revocation, explicit pending Save
refusal and independent whole-owner apply/undo. Existing tests for stale
or over-budget direct text callbacks now require retained detached input
and explicit discard, then reassert the original accepted value: detached
input is not silently ignored.

### Actual screenshots

- [Wide accepted Thread read page](../apps/campaign-native/evidence/thread-page-read.png)
- [Narrow accepted Thread read page](../apps/campaign-native/evidence/thread-page-read-narrow.png)
- [Canceled draft with historical-origin preview](../apps/campaign-native/evidence/thread-page-cancel-draft.png)
- [Complete retained draft](../apps/campaign-native/evidence/thread-page-edit.png)
- [Identical held public card](../apps/campaign-native/evidence/thread-page-held-player.png)
- [Restored accepted Thread](../apps/campaign-native/evidence/thread-page-restored.png)

This focused proof is not full rich-note-image/copy/range actual regression,
legacy background-draft behavior, other OS, physical-projector or optimized
release qualification. Existing older Thread editing verifier scripts must
explicitly enter Edit and account for responsive layout; their adaptation
and broader runner registration await prior pinned regression completion.
