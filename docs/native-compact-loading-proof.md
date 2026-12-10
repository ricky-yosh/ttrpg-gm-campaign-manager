# Compact GM campaign loading

## Contract

The native GUI explicitly selects `responseView: "overview"` on
`campaign.new/open/save/inspect` and `recovery.restore`, and
`responseView: "summary"` on `map.list`. Ordinary CLI/RPC requests omit
the selector and retain their historical full aggregate (explicit `"full"`
is also supported). Compact results are strictly tagged and have separate
typed schemas. The native client rejects missing nested required fields,
missing nullable keys, unexpected row fields, and malformed acknowledgements;
uncertain mutation results require reconciliation, never retry or silent
empty metadata. The full ordinary output and exact raw comparison/record
reads remain available.

The overview includes the exact native registry fields used for private
record/relationship/workspace navigation. Full NPC raw notes and presentation
are deliberately retained for the existing private NPC editor. Map overview
and summaries omit the inline artwork, fog and other unneeded map data;
individual `map.get` remains exact and image-bearing. Other private
record details use their existing typed queries. No campaign schema,
stored assets, general CLI default, historical raw record or public
Presenter projection is changed. This is not a player-safe API exposure.

## Reproducible synthetic benchmark

`python scripts/benchmark-campaign-loading.py /path/to/campaign /tmp/new-evidence`
creates a new disposable 11-map fixture sharing one valid image asset,
opens it in independent host processes for full and compact views,
and verifies exact full map identities/images and null player Live.
The script rejects evidence within campaign directories and verifies the
host hash at every phase boundary. Open timing is a one-shot observation;
Inspect and map.list use warm repeated medians. This is not a physical
hardware latency or memory budget.

Pinned debug host SHA-256
`91fc7ef244b06934ea88e83d14d435a140f51f92e9664d70bcfaf2d61b51e225`,
report `/tmp/parity-loading-current-fixed/report.json` SHA-256
`f3d497a6298034cc30c9290c0312bd1989ecb15f4670ad458f765096e6fcde3d`.
Observed under concurrent synthetic test/compiler load:

| Operation | Full bytes | Compact bytes | Full wire ms | Compact wire ms |
|---|---:|---:|---:|---:|
| Open | 142,757,360 | 2,113 | 20,111.54 | 11,824.09 |
| Inspect (median) | 142,757,360 | 2,113 | 9,719.76 | 9.60 |
| map.list (median) | 142,756,134 | 1,341 | 12,748.60 | 4.19 |

The map-heavy fixture eliminates over 99.998% of serialized bytes on
these compact paths. Debug wall-clock timings depend on contention.
This does not mean all campaign media is lazy: the storage layer still
hydrates accepted aggregate records, NPCs retain full raw content, and
specific exact raw readbacks intentionally transfer full records.
A separate clean optimized benchmark and representative owner-copy
qualification remain required for release performance.

## Verification boundaries

Core tests verify explicit view selection, strict discriminated output
schemas, invalid selector rejection before mutation, archived map identity,
exact ordinary full media and on-demand queries. The independently reviewed
native DTO tests exercise missing/excess nested field rejection and
uncertain mutation acknowledgement reconciliation. The 141-method actual
output consumer validated 369 successful replies including compact
lifecycle branches.

Historical GUI verifier paths that assert full campaign equality keep the
actual compact acknowledgement separately and issue an explicit read-only
full Inspect against the same confirmed revision for their existing exact
raw assertions. The helper compares exact JSON types, identities, scope and
projection, checks the response id, and does not replay any mutation or
invent an acknowledgement. This additional verifier-only query is not part
of the native application's performance path.

## Repeated managed-asset hydration

Storage load now also caches only repeated verified managed image data URLs
within one GM document hydration traversal. A prepass tracks at most 4096
canonical managed references and visits at most one million JSON nodes;
an incomplete scan falls back to ordinary verified loading. At most 32 MiB
of retained string capacity is cached, only for known duplicates, and the
last reference consumes/drops the cached value. Unique and over-budget
references still follow the previous canonical path, hash, read and encode
procedure. Every subsequent load starts with an empty cache. No save,
legacy, scene or player-facing hydration path is changed. The accepted
campaign still owns full hydrated data; this is not in-memory deduplication
of all image strings.

Focused cache bounds/read-count tests and the actual storage/package
regression pass, including repeated and unique image exactness, preserved
opaque notes, missing/corrupt asset rejection, identical-content symlink
escape rejection and restored fresh reopen. Independent source review
confirmed the per-load scope and fallback semantics.

A second controlled synthetic comparison used the same copied 11-map
package with three alternating independent compact Open trials. Exact
pre-cache host `91fc7ef244b06934ea88e83d14d435a140f51f92e9664d70bcfaf2d61b51e225`;
cached host `647603eab6e113dff1515f3a6cbe1c221b37db5b5475df9da17c27b9335e00c9`.
Report `/tmp/parity-loading-cache-comparison/report.json` SHA-256
`d111e1648184fd1352e2d9c3773ccd0579200bfb4e286c959d10ecf39dbe7818`.
Median Open wire observation decreased from 5,196.15 ms to 2,139.00 ms
(58.8% lower in this concurrent debug environment); both 2,116-byte compact
results matched exactly, as did full 11-map artwork hashes and on-demand
map readbacks, null Live, and source DB/asset bytes. The deterministic
read-count regression is the stable performance constraint; the timing is
not a portable release budget.

The later [frozen optimized benchmark](native-81298de-optimized-stage-proof.md)
measured one independent compact Open response of 2,142 bytes at 522.29 ms
wire / 0.34 ms parse; warm compact Inspect measured a median 0.07 ms wire
across three observations. An independent source trace confirms a remaining
host-side cost: `campaign_open` still calls `Storage::load` regardless of
response view, validates and hydrates full managed image references through a
JSON-value round trip, and clones the hydrated campaign for the separate
saved Presenter snapshot before projecting the compact overview. The repeated
asset cache avoids repeated reads/base64 encoding, not each full image string
allocation or the saved-snapshot clone. No stage-level profiler established
which operation dominates the single Open observation.

The subsequent [bounded immutable typed URL sharing](native-shared-image-url-proof.md)
removes the second large String allocation across the accepted/saved Campaign
clone without changing JSON, storage or Player output. Three alternating clean
optimized synthetic Open pairs measured median host RSS/HWM 299,376 → 160,908
KiB (46.25% lower); exact full map reads and all 142 schemas matched. Full initial
hydration, duplicate URLs within one freshly loaded graph, arbitrary note Value
image strings, lazy selected media and general performance budgets remain
separate architecture work. Do not drop full image data or broaden Player
projection to shorten Open.

## Narrow private map thumbnail reads

The additive `map.thumbnail` method requires the exact campaign ID, map ID and
accepted revision. Unlike a full map response, it returns only a bounded fitted
WebP image with the source dimensions and verified source digest. Managed media
is verified against its package-local immutable asset before decoding; unsupported,
archived, stale, corrupt or oversized sources are rejected rather than substituted.
The endpoint is read-only and is not advertised as a player projection method.

The headless verification for this slice passed 322 all-feature tests (including
70 CLI journeys, 223 core tests and 23 media tests), strict all-target/all-feature
Clippy, and 375 actual successful CLI result validations against all 142 advertised
schemas using the pinned host SHA-256
`a280d669e5ff0503581a2aeba97c43a26989412f72005446a36781281108a248`.
Native thumbnail pages are verified separately from this headless contract.

Native Location cards fetch at most eight unique active map previews per page,
serially and only for their exact GM dossier mount, revision and accepted map
registry generation. Stable polls skip registry traversal entirely; a changed
directory invalidates cache entries and in-flight receipts. A failed/empty page
is not repeatedly derived. The focused cache regression and the other three
thumbnail unit tests passed. The synthetic actual X11 `location-thumbnails`
journey also passed with 10 exact requests across scopes/pages, reply sizes
49,915–50,467 bytes, four distinct exact raster pixel samples, identical held
player pixels and an unchanged fresh raw campaign. Report SHA-256:
`10e206ac58658d0d90aa1addfe500314e670099a8d4f30e3906520af96987e42`.
The pinned native executable for the integrated synthetic proof was
`dfa18127da8acb97e138e5749250be3945077d85fa34f9d247eefda7de5347af`.
This is not physical projector qualification.
