# Native Location atlas preparation (Linux)

The accepted active Location's read-mode **Prepare atlas · private drafts**
card directly hands off to existing Map authoring; it is separate from
**Maps of / Open** and **Appears on / Locate**. Import opens the exact
Maps directory and seeds the source Location in an otherwise new map
draft. Choose existing map reveals up to 32 accepted exact-ID choices,
including duplicate display names; already-attached rows refuse a
second attachment, archived rows cannot initiate either preparation.
Attach opens/reuses the exact active map with the source Location
added to the local metadata draft, preserving the previous list and all
other raw map fields. Prepare new pin form opens the exact map and
selects the Location in an ordinary **unarmed** blank new-pin form; no
coordinates, ghost, placement or actor movement are chosen or submitted.

The source guard binds active Location, campaign ID/revision, host,
path/mode, exact owner editor epoch, layout/pane/tab and chooser
incarnation (including close/reopen), with existing dirty, IME,
recovery/reconcile, modal and Stop admission. Worker verifies fresh
whole `location.get` equality and, for a map, independent raw `map.get`,
then exact typed origin-pane Open and expected core existing-tab reuse.
The one-shot local receipt is adopted after accepted destination sync
only if the exact layout/pane/tab, host/path/mode, revision, editor
generation, chooser, active registry, and whole raw destination still
match; otherwise no draft created. Stale callbacks cannot reopen a
closed/reopened chooser. Existing Map Create and metadata Apply use
the original exact media preparation/owner acknowledgement logic.
Atlas-seeded map drafts explicitly refuse global Save or pending
confirmation Save before Apply/Discard. Other ordinary map draft
behavior is unchanged.

No campaign mutation, asset, automatic placement, Save, knowledge,
player link permission or public projection results from these handoffs.

## Verification

- Native final locked build, fmt, default/all feature tests 438 passing
  each (one opt-in ignored), both strict Clippy. Focused real host import
  handoff test and accepted registry duplicate/archive/already attached
  checks, owner Edit guard, chooser close/reopen stale rejection, stale
  receipt and Stop rejection, explicit local creation/discard with no
  record/revision change.
- Root compact gates passed 299 incl64 CLI, strict Clippy and fmt
  `/tmp/root-location-prep-gates-1796659621.log`.
- Independent source, actual evidence and retrospective audit approved.
- Exact native SHA-256
  `48d171e53a61f2b39606968ee48be58514114144d367fc01bdf2a34079c98640`;
  exact v27 host SHA-256
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.

### Complete actual UI journey; strict retrospective audit

Real private synthetic managed package only, Linux X11/AT-SPI with
software Vulkan, wide GM 1600×2500 and a separate paused Player window.
Actual `/tmp/location-atlas-prep-actual-1` completed every UI step, both
explicit Saves and final Stop. The direct verifier exited 1 only in the
post-run mutation allowlist, which omitted two expected host-local pure
image-job RPCs (operation.start and operation.takeResult). This original
exit 1 is retained; no complete direct exit0 claim.

The corrected verifier supports `--audit-existing`: checks exact pinned
binary hashes, existing synthetic package containment and measurements,
then audits the same completed UI wire/screenshots and independent
fresh CLI package. It permits precisely one expected prepareImage
operation.start containing the exact fixture bytes, and precisely one
takeResult with the exact returned operation handle; returned 73×49
WebP payload is then checked against exact map.create and stored managed
asset. The stronger retrospective audit passed exit0 twice,
final `/tmp/location-atlas-prep-retrospective-final.log`.
No UI rerun or repeat mutation. Final standalone verifier
`apps/campaign-native/scripts/verify-location-atlas-preparation-x11.py`
SHA-256 `5a6e23b1492273563f287ea78052a577dca98bdd9893697d6a5de85dd41a066c`.
Original and retrospective evidence use the same exact product binary.
Wire SHA-256
`6b3b2e57f85c902518ea794d4c443810928215a8c6c5e7e3376347ed28a37bae`.

119 exact successful pairs; three same-name existing maps, including
already attached, eligible other-only and archived, two same-name
Locations. UI explicitly expands choices with exact IDs and disabled
ineligible rows, closes chooser, opens exact Maps directory and cancels
the seeded import without record or asset. Opens the exact eligible
map (existing-tab reuse) and checks metadata Apply enabled; global
Save refuses and Discard performs no owner write. Back then reopens
that exact map to explicitly Apply one `map.update` at revision 1→2:
whole raw map exactly original plus source ID appended; existing
other attachment, all pins, art, dimensions, visibility and other
fields unchanged. One Undo2→3 and one Redo3→4; independently exact
whole campaign equals original or expected attachment addition
respectively (timestamp only normalized). Explicit Save4→5.
Back to Location, now exact eligible map is marked already attached.
Prepare new pin form on another exact active map: new-pin control
enabled, preselected source Location, no armed mode, no ghost and
Confirm disabled. Explicit Discard, no additional mutation. No
movement, placement, target or map visibility action performed.

Second Import opens/reuses exact Maps directory, ordinary name and
local image path input, explicitly starts prepared artwork job from
synthetic PNG, then explicit Create5→6. Exact returned 73×49 WebP
is used with source Location only, no pins/party. Ordinary newly
created map tab Open and explicit Save6→7. Fresh CLI entire raw
campaign equals last accepted whole campaign; all old raw records
unchanged except exactly intended map attachment and timestamp;
new imported map exact whole originally accepted raw including art.
Managed WebP exact content address
`b5ed5decb61f67d15634596b265231e4d6e71d4bf74f3a72f52e3cfd75fb75a9`
equals prepared bytes preserved after Save/reopen. Exact 11 workspace
actions: one Focus, five origin-pane handoff Opens, one ordinary
allocated new-map Open, four Back, contiguous workspace revisions,
no position writes. Exact fresh raw workspace except fresh stream
revision 1. Independent fresh source and map reads immediately before
all handoff Opens. Held typed paused Live/Next and before/after
PNG byte-identical SHA-256
`32b04edb4d547054a72f688a10fa0fb7aa19c50b401682aad74717fc7eb4999b`.
No automatic player staging, permission/reveal or publication.

Actual screenshots (unmodified GM window):

- [Exact duplicate map choices, already attached and archived](../apps/campaign-native/evidence/atlas-choices.png)
  SHA `60bdf8a4a8e5a783cc1134ee70c66af1114274c1468756530decd51f4c47b7fb`.
- [Import draft with preselected location, no image/creation](../apps/campaign-native/evidence/atlas-import-draft.png)
  SHA `3761564e2ff99d5135ff4083eb57c8a24f06d9315b3e504ea266c91aa0087866`.
- [Local attachment draft](../apps/campaign-native/evidence/atlas-attach-draft.png)
  SHA `f74eaf17c94995734d654f2c299d39bdf659ecc784291934e4e3a88fe05a8479`.
- [Unarmed new-pin form, no ghost](../apps/campaign-native/evidence/atlas-unarmed-pin-form.png)
  SHA `93818e881cd56201ca9c51208cca76c3dedaaea923985095a213899099350f7c`.
- [Explicit prepared import before Create](../apps/campaign-native/evidence/atlas-import-ready.png)
  SHA `eb56c25723a68e09ee807dff082f7d64740dfe4035ae9adbb026673b313ac90b`.
- [Imported saved map](../apps/campaign-native/evidence/atlas-import-saved.png)
  SHA `ddcc72ac3dd4aa1128392e10daadea4d239c545f39a605cc5e5d7e812cd0561c`.

The choice browser is deliberately bounded; additional maps remain
available through generic Maps directory workflows. Thumbnail preview,
additional paging, nested beat and Session Locate, physical projector
qualification, and complete general migration cutover are not claimed.
