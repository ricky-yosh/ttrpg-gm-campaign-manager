# Native recovery of unapplied local buffers

This slice distinguishes **A** (last explicit saved package), **B** (accepted
unsaved authoring), and **C** (unapplied local editor text). The automatic
recovery snapshot captures B and bounded private C fields separately; C is
not merged into campaign authoring, never sent to Presenter, and never
implicitly Apply/Save'd. The source package is only informational
provenance and managed authoring asset resolution; it is never reopened or
overwritten by restore.

Recovery v1 accepted-only snapshots retain their exact format and digest.
A nonempty private local field array uses recovery format v2, parsed
presence-strictly; older v1 readers cannot open a v2 artifact. The verified
summary exposes a count and private-array digest but not values. Explicit
restore reads private fields with the exact inspected whole-file digest
and verifies their independent array digest and bounded label/count/byte
limits; the accepted detached B package restore itself still uses the exact
original restore acknowledgement/readback. The GM can review or explicitly
copy C, then discard retained review input before normal authoring/save.
There is no silent rebasing or automatically replayed mutation. A detached
review can checkpoint its exact own retained C again; unrelated previous-host
detached text does not inherit this admission.

The native collector includes exact dirty NPC name/description/reference and
note leaves/structure, ordinary structured candidates for NPC, session,
thread, item, dossier and inventory, and supported retained faction,
relationship, capture and marker label text. Composition is preserved
separately where mounted. Other specialized states and inaccessible/
over-budget candidate content remain bounded limitations, not silently
advertised as complete raw editor serialization. The 512-field / 4 MiB
private review budget prioritizes individual fields ahead of candidate JSON
and adds an explicit coverage warning for omitted fields. A private
recovery field may be preview-truncated in the renderer; explicit Copy
accesses its full retained value. The existing full snapshot 112 MiB
budget still applies.

A passive automatic checkpoint must not interrupt local lifecycle filename
typing. The first real journey exposed a partial path on X11 due to entire
toolbar inertness; exact auto-checkpoint ticket admission now retains local
text input but leaves all authoritative lifecycle controls disabled.

## Evidence (development candidates, synthetic data only)

- Root all-feature 310 tests (215 core, 69 public CLI journeys, 21 media,
  3 CLI, 2 diagnostics); presence-strict v1 injection regression and exact
  A/B/C public CLI recovery, with no original write, no history, no C
  in accepted/Presenter data, and explicit new detached identity.
- Independent review found aggregate size, v1 raw shape, detached C
  recheckpoint and local toolbar input issues; these were addressed.
- Initial actual run `/tmp/local-draft-recovery-proof` failed on the
  first Save path typing; the failure and partial-path screenshot are
  retained. Complete no-proxy ordinary X11 A/B/C run following the
  lifecycle fix passed in `/tmp/local-draft-recovery-proof-v2`. Report
  SHA-256 `1b9114d3a7d4a46cd4abc438bf1b4c3c2c67c32a79847702eea84f24b1ae8c18`.
  Host SHA-256 `415627a5aef0b6242b2b87f135b1492e8b5128863c6ec469a9176d3cfa03aa1b`,
  native SHA-256 `0576694acd23ec0065736bd48158b755c14512dde8407ec1ff8424a89b8714d0`.
  The independent original readbacks before/after killing the exact
  sibling and GM process agree. The selected snapshot's B campaign omits
  C, the explicit GM review shows C, a fresh review checkpoint contains C
  again without accepting it, and explicit discard then Save creates a new
  clean detached package containing B only. Evidence includes
  `retained-unapplied-C.png` and `review-recheckpoint.json`.
  The digest strengthening was added after this pass; exact final candidate
  verification is recorded separately below.

The digest-strengthened complete no-proxy A/B/C proof also passed in
`/tmp/local-draft-recovery-proof-digest` (report SHA-256
`ac275ffbda1e8ddc6fb24746eb8fff73aa7278878274ee7043f2742c8b7ab306`;
host `a14ca5654306eec0e6680e659ca8dcd4dd4e7d1c4be81f897d22d456104f428b`,
native `c890bc1d114af240cc1fc29e6f9e2bec21c9dd1a142049a2e1727010c09abfcc`).
The final source additionally boxes the larger typed restore request
(denied-warning Clippy) and extends raw retained fields for session
metadata, selected beat notes/titles, artwork, scene, card, session place,
creature, decorative outline and compound drafts. Those additions are
not a claim of complete serialized workflow/geometry/asset/IME state.

Final nested all-feature tests: 448 passed (one opt-in ignored);
default 448 passed before the final coverage-only additions, and denied
warning Clippy passed both final configurations. Root all-feature
310 passed, focused public CLI recovery journey passed and root strict
Clippy/fmt passed. No legacy files or original campaign packages changed.

## Final combined-development-candidate A/B/C regression

The complete no-proxy A/B/C journey was subsequently rerun on the same
immutable pair used for the marked clipboard and specialized/direct navigation
proofs. Actual abrupt termination of the exact native process and its sibling
host, original A preservation, accepted unsaved B restoration, separate private
C review and exact recheckpoint, and explicitly discarded C followed by a
detached saved B-only package all passed again.

Report `/tmp/native-final-abc-recovery/report.json` SHA-256
`bbc3a9576d50521ba84e7203e3bf1b8fab2284f08e5e971efa5b56bce05fe30b`;
native `ff99e527cb4e0bb97eb914626d34148960b67b82cea1b96cab048740099b066a`,
host `a14ca5654306eec0e6680e659ca8dcd4dd4e7d1c4be81f897d22d456104f428b`.
The final evidence retains independent source and detached raw readbacks,
`review-recheckpoint.json`, and the actual `retained-unapplied-C.png`.
The scope remains bounded copy/review recovery, not silent in-place
rehydration or power-loss qualification.
