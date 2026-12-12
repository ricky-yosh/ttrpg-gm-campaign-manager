# Bounded ordinary map authoring choosers and dynamic X11 accessibility

The former ordinary map authoring choosers mounted or exposed only an initial
bounded selection, leaving late ordinary location, destination-map and existing
pin identities difficult or impossible to select. The new private GM controls
page exact accepted choices in 32-row windows. This is a bounded authoring
improvement, not a change to storage, projector output or publication policy.

## Workflow and admission

- **New map** and **Edit map** attach active locations using adjacent Previous /
  Next controls. The current page and count are visible. A separate paged
  selected-attachment review retains exact off-page selections and explicitly
  offers removal of unavailable existing attachments; it does not silently
  drop them when a chooser page changes.
- The existing-pin, linked-location and destination-map choosers have independent
  cursors. Identical names are distinguished by exact record ID; an archived
  destination or the current map is not offered as a new shortcut.
- A cursor is transient UI state, not an accepted record, recovery draft,
  workspace checkpoint or history mutation. Callback admission checks owner,
  mount, path, campaign and revision, captured complete active catalog, exact
  section/page generation, row index/identity and former selection. Changing
  ownership, catalog, action mode, or returning to an earlier page retires stale
  callbacks. Existing selection and confirmation rules still apply.
- Actual Rune tests cover create/edit attachment selection beyond index 256,
  selected-review pagination and local removal, existing late pin selection,
  duplicate-name location/destination links, stale owner/catalog/selection and
  semantic node identity retirement. Page browsing submits no mutation.

## Accessibility regression and correction

The first actual clipped-tree verifier incorrectly expected all 32 mounted rows
in the reachable AT-SPI tree. A corrected verifier traversed the physically
visible viewport with real wheel input and checks the union of exact row IDs.
It then demonstrated a distinct genuine adapter failure: on page 9, the newly
exposed selected-review controls rendered in X11, but the accessible tree
repeatedly returned a dangling `UnknownObject` reference. No authoring command
had executed; the host remained alive. A fresh diagnostic repeated the same
persistent failure, including a physical screenshot and repeated reference
observations. An earlier diagnostic setup failure (literal xdotool path absent)
was preserved, not represented as confirmation.

The local native-only `accesskit_atspi_common` correction reconciles filtered
interface/cache membership for the nearest clipping-root subtrees affected by
geometry, child-order or membership changes. This includes a transparent,
non-clipping transformed ancestor and a visible sibling insertion that changes
layout clipping. The existing registration and cache event transitions are
reused; reconciliation roots are deduplicated per update. The subsequent
nested-root regression demonstrated incorrect callback order in the union of
roots. The final correction orders only actual transition members by cached raw
depth, unregistering children before parents and registering parents before
children. It is not a replacement for the other platform adapters or broad
assistive-technology certification. The modified local NOTICE retains exact
upstream provenance and license references.

The three independent red callback-ledger regressions failed before their
respective fixes and are green after them. The complete standalone vendor suite
passed 16 tests, formatting and strict Clippy. The final combined product source
patch (six source/notice files) has SHA-256
`ee7892737c90838028599147408bd11f0d0455912a4a9e196f39df24147b6930`.
The independent source review found no blocker and specifically examined exact
row/owner/catalog admission, privacy, and child-first/parent-first callback
registration order.

## Verification

The final combined source, based on product `68023e4` and the exact patch above:

- Native focused `map_authoring::tests::`: 12 passed.
- Native locked all-feature workspace: 622 passed, two intentional opt-in ignores.
- Native formatting, strict all-target/all-feature Clippy, and locked default-off build: all passed.
- Headless locked all-feature workspace: 327 passed, including 70 public CLI
  journeys; formatting and strict Clippy passed.

The initial integrated (before nested-order correction) exact binary had
SHA-256 `b42edb8a602d96cfbb8c48b55345606016cc275a0acbb3a8ebe4b5827ce35977`.
The first integrated GUI journey passed the formerly broken page-9 transition
and then failed a literal unavailable-caption expectation in the verifier. The
caption correction did not change the product. The subsequent fresh exact
integrated journey passed, with 53 one-time admitted actions, 115 unique closed
successful matching wire pairs, exactly one `map.update` and one `campaign.save`,
and identical Player tree and PNG across attachment Discard, placement Cancel
and Save while held. Independent evidence review approved. The exact report
SHA-256 was `b3712d8d97594a32ce4f1db76c92fc4c19aece35dba803ad688d30574998e7b5`;
wire `f6d7a45fdc7ae569b3ab4b7eba56d1263e4f1cb34fe945f24b6d73a0be3f764c`.
Actual directory-tree and tab-position checks on that pair also passed.

The **final** exact native binary including nested-depth order and the
other committed native changes has SHA-256
`5ab9d58bbd94c61d9b70dd167bafa67eaece08ab3238a3e501d349e2e17d59ab`; its
sibling host is `977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf`.
The fresh final map journey exited zero (53 single-dispatch actions, 123
ordered unique successful wire pairs, closed child exit 0, exactly one
`map.update` request 94 and explicit `campaign.save` request 109). The
final raw map retained all other authored fields and selected the exact late
duplicate-name location and destination IDs. The full raw campaign and
workspace matched the expected independent fresh reopen; `presentation.live`
returned null while stopped, retaining only the previously redacted public
checkpoint. Four held trees and PNGs were byte-identical through Discard,
Cancel and Save. All source and executable hashes were independently checked.

Final immutable evidence under `/tmp/native-parity-map-pager-final/`:

- `map-gui-evidence/final-result.json` SHA-256
  `26238342210f03ca95a962698060c6496c98ca87b24787f46efb22372eb13701`;
  closed wire SHA-256 `151821ccd750c29b0aba5411f4ad627a4ed478d44764103416758d42bdb0051f`.
- Fresh raw campaign SHA-256 `8aebe9ee659d0cf641a9f81cf6908e8d17d66e36381fbaaf32ae976697f76eb4`;
  held raster SHA-256 `605cd83ef5bd5eb3e323e46ea71fc8f6cc4e01bcb68334b035cbd6aef871b045`.
- Exact final `directory-tree` and `tab-positions` actual checks exited zero;
  complete AT-SPI directory tree healthy, directory offsets, mode/history,
  reopen/dock/layout restoration and unchanged Player pixels verified.
  `map-gui.exit`, `directory-tree.exit`, `tab-positions.exit` and aggregate
  `gui-all.exit` are all 0, with pair rehashed unchanged afterward.

Independent source and actual reviewers found no remaining blocker in this
bounded slice.

The synthetic `verify-map-authoring-pager-x11.py` verifier has SHA-256
`689248eebe29206cf50414fa658b38899e7589525aba03b453452a95586343d8`.
It generates a fresh campaign with 270 active location choices and late same-name
map/location identities, verifies the exact page order and reachable visible row
union, browses both selected-review pages, proves local Discard and Cancel,
confirms and saves exact links, compares held Player trees and PNGs and reopens
with the real host to check the complete raw accepted map and stopped/null
output with the exact retained public checkpoint. The full run records exact sibling native/relay/real-host process
identity and rehashes the pair before/after. No original campaign is used.

Run the registered synthetic case with an exact executable sibling pair:

The aggregate runner invocation below is historical, matching this proof's
frozen registry. For current checkouts use the explicit profile and build hash
pins in [selected native regression batches](development.md#selected-native-regression-batches-linux).

```sh
python3 scripts/verify-native-regressions.py --host /path/to/campaign \
  --native /path/to/campaign-native --case map-authoring-pager \
  --evidence /new/disposable/evidence
```

## Registered repeat and legacy capture geometry disposition

The separate clean registered selection at `dea4cb2` is **not** a whole pass.
Its existing `map-authoring` case failed at the fixed 1700-pixel window: the
new selected-pin/review rows placed the party-arm control at y=1703.75,
physically outside the capture. The one-line verifier correction uses a common
1440×2000 geometry-probe and journey viewport; it recomputes the exact artwork
rectangle and retains every interaction and normalized-coordinate assertion.
The fresh exact same binary pair completed this corrected existing journey with
exit 0, including actual prepare/create, explicit cancel/confirm, undo/redo,
save, content-hash artwork and archived read-only reopen. Independent review
confirmed the old failure and the correction; method-only proxy wire pairs
were 68/68 for authoring and 34/34 for reopen, with no IDs/parameters recorded
by that historical proxy (do not represent these as exact payload receipts).
Corrected verifier SHA-256
`b38f62ee389f609c38c9e09766c673a46c324ed99db2de1247591b57981c79cb`;
immutable evidence `/tmp/native-parity-dea4cb2-map-authoring-geometry-v2/`.

The registered pager repeat failed later at its post-confirmation observation:
its one map.update was acknowledged and the footer showed working revision 2,
but the clipped viewport did not expose the Confirm/Cancel controls needed to
prove the ghost cleared. It did not proceed to Save. This is distinct from the
original page-9 dangling-reference regression and is not rewritten as a pass.
The first final exact pager journey above remains an actual passing receipt;
a strict bounded geometry-aware read/scroll correction is being investigated
for the separate registered repeat (no action replay or relaxed negative
assertions).

This is a focused synthetic Linux/X11 acceptance proof; complete map destructive
lifecycle, populated artwork replacement when dimensions differ (owner decision),
physical projector acceptance and representative campaign compatibility remain
separate. Keep the legacy app and original data until all retirement gates pass.

## Exact combined optimized re-exposure acceptance

The later exact `a568047` optimized selected case completed the first
staged ghost but failed before Cancel dispatch: its placement controls
were clipped/unregistered below the pane, and the old one-shot scroll
accepted transient geometry before a passive 35-second wait. V6
re-exposed the exact Cancel and completed it with no mutation, then
stopped before the second destination selection when the retained
scroll-tail position left no fully visible destination-list row anchor.

V7 admits placement controls and a clipped list only through bounded
pre-dispatch local wheel/read re-exposure, exact current source tab,
page/selected ID, accepted workspace state/revision, interior viewport
geometry, two stable fresh observations and closed passive wire.
It never replays an uncertain semantic action. All original page,
exact late duplicate ID, negative Cancel/discard, confirm/readback,
separate Save and held-output assertions remain.

V7 passed on the exact
[combined optimized pair](native-a568047-optimized-stage-proof.md).
Independent actual audit confirms 53 semantic dispatches, 108 unique
closed successful JSON-RPC pairs, four nine-page lists with exact
late IDs, first ghost/Cancel with no host mutation, exactly one
`map.update` ID76 to revision 2 and separate Save ID95 at revision 2,
and explicit Stop ID105. The re-exposure observations prove one
local wheel before Cancel, one before the second destination list, and
zero extra wheels before Confirm, with exact unchanged scope and no
semantic replay. Four held Player PNGs are byte-identical. The fresh
raw campaign differs only in its advancing timestamp and the intended
source map pin's exact late location/destination IDs; unrelated
pin, coordinates, label and attachments remain unchanged.

Evidence `/tmp/native-parity-map-authoring-pager-v7-optimized-actual/evidence`;
summary output `9f525e7021ef0546fa8c23fe228684318b4678bffb8d983c23f27900adbb769e`;
wire `7cc86228a3bdcd1dff2927a512340f3e8b649f063329fe86895efd9be49aec1f`;
scroll observations `f7993839d2f9c72a7f0e2b8dd83e0174ee7675a21d6488e0506ec5405d27d81d`;
readback `186cbc349fa08c85fd7cf82757f55e203ff3ad0dffefa0138d4625321ff24315`;
dispatches `1f2860468f1c223caf3773be0fdcff34b8054fe6a815136e9ca0abd8a93242ff`;
verifier `f498d99ee84531b132a23fb57dfc23948b1d5410b9b701496a98e625d898eeee`.
The original optimized selected aggregate remains nonpassing; this
separate corrected case does not qualify the whole current registry.

## Settled pager cursor scope on optimized 10787c1

The registered v7 case had previously passed optimized a568047 but
failed on the newer 10787c1 pair at an expected destination Page 3:
the AT-SPI dispatch returned true, the page remained 2, and the later
actual control reference differed from the dispatched reference. No
map/campaign mutation was accepted. This is consistent with a stale
mount/cursor or busy admission, not evidence of a pager geometry defect.

The corrected v8 admits a page change only after two exact current
observations of the prior caption, shared source-backed cursor-scope
parent, selected source tab, unchanged workspace, closed wire prefix,
unique enabled action and interior geometry. Only bounded pre-dispatch
wheel re-exposure is allowed. Every semantic action remains single
dispatch, with exact post-page assertion and no replay. All previous
placement, choice, cancellation, private/public and raw gates remain.

The exact v8 passed the [10787c1 optimized pair](native-10787c1-optimized-stage-proof.md).
Independent audit checked 32 page admissions (eight Next for each of
four nine-page lists), 53 total semantic dispatches, and 110 unique
successful request/ACK pairs. Browse, attachment Discard, first Cancel
and pre-Confirm brackets contain only permitted heartbeats.
Exactly map.update 79 accepted revision 2, separate Save 97 accepted
revision 3, and Stop 107 retained the paused checkpoint; all four held
Player PNGs were identical and four actual public trees lacked private
identity/canaries. Fresh independent raw open/inspect equals the
baseline except the intended late private first-pin links and timestamp,
clean, stopped and null Live.

Evidence `/tmp/native-parity-map-authoring-pager-v8-10787-optimized-actual/evidence`;
report `593360544383dbaa604f98d8d3b644c4e23e7c5ad78cc209b3f0f3c682a8f863`;
wire `1e1c640ea262f789d31a5b7569042d95caa8aa1ea140e75cf2ad1bbf4c80052d`;
scroll/admission `652c5763db30c9877fdd784e8aaf7ebd878008b0fc7d6ad0501836844b173399`;
dispatch `487c74fb3701019f749fc769698d07af456014d903b84bb4deab70edc4eac867`;
verifier `71e52088239bb388b585c946003199fe627c44b24031a61cac2a332258028e55`.
Original focused failure remains preserved; this is a separate
synthetic virtual Linux engineering proof.

## Exact 22671de optimized final-registry targeted retest

Frozen case 97 did not observe the first staged ghost after one Stage action;
all 30 bounded scroll samples lacked its registration, with no map mutation.
The separate verifier v1 qualified Stage using exact source and pin scope,
private late choice IDs, a fresh acknowledged/adopted heartbeat, and two
stable visible/hit geometries before one dispatch. Both Stage intents and the
sole explicit map update succeeded, but a one-shot post-ACK Confirm-control
visibility observation failed before Save. V2 additionally reacquires stable
top and bottom exact editor control geometry using bounded read-only scrolling
and verifies the accepted map/readback, exact selected owner, absent ghost,
and disabled Confirm/Cancel. It does not repeat either semantic action or
relax the original raw campaign, held Player, or privacy assertions.

V2 **passed** on the exact optimized pair from [the 22671de stage](native-22671de-optimized-stage-proof.md).
Independent review checked 96 closed successful RPC pairs, all 32 exact page
transitions (four nine-page catalogs), 53 semantic dispatches, two deliberate
Stage intents and corresponding explicit Cancel and Confirm, one map update
(revision 1→2), one explicit Save (revision 2→3), and stable post-ACK negative
witnesses. Browse, attachment discard, cancellation and pre-confirm brackets
contained only heartbeat operations. Four held Player rasters were
byte-identical, Player trees excluded private IDs/canaries, and a new host
reopened the exact durable map/campaign with only the intended private pin
links and timestamp changed, stopped with null Live. The original frozen
case and v1 remain recorded as failed; this is a separate passing targeted
retest, not a replacement aggregate or physical qualification.

Evidence `/tmp/native-parity-map-authoring-final-retest-v2/evidence`:
- verifier `7fe6e4735f47dc7b8bd0accaeb64902772bef7bcf80abe6d723d3f9cae280d0f`
- result `08c0279ac3f8f15d9d1dd1bfb9457efb5ddca2ff044125e8f8475c7c2836f5ca`
- wire `05381b3c493e39b42a9d41ca67ce2843c638fcaf3fac33876e24b1df5037ddc7`
- scroll/admission geometry `c73d05e19a894d22c9fb80763d74b8f1be1bbbc0cf1ca2c6720004b1f7179d51`
- negative witnesses `bc12a20af8d6be7f2ba1bd8272b8e2f28f11e6154ef3691120a707cdae8707fc`
