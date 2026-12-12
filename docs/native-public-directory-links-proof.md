# Explicit saved-only public directory relationships

## Faction directory headless contract

Faction directory entries optionally carry the same closed, bounded relation
kind and counterpart-name summaries as selected Faction cards. The projection
uses only the existing explicit per-edge reveal policy, exact semantic edges,
known active endpoints and saved authoring. A directed ally edge is displayed
with its correct directional relation on both eligible endpoints; it does not
create a reciprocal authoring edge. Member roles, private labels, IDs and
unrelated records are never exposed. Existing links remain private by default.
Characters and Location directories remain unchanged in this first slice.

The stored frame defaults absent links to empty for older checkpoints. New
exposure reprojects against saved authorization, while Pause retains the exact
already-visible frame. The per-entry limit is 64 and the aggregate limit is
bounded by twice the maximum explicit link count; the existing stored and wire
JSON budgets include the summaries. The advertised output schemas reject
non-faction directory entries carrying this faction-only metadata, as well as
private fields in a summary.

Headless verification on the faction-directory slice passed 284 default and
326 all-feature tests, including 70 CLI journeys and four new focused tests
for directed safe summaries, revocation/unknown/archive, old checkpoint
reprojection and summary bounds. Both strict Clippy configurations passed.
The schema consumer validated 385 actual successful results across all 142
advertised schemas, including nonempty authorized directory summaries and
rejection of wrong-directory kind/private extra fields. Pinned host SHA-256:
`b08d3d04900fefa6a56a168dc417fe74c9fcf4504bdeb5f4afd6f9bea955a841`.
Native display and actual player held/resume/reopen acceptance are separate
from this headless slice; no physical output or owner-package qualification
is asserted here.

## Location directory headless extension

Location directory entries now accept only `mapOf` and `appearsOn` summaries
under the same saved explicit per-link reveal policy as selected Location
cards. The location must remain known or visited and active; the map must be
active with an explicit public title. `appearsOn` additionally requires the
exact associated pin to be visible on revealed terrain and its destination,
if any, not archived. Names come from the public title, never private map or
pin identifiers, coordinates, labels, or access to GM navigation. Characters
remain link-free. The existing 64-per-entry, 256-total and escaped JSON limits
still apply; the advertised schema constrains allowed relations by the actual
directory kind. Old frames without links remain readable and are reprojected
from saved authorization at new exposure.

Focused directory tests passed 10/10 (including old checkpoint, exact public
summary and hidden pin/revocation); the full headless workspace passed 285
(default) and 327 (all features) tests, and strict Clippy passed both. The
consumer validated 398 actual successful CLI replies across all 142 advertised
schemas, including new Location directory exposure and wrong-kind rejection.
Pinned host SHA-256:
`977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf`.
Native decoding/rendering and actual held/revoke/reopen proof use a separate
integration slice; no physical monitor or owner campaign qualification is
claimed by the headless results.

## Native directory rendering and actual acceptance

The Rune client decodes the closed relation/name DTO, rejects wrong-directory
kind and private fields, bounds entries to 64 summaries each and 256 total,
and counts escaped directory JSON without allocating a second serialized
buffer. Earlier entries with omitted links still decode in all three kinds.
Rendering is read-only: positional keys, relation labels and public names,
with no GM authoring identity, click, navigation, role or private payload.

The final actual private X11/AT-SPI run used separate synthetic packages for
selected cards, Factions directory and Locations directory. Stage/Play before
Save showed no newly authorized summary. Saving projected the authorized
faction relations or public map titles. Paused revoke+Save kept the entire
held Player frame byte-identical; Resume showed only the surviving authorized
summary. Stop and fresh reopen/Play verified saved state. Independent raw
campaign readback, exact link permission mutation/save sequence, private
canaries and all original selected-card uncertainty checks passed.

- Attestation report SHA-256 `f84acd9a442b6a2ece246132cf5c22ddffe50c4f6e1a4ec696e5e09191e21837`.
- Exact host SHA-256 `977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf`.
- Exact native SHA-256 `46e2a6f989c3b5a63055d6839a55a065190b3501b482b71b6bb4b5402d23a908`.
- Exact verifier SHA-256 `37be06e22d803a4cd461a2c558fe760a927e8f229abe238a281b23dbbbb3b71b`.
- Faction held-before/after PNG SHA-256 `4efc38135fefe648670e4847e3e74aaa880c98a78c9b4b8b690dc32fa4a948e7` (identical).
- Location held-before/after PNG SHA-256 `8c759e2b7d4d72dee78604f02fa374149fda33205fcf1b68c84d1bc4b3fe547f` (identical).
- Independent faction and location readback SHA-256 respectively
  `0d5eca41ce064cc80f9aaaf000d295ff162df67dda35c39e85884645191d582a` and
  `fd5f1ee26334db6ec66298d0bba1db2196a2af16b36f2ccf8e32913786e14f48`.
- Retained synthetic evidence `/tmp/player-links-attested-final`.

Full integrated native default/all-feature tests each passed 507 (two
ignored), strict Clippy passed both, formatting and locked build passed.
This is a bounded native directory and selected-card proof, not arbitrary
player navigation, chart publication, physical monitor or all-current-suite
acceptance.
