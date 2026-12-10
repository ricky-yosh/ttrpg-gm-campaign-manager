# Native visible GM record comparisons (E1)

The explicitly focused pane remains the only owner of an editable record and
its draft. A visible active nonfocused NPC, Session or Map tab now displays a
bounded immutable GM-only comparison instead of requiring promotion merely
to read its content. NPC comparisons show accepted private GM reference
fields and rich notes; Session comparisons show metadata, private prep,
prior/current events and GM-draft summary documents; Map comparisons show
static artwork fit without altering its source and basic accepted metadata.
No comparison renders player controls or consumes a player projection/cache.

## Scope and admission

- The dedicated serial worker reads only supported active nonfocused tabs of
  the accepted GM layout, up to eight. It never scans hidden tab records
  or mounts a second editable owner. The exact immutable key includes host
  generation, package path, campaign identity/revision, active layout,
  pane/tab and destination identity, and archive status.
- The worker verifies the exact typed record identity and revision, an
  independent canonical `campaign.inspect` record comparison, and the
  current `workspace.status` scope/revision before returning the whole
  comparison batch. A mismatched or rejected batch cannot supply partial
  cache data. Changed record/layout/path/host scopes invalidate stale
  records; the mode generation and exact serial ticket also guard adoption.
- Query-only outcomes never use generic model adoption, scroll/camera
  checkpoint preflush, publication or draft mutation. Local focused text
  and IME remain usable during the pending exact read; authoritative commands
  retain their normal admission checks. Stop still clears the actual player
  window immediately. Local shell trigger/keyboard routes may open Search,
  Layout, Mode or Help without queuing an authoritative command.
- Unchanged scopes do not reread on typing, rendering, or resize. Local
  input is not part of the cache key. A failed same-scope comparison does
  not auto-retry; focus explicitly to inspect that record or change scope.
  Background reads remain available beside a dirty focused draft; dirty
  focus, tab close/move/drag and history guards still apply.
- Accepted rich-note structure uses the existing bounded read renderer,
  not an editable lens. Individual note documents above 512 KiB and
  private note image content use explicit placeholders. Metadata excerpts
  are bounded, as are the first twenty beat/pin labels. Static comparison
  artwork is restricted to the existing verified GM asset decoder with a
  one-million-pixel comparison limit. Larger artwork and the interactive
  map canvas require focusing the map.

This is a first comparison slice, not full independent per-pane editing,
image-rich private note parity, map overlay/camera/gesture parity, or
general per-tab scroll restoration. Other record kinds retain existing
focused editors or placeholders. No simultaneous multi-owner draft is
introduced.

## Actual Linux X11 / Rune / CLI proof

Run `apps/campaign-native/scripts/verify-visible-records-x11.py <new-output>`
or select `visible-records` in the native regression runner. The verifier
uses a fresh synthetic package, two same-name NPC identities, a session,
a decorative three-color map, a private Xvfb/AT-SPI bus, real native
pointer and keyboard input, and a transparent owned stdio host relay.

Verified 2026-12-06 against the immutable v27 host and final native build:

- Host SHA-256:
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`
- Native SHA-256:
  `c2aa11a28aafc5dbdc8ccc9278b66d8833f11fdf44c949f303c888aa5061980a`
- The initial three-pane layout has a focused NPC, private session prep
  and static GM map comparison. The hidden duplicate NPC is not queried.
- Actual keyboard Quick Capture input occurs while an exact background NPC
  read is held at the real relay. It remains focused and exact on completion,
  while the accepted private GM note and secret are read side by side. Dirty
  tab/close/move/Back attempts and a real pointer tear-out send no workspace
  mutation or private-record reread. Explicit discard, not auto-focus,
  releases the draft.
- Actual promoted same-name sibling identity, Back/Forward, physical divider
  resize (ratio 0.5 to approximately 0.5453), explicit tab move, promotion and
  confirmed named layout save result in exactly ten workspace actions.
  Seven adjacent readback batches (two visible active record reads, canonical
  campaign inspection, independent workspace status) verify exact identities,
  full same-revision records and no hidden tab reads within the comparison
  batches. All 101 host acknowledgements succeeded; no campaign Save or
  record mutation was sent.
- An actual public NPC player preview is held paused throughout. Real
  nonoverlapping X11 windows prevent capture occlusion; before/after held
  pixels compare exactly (absolute error 0). Player accessibility excludes
  the private note/reference/session/duplicate/campaign canaries, package
  path and record IDs. Fresh independent CLI open verifies unchanged
  campaign records and campaign history, exact final saved workspace, and
  stopped/null player endpoint with the retained held checkpoint selections.

Native 356 passed + one opt-in ignored in default and all-feature suites;
strict all-target Clippy passed in both configurations; fmt and diff check
passed. Headless root fmt, 299 all-feature tests (including 64 real CLI
journeys), and strict Clippy separately passed. Independent source/actual
artifact review performed. No original/user campaign was accessed.

- [Initial private session/map comparison](../apps/campaign-native/evidence/visible-records-initial.png)
- [Dirty focused session beside private NPC and map](../apps/campaign-native/evidence/visible-records-dirty-session.png)
- [Exact same-name duplicate promoted](../apps/campaign-native/evidence/visible-records-duplicate.png)
- [Moved/resized and saved layout](../apps/campaign-native/evidence/visible-records-moved-resized.png)
- [Unchanged held public-only player](../apps/campaign-native/evidence/visible-records-held-player.png)


## Additional accepted dossier, story and inventory comparisons

The same private worker now supports Location, Faction, Story thread,
Item, Scene metadata and Party inventory as active nonfocused destinations.
It retains an exact raw same-revision independent campaign and workspace
readback, including the whole inventory object rather than a synthetic record
ID. Record identity, host generation, campaign ID/path/revision, working layout,
pane, tab, destination and archived state remain part of the immutable scope.
The aggregate raw comparison receipt limit is 32 MiB and at most eight panes;
existing bounded rich-note and map preview limits are unchanged. A failure
does not adopt partial private content or retry due to local input.

Only explicit safe metadata and recognized rich notes appear in these
GM-only panels. Location private notes/reference and public description,
faction private notes/public description, thread private origin/current
situation/possibilities and explicit public card, item description/private
notes and explicit public card, scene title/dimensions, and inventory gold
and up to 20 named entries/public notes are bounded read-only views. Raw
artwork URLs, arbitrary item properties and unverified scene images are not
rendered; focus the scene for its normal verified artwork workflow. Archived
records retain their comparison identity but are labeled archived. Comparison
panels cannot mount editable drafts or stage public frames.

Actual synthetic Rune/X11 acceptance:
[verify-visible-dossiers-x11.py](../apps/campaign-native/scripts/verify-visible-dossiers-x11.py)
passed at `/tmp/native-visible-dossiers-1796631068`. The report SHA-256 is
`a303e027b39d35b3a0ac57aef7f265d78d5ee653c6efa550119e793c7ea31b63`;
native binary `3febaa8061432749f256c6198d340ca9e3f96a37a0d399fd4d7855b5a0ca4237`,
independently retained v27 host
`cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.

- Four actual panes show an active NPC, accepted session, private Location
  note and reference secret, and accepted rich Story thread note. The
  same-name inactive Location sibling is not read or displayed.
- After explicit Session focus, the synthetic host relay holds a real
  location.get request while actual keyboard input enters private local
  Quick Capture. After release the exact local draft survives; Location
  and thread canaries are visible simultaneously. Dirty promotion is
  unavailable and attempted navigation cannot submit a request or reread.
- Explicit discard permits promotion by exact Location tab identity, then
  switching to its same-name sibling and returning to Session. The hidden
  canary changes accordingly. Four independently checked three-record
  comparison batches match same-revision raw canonical records and exact
  visible background destinations. All 75 acknowledgements succeeded;
  five workspace actions (four focus, one confirmed layout save); no
  record mutation or campaign Save.
- A separate actual public NPC preview remains paused, before/after
  PNGs byte-identical (SHA-256
  `b675dcdadde3a132101913c269201df71806bae8c6c8de42b977b71204852f72`,
  pixel absolute error zero). Private notes, secrets, thread canaries,
  package path and record IDs are absent from player accessibility.
  Independent fresh CLI confirms unchanged complete campaign and history,
  exact saved workspace and retained stopped/null player checkpoint.
- Native default and all-feature 364 passing tests each, one opt-in ignored;
  strict all-target Clippy in both configurations, fmt and locked default build
  passed. Independent source and actual artifact review approved. The fixed
  regression runner registered this new case and its four unit tests passed. Remaining
  comparison variants are covered by allowlisted summary unit tests;
  actual X11 proof specifically exercises Location/Story thread,
  not all new types. Headless root compact fmt, 299 all-feature tests
  (64 public CLI journeys), and strict Clippy passed separately. This is not physical-display or release qualification.

[Initial comparison](../apps/campaign-native/evidence/visible-dossiers-initial.png) ·
[Dirty Session alongside accepted private comparisons](../apps/campaign-native/evidence/visible-dossiers-dirty-session.png) ·
[Exact duplicate Location promoted](../apps/campaign-native/evidence/visible-dossiers-duplicate.png) ·
[Unchanged held public player](../apps/campaign-native/evidence/visible-dossiers-held-player.png).

### Actual remaining summary kinds

A verifier-only follow-up on the exact independently retained `a1ffefc`
binary pair (same native and host SHA-256 above) exercised the remaining
four added summary destinations, without changing native or core source.
[verify-visible-summary-kinds-x11.py](../apps/campaign-native/scripts/verify-visible-summary-kinds-x11.py)
passed at `/tmp/native-visible-summary-kinds-final-1796631613`, report
SHA-256 `ad52d8c596b82beba25787b452efcf03a01cfe379b59920420bf09968bb4de07`.

- Actual private 1600×2050-pixel Rune GM window shows four simultaneous
  nonfocused panels beside the focused NPC: archived Faction with private
  note and description and explicit archived state, Item catalog description
  and private note, Scene GM name and unstaged public title plus verified
  3×2 dimensions and explicit focus-for-artwork message (no raw URL), and
  Party Inventory gold 137, entry name, quantity three and public note.
- Exact inventory focus promotion mounts the editable gold field only in
  the focused owner. Explicitly returning to NPC removes that owner and
  restores all four read-only comparisons. The prior named layout becomes
  clean naturally; no layout Save is sent. The first exploratory run used
  a smaller window and incorrectly expected Save Layout to remain enabled
  after returning to the same exact original focus (timeout, no product
  mutation); the corrected independent rerun uses the actual clean state.
- Three adjacent four-destination private-read batches match exact
  same-revision canonical campaign inspection and independently reread
  visible workspace. Inventory uses the whole exact raw object and empty
  query parameters. Fifty-five successful acknowledgements and exactly two
  `workspace.apply` focus actions; no campaign Save, record mutation or
  unexpected publication.
- Separate NPC player window held paused during both focus transitions;
  before/after PNG byte-identical SHA-256
  `b2263e82dc8e3008a3fd9a288150a23936b33ca35c4161b17943ca389837c78e`
  (pixel AE zero). All private/unstaged canaries and IDs/path absent from
  player accessibility. Fresh independent CLI exact campaign and history,
  final focused workspace and stopped/null held checkpoint.
- Independent actual artifact, wire, and accessibility review approved.
  Registered fixed regression runner case `visible-summary-kinds`; its
  four Python unit tests pass. No Rust changes or new native build; no
  claim of full background editors, scene artwork preview, arbitrary item
  fields, physical monitor, or production release qualification.

[Five-pane initial summary](../apps/campaign-native/evidence/visible-summary-kinds-initial.png) ·
[Inventory focused promotion](../apps/campaign-native/evidence/visible-summary-kinds-inventory-promoted.png) ·
[All four comparisons restored with Live held](../apps/campaign-native/evidence/visible-summary-kinds-held-comparisons.png) ·
[Unchanged held player](../apps/campaign-native/evidence/visible-summary-kinds-held-player.png).

## Exact 22671de optimized release retest

The frozen 133-case run's original visible-records case exited 1 waiting
for the dirty-navigation Cancel prompt. It had already admitted the exact
focused Session Quick Capture during the deliberately delayed pure
comparison read; its older action helper did not bind the attempted click
to the settled current checkpoint or retain an action witness. Thus the
specific lost action/product cause was not established. The original
nonpassing result remains immutable.

A separate direct v2 exact-pair retest added exact wire IDs, current
owner/draft, newly adopted heartbeat and two settled action/geometry
observations, replacing semantic retries with one dispatch. All five
dirty navigation/Cancel pairs and physical dirty tear-out passed. It
then stopped before dispatching Discard Capture because the actual
1600×1500 stacked Session pane clipped that control. V3 retains those
original short-pane checks, then physically grows only GM window height
to 2000 in the private display, verifies the unchanged disjoint Player
window, exact workspace/draft and fully contained actual Discard control,
and issues one ordinary Discard. All original subsequent comparison,
navigation, layout Save, raw fresh and held-player assertions pass.

Independent exact optimized v3 review confirmed 120 unique matching
successful RPC pairs; ten exact workspace requests with revisions 1–11;
eight exact adjacent private comparison read batches; only exact draft
recovery and elapsed heartbeat receipts during the five guarded
local Cancel paths and tear-out; one height-only GM resize with unchanged
Player geometry and one Discard; no unintended authoring or Save; exact
fresh raw campaign and saved workspace, stopped/null Live. Held Player
PNG files are byte-identical and private canaries are absent.

- Release host `586b3fa090f6dd42223746cca044489c352e64c72564b99a73259d3a4b2b5e24`; native `682b63b9d2f2dfbb7849d196203a08bb46b6e82301b440f297383b625a7608a4`.
- Exact corrected verifier SHA-256 `37cee478dfcdbc52839e989a62d280fbea6eed6fbdeb29f1b27c7b3c0d9c1035`; evidence `/tmp/native-parity-visible-records-final-retest-v3/evidence`.
- Report `81c25df8bdee9d08dafddd7846a982d65c573a1f553d87d493076d9f4caf453b`; wire `5d4b15972b6c91131cf45ba3203eacf69221530813ac2bf72c8f86a03f745215`; action `5a3d42c9edaa40901e341c327f7116f3eed1e54e3a8e84560d2403321ddcb068`.
- Resize witness `939e47a21560884ddfbfb4bd546e5dc9c9b0fe1a2f1cfbc2bc29cda9c0b1e1b3`; held PNG `29d1ad0c944f0bfb0a12ea730905c63d775ef9b8a559a09d580ec3a8d6d80e2c`; fresh raw `6ebc96949d24c21ac697dc654b3da8d1622f179aba55dfe7fad5b4560046304e`.

This is a separate synthetic actual X11 corrected retest via a private
one-to-one relay; not a retroactive aggregate pass, no-proxy launch
claim, or physical projector qualification.
