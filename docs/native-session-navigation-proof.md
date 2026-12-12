# Native Session read-mode related records, plans and visits (Linux)

An explicit **Load / refresh private Session links** action in an accepted
Session's read/Quick Capture view loads three independent bounded cards:
generic related records, planned places by beat, and recorded visits
(fixed location). Each has a 12-row local page; combined accepted read
budget is 2,048 rows and 2 MiB. Local paging makes no host request. Existing
dedicated relationship and place/visit authoring remain separate.

The worker independently reads the exact whole accepted `session.get`,
typed ordered `session.references`, and `session.places` at the campaign
revision. Generic kind/ID/label/order and resolved name/availability are
checked against the accepted raw owner and unique campaign registry.
Planned and recorded descriptors retain exact stable beat/visit IDs and
order; existing strict places validation and accepted registry resolution
are required. Archived or missing destinations remain visible and disabled.

- Generic explicit NPC/location/faction/thread/item links open the exact
  active record, not a matching label or inferred reciprocal link.
- Planned direct locations open the exact active Location. A planned pin
  displays exact composite map/pin identity and its *current* linked
  location; an available active pin can open its exact containing map.
- A recorded visit always displays and opens its fixed recorded location
  independently of original pin provenance. A relinked pin's current
  location is separately described, never substituted for recorded
  location. The original map/pin may independently Open the containing
  map if still available/active; missing provenance is not guessed.
  Direct visits have no map action. Repeated visits stay separate.
- Map Open checks exact `map.get` revision and original pin identity/
  location/label, preserving existing camera and selection. It is not a
  Locate/selection, map edit, visit correction or nested beat destination.

The scope binds campaign ID/revision, host/path/mode, focused Session
record, layout/pane/tab incarnation, draft generation and browser/page
context. Stale pane checks are non-allocating; dirty Quick Capture, Edit,
other private panels, pending modal, recovery/Stop or unavailable owner
cannot issue navigation. Each active row request repeats exact accepted
Session reads, then the typed origin-pane workspace Open honors and checks
core existing-destination reuse. Existing deferred elapsed-checkpoint
navigation is used; no duplicate confirmed mutation. No Save,
knowledge/permission, player stage or publication action is implied.

## Verification

- Linux native locked build, fmt, nested default/all-feature tests
  (434 passed each, one opt-in ignored), both strict Clippy passed.
  Root compact gates (parent) 299 incl64 CLI, strict Clippy/fmt
  `/tmp/root-session-read-nav-gates-1796657064.log` passed.
- Three focused tests cover exact ordered typed refs, archive/missing and
  duplicate identity, same pin ID on another map, relinked fixed repeated
  visits, malformed names/order/composite refusal, exact current accepted
  Session scope, modal defenses and non-allocating stale pane rejection.
- Independent source review and actual #1 proof approved.
- Exact binary pair:
  native SHA-256
  `20435b32f09eda4efb3146b7fb5f49dad1abb24f88816aa8a00b32da25d6613a`,
  host SHA-256
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.

### Complete actual private X11 proof

`apps/campaign-native/scripts/verify-session-navigation-x11.py`,
`/tmp/session-navigation-final-1`, direct exit0 PASS, then the restored
verifier independently re-audited the same completed UI evidence
(`--audit-existing`, exit0). Wire SHA-256
`aee5f3f51a69e3f365bfabfe403d26ef05d2927f396faea86879bf32a0eb0bb3`.

132 exact successful request/ACK pairs, 14 identical typed
`session.references` queries (eight explicit Loads + six Opens), exact
fresh Session reads before each Open and three independent exact map
reads for map destinations. 13 related rows with active/archived
same-name NPC and missing item, exact local second page and return without
additional query; four plans (direct, composite pin, archived location,
removed pin) and five recorded visits (two repeated at the old location
before relink, direct, same pin ID on different map, missing original pin).

Exactly 13 typed workspace actions: one Focus Session, six origin-pane
Open (active same-name NPC, direct planned old location, exact map A,
fixed recorded old location, exact historical map A, same pin ID on map
B), six Back. No camera/selection write; map tabs retain their accepted
position. Unsubmitted Quick Capture retained with Load/open refused,
explicit Discard restores clean read action. Whole fresh CLI campaign
equals initial accepted raw, persisted workspace exact except new
workspace revision stream 1. No campaign mutation, Save or publication
during navigation. Held paused Live/Next and before/after PNG identical
SHA-256 `32b04edb4d547054a72f688a10fa0fb7aa19c50b401682aad74717fc7eb4999b`.

### Supplemental visible wheel evidence (not a full passing rerun)

The direct #1 proof used actual AT-SPI row action dispatch; the tall
viewport still clipped the bottom plan/visit cards in several screenshots.
One same-binary supplemental attempt
`/tmp/session-navigation-final-2` added deliberate physical wheel and
current control visibility checks. It completed 107 exact successful
pairs, three Opens/three Back/one Focus and five Session-tab position-only
checkpoints Y1109.5,720,1109.5,480,1109.5. Independent raw expected
working tree/semantic history/recentlyClosed/saved arrangement transition
and readback matched each. Wire SHA-256
`59e7183ae8509d8c16b96d68deaa4075f0a9d458dedf110cba8334178666934d`.

Actual visible screenshot
[`session-nav-plans-and-visits-visible.png`](../apps/campaign-native/evidence/session-nav-plans-and-visits-visible.png)
(SHA-256 `57b731d26921ca4b6a4b9f6398997758c97a087b729a58ceb86782e98c227ab4`)
shows all four plan rows and all five fixed visit rows including distinct
relinked/original map/pin, direct visit, same pin ID on another map and
disabled missing original pin. This attempt exited 1 on the extra harness
strict bottom visibility threshold for a disabled last control at maximum
scroll; the screenshot and earlier actual read/position actions remain
valid but later journey/Stop/fresh readback were not reached.
Independent supplemental evidence review confirmed all five raw transitions and actual visible screenshot. No full #2 pass claimed, unverified extra harness changes reverted,
original #1 passing verifier retained, no speculative further retry.

Actual #1 screenshots:

- [Related exact duplicate/archived/missing rows](../apps/campaign-native/evidence/session-nav-related.png)
- [Exact containing map Open without camera/selection action](../apps/campaign-native/evidence/session-nav-open-map.png)
- [Dirty local Quick Capture navigation guard](../apps/campaign-native/evidence/session-nav-dirty.png)

This bounded milestone does not add direct pin-side history, Locate from
Session, nested beat destinations, new storage schema, new player content,
physical projector or full cutover claims.

The later [Session Locate proof](native-session-locate-proof.md) adds the
explicit private map/pin center-and-select workflow; this historical Open
proof retains its original position-preserving behavior and evidence.
