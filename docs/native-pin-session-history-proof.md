# Native GM selected Location pin: private Session history (Linux)

An accepted active map's selected Location pin in ordinary GM read/Select
mode offers **Load private pin history**. This explicitly loads the exact
composite map/pin query, not the pin's current Location dossier and not a
matching map or pin label. The panel follows existing map/reveal/marker
controls so ordinary selection does not move those controls. It does not
automatically load on click, move a pin, change the map or camera, mark a
visit, or stage player content.

The read scope binds campaign ID and revision, host generation/package
path, mode, focused layout/pane/tab and map mount, exact editor identity
and unique raw selected pin, draft and browser generation. Read/Select
only: map authoring, display tools, other map subeditors, dirty map or
public label, pending modal, recovery/reconcile/Stop and stale callbacks
cannot dispatch a history action. Every selection event revokes the old
browser generation and resets the local page. Existing map Edit close
clears the pin editor selection; it does not resurrect an old cache.

The worker independently reads exact `map.get` raw equality at the
accepted revision and the unique raw pin identity before querying
`session.placeBacklinks` with `{kind:"pin",mapId,pinId}`. Bounds are 512
sessions, 1,024 rows, 2 MiB retained response, and 16 rows per local page.
Planned beats and recorded visits keep separate exact identifiers and
provenance, including repeated visits. A visit displays the fixed
recorded location name/ID, and separately warns that its original pin has
been relinked. Direct Location-only visits and the same pin ID on other
maps do not match. Archived rows are historical and disabled; an unknown
session cannot be fabricated from a label or stale response. The core's
backlinks return existing session-owned facts; a malformed/unavailable
owner response fails closed rather than guessing a session.

An active row **opens the whole Session**. Before any navigation,
independently repeat map raw and typed place facts, validate exact
session.get identity and raw fact, then typed workspace Open in the
origin pane with verified current layout/focused pane and existing
destination reuse (or new tab if absent). Existing guarded elapsed
heartbeat navigation applies. No automatic placement, nested beat
navigation, visit correction, campaign Save, private publication or
player permission is added.

## Verification

- Native locked build, fmt, default/all-feature 437 passing tests each
  (one separate opt-in ignored), strict Clippy both. Focused exact
  pin-composite rejection and fixed relinked visit test.
- Headless root compact gates 299 incl.64 CLI, fmt and strict Clippy,
  `/tmp/root-pin-history-gates-1796658961.log`.
- Exact native SHA-256
  `53d35c67d25ae90f5eea9941616262b2911afb1c140d682705381849d50870b8`,
  exact v27 host SHA-256
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
- Passing standalone actual verifier
  `apps/campaign-native/scripts/verify-pin-session-history-x11.py`,
  SHA-256
  `560bace5785ed370e1e964b92e2c7527992628a6381384bf9c89b73a40ce7156`.
  Private X11 software Vulkan/AT-SPI physical canvas pin clicks, synthetic
  managed portable package only, 1600x2500 GM and separate Player preview.

### Exact final actual proof

`/tmp/pin-history-actual-2`, exit0 PASS. Wire SHA-256
`8024485d6800fe5881d10ed5faea8a6760b3523b54341c305d121c5428bb8f5c`.
65 exact successful request/ACK pairs; 5 exact composite history queries
(3 explicit loads + 2 Open revalidations), each immediately preceded by
fresh exact whole raw map.get and checked against the independent seed
campaign baseline. Each typed Open was immediately preceded by the
exact whole raw session.get matching its independent baseline.

Two maps, both named Twin chart, each have the same opaque pin ID and
label Twin gate. The map A pin was relinked from Old harbor to New harbor
in the seed after two separate recorded visits at Old harbor. Actual
physical canvas clicks select each map's own pin. A shows one planned
beat and two fixed old-location visit rows from the first Twin session
plus a disabled archived Twin session planned row. The direct Old harbor
visit and map B history are excluded. B shows only its own plan and
visit, despite duplicate map/pin/session titles. The two accepted facts
from B and all four from A are independently checked for exact query
and fact identity.

One actual active map A history row opens the already-existing exact
Session A tab in the same pane; Back restores map A and a fresh explicit
selection/load. A typed unsubmitted label draft is retained visibly,
history unavailable, no RPC or workspace action; explicit Discard and
map Edit mode both correctly guard the panel. Close map Edit revokes
selected pin form. Switching to map B and physically selecting its same
label/ID pin does not reuse A's cache. One actual B visit row opens exact
Session B; Back returns B. Exactly six workspace actions: two Focus,
two exact typed Open, two Back; no position/camera/selection writes.
Fresh CLI campaign equals complete initial raw, persisted workspace
equals last accepted raw except fresh revision stream 1.

Held typed paused Live/Next are the same separate saved NPC throughout;
before and after Player PNG byte-identical SHA-256
`32b04edb4d547054a72f688a10fa0fb7aa19c50b401682aad74717fc7eb4999b`.
Only setup open/stage/play/pause, workspace navigation/elapsed
checkpoint reads, final Stop; no campaign owner mutations or player
updates in the browsing journey.

Actual screenshots (unmodified full GM window):

- [Map A, four exact facts incl. archived and fixed recorded visits](../apps/campaign-native/evidence/pin-history-map-a.png)
  SHA-256 `d66cac5722213d8645a3c738f286e07fb7d010057ae99f020c366ec392c1f110`.
- [Map B, distinct exact facts despite identical labels and pin ID](../apps/campaign-native/evidence/pin-history-map-b.png)
  SHA-256 `32d748bcb1aab499ea19301d9f9db322504267b7812d703721b3de223dda8d19`.
- [Retained dirty label, history unavailable](../apps/campaign-native/evidence/pin-history-dirty.png)
  SHA-256 `f8812225a49107bcae9f981afb1bdb81a7d45a4e4d737b5223f7a7ad58131ae2`.
- [Map Edit with history unavailable](../apps/campaign-native/evidence/pin-history-edit-hidden.png)
  SHA-256 `5920cd22bb8a493f6b026a4723c9acc9e237083227010222f0f13c4e36434384`.

### Earlier partial actual attempt (not a pass)

`/tmp/pin-history-actual-1` exit1, same exact final binary and host.
47 successful pairs, map A four correct accepted facts (archived row
disabled, two distinct fixed old visits), one exact Open/Back, label
draft retained/Discard and map Edit hidden. Three exact map+place reads
and exact pre-Open session read independently verified. The harness
incorrectly expected private history to reappear directly on closing
map Edit, but the existing map editor deliberately revokes pin form and
increments its epoch in cancel_placement. The corrected verifier checks
the actual accepted Edit map control and stale row absence, then
physically selects a different map's pin. Same product source/binaries
throughout; no assertion about identity/privacy/raw read weakened.
Earlier preserved wire SHA-256
`db60ad49e455f64f59f1ffbf51d9101e2aac5c2f7b76ba150b865cd708eaab82`.
No complete #1 pass claimed. Exact final #2 above is the passing proof.

Session-to-containing-map Open remains distinct from Locate and
authoring. No nested beat destination, storage change, private-to-public
publication, physical projector qualification or final cutover claim.
