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
