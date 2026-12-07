# Native private Connected sessions browser

An ordinary focused active NPC, Location, Faction or Story thread has a
**Connected sessions · GM only** card. Explicit **Load connected sessions**
requests existing accepted read-only queries. No network or host call
is made just because a dossier is displayed. Reload is an explicit new
request. The browser displays one fact per row, by exact session ID,
session number/title/date/upcoming-or-previous and separate literal
relationship/plan/visit/origin context. Similar names are never identities.
Each active row opens the exact whole Session workspace destination, reusing
an existing destination where applicable, with Back/Forward history.
A beat or visit ID is displayed as provenance, not invented as a separate
workspace destination.

- **Explicit session link:** `session.backlinks` retains the exact source
  owner's kind and ID and authored label, with one matching row per
  session in host order.
- **Location history:** separate `session.placeBacklinks` supplies direct
  planned places, plans for an exact map/pin currently linked to that
  Location, and visits at the recorded historical Location. Repeated visits
  are separate facts. A moved or missing pin does not rewrite a visit; its
  exact composite map/pin ID and current resolution are reported separately.
- **Thread origin:** a separate row from the already accepted and validated
  `thread.origin.get` inspection, preserving an exact session/beat pair. It
  never becomes an inferred reciprocal session link. An unavailable
  historical origin remains visible; its row is not actionable.
- Archived sessions remain visible as historical context and are disabled.
  Missing historical origin sessions/beats are also disabled.

Native typed query envelopes reject unexpected fields, wrong owner or
revision, malformed/duplicate exact identities, inconsistent accepted
metadata, invalid plan/visit provenance or mismatched map/pin registry
resolution. Existing session metadata in the accepted campaign overview
is decoded locally, with no schema or wire changes. The unpaginated
existing query responses are admitted only as a complete bounded native
projection (at most 512 sessions per response, 1,024 facts, 2 MiB retained
text/provenance budget and bounded field/ID sizes). Oversized or malformed
responses report an error instead of showing a silently truncated list.
A local page contains at most 16 rows, with an independently scrollable
bounded viewport, explicit previous/next and rendered full IDs. Display
labels use the existing bounded text excerpt convention; exact retained
IDs and authored data are never rewritten or used after truncation.

The accepted cache is keyed by exact host, campaign, path, revision,
record identity, GM mode, layout/pane/tab, mount, local draft and explicit
browser incarnation. Local page controls and each row capture that bound
scope. Dedicated authoring, dirty drafts, modal/mount changes, lifecycle
review, Stop or recovery revoke admission. A clean row goes through the
existing one-slot, exact typed deferred GM navigation path during an
elapsed-only outstanding checkpoint; no general queue, mutation retry
or silent draft disposal is added. Before dispatching an exact workspace
Open, the worker independently requests `session.get` and verifies
revision, metadata, unique exact row identity and raw relevant
link/beat/visit fields; it then verifies the exact active destination.
No campaign edit, reciprocal link, history edit, knowledge, visit
creation, save or player publication results from viewing/navigating.

Item is intentionally excluded from this first ordinary dossier mount
scope; its specialized catalog has separate mount semantics. Existing
session-side dedicated Places/Visits and Private record links remain
unchanged. Additional read-mode session-side clickable references/places,
directory number/date/grouping, nested beat-focus navigation and larger
server-side paginated history are separate, not claimed here.

## Verified Linux synthetic proof

Exact locked default-feature native SHA-256
`e4c8a402b7cd1fc35fe1ef56c3331571ff559eae094e0e491aa33ee4d7922863`,
stable v27 CLI SHA-256
`cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
Both native test configurations 424 passed + one existing explicit
opt-in ignored, separately passed with the selected stable host.
Root compact gates 299 passed (64 real CLI journeys), root fmt and
strict all-target Clippy. Native locked build, both strict Clippy and fmt.
Independent source and actual evidence review approved.

The real X11/Rune proof `/tmp/connected-sessions-final` exercises two
same-title sessions, an archived session, same beat ID in separate
sessions, exact same pin ID on two maps, and a pin relink after two visits
were recorded. The Old quay browser includes explicit relevance, archived
relevance, the direct plan, both distinct fixed historical visit rows
and the other map's still-current pin plan; the New quay browser shows
only the moved map's current plan. Session rows opened exact saved
identities, including the separate thread origin beat of the second
same-title session. NPC dirty draft hides the ordinary browser; explicit
Cancel and Reload restores a clean browser without a campaign edit.
A real held elapsed ACK accepted a single deferred session navigation,
with no workspace request before the held ACK. Removing the hold
dispatched one exact readback and one Open of the second same-title
session, not an inferred ID.

84 paired successful ACKs; exactly six explicit generic backlink queries,
two distinct Location place-history queries, ten workspace actions
(five exact Open B/A/A/A/B, one Back and four explicit Focus).
Each Open was immediately preceded by an independently requested exact
whole raw `session.get` matching the originally seeded session.
Independent fresh CLI whole raw campaign and entire workspace status were
equal (fresh stream-local workspace revision 1 instead of 11).
Exactly one stage/play/pause/stop; paused typed Live and Next repeatedly
equal the original public NPC card, untouched by private row data. Held
actual player PNG SHA-256 before/after identical:
`a767b3bfa03f15fdbd91553663a2cbe85d573d331c4077aba3272bdd4d8c97bb`.
Fresh stopped Live null. No campaign/knowledge/visit/record mutation.

Measurements SHA-256
`04caa42f9c6c2256d717f33df8e99a13258a489809b8d65ce106759433b41345`;
wire SHA-256
`d583545d5091dd472afbb3661f4917e7b5e859a5efaf44d991bce24097075a5d`.
Independent stronger post-run `--audit-existing` pass rechecks exact
same binary hashes, raw workspace status, paused Live/Next and mutation
scope without rerunning input or seeding new data.

The first seed-only attempt failed because an empty beat-notes list is
invalid; no native window was opened. The next exact binary attempt
passed NPC/dirty/deferred navigation and Old quay fixed-history
assertions, then a new Location load click crossed an elapsed-only
inert frame, sending no query. The final verifier uses early exact
accessibility lookup and a bounded single fresh *read-only* query click
only after proving no first request was sent and the exact owner remained
unchanged; no mutation is retried. Prior traces retained separately.

### Actual screenshots

- [NPC same-title sessions and archived link](../apps/campaign-native/evidence/connected-sessions-npc-connected.png)
- [Deferred exact navigation during held heartbeat](../apps/campaign-native/evidence/connected-sessions-deferred-connected.png)
- [Old location fixed visit history and direct plan](../apps/campaign-native/evidence/connected-sessions-old-location-history.png)
- [New location moved composite-pin plan](../apps/campaign-native/evidence/connected-sessions-new-location-plan.png)
- [Faction explicit session relevance](../apps/campaign-native/evidence/connected-sessions-faction-connected.png)
- [Thread explicit relevance and exact separate beat origin](../apps/campaign-native/evidence/connected-sessions-thread-origin.png)
- [Held public player before](../apps/campaign-native/evidence/connected-sessions-held-before.png)
- [Held public player after](../apps/campaign-native/evidence/connected-sessions-held-after.png)

### Reproduce

Private synthetic X11, system Python with Gio/GLib, Xvfb, xdotool,
xfwm4, D-Bus/AT-SPI, and ImageMagick. Set the exact native and compatible
general host paths; the verifier uses fresh synthetic data only.

```sh
CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native \
CAMPAIGN_HOST=/absolute/path/to/campaign \
/usr/bin/python3 apps/campaign-native/scripts/verify-connected-sessions-x11.py \
  /tmp/new-connected-sessions-proof
```

Not a release, physical monitor/IME, Wayland, macOS or Windows claim.
