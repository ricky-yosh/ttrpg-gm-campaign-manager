# Native private decorative artwork outlines

The focused GM atlas offers **Private outlines**. This deliberately bounded
editor is independent of movement, visibility, measurement and other map
tools. It supports generic circle/circular-sector decorative line art in
image pixels on fictional artwork, with an explicitly chosen artwork point.
There is no calibrated distance unit, actor or target lookup, gameplay
query, weapon or attack mechanics, damage/adjudication, or player publication.

- The directory shows accepted private outlines in mint while open. Other
  retained overlays are listed as unchanged, never edited or rendered here.
- **Add decorative annotation** opens a local draft. **Choose artwork
  point** arms only that exact current artwork/viewport/camera. Preview is
  read-only, clips to the artwork, and defaults to a distinct lavender tint.
  Mint, lavender and ochre are local preview choices, not persisted data.
- Cancel leaves the campaign and history untouched. Confirm is explicit;
  one changed retained outline is one ordinary undoable campaign edit. Edit
  preserves the exact accepted point unless a new artwork point is explicitly
  chosen. Unchanged edits are no-ops. Remove requires separate review and
  explicit confirmation.
- Dirty draft admission prevents other editor/Save/navigation changes.
  Scope includes host generation, campaign/path/revision, exact actual map
  mount, layout/pane/tab, GM mode generation, directory mount, checked
  monotonic draft incarnation and nonce, and viewport/camera at placement.
  An old callback cannot act on a different draft at the same revision or
  after switching GM/Presenter modes.
- Independent raw complete `campaign.inspect`, `map.get` and `template.list`
  are checked on load and before authoritative operations. A mutation predicts
  the exact map transition and verifies the independent complete campaign,
  map/list and exact retained `template.get` readback before adoption.
  Unchanged edits require an unchanged timestamp too. Opaque overlays and
  exact retained historical identities are preserved. Uncertain mutation
  acknowledgements retain the local mode, shape, exact point and input for
  copy and explicit reconciliation/discard; the adapter never retries.
- The GM canvas renders a separate inert decorative layer, never a player
  frame or hit-test surface. No schema, storage, CLI, legacy frontend or
  public Presenter DTO changes were needed.

## Linux verification

Disposable synthetic campaign and solid-colored fictional paper artwork
only. Exact locked default native binary SHA-256
`9268d2689c14a09453101f0dc19fb2f2b6a732de33055bb6b47db9bdc722fb63`,
stable v27 host `/tmp/presenter-sidebar-v27-host/campaign` SHA-256
`cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
Independent source reviews identified and then approved corrections to
stale draft/mode/mount callback admission, retained shape/point and strict
no-op timestamp comparison. Tests cover stale callbacks and detached input,
viewport, exact readback, opaque records, and actual unchanged updates; the
opt-in real-host test runs actual preview/cancel/create/update/no-op/
reopen/removal.

Root locked all-feature workspace: 299 tests, including 64 actual CLI
journeys, strict all-target/all-feature Clippy and format all exit 0.
Nested native default and all-feature suites each 362 passed, one existing
separate opt-in test ignored, zero failed; the decorative real-host test was
explicitly enabled with the above stable host in both runs. Both strict
Clippy configurations, format, locked default build, runner tests (4/4) and
scoped diff checks passed. Command logs: `/tmp/decorative-gates/`.

The private X11/AT-SPI verifier uses software Vulkan, separate actual GM
and player windows, physical pointer clicks and text inputs:

1. Actual Play/Pause on a synthetic public picture; open GM private
   outlines, switch GM/Presenter modes and back (directory invalidated),
   choose a decorative artwork point, obtain a read-only preview, cancel.
2. Create one retained circle at a different explicit point; edit the same
   outline to a circular-sector decoration, preserving that point, choose
   ochre as a temporary preview tint and confirm. One unchanged edit is
   acknowledged at the same revision.
3. Review and remove the new outline, close the directory, **Undo** once
   to restore the edited decoration, then explicitly Save. The independently
   reopened raw campaign equals the initial baseline except the precise new
   retained decoration and update time. A historical oversized decorative
   overlay remains opaque and unchanged.
4. The paused player's screenshot pixels are identical before/after; the
   private decoration IDs and pixels are absent from the player. Exact
   public Live replies and fresh stopped held checkpoint are unchanged.
   Fresh native reopen renders the retained private outline again.
5. Separate malformed-ack fixture: a proxy substitutes an unsupported
   envelope for a real accepted create. Private exact input and point remain
   copyable. Explicit Refresh, local draft discard and one Save reconcile
   exactly the one authored edit, without retry. Independent fresh CLI
   readback proves no unrelated changes.

Actual selected case passed with 117 successful wire replies in the normal
case, 15 on fresh native reopen, and 42 underlying real-host successes in the
malformed-ack case (the single altered create acknowledgement is deliberate).
Normal wire has four read-only previews, one create, two updates (one exact
no-op), one remove, one Undo, one explicit Save. Recovery has one real create
and one Save, no retry. The two held player PNG files have identical SHA-256
`9efacae29a59aa73a7144527591d5bb6f092deca2ec19724d76a9920899e7281`.
The stronger verifier checks actual GM outline colors are rendered in the
correct stages and all three private ink colors are absent from the player.

Independent source and actual evidence reviews approved. The selected
synthetic regression runner completed **3/3 PASS**, no timeout/drift:
compound-pin 32.13s, decorative-outlines 53.31s, map-display 171.76s.
Report `/tmp/decorative-outlines-selected-final/report.json`, SHA-256
`b91b9cd9f6e022424325384a648330c33e9170ff24c66e27c67473a12a11c4de`.
Start checkout `935a8732508c986ded46f0a810fd72e88c82e21c` was dirty with
this milestone's verified source and staged verifier; checkout identity is
not binary build provenance. The runner separately pins both executable
hashes and every tracked verifier identity throughout execution.

Screenshots:

- [Separate retained and temporary private ink](../apps/campaign-native/evidence/native-private-decorative-outline.png)
- [Unchanged held player picture](../apps/campaign-native/evidence/native-private-decorative-player.png)
- [Copyable retained draft after explicit Refresh](../apps/campaign-native/evidence/native-private-decorative-recovery.png)

This is a bounded generic artwork editor, not a full map-tool, attack-area,
physical-monitor, other-OS, optimized-release or whole-product parity claim.
