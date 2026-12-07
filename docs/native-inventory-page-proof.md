# Native shared party inventory read/edit and projection proof (B4)

This milestone completes the currently documented name-based shared inventory
workflow in the native Rune GM page, using the existing core inventory record,
history, CLI and saved-only Presenter snapshot. No campaign schema or legacy
application changes are needed.

## Behavior

- The focused shared inventory opens as the accepted **read-only** row list:
  gold, named item/material entries, positive whole quantity and optional public
  note. Explicit **Edit inventory** creates a new local draft incarnation.
  **Apply changes** submits the whole owner once; **Cancel** discards the
  draft. Both return to read mode after the appropriate exact acknowledgement
  or local discard. Campaign Save remains the existing persistence/publication
  boundary; the existing global Save can submit a valid local draft first.
  Explicit pending campaign-confirmation Save also uses the exact prior owner
  scope, without enabling any underlying editor input while the prompt is
  visible.
- Edit supports literal nonnegative whole gold, item/material category,
  positive whole quantity, name and public note, explicit add/remove and
  a stable local ID for a new entry. Invalid integer syntax, zero quantity,
  above interoperable safe-integer bound, empty/whitespace name and unfinished
  text composition refuse the entire candidate. No automatic clamping,
  inventory award, transfer or derived quantity/gold is introduced. The local
  editor retains over-limit accepted text unchanged; its bounded raw and
  entry/identity budgets fail closed rather than truncate a candidate.
- Scope is the accepted host generation, campaign/package/revision, GM mode,
  focused layout/pane/tab and editor epoch. Late inputs for a stale scope
  or removed identity are retained in a bounded scratch surface, never
  rebound to a different entry. IME preedit counts as dirty, is retained
  visibly if detached, and cannot commit before completion. Dirty navigation
  stays guarded. Retained uncertain drafts are copyable/discardable, with no
  automatic retry or publication.
- The worker checks an independent exact pre-update whole campaign snapshot,
  then `inventory.update`, exact expected receipt (only documented core
  name/note trimming, same revision for exact no-op or exactly +1 for a
  change), independent `inventory.get`, and exact whole post-update campaign
  record. Other campaign values, IDs, ordering and untouched fields must
  remain unchanged except the core's update timestamp. Reconciliation fails
  closed on an inconsistent acknowledgement; a valid old-owner confirmation
  Save followed by switch is accepted only against the exact previous mount
  and unchanged local candidate.
- Read-page Undo/Redo invokes existing whole-campaign history, not a targeted
  or optimistic local edit. All inventory fields are explicitly player-facing,
  but neither editing nor Apply publishes the unsaved working value. While
  paused, Save updates saved Next, the separate player window holds exact
  Live, and Resume explicitly publishes the updated public inventory.
  Stop clears the output. Unrelated private NPC/catalog records remain
  outside the public snapshot.

## Actual Linux X11 verification

New `verify-inventory-page-x11.py` uses only a disposable synthetic package,
private Xvfb/DBus/AT-SPI, physical keyboard/pointer input, a passive real-host
wire log and independent fresh CLI readback.

Passing proof `/tmp/native-inventory-page-proof2` used exact native SHA-256
`a86ca11745ac73f4e80eb074e32f97c7d6c75ab2b67ee80cc32bab9f00409da1`
and v27 host
`cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
The initial proof attempt was stopped by the verifier when the synthetic
empty-name BackSpace input did not settle; the final verifier enters one
literal whitespace character and checks the exact validation error instead.
The failed run was not counted as a pass.

- Read-default with actual absence of input/Add controls; stage saved
  inventory, Play and Pause. Reject fractional gold, zero quantity and
  whitespace-only name locally, no owner write. Edit gold, name, quantity,
  public note plus new material/depleted removal, then Cancel: zero owner
  updates and accepted baseline restored.
- Re-enter Edit; gold 7 → 25, existing item renamed, category switched to
  material, quantity 3 → 6, note revised, depleted second entry removed,
  new material with quantity 2 and distinct stable ID added. Dirty tab
  navigation rejected; one `inventory.update` at exact revision 1 with
  exact full candidate. One Apply, no Save yet, independent get and full
  pre/post campaign comparison.
- Separate Save while paused: public typed Next contains exact modified
  inventory, held actual player image unchanged after both Apply and Save.
  Resume publishes the updated public-only rows on the real player window;
  accessibility tree has no editable controls or private canaries. One
  campaign Undo then Save restores exact original inventory and Live. Stop
  and independently reopen the full package. All campaign data exactly
  matches the original except the explicitly advanced `updatedAt`;
  no catalog award, record changes or navigation mutations.
- Independent final reviewer confirmed 63 exact paired successful
  authoritative replies, no workspace writes, one update, two Saves,
  one Undo, stage/play/pause/resume/stop each once, full raw campaign
  preservation and exact public/held behavior. All four held-before,
  after Apply, after Save and restored Live PNG SHA-256 values are identical:
  `ac51bbbce75d393b74da7996ca48d0c640ffac8fde1b4e90119af3c0de651868`.
  The resumed PNG differs,
  `cf70a31eea736982b47314edffa4add4e77ee27bd04e01656898c4873423f54d`.
  Proof summary file SHA-256
  `db58aaccb3fc60067b359968bc74f82ce2ca407581941e81042c61ab67f5ad57`.

Root compact locked all-feature tests passed 299 incl 64 actual CLI journeys,
format and strict Clippy. Nested native default and all-feature tests passed
393 each (+ one existing opt-in ignored), strict both all-target Clippy,
locked default build, format/diff and Python syntax checks. Source and actual
evidence were independently reviewed. Focused tests also exercise real Rune
IME, stale input, invalid actual pending Save confirmation and an exact
accepted old-owner acknowledgement before campaign switch.

### Actual synthetic screenshots

- [Read-only accepted inventory](../apps/campaign-native/evidence/inventory-page-read.png)
- [Canceled local draft](../apps/campaign-native/evidence/inventory-page-cancel-draft.png)
- [Complete retained draft](../apps/campaign-native/evidence/inventory-page-edit.png)
- [Held player after Save](../apps/campaign-native/evidence/inventory-page-held-player.png)
- [Resumed updated public snapshot](../apps/campaign-native/evidence/inventory-page-resumed-player.png)
- [Restored GM read view](../apps/campaign-native/evidence/inventory-page-restored.png)

Item links/automatic awards, character inventories, transfers and rule
automation remain expressly deferred. No other OS, physical projector,
release packaging or full regression claim is implied.
