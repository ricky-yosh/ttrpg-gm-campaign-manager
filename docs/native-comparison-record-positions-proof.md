# Native accepted background record comparison scrolling

An ordinary visible nonfocused active record comparison can now remember
the tab's existing vertical position without focusing the pane or mounting
an editable owner. This includes active NPC, Session, Story thread, Location,
Faction and Scene metadata comparisons under the existing ordinary focused
directory/record admission. The background record must be present in the
exact independently verified immutable comparison cache. An unavailable
placeholder, archived record, map, item, inventory, unsupported record or
specialized focused camera/catalog/dedicated editor mode is not admitted.
The existing wrapped vertical record viewport is retained; no record art,
selection, camera, authoring or Presenter behavior is introduced here.

The workspace model has one position per tab, not distinct persisted
focused and comparison offsets. Both roles restore the same remembered Y
subject to their different actual content/viewport geometry. A shorter
read-only comparison's local clamp does not, by itself, change the saved
position. A deliberate effective scroll in that role updates the same
shared position, which the next role can restore subject to its geometry.
The accepted horizontal value and other tab metadata are untouched.

The bounded per-pane serial queue now additionally records the actual visual
Y, maximum extent and viewport height of each admitted comparison mount.
Initial layout, programmatic restores, elastic-edge returns, extent/viewport
changes and unchanged/direct edge notifications establish or refresh that
local baseline without writing. A direct or momentum movement must have
finite coordinates and materially change the actual visible offset. Local
mount/role/host/package/layout/record/cache loss retires the baseline and
callback; an exact acknowledged position-only update rebases the existing
queued scopes without resetting their visual mount. The earlier guarded
preflush, exact raw acknowledgement/readback, rejection isolation,
uncertainty fail-closed and sticky Stop behavior remain.

## Actual Linux X11 acceptance

Run `apps/campaign-native/scripts/verify-comparison-record-positions-x11.py`
or selected runner case `comparison-record-positions` with the explicitly
selected stable native and general CLI binaries. The verifier uses private
Xvfb/AT-SPI and only a synthetic campaign. The focused NPC remains the sole
editable owner, with background Session, Story thread and short NPC
comparisons. Actual pointer and keyboard actions and real screenshots
prove:

- The short comparison visibly fits its pane while its remembered Y is
  10,000 and X is 31. A real downward wheel that cannot move it produces
  no position request, no changed crop and no loss of the remembered Y.
  Explicitly promote the short NPC and return to the original focused NPC;
  the same read-only crop and exact high position return without a write.
- Enter actual focused NPC editing and type a private note draft. A real
  Session wheel submits a vertical position with a deliberate two-second
  ACK delay; a second-pane Thread wheel arrives before that ACK. Both
  independent writes are accepted, Session X17/Y240 and Thread X23/Y480.
  The original note accessibility object remains focused and accepts
  continued typing without reacquiring focus. Both comparison crops
  visibly change from real motion; the short record remains unchanged.
- Explicitly cancel the focused draft. Promote the Session and return;
  compare matching read-only role crops, not unlike editor geometry.
  The same exact comparison crops survive this role remount, GM/Presenter
  mode changes, explicit confirmed Save Layout and a separate ordinary
  GUI launch with no test proxy. All compared crops have AE0.
- A separately staged/played/paused player window remains pixel-identical
  throughout (AE0). Explicit Stop closes the window. Independent fresh
  CLI readback confirms the entire campaign equals the initial snapshot,
  the exact saved and working named arrangement and selected focus remain,
  the three tab X/Y pairs are unchanged, and Presenter is stopped with
  null Live.

The two position-only host writes are audited against complete raw workspace
baselines and independent readback: only the active target tab Y, same
semantic destination history/recently-closed snapshots, workspace revision
and corresponding layoutDirty may change. Four explicit focus operations
(promote/return twice), one confirmed layout Save, opening and the explicitly
requested Presenter operations/elapsed heartbeat are the only recognized
mutations. No record update or campaign Save occurs.

### Earlier long-view clamp diagnostic

An earlier synthetic run used a long Session comparison with remembered
Y10,000 and assumed that a downward wheel at its initially clamped mount
would be a no-op. Actual pixels show otherwise: the exposed content
translated upward by exactly 36 pixels (matching shifted overlap AE0),
and the real host acknowledged Y3945.75, X17. This was genuine movement,
not an erroneous no-motion checkpoint. The full initial no-op verifier
assertion therefore failed, and is **not** counted as a passing proof.
The original accepted behavior and restoration mechanics are retained;
the final no-motion fixture uses the visibly short comparison instead.

- [Actual pre-wheel long comparison crop](../apps/campaign-native/evidence/comparison-scroll-earlier-clamp-before.png)
- [Actual moved long comparison crop](../apps/campaign-native/evidence/comparison-scroll-earlier-clamp-after.png)


## Final evidence and checks

Final actual verifier PASS `/tmp/comparison-scroll-proof3`: 85 successful paired host
acknowledgements, measurements SHA-256
`a2a064c2105aa405a811c5f471c24469062520df441174ae792d4a4e8d6394c2`.
Exact native SHA-256
`00f3c586e2567375ef3c3d92316065f372a1c1bddb6c80bc49f70fc22a51c651`,
v27 host SHA-256
`cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
Root fmt, locked all-feature tests (299, including 64 real CLI journeys)
and strict Clippy passed. Native locked default/all-feature tests each
passed 405 (+ one pre-existing opt-in ignored), strict Clippy both
configurations, fmt and locked default build passed. The real-host focused
unit check covers cache-miss/loss, a high remembered offset clamped to
nonzero visual max, no-op/programmatic/geometry notifications, genuine
motion, X preservation, exact acknowledgement and stale callbacks.
Selected runner unit tests 4/4 pass. Independent source and actual evidence review approved, including the earlier genuine-motion diagnostic.

Actual synthetic screenshots:

- [Short comparison fits despite high remembered Y](../apps/campaign-native/evidence/comparison-scroll-high-clamped.png)
- [Real no-motion wheel; unchanged comparison](../apps/campaign-native/evidence/comparison-scroll-high-no-motion.png)
- [Short comparison remounted after explicit promotion/return](../apps/campaign-native/evidence/comparison-scroll-high-remounted.png)
- [Both long comparisons scrolled while the focused private note remains dirty](../apps/campaign-native/evidence/comparison-scroll-dirty.png)
- [Matching comparison role restored](../apps/campaign-native/evidence/comparison-scroll-role-restored.png)
- [Separate fresh native reopen](../apps/campaign-native/evidence/comparison-scroll-fresh.png)
- [Unchanged held player](../apps/campaign-native/evidence/comparison-scroll-held-player.png)

Actual NPC/Session/Story thread comparison scroll is verified; Location,
Faction and Scene metadata use the same exact accepted-cache admission,
but separate actual horizontal/vertical workflows for those kinds are not
claimed. Specialized focused queue coexistence, nonfocused map camera,
additional nested editors, independent role-specific position storage and
physical/Wayland/Windows/macOS acceptance remain separate.
