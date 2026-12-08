# Native session beat authoring

The focused active GM session's **Edit session** pane now includes an ordered
private beat subdraft. A blank beat is created locally only after an explicit
Add, using a fresh UUID v4. Select an exact beat to edit its title, Planned /
Happened / Skipped status or rich-note leaves and supported structure; move
it up/down in the same draft. Remove is a two-step local review and confirm,
with a cancel path; the review includes the exact beat ID, existing
note contents, plan presence and count of retained historical thread origins.

Session metadata, four top-level note documents and all beat edits share the
same owner Apply and the same `session.update` history entry. Neither Add,
Remove, note edits, ordering nor local selection independently calls the host.
Pending review, composition, stale or detached private input blocks candidate
submission; Save cannot bypass those guards. Existing plan fields and the
recorded visits and generic references remain exact, including legacy padded
IDs; removing a beat explicitly removes only its own plan. Retained thread
origins, including archived and unavailable historical sources, are not
rewritten. Fresh IDs are reserved against current, historical same-session
origins and same-owner local retirements; the same raw ID in another session
is a different identity.

The editor is mounted to the exact host generation, package path, campaign,
revision, layout/pane/tab, session, owner epoch and beat-selection nonce.
Retained notes use the standard lossless private rich-note editor; stale
events cannot bind to another beat. The worker verifies the original raw
session and thread-origin catalog against an accepted campaign inspection
before mutation, then checks the exact normalized result, independent
`session.get`, and complete raw campaign transition (the normal updated
timestamp may change only for an advancing campaign revision). The typed
adopted snapshot comes from that same verified raw body. Any unsupported or
inconsistent acknowledgement requires explicit Refresh and exposes retained
private input for copying or explicit local discard, never automatic retry.

The scope is **private beat metadata and rich text/structure**. Existing
opaque note data, marks, image and caption data are retained; mounting,
preparing and inserting a selected beat's private inline image is a separate
milestone, not claimed here. Session Places remains the separate explicit
recorded-visit/plan authoring editor. No implicit discovery, re-link,
publication, stage/play or other Presenter change.

## Synthetic actual verification

Stable v26 real host SHA-256
`bc504398a4a64ac68e2d3dfbe7c71c7f9806327472e00b448982ccb19cbd5713`;
native exact executable SHA-256
`34ef5cb52eb0630bf31a91a6694dc59120818a4d2cd36022d54d81b9e31948cb`.
Rune real input/rendering scripted at 1600 × 1900 using software Vulkan.
The verifier creates only disposable synthetic packages.

- Normal: `apps/campaign-native/scripts/verify-session-beats.py /tmp/native-session-beats-exact`.
  Exact padded retained beat IDs, two active/archived thread origins into one
  reviewed removal, an already-unavailable historical origin, and another
  session with the same raw ID. The UI changes owner metadata and a top-level
  private note, retains and edits a marked/opaque beat note and plan, creates a
  new blank beat with a heading and note, changes statuses and reorders,
  reviews removal, tests guarded Save/navigation, cancels then confirms.
  One owner Apply, one Undo and Redo, then explicit Save. The proxy captures
  exactly one `session.update` with the full expected owner and unchanged
  references; independent fresh CLI verifies the whole campaign, exact fresh
  UUID, both note documents, archived and unavailable origins, other session,
  and the previous stopped/paused public Live/Next projection and typed
  selections, with no private canary and no active player.
  [Accepted ordered draft screenshot](../apps/campaign-native/evidence/session-beats-accepted.png).
  A second fresh actual GUI open/select/scroll shows the persisted new heading
  and exact generated beat identity, without committing an edit:
  [reopened beat note](../apps/campaign-native/evidence/session-beats-reopened-note.png).
- Recovery: `apps/campaign-native/scripts/verify-session-beats.py /tmp/native-session-beats-recovery-exact --recovery`.
  The proxy forwards the real host mutation exactly once, replaces its
  acknowledgement with an unsupported synthetic shape, and verifies explicit
  Refresh → copyable retained beat order/IDs and private notes → explicit
  local discard → Save. No automatic replay, Undo/Redo, or unrelated
  mutation. A fresh CLI independently verifies the same accepted transition.
  Recovery frame 2 explicitly shows both exact draft IDs/status/order and
  selectable retained note text; [post-discard accepted screenshot](../apps/campaign-native/evidence/session-beats-reconciled.png).
  Both actual runs passed; strict discovered query/mutation allowlist and
  all-success envelope checks were also re-evaluated against both captured
  exact wire logs.

Source checks passed: required root format, all-feature locked workspace
(295 tests), strict Clippy; native default/all-feature locked tests (314/314
each), strict all-target/all-feature Clippy, locked build and format.
Independent reviewer approved source and actual evidence. No legacy source
or original campaign data changed; no physical monitor or release claim.
