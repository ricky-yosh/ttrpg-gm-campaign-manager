# Native focused record editor tab view positions (Linux)

This extends the E1/E2 [ordinary directory view position slice](native-tab-view-positions-proof.md)
to ordinary **focused GM record owner editors**. NPC, Session, Story thread,
Location, Faction and Scene are admitted only when their accepted editor and
active lifecycle state are available for the exact focused destination. An
NPC, thread or session record has its own remembered position, rather than
inheriting the offset of another tab in the same pane. Session Read / Quick
Capture and Edit share the outer tab viewport. Nonfocused comparisons,
archived/unavailable records, dedicated relationship/faction/public-card/place/
artwork modes, item catalog/detail, inventory, map camera, and nested note
scroll surfaces are outside this slice.

The shared checkpoint identity contains the full semantic destination
(including exact record kind and ID), tab, active pane/layout, host generation,
package path/campaign, campaign/workspace revision, GM mode generation and
viewport mount incarnation. The ordinary editor remains vertical-only (so
text continues to wrap at the pane width), while the existing two-axis
directory behavior remains unchanged. Accepted horizontal metadata of a
vertical editor is not clamped away. A viewport is restored on mount, never
by treating initial layout, programmatic/IME caret-follow, resize or elastic
return as user motion. Only direct/momentum scroll from the current observer
is accepted. Settings, Palette, Presenter and retained-draft recovery
replacements invalidate the mounted observer. Dedicated local record mode
changes wait for an already queued checkpoint rather than dropping it.

The existing serial typed `workspace.apply/setPosition` route verifies the
raw baseline and exact complete acknowledgement plus an independent readback.
It changes the owner tab's scroll coordinates and refreshes existing matching
semantic visits without creating history, changing the history index, saving
the named layout, changing campaign revision/records, or editing/publishing
player output. A position checkpoint adopts only workspace state -- not a
generic model refresh -- retaining the current owner editor and local text.
Explicit Stop has priority and no private position preflush; uncertain
acknowledgements fail closed. A real-host regression exercises direct scroll,
a dirty text race with checkpoint adoption, ignored initial/programmatic/
edge-return motion, stale local submode and whole-view remount observers,
no pending-position drop on immediate local mode request, and active focused
admission for Session/Thread/Location/Faction.

## Actual private Linux Rune/X11 acceptance

The deterministic synthetic fixture has a public NPC with fourteen long
private note blocks, a Session with long note sections, and a Thread with
long private situation/possibility notes. The actual 1450×1150 GM window
and a separate nonoverlapping paused player preview are run on a private
Xvfb display, xfwm4, D-Bus/AT-SPI and temporary profile. Real wheel
events, native text typing and focused controls, wire method/action and
acknowledgement audit, screenshot comparisons, and independent CLI package
reopen verify:

- Distinct ordinary record view offsets, with actual long note rendering
  restored through tab switching, Back/Forward, GM/Presenter local mode,
  close/reopen, split/move and named layout save. Content crops compare
  pixel-exactly relative to the pane's settled border; heartbeat can move
  the entire pane vertically by 36px and fractional layout animation is
  allowed to settle before comparison, not treated as matching content.
- A real dirty NPC note remains local when wheel input triggers a second
  position-only checkpoint. More actual typing remains in the same focused
  text field across that checkpoint; GM mode navigation is blocked, and no
  record update or campaign save is sent. Only explicit Discard restores
  the original note. The latest accepted tab position remains.
- All position calls have exact independent before/after status reads. The
  working layout is explicitly saved with confirmation. A new CLI
  process reopens the package and checks the captured offsets, exact saved
  versus working arrangement, unchanged committed campaign, stopped
  presentation and null Live. The separate held player screenshot is
  pixel-identical before and after (AE=0).

Reproduce the isolated case with a matching built native and v27 host,
Linux system Python with Gio/GLib and Pillow, Xvfb, xfwm4, xdotool and
ImageMagick:

The aggregate runner invocation below is historical, matching this proof's
frozen registry. For current checkouts use the explicit profile and build hash
pins in [selected native regression batches](development.md#selected-native-regression-batches-linux).

```sh
CAMPAIGN_HOST=/path/to/campaign CAMPAIGN_NATIVE_BIN=/path/to/campaign-native \
  /usr/bin/python3 apps/campaign-native/scripts/verify-record-editor-view-positions-x11.py /tmp/record-scroll-proof
python3 scripts/verify-native-regressions.py --case record-editor-view-positions \
  --case tab-view-positions --host /path/to/campaign --native /path/to/campaign-native \
  --evidence /tmp/record-scroll-regression
```

This is a bounded actual Linux acceptance of vertical outer editor
positions; it does not qualify every Location/Faction/Scene subview or
nested editor, keyboard scrolling, nonfocused record positions, actual
horizontal-overflow content, physical IME/device/platform parity or all
legacy geometry. Other scope is tracked separately.

## Recorded exact pair and screenshots

The selected regression runner passed both cases: existing directory
positions (22.10s) and ordinary record positions (36.42s) on native SHA-256
`6a22194fa9cdfa614c716df8aaf468c93ae1f0f768232e2eac2e53a13e6107e8`
and host v27
`cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
Report: `/tmp/native-regression-record-view-positions-final/report.json`,
SHA-256 `b4c10046cbd45ff2048fe46b461105ac2e063c8df71360f1285167b87da7650b`.
Measurement JSON SHA-256
`ffd74484a46178b53851282e898cb3f20c59ea047695f78fd4cbaf22d8a48760`.
The initial clean wheel checkpoints were NPC y=480, Thread y=240 and
Session y=480; a later dirty NPC wheel checkpoint moved the remembered
position to y=240. The trace contains exactly four position-only checkpoints
and sixteen deliberate workspace actions; their independent status reads
and acknowledgements match. The held player images were byte-identical,
SHA-256 `b5120dadb6ee1c87912869155ba14d30a15228762d20a29c14ffabfa98994dbf`.

Both nested default/all-features native suites passed 368 tests (+ one
pre-existing opt-in ignored), strict Clippy in both configurations, fmt
and locked default build. Root all-features passed 299 tests including
64 actual CLI journeys, strict Clippy and fmt. Independent source review
and actual screenshot/trace cross-check approved.

- [NPC scrolled private notes](../apps/campaign-native/evidence/record-position-npc-scrolled.png)
- [Story thread restored through Back](../apps/campaign-native/evidence/record-position-thread-back.png)
- [Session restored through Back](../apps/campaign-native/evidence/record-position-session-back.png)
- [NPC restored after GM/Presenter mode](../apps/campaign-native/evidence/record-position-after-mode-switch.png)
- [NPC after split](../apps/campaign-native/evidence/record-position-npc-split.png)
- [NPC moved back](../apps/campaign-native/evidence/record-position-npc-moved.png)
- [Dirty private text retained during scroll checkpoint](../apps/campaign-native/evidence/record-position-dirty-scroll.png)
- [Explicit Save Layout confirmation](../apps/campaign-native/evidence/record-position-save-confirmation.png)
- [Unchanged held separate player window](../apps/campaign-native/evidence/record-position-held-after.png)

## Current v30 strict follow-up

The exact `9a72789` native development candidate completed this full
actual private Linux X11 workflow again after the draft and passive
mode-history corrections. The verifier now resolves exact controls
without an expensive complete-tree scan, crosses the restored scrolled
viewport with real wheel input to physically reveal Edit, uses one
visible Edit gesture and actual Ctrl+End typing into the visible exact
multiline note field, and retains the same focused field and exact
text across dirty wheel input. The GM remains in GM mode during typing;
the new owner's mode decision is verified by the separate draft
navigation proof, not a legacy disabled-button expectation.

Evidence: `/tmp/v30-record-ctrlend`; measurements SHA-256
`02df138682324057cde82a940f004dac810b969547fae1abda7d1cec2c0f23ae`,
full wire SHA-256
`7ce7d6fe9dac2fee2c961bd65053c5bf91282a8c617bcb8885105c6a692fca71`;
exact native SHA-256
`5f3ff9b2594f99603c823e99d1c5e582e1cdea1e3a31b48c54a75f0b373db6f6`,
host SHA-256
`bdcb57f4221db9cbc774899cac760e2c95850242ffb659bfe2e3f46359fcee01`.
Session y=480, Thread y=240, NPC clean y=480, real Edit reveal y=0,
Edit clean y=480, retained dirty draft after wheel y=270.75. The
complete retrospective before/after/readback audit includes every extra
physical reveal/restore checkpoint. All history/tab/reopen/dock/mode
restorations, exact same-state content pixels, held player equality,
explicit layout confirmation and fresh independent CLI reopen passed.

Earlier v30 attempts remain at `/tmp/v30-record-current`,
`/tmp/v30-record-current-final` (Edit visibility/AX observation) and
`/tmp/v30-record-cancel` (multiline End append). The final pass is
additive evidence, not a rewrite of any earlier failure.
