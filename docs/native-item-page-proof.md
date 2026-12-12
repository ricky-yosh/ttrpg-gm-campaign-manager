# Native item dossier read/edit and separate public card proof (B5)

The item catalog remains GM-only by default. This milestone extends the
existing native typed compound item editor and accepted catalog, without any
schema, core, legacy or automatic inventory changes.

## Scope and behavior

- Existing focused active catalog items open as an accepted **read-only**
  dossier: item name, optional description and private GM notes, and existing
  typed property definitions/values in accepted definition order. Zero, false,
  explicit empty text, unset and named choice are separately represented;
  the existing raw accepted values and untouched fields remain intact.
  Explicit **Edit item** starts a new local incarnation. **Apply changes**
  submits one compound owner/definition candidate; **Cancel** discards and
  returns to the original read view. Creating a new catalog item can enter
  Edit only after verified creation and exact focused owner acceptance.
- The existing local staged-new-definition builder remains available in Edit;
  no existing definition editing/deletion or templates are added. Global
  Save never applies a local item dossier draft implicitly: Apply or Cancel
  first. Campaign switch/close confirmation Save likewise instructs the
  user to cancel that prompt and resolve the item draft explicitly. Dirty
  navigation is guarded. Existing read-page campaign Undo/Redo operates
  on the single accepted item+definitions history transaction.
- Input and mutation authority is checked against the exact host generation,
  GM mode, package, campaign, revision, item, focused layout/pane/tab and
  editor epoch. Mode transitions wait for pending view-position checkpoints;
  transient local modal/prompt remounts revoke old epochs without losing
  retained draft content. IME composition is dirty but cannot submit before
  commit. Late detached input or mismatched owner is retained for explicit
  recovery and never accepted into another item.
- Existing separate artwork, knowledge, links and public-card authoring
  remain independent from the item dossier transaction. In particular a
  saved text-only explicitly revealed public card never falls back to the
  private item dossier. Catalog edits never award shared or individual
  inventory items and do not automate mechanics.
- The serial worker verifies the exact accepted raw owner+definition array
  in the independent pre-update whole campaign, dispatches a single
  `item.update`, validates exact accepted owner and ordered definitions in
  its ACK, obtains an independent exact item owner from `item.get`, then
  verifies the independent full post-update campaign against the expected
  compound change. `item.get` returns the owner only; the whole-campaign
  readback separately proves the definition array. Unrelated entries,
  private/public-card fields, inventory and the remainder of the campaign
  are preserved; the normal changed revision and timestamp are expected.
  Acknowledgement/readback uncertainty fails closed with retained text,
  no silent retry.

## Actual Linux X11 proof

`apps/campaign-native/scripts/verify-item-page-x11.py` uses a disposable
synthetic campaign, private Xvfb/DBus/AT-SPI and actual Rune keyboard/pointer,
separate player window, a passive real-host wire log, and independent fresh
CLI readback. It does not touch original campaign data.

Passing evidence `/tmp/item-page-proof2`:

- Native SHA-256
  `a536fb05153c5f886dad30b408171b501e48a09f4842820681fa9eb25515c41a`.
  Compatible v27 host SHA-256
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
- Exact item selected in a package with another same-name item; accepted
  read-only property order/value assertions: zero, No, Plain, Set (empty
  text), Unset. Stage its separate saved public card, Play, Pause.
- Actual Edit disables separate artwork/public card transitions. Mixed
  private description, number, checkbox, choice and staged definition
  canceled, including new field set: no mutation; exact original read page
  restored.
- Re-enter Edit, update private name, description and notes; number 0 → 7,
  false → true, Plain → Fine, explicit empty inscription → unset, optional
  unset → explicit text, stage a checkbox definition Attuned and set false.
  Actual global Save rejects the un-applied draft with explicit guidance,
  dirty Inventory navigation does not move or dispatch a workspace action.
  Apply submits exactly one owner + definition mutation at revision 1.
  Independent whole campaign and item readback verifies the exact compound
  result before returning to read mode.
- Save at revision 2, Resume, one campaign Undo at revision 3, Save at
  revision 4, Stop. Both fresh item and ordered definitions, whole raw
  campaign (apart from advanced update timestamp), original inventory and
  stopped/null public checkpoint are exactly restored. The other same-name
  item and public-card metadata were never changed.
- Exact 80 successful sent/ACK pairs, no workspace changes, one item.update,
  two Saves, one Undo; stage/play/pause/resume/stop each once. Paused typed
  Live/Next remain the exact separate saved public card; real player
  accessibility excludes private canaries and editable controls. The held
  before, held after Apply, held after Save, resumed and live restored PNGs
  are byte-identical SHA-256
  `cb272f9a6cb338a460f5c0dcb8554270264c3dea24549e60aa44517e96008b90`.
- Proof summary SHA-256
  `6905d745c3a76ae6198199c216cc0e99e61935423ee2de0132e04128aa350238`;
  wire SHA-256
  `cd6767d8d1beeaa2981153c871f9c49ec0d8204943e310c7de242ba31df6c48e`.

Earlier `/tmp/item-page-proof1` at native 95fa256b… reached exactly one
compound update and independent owner GET, then failed closed because the
initial worker check incorrectly required item.get to include the definition
array. This failed attempt is not a pass; the protocol distinction was
corrected in source as described above, and the complete fresh synthetic
proof was rerun on the corrected pin, not replayed against the mutated
failed-run package.

A separate synthetic creation-only run `/tmp/new-item-proof1` used the
byte-identical final native and host pair. Actual catalog New item entered its
exact new-name editor automatically; typing a private description then
Cancel returned to read mode with description absent. One create, no
item.update, one Save; independent full raw campaign matched the original
plus exactly the name-only item (and the advanced timestamp). 32 paired
successful replies; exact four workspace actions (open catalog, selected
new ID position, open exact new item, split detail). Proof summary SHA-256
`4fa50a5df0c21d33171cfc6cf6f626ac20f1f17af8bcb6a2ef13426a745040fe`,
wire SHA-256
`5be73902f0827af0dfdd88706068cb2ebf2192721073c4b661e17feca4f11512`.
This journey is reproducible via the verifier's optional `--new-only`
argument following the fresh evidence directory.

Root compact locked all-feature tests passed 299 incl 64 real CLI journeys,
format and strict Clippy. Native default and all-feature locked tests passed
430 each (+ one opt-in ignored), with separate actual owned host image job
PASS. Locked default build, strict both all-target Clippy and format pass.
The final Clippy-only receipt type alias yielded a byte-identical native
executable to the actual proof pin. Synthetic real Rune tests additionally
verify input composition, detached input, transient epoch revocation and
pending confirmation Save refusal.

### Actual screenshots

- [Accepted read-only Item](../apps/campaign-native/evidence/item-page-read.png)
- [Canceled local draft](../apps/campaign-native/evidence/item-page-cancel-draft.png)
- [Complete retained draft before Apply](../apps/campaign-native/evidence/item-page-edit.png)
- [Identical held player card after Save](../apps/campaign-native/evidence/item-page-held-player.png)
- [Restored accepted Item](../apps/campaign-native/evidence/item-page-restored.png)
- [New name-only Item after draft Cancel](../apps/campaign-native/evidence/item-page-new-read.png)

Existing catalog directory selection/filter/column/scroll now have a
[separate actual combined regression](native-item-catalog-aggregate-proof.md).
This focused implementation retains the existing dirty-navigation guard rather than
introducing background drafts that survive closing an item tab; that broader
historical behavior is not claimed. This focused proof is not
a full catalog regression, full physical-projector/other-OS qualification or
optimized-release claim. The existing scripted catalog verifier must enter
Edit explicitly and remain compatible with epoch-scoped table keys.
