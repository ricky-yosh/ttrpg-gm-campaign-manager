# Headless foundation

The working headless slice is **CLI → JSON-RPC stdio → Rust core → embedded Turso**.
Rune is not installed or required. The React/Tauri app remains available as the
behavior reference; do not delete it during migration.

The source-linked acceptance map and approved scope live in
[Headless acceptance map](headless-acceptance-map.md). That map is the durable
checklist; this document records the current contract, evidence, and capability
ledger.

## Build and check

Run from the repository root with a current stable Rust toolchain (validated with
Rust 1.99.1). Native build tools are needed by Turso's dependencies. Turso's Rust
API is pinned to `0.8.0`; commit and use the workspace lockfile, which also pins
the engine dependencies.

```sh
cargo build --workspace --locked
cargo test --workspace --locked
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo fmt --all -- --check
```

The default build has no Tauri, Rune, or `rusqlite` dependency. `--all-features`
enables the temporary `legacy-sqlite` adapter and its persistence regression
tests, plus SQLite ↔ Turso compatibility fixtures.

### Development-only diagnostics

The general CLI remains `campaign`. The separate `campaign-debug` binary is
available only with the default-off `development-diagnostics` feature:

```sh
cargo run --locked -p campaign-cli --features development-diagnostics --bin campaign-debug -- self-test
cargo test --locked -p campaign-cli --features development-diagnostics --test diagnostics
```

The self-test uses a fixed clock, deterministic IDs and a temporary synthetic
campaign. It deliberately triggers a stale revision and an occupied save
destination, verifies the campaign/history and occupied files are unchanged,
then saves and reopens the synthetic package. It accepts no campaign path and
removes temporary fixtures. It does not add debug methods to the public RPC
catalog.

For distribution, build only `campaign` without development features (never
ship artifacts from an all-features development build):

```sh
cargo build --release --locked -p campaign-cli --bin campaign --no-default-features
```

The existing desktop host is still a separate Cargo project:

```sh
cargo test --manifest-path ttrpg-gm-cm-app/src-tauri/Cargo.toml --locked
cd ttrpg-gm-cm-app
pnpm lint
pnpm test
pnpm build
```

## Try the CLI

Discover operations, query/mutation grouping, and generated input schemas:

```sh
cargo run -p campaign-cli -- describe
```

Run a sequence in one session. Choose a **new, unused** destination:

```sh
cargo run -p campaign-cli -- run <<'EOF'
{"method":"campaign.new","params":{"name":"Headless demo","expectedRevision":0}}
{"method":"location.create","params":{"name":"Greyhaven","expectedRevision":1}}
{"method":"npc.create","params":{"name":"Scout","expectedRevision":2}}
{"method":"campaign.save","params":{"path":"headless-demo.campaign","expectedRevision":3}}
{"method":"campaign.inspect"}
EOF
```

`run` launches a child host, assigns JSON-RPC request IDs, and prints one response
envelope per input line. It continues after application errors and exits with
status 1 if any operation failed. Invalid CLI input or host/I/O failure exits
with status 2. No interactive prompts or human-formatted output.

Reopen in a new process:

```sh
cargo run -p campaign-cli -- run <<'EOF'
{"method":"campaign.open","params":{"path":"headless-demo.campaign","expectedRevision":0}}
{"method":"location.list"}
{"method":"npc.list"}
EOF
```

Game sessions follow the same pattern: `session.create` makes a session with a
title/number/date and blank note documents or supplied initial notes/beats;
`session.get` returns the full record; `session.update` replaces the ordered
beats, prep/running notes, recap, and NPC/location/faction/thread/item links.
Omitted visits/beat places are retained; explicit place edits use the typed
[session place actions](sessions.md#planned-places-and-recorded-visits).
`session.list` returns all saved sessions.

Resolve a session's links with `session.references`; the response preserves
authored order and labels, resolves live names, and keeps missing targets as
`available: false` with `name: null`:

```json
{"method":"session.references","params":{"sessionId":"session-8"}}
{"revision":12,"sessionId":"session-8","references":[
  {"kind":"npc","targetId":"npc-1","label":"Witness","available":true,"name":"Niya Jade"},
  {"kind":"item","targetId":"item-1","label":"Clue","available":false,"name":null}
]}
```

Find sessions that reference an exact kind + stable ID (including any
surrounding whitespace in an existing ID) with `session.backlinks`. Results are deduplicated per session and returned in
campaign session-list order; an unknown but valid target returns an empty list:

```json
{"method":"session.backlinks","params":{"kind":"npc","targetId":"npc-1"}}
{"revision":12,"kind":"npc","targetId":"npc-1","sessions":[
  {"id":"session-8","title":"The Low Tide","number":8,"date":"2026-11-14",
   "previous":false,"label":"Witness"}
]}
```

Kinds are `npc`, `location`, `faction`, `thread`, and `item`. Unsupported kinds
and empty/whitespace-only target IDs return `validation`; an unknown session
ID returns `not_found`. Target ID lookup is byte-exact (the existing
kind-discriminator whitespace compatibility is unchanged). Session
create/update now preserve target ID and label bytes rather than trimming;
title/date and beat title normalization is unchanged. A newly authored
exact target must exist and be active; missing targets return `not_found`,
archived targets `archived_record`. Existing historical links can be kept,
relabeled or removed without resolving a new target. Duplicate exact pair
or whitespace-only ID returns `validation`. This deliberately corrects
former authoring normalization and new missing target acceptance; legacy
stored missing IDs remain intact. Both
queries read the current in-memory campaign, including unsaved edits and
undo/redo state, and do not change revision, dirty state, history, or saved
data. They are GM inspection endpoints, not player-safe projections. Current
names come from live records, so a rename changes lookup output without
rewriting session links.

For interactive agents/test harnesses, use `cargo run -p campaign-cli -- serve`
or the built `target/debug/campaign serve`. Keep stdin/stdout open and send
newline-delimited JSON-RPC 2.0:

```json
{"jsonrpc":"2.0","id":1,"method":"campaign.inspect","params":{}}
```

Use IDs and the revision returned by the preceding action; never assume a
revision from an example. Revisions increase across campaign switches, saves,
and successful campaign-record mutations. No-op updates and Save Copy leave
the source revision and history unchanged.
Parameters are named objects; unknown fields are rejected. Discovery schemas are
generated from the decoding types.

## Implemented contract

Campaign-record mutations require `expectedRevision` and return the accepted
`revision`; `asset.import` is preparation-only and intentionally does not.
Presentation mutations use a separate `expectedPresentationRevision` and
`campaignId`; workspace actions use `expectedWorkspaceRevision` and
`campaignId`. Success means **applied in memory**, except Save and semantic
presentation mutations, which mean the database transaction committed,
workspace mutations to a saved package, which commit its workspace checkpoint,
and Save Copy, which means a verified destination package has been published.
There is no authoring autosave to campaign packages: EOF releases the package
lock and discards in-memory authoring work, but keeps independent committed
checkpoints and previously captured private recovery snapshots.
`campaign.inspect` returns complete GM data; it is not a
player-safe endpoint. `session.references` and `session.backlinks` are also GM
inspection queries, not player-safe projections.

| Methods | Behavior |
| --- | --- |
| `system.describe` | Protocol version, query/mutation lists, input-schema catalog, incremental typed success-result `outputSchemas`, limitations |
| `campaign.new` | Validated unsaved campaign; refuses to discard dirty work without `discardChanges` |
| `campaign.open` | Loads and validates before replacing state/history; requires explicit dirty-work discard |
| `campaign.close` | Guarded end of active campaign; stopped Presenter and explicit dirty discard required; releases writer lock without saving or deleting package, keeps host alive |
| `campaign.save` | First save verifies a private staged package, publishes it without replacing an existing path, and adopts its writer lock; subsequent saves use the open package; use explicit Save Copy for a separate destination |
| `campaign.saveCopy` | Verify and publish a portable copy of the open package's committed database and all referenced assets, including its saved Presenter and GM workspace checkpoints; leave the source path, revision, dirty state, and history unchanged |
| `campaign.inspect` | Revision, dirty flag, selected package path, complete GM campaign |
| `workspace.status` / `workspace.apply` | Typed GM named layouts, split panes, tabs, focus, positions, recently closed tabs and Back/Forward; independent revision and immediate checkpoint for saved packages |
| `asset.prepareImage` | Validate and convert raw base64 PNG/JPEG/still WebP to a WebP data URL and actual oriented dimensions; no campaign required, no writes, revision or history |
| `asset.import` | Content-hashes an already-encoded PNG/JPEG/WebP data URL into an open package; preparation only, no revision/history |
| `npc.list` / `npc.get` / `npc.create` / `npc.update` | Inspect and author the full saved NPC dossier: Plate notes, banner/portrait/token, player description, GM reference, statblock, relationships, location/faction links |
| `presentation.npc` / `presentation.location` / `presentation.faction` / `presentation.inventory` | Build typed player-safe selected cards and party inventory from the working copy; GM preview only, no publication or change to party knowledge |
| `presentation.status` / `presentation.live` | GM checkpoint/status and separate current published player frame (null while stopped) |
| `presentation.stage` / `presentation.play` / `presentation.pause` / `presentation.resume` / `presentation.discard` / `presentation.stop` / `presentation.new` | Explicit revision-checked playback of saved public fields; persist Live/Next and elapsed time without saving unsaved campaign edits |
| `presentation.layers.apply` | Guarded saved-only spotlight, NPC presence, and available-views hint composition; independently staged Live/Next, no authoring/knowledge mutation |
| `npc.undo` / `npc.redo` | Compatibility views over the campaign history; require the latest edit to target that NPC |
| `location.list` / `location.get` / `location.create` / `location.update` | Saved locations, hierarchy, dossier fields, images, association lists |
| `knowledge.list` / `knowledge.get` | GM-only persistent party knowledge classifications, including unknown record names and IDs |
| `knowledge.set` | Revision-checked explicit knowledge classification, independent of publication and session visits |
| `faction.list` / `faction.get` / `faction.create` / `faction.update` | Saved factions with images and private notes; NPC affiliations live on the NPC |
| `faction.members` | GM-only bounded computed membership from canonical NPC affiliations |
| `faction.affiliation.set` | Guarded shared NPC/faction membership/role edit or explicit unlink |
| `faction.structure.set` | Guarded independently authored parent and directed ally/rival structure or explicit clear |
| `record.publicCard.get` | GM-only inspect optional separately authored item/thread public card and reveal permission |
| `record.publicCard.set` | Guarded explicit configure/replace/clear item/thread public text |
| `record.publicCard.reveal` | Guarded independent reveal/hide permission, does not stage or publish |
| `inventory.get` / `inventory.update` | Atomic party inventory replacement with validated gold and entries |
| `item.list` / `item.get` / `item.create` / `item.update` / `item.delete` | Item catalog, typed custom-field definitions, values, images; deprecated delete alias requires confirmed: true |
| `thread.origin.get` | GM-only resolved optional thread origin session/beat, including unavailable historical targets |
| `thread.list` / `thread.get` / `thread.create` / `thread.update` | Saved story-thread dossiers, Plate notes, and people/location/faction links |
| `session.list` / `session.get` / `session.create` / `session.update` | Persistent game-session preparation and review: title, number, date, previous/upcoming grouping, prep/running notes, recap, ordered story beats, and NPC/location/faction/thread/item links |
| `record.search` | GM-only bounded search/directory by name/title and location ancestry, with archive scope and exact target IDs |
| `record.references` / `record.backlinks` | GM-only paginated directional edges across supported authored record fields, with live names, archive and availability status, and exact composite context |
| `record.lifecycle.get` / `record.lifecycle.list` / `record.archive` / `record.restore` / `record.deletePreview` / `record.deletePermanent` | GM-only record lifecycle: active/archived inspection, archive and restore, explicit confirmed destructive edit and operational cleanup |
| `session.capture` | Guarded literal private note append to What happened, one undoable accepted edit, no implicit save/publication; see [quick capture](sessions.md#private-quick-capture) |
| `session.references` / `session.backlinks` | GM-only reference lookup: resolve a session's authored links by kind + stable ID with live names and missing-target state, or list the sessions that reference an exact target pair in campaign order |
| `session.places` / `session.placeBacklinks` | GM-only ordered beat plans and explicit recorded visits, resolved by exact composite map/pin or historical location ID; see [Sessions](sessions.md#planned-places-and-recorded-visits) |
| `session.visit.record` / `session.visit.update` / `session.visit.remove` / `session.visit.reorder` / `session.beat.setPlace` | Explicit revision-checked session place mutations, undoable and independent of movement, knowledge and Presenter |
| `map.pin.createWithLocation` | GM-only compound new location and pin placement in one revision/history action; exact active parent/map, no orphan or publication |
| `map.list` / `map.get` / `map.create` / `map.update` / `map.delete` | GM-only saved map authoring data: artwork, locations/pins, party marker, calibration, grid, snap, tokens and fog/visibility; deprecated delete alias requires confirmed: true and clears incoming map shortcuts and their old public exposure |
| `map.fog.paint` / `map.visibility.set` / `map.visibility.setTitle` / `map.visibility.reset` | Revision-checked, undoable terrain reveal/conceal and independent public placement/title settings; never publish unsaved edits |
| `map.calibrate` / `map.configure` | Revision-checked GM authoring for two-point scale calibration, scale units, grid mode/visibility/size/offset/orientation, and snapping; changes are undoable and never move pins or the party marker |
| `map.snap` / `map.measure` | GM-only read-only geometry: preview nearest square/hex cell centre snapping, or measure a straight/waypoint path with explicit physical or cell policies |
| `template.preview` / `template.list` / `template.get` | Private read-only geometric drawing previews and retained overlay inspection |
| `template.create` / `template.update` / `template.remove` | Revision-checked retained circle/sector drawing aids, one undo step per change |
| `creature.definition.list` / `get` / `create` | Campaign-local, immutable reusable creature definitions with unique source ID/version, name, tagged statblock, and optional token artwork |
| `creature.instance.list` / `get` / `create` / `update` | Independent creature individuals copied from a definition for offline use; update display name/notes without editing the source or siblings |
| `token.list` / `get` / `previewMove` | GM-only placement inspection and read-only movement proposal: resolved identity/availability/artwork presence plus ghost endpoint and measured waypoint path |
| `token.create` / `move` / `remove` | Revision-checked placement lifecycle and one-entry movement commit using the shared geometry/snapping rules |
| `history.status` / `history.undo` / `history.redo` | One chronological in-memory campaign-edit stream with labels |

Application failures use JSON-RPC code `-32000` with a stable `error.data.code`
(`validation`, `conflict`, `not_found`, `storage`, `unsaved_changes`,
`no_campaign`, `no_storage`, `presentation_active`, `published_not_adopted`) plus the action and, for revision conflicts, the
expected and actual revisions. A first save that published but could not adopt the
package reports `publishedPath`. Standard parse/request/method/parameter errors use
standard JSON-RPC codes. Notifications run without responses. Batch requests are
not supported. Input lines are limited to 16 MiB.

Responses may exceed 16 MiB because a campaign can aggregate many individually
bounded edits and images. `run` spools each response from its own child host to a
private temporary file, validates the JSON and request ID, then forwards the
original envelope unchanged. The file is automatically removed when closed.
This avoids a second full in-memory response in the CLI, but requires temporary
disk space proportional to the largest response. The host still builds full
campaign snapshots in memory; compact projections and separate asset retrieval
remain future optimizations. An I/O failure after dispatch does not mean the
operation was rolled back; do not blindly retry a mutation.

### Image preparation

`asset.prepareImage` takes `{"base64":"<raw PNG, JPEG or still WebP bytes>"}`
and returns `{"dataUrl":"data:image/webp;base64,...","width":...,"height":...}`.
The shared Rust decoder checks actual file format, input/output byte limits,
dimension and allocation limits, animation, and EXIF orientation. Existing
still WebP bytes are fully validated and reused. The result is a draft-ready
asset, not an accepted edit: neither successful nor rejected preparation
requires a campaign or changes its dirty state, revision, history or files.
Clients can submit the result in a normal map or image-bearing record change
(then explicitly save) or import it into a saved package via `asset.import`.
Run long requests off the GUI input/rendering thread.

### Player-facing NPC card

From the GM host, call `presentation.npc` with `{"npcId":"<selected NPC id>"}`.
A successful query returns a card with this shape.

```json
{"kind":"npc","name":"Mira","description":"A harbor guide.","portraitUrl":null}
```

The card uses the working campaign record, including edits already applied in
memory. The portrait is an embedded image URL, or `null` for a display fallback.
Package-relative portrait assets are read and verified before embedding. The
query leaves campaign revision, dirty state, and undo/redo history intact.

The GM uses these queries for a safe, private preview, not publication.
The player surface must consume only the stateful `presentation.live` result
described below. Keep the JSON-RPC host under GM control because its other
operations expose private campaign data. Party knowledge tracking and the player
directory are deferred.

The same read-only contract provides `presentation.location` (locationId: name,
public description and scene image), `presentation.faction` (factionId: name,
public description and image), and `presentation.inventory` (no parameters: gold
and public entry ID/name/kind/quantity/note). Location hierarchy, links, banners,
GM notes, item-catalog data and story-thread details are not returned.

### Persistent Live/Next presenter

A campaign must be saved or opened before using playback. The host owns an
independent in-memory presentation revision, monotonic across campaign switches;
it is not a campaign-record revision or undo entry. Every mutating
presentation request carries `campaignId` and
`expectedPresentationRevision`, obtained from `presentation.status`. A stale
revision or mismatched campaign is a conflict, and an active presentation must
be stopped before switching or creating another campaign.

For example, after retrieving the actual IDs and revision with
`presentation.status` and `npc.list`:

```json
{"method":"presentation.stage","params":{"campaignId":"<campaign id>","expectedPresentationRevision":1,"selection":{"kind":"npc","npcId":"<npc id>"}}}
```

Use the returned revision for the next mutation. Supported selection kinds are
`blank`, `npc` (`npcId`), `location` (`locationId`), `faction`
(`factionId`), `inventory`, `directory` (`directoryKind`), and `map` (`mapId`), with no additional fields. Selection is an
explicit GM instruction; it does not change party knowledge. Unlike the
stateless previews, these selections resolve **saved** records only.

- `presentation.stage` prepares the selected frame while stopped, publishes it
  immediately while live, and updates Next only while paused.
- `presentation.play` restores the checkpoint and starts elapsed time;
  without a checkpoint the output is blank. Play while already active is a
  no-op.
- `presentation.pause` freezes the owned Live frame, setting Next initially
  to that frame. `presentation.resume` validates Next's selection and promotes
  Next atomically; `presentation.discard` sets Next back to the exact held
  Live frame.
- `presentation.stop` ends output and retains both frames, pause state and
  elapsed time; stopping an already stopped presenter is a no-op. A stopped
  checkpoint remains available to the GM. `presentation.new` deliberately
  resets it to blank and zero elapsed time, retaining whether output is active.
- `presentation.status` is GM-only and returns `campaignId`,
  `presentationRevision`, `status` (`stopped`, `live`, `paused`),
  `checkpointPaused`, `elapsedMs`, both GM selectors, and both public frames.
  `presentation.live` takes no parameters and returns only the current player
  frame (the card/inventory shape or the safe map projection below),
  `{"kind":"blank"}` for active blank output, or JSON `null` while stopped.
  Forward only this result to the player renderer, never GM status or the
  general RPC connection.

Accepted but unsaved record edits, history actions, private-only saves, and
unrelated record saves never implicitly publish or switch the frame. Successful
saved changes to the displayed public record refresh its content while live,
or the selected Next frame while paused, in the same database transaction as
the campaign save. The stopped checkpoint is held until Play or explicit
selection, subject to lifecycle safety. Archival or deletion blanks removed
selected records on new exposure and filters known directories and linked
map markers. An actively paused Live remains byte-identical; a saved archive
or permanent deletion conservatively invalidates any held map snapshot for
future exposure, including one containing placements removed on an earlier
save. Discard, Resume or Play cannot newly publish that stale map. Resume
otherwise preserves deliberate Discard's held frame after validation. For maps this means
that Pause and stopped/reopened checkpoints deliberately retain previously shown
terrain, even if new saved fog conceals it; Resume publishes the prepared Next
frame unless the GM explicitly chooses Discard or stages another selection.
Concealing terrain cannot retroactively revoke a deliberately held historical
frame.

#### Independent presentation layers (v17)

Use the same campaign ID and presentation revision guard for
`presentation.layers.apply`. The single typed `action` supports:

| Kind | Other action fields |
| --- | --- |
| `setSpotlight` | `selection`: an explicitly chosen saved NPC, location or faction card selector |
| `dismissSpotlight` | none |
| `setPresence` | `settings`: `visible`, `placement` (`bottom`, `left`, `right`), ordered `entries` (up to 16 unique `npcId`, `identity` default `unknown` or explicit `public`, `speaking` default false) |
| `configureHint` | `enabledViews`: unique category names from `inventory`, `maps`, `characters`, `factions`, `locations` |
| `showHint` / `dismissHint` / `tickHint` | none |

```json
{"method":"presentation.layers.apply","params":{"campaignId":"<campaign id>","expectedPresentationRevision":2,"action":{"kind":"setPresence","settings":{"visible":true,"placement":"bottom","entries":[{"npcId":"<npc id>","speaking":true}]}}}}
```

Unknown identities output exactly `{"identity":"unknown","label":"Unknown","speaking":true}`
(or false). Public identities output only `identity`, `name`, optional
`portraitUrl`, and `speaking`. No record ID, private image, note, description,
or underlying selector enters the silhouette. Presence and explicit card
selection never reveal persistent party knowledge. Hiding the strip preserves its
prepared entries. Dismissing a spotlight preserves the base and presence.
A base change preserves prepared layers. If none is visible the original base
wire shape is unchanged; otherwise `presentation.live` returns
`{"kind":"composition","base":<public base>,"spotlight":<public card or null>,"presence":<public strip or null>,"hint":<public cue or null>}`.
No nested arbitrary composition or GM selectors are accepted. Each hydrated Live/Next layer state is limited to 24 MiB of serialized JSON (including escaped text and image URLs), rejecting oversize without mutation rather than truncating an accepted layer. Load validates selector, snapshot variant, presence cardinality/uniqueness and hint metadata before reading layer assets; bounded hash-checked reads enforce both the individual 10 MiB raster and remaining encoded budget. Base frames now have an independent 32 MiB serialized limit on both the storage and actual public wire shape per Live/Next side, including escaped names/descriptions, inventory, directory portraits and map markers. The optional
GM status fields `liveLayers`, `nextLayers` contain controls (including private
NPC selectors), and `liveHintRemainingMs` / `nextHintRemainingMs` report
countdown or null; they are omitted while both layers are default. Never
forward these fields to the player.

**Bounded Presenter payloads.** Base projections are built incrementally
under the 32 MiB limit; map markers, known directory entries and inventory
entries are never silently truncated. Exact GM selection and campaign IDs
are individually limited to 1 MiB of serialized JSON (not truncated).
The host counts actual borrowed public/GM status serialization before
materializing a response, capped at 127 MiB to leave envelope room under
the native transport's 128 MiB limit. Raw stored checkpoint JSON is capped
at 128 MiB before deserialization. Both sides' typed metadata and syntactic managed image references are validated
before any image read; base and layer image fields hydrate under separate
cumulative encoded budgets and individual 10 MiB hash-verified read caps,
then validate the actual hydrated frames. A previously ordinary valid
checkpoint has the same wire and storage shape; no schema change occurs.

Oversized Stage, playback candidate or relevant saved public refresh rejects
without replacing Live/Next, Presenter revision, or committed campaign data.
The GM can stage blank or a smaller view before saving the record. Oversized
or malformed old checkpoint rows fail Open without replacing the current
campaign; no automatic truncation or deletion of the original package is
performed. This bounds Presenter output, not general campaign.inspect size
or native directory virtualization.

Available-view cues default disabled (empty categories) for compatible base-only
output; explicitly configure enabled categories to activate automatic cues on
actual base selection changes and Resume. Speaker/spotlight edits and saved same-base
refreshes do not retrigger a cue. `showHint` starts a fresh 4-second display.
The host reads monotonic remaining time separately from accumulated playback
time; a GM timer calls guarded `tickHint` when due. Early ticks, ticks while
paused/stopped, and status/live queries do not write or alter output. The
visible hint is removed only when an expiry candidate is committed. A system
without the timer integration keeps the hint visible until an explicit tick or
dismissal. Pause freezes the exact composed Live frame including hint, changes
stage Next, and Resume shows a fresh cue if enabled. Stop stores remaining
duration; Play continues it (or preserves paused state). Save/restore/Copy
include held layer-only assets. Saved public changes refresh relevant Next
layers (or Live and Next if unpaused); private edits do not. Archive/delete
remove affected sources at a new exposure (including Discard/Resume/Play),
while active paused Live remains held. Unavailable saved sources cannot be
newly staged.

The v10 `presentation_checkpoint` table stores typed public snapshots and
their GM selectors independently from campaign-record history. It uses immutable
content-hashed image references, including images no longer used by current
records, and rehydrates those references on open. Images in stateful frames
must have raster PNG/JPEG/WebP signatures and bounded encoded length;
unsupported card images are omitted, not exposed as raw URLs. Map frames instead
require a fresh redacted lossless WebP, and persisted map checkpoints undergo full
bounded raster decoding and dimension verification on open/backup validation.
The normal import and native renderer still own card decoding limits. An asset or database
write failure leaves the previous frame, revision and campaign state intact.
Opening a campaign restores the checkpoint as stopped, not automatically
publishing it; Play explicitly restores held pause and frame. Stopped duration
does not contribute to the monotonic elapsed timer. A terminated process
restores the last **committed** elapsed value. The host supports an explicit
guarded heartbeat for periodic persistence:

- `presentation.heartbeat {campaignId,expectedPresentationRevision}` checks
  the same campaign identity and semantic revision as other Presenter actions.
  It returns the compact GM acknowledgement
  `{campaignId,presentationRevision,checkpointed,elapsedMs}` at one monotonic
  sample. It does not transfer frames or increment semantic revision.
- While output is active, including Pause, a heartbeat commits elapsed time
  only after at least five seconds since the last successful timer fold.
  Stopped and early heartbeats are true no-ops. The core hosts no background
  timer; a native caller should schedule active heartbeats at this cadence.
- The same sample folds the active hint clock without changing published
  Live/Next. Pause holds both hint clocks and exact frames. An overdue visible
  cue remains visible until its separately guarded expiry tick; the persisted
  checkpoint retains a positive 1 ms duration for compatibility while the
  running host reports zero remaining. An expiry tick still increments the
  semantic revision; heartbeat never does.
- Candidate checkpoint writes are transactional. A failed write leaves the
  prior durable checkpoint, runtime clock anchor and semantic state unchanged,
  allowing retry without waiting another interval. Authoring revision/history,
  workspace and committed campaign records are unaffected. Abrupt process loss
  recovers the last committed heartbeat or semantic checkpoint, not uncommitted
  time after that sample.

The headless state machine and safe composition do not implement native rendering, native Presenter tab/framing controls, native periodic heartbeat scheduling, or event streams. Those remain separate acceptance requirements; a passing CLI journey is not GUI or full Presenter parity.

### Independent Presenter tabs and normalized viewport

The Presenter checkpoint now stores bounded GM-only open view tabs separately
from the ordinary GM workspace. Each tab has a stable positive monotonic ID,
an exact typed selection and optional normalized viewport. The current
`activeTabId` is the active staged **Next** tab, not an instruction to
reconstruct the frozen Live frame. The checkpoint owns Live and Next viewport
state independently. Tabs hold no authoring records, artwork, or projected
snapshots; an activation always projects the saved campaign.

Use guarded `presentation.tabs.apply {campaignId,expectedPresentationRevision,action}`:

- `{kind:"open",selection}` opens or activates the matching exact selection;
  new destinations start at default framing; a remembered closed destination
  restores its latest viewport under a fresh monotonic tab ID. `{kind:"activate",tabId}` deliberately
  stages that tab's saved selection and retained viewport. This immediately
  changes Live only while unpaused. While paused, it changes Next exclusively.
- `{kind:"close",tabId}` removes an open tab; closing the active tab clears
  the association but never implicitly selects another tab or changes output.
  The exact closed selector and latest viewport enter a bounded recently closed list.
  `{kind:"reorder",tabIds:[...]}` requires an exact permutation of all
  open IDs and does not change the public image.
- `{kind:"setViewport",viewport:...}` changes the staged view, and stores
  its viewport in the active tab when associated. Pass literal `null` to
  reset; omission is invalid. Map viewport is
  `{kind:"map",centerX,centerY,zoom}`, with finite normalized coordinates
  in [0,1] and finite relative zoom in [1,16]. Other card/directory/inventory
  views accept `{kind:"scroll",position}`, with finite [0,1] vertical scroll
  fraction. Blank accepts only the default. Map default center (0.5,0.5) at
  zoom 1 and scroll 0 normalize to absent metadata. The native renderer owns
  device pixels, aspect/letterboxing and viewport clipping; no raw private
  map source or GM workspace state is transferred.

Up to 32 unique open selections, 64 ordered visits and 16 recently closed
snapshots are retained, with an aggregate 1 MiB serialized tab-state limit
and no ID reuse (including reopen). Oversized candidates fail atomically. A nondefault viewport uses the
existing public composition envelope with an additional optional
`viewport` field; unframed base-only and ordinary layer composition retain
their previous wire shapes. Only finite public coordinates/zoom/scroll enter
that field. All tab IDs, selections and order remain GM-only in
`presentation.status.tabs` (omitted when default).

Existing explicit `presentation.stage` selects a matching tab if open,
otherwise clears its active association without opening a tab. The same-view
saved public refresh preserves viewport, unlike selecting a different view
without a saved tab preference. Paused Live remains exact; Discard restores
Next and any matching open tab to Live's held viewport. If archive/deletion
makes a saved selection unavailable, re-exposure blanks it safely and clears
an incompatible active pointer; the historical tab stays open but cannot be
activated until its selection exists and is active. New Presentation resets
output/timer/layers and active association but retains the open tabs,
navigation cursor, recently closed snapshots and their preferences. Stop
does not navigate.

In v25 the private Presenter workspace has a distinct persisted navigation
history, unrelated to the GM workspace:

- `{kind:"navigate",direction:"back"|"forward"}` traverses ordered visits
  (no new visit); unavailable saved selectors (archived, missing or revoked
  explicit public cards) are skipped. Focus an existing destination or reopen
  the exact historical selector and latest remembered viewport under a fresh
  tab ID. If a valid closed destination cannot fit in 32 open tabs, reject
  rather than implicitly close something else. No eligible destination is a
  no-op.
- `{kind:"reopen"}` reopens the most recent available closed tab. Optional
  `tabId` chooses an exact closed snapshot; an unavailable or stale explicit
  ID fails atomically. Closing does not add visits. Explicit Open, Activate,
  matching-tab Stage, and Reopen record a distinct visit; selecting the
  already active destination does not duplicate it, and opening a different
  destination after Back truncates the forward branch. A raw Stage without an
  open matching tab does not add a tab history visit.
- Viewport edits update all retained entries for that exact destination; no
  visit is appended. Discard, fallback redaction, Reorder, New, and Stop do
  not append visits. Old v20–v24 packages without history start empty;
  the first changed deliberate open/activate/matching Stage can seed the old active
  tab as the only known baseline, never infer old navigation order. Same-tab
  no-op does not synthesize history or migrate the package.

Read-only GM query `presentation.tabs.navigation {}` returns
`{campaignId,presentationRevision,historyIndex,visitCount,canGoBack,
canGoForward,canReopen,recentlyClosed}`; historyIndex is required nullable,
zero-based. Recent entries are newest first, `{tab:{id,selection,viewport?},available}`,
where available denotes saved source eligibility (not slot capacity). The
query has a 2 MiB serialized response cap; private history/checkpoint metadata
never enters the public frame. Existing `presentation.status.tabs` and
`presentation.live` wire shapes are unchanged. Both navigation actions go
through the existing guarded fresh saved projection, so a running view can
change Live, Pause retains its exact held Live while staging only Next, and
a stopped host remains stopped. No history entry stores or replays old
frames, overlays, playback commands or the timer. Mode toggle itself is local
UI navigation and must not stage, start or stop. Native controls follow in
a separate milestone. The new checkpoint member is omitted when empty;
v24 packages read without migration and the first checkpoint mutation
upgraded atomically to v25 when introduced (current writers upgrade to v30). Legacy ordinary saves preserve the checkpoint.

#### Explicit player links (v26)

`playerLink.list {}` returns `{revision,links}`, the bounded private exact
authorization list; `playerLink.set {expectedRevision,link,revealed}` is an
ordinary guarded campaign edit. Selectors are:

- `{kind:"factionParent",childId,parentId}`
- `{kind:"factionAlly"|"factionRival",sourceId,targetId}`
- `{kind:"factionMember",npcId,factionId}`
- `{kind:"mapOf",locationId,mapId}`
- `{kind:"appearsOn",locationId,mapId,pinId}`.

All existing and new links default private. Reveal requires the exact existing
eligible edge with active, party-known faction/NPC endpoints (or known/visited
location and active map with explicit public title). A pin additionally requires
the exact owning map and location, visible placement and revealed fog tile;
archived shortcut destination suppresses the marker. Pin destination maps are
not themselves location links. Friendly/enemy nonmembers are not members.
No authorization changes knowledge, party location, workspace or Presenter
until an explicit save/selection under the existing contract. Private labels
and roles are never display sources. Archive/unknown/fog/title changes can
temporarily suppress an authorized edge; removal or membership reclassification
prunes it in the same undoable edit so recreating the same identity does not
authorize it. Hide removes authorization even when currently ineligible.

Selected faction/location base cards gain optional nonempty `links` of
`{kind,name}` only; faction variants parent/child/ally/alliedFrom/rival/rivaledFrom/
member distinguish the directed authored relation, not inferred reciprocity;
location mapOf/appearsOn display only the map's explicit public title. No IDs,
coordinates, private labels, roles or player input/navigation. Stateless
`presentation.faction/location` retain their working-copy public dossier preview
behavior but their new links are saved-only. Directories and spotlight cards
remain unchanged. An active Pause holds exact Live; relevant saved changes
refresh Next. Durable private exact evidence records each held summary's
selector and revocation. Discard/Resume/stopped Play filter existing held
summaries against currently eligible saved exact edges and names, without
adding new links to a historical frame; explicit Stage or relevant saved Next
refresh can publish freshly eligible links. Hide-save-reveal does not restore
revoked historical evidence. Evidence is never part of public or GM status
frame output. Old empty/default public and campaign wire shapes are unchanged.

Limits: 128 authorizations campaign-wide, 64 per projected owner, exact IDs ≤
1024 UTF-8 bytes, 512-byte summary names and 1 MiB serialized private metadata
(including reserved space for checkpoint evidence). Oversized projection
rejects rather than silently truncating. Native authoring/rendering follows.

v20 uses additive checkpoint JSON fields in the existing row; v19 and earlier
fields default absent, and opening alone does not migrate. Explicit successful
checkpoint mutation upgrades the database atomically. Failed writes preserve
the old version and checkpoint. Legacy reference saves and verified Save Copy
preserve the typed tab/viewport checkpoint. The native Presenter tab strip,
framing gestures, normalized viewport renderer and mode restoration are
separate native integration work; crafting projection remains deferred.

### Explicit public scene cues

v21 adds a dedicated saved campaign collection for explicitly authored static
public scene images. It does not turn GM notes, map originals, NPC banners,
portrait/token art, or any other existing record image into a scene source.

- `scene.create {gmName,publicTitle?,imageUrl,expectedRevision}` accepts a
  deliberately prepared inline clean still-WebP data URL (for example
  `asset.prepareImage` output from a chosen PNG/JPEG export). Dimensions
  are derived from verified decoded bytes, not caller supplied. Arbitrary
  filesystem/HTTP URLs, existing asset paths and embedded artwork selectors
  cannot create a cue. The optional public title is separate from the private
  GM name; empty/omitted public title means no public label.
- `scene.update {sceneId,gmName,publicTitle?,imageUrl,expectedRevision}`
  replaces the cue atomically; a new image must be an explicit clean inline
  upload. An unchanged exact internally managed reference may be retained.
  `scene.get {sceneId}` returns the single GM cue, and `scene.list {}`
  returns active cue summaries (no image bytes). Explicit upload of identical
  pixels is intentional authoring, not inferred private-artwork reuse.
- Scene cues participate in the same kind-qualified `record.search`,
  lifecycle/archive/restore, confirmed permanent deletion and undo/redo as
  other campaign records. Historical Presenter tabs retain exact scene
  identity but cannot reactivate an archived or missing saved cue.
- After saving, `presentation.stage` or opening/activating a Presenter tab
  with `{kind:"scene",sceneId}` deliberately selects the saved scene.
  Player output is strictly `{kind:"scene",title,width,height,imageUrl}`;
  title is null unless explicitly authored, and no cue ID, GM name,
  filename or other source is serialized. Scene is a static fit view (no
  map viewport or scroll); optional enabled-view category `scenes` can
  name it in the hint. Existing base/card/map wire shapes are unchanged.

Scene library limits: 256 cues, bounded 512-byte ID/name/title, 64 MiB aggregate
encoded image URLs, 10 MiB individual image bytes, 40 million pixels and
16,383 maximum dimension, verified actual still WebP. Public scene WebP with
ancillary/unknown RIFF metadata (including EXIF/XMP) is rejected rather than
silently stripped; use a clean prepared export. Normal image import behavior
is unchanged. Stored scene row count/metadata are bounded before transfer,
and hash-verified image hydration charges the cumulative encoded budget
before asset reads. No external image fetch or source fallback is permitted.

Save refreshes only changed public scene title/image/dimensions; private
GM-name edits do not change Presenter state. While paused, old Live remains
exact even after a saved replacement or archive; Next refreshes or safely
blanks. Resume/Discard/Play never newly expose a missing/archived scene.
Save Copy preserves scene and checkpoint-only image assets; detached draft
recovery embeds and verifies scene bytes without copying Presenter state.

v21 adds `scene_record`, default-empty for all historical packages. Opening
v20 alone does not write. Legacy reference writes retain authoritative native
cues (including empty after deletion) instead of importing stale snapshot
arrays, and legacy Save As with native cues is rejected before creating a
package. Native scene editor/selector/rendering and optional session-beat
media links remain separate work; no inferred record-artwork reuse.

### Native GM workspace checkpoints

The renderer-independent workspace checkpoint is separate from campaign authoring
history and Presenter output state. It owns named GM arrangements and the
private Presenter-shell sidebar preference independently. `workspace.status` has no parameters and returns
`campaignId`, `workspaceRevision`, `persisted`, `layoutDirty`, `canGoBack`,
`canGoForward`, and a typed `state`. The state includes the active named layout,
each layout's saved arrangement, the working arrangement's recursive split or
pane tree, focused pane, tabs and positions, sidebar, navigation cursor and
recently closed tabs, plus optional `presenterSidebar` (v27). Layout, node and tab IDs are numeric, stable within the
workspace; record destinations use their stable campaign record IDs, not names.

Apply semantic actions against the returned campaign and workspace revision:

```json
{"method":"workspace.apply","params":{"campaignId":"campaign-id","expectedWorkspaceRevision":1,"action":{"kind":"open","destination":{"kind":"record","recordKind":"npc","recordId":"npc-id"}}}}
```

The same typed action schema in `system.describe` defines the exact supported
parameters. Select a record using `recordKind` (`npc`, `creature`,
`creatureDefinition`, `location`, `faction`, `map`, `item`, `thread`, `scene`, or
`session`) and exact `recordId` (nonempty, at most 256 UTF-8 bytes), an
explicit `directory` destination, or `inventory` / `settings`. The existing
`creature` wire kind still means a campaign-local instance; `creatureDefinition`
means its separate catalog definition. Search and archive each have their own
persistent directory destination (`{"kind":"directory","directory":"search"}`
and `{"kind":"directory","directory":"archive"}`). The explicit scene cue
library has its own persistent `{"kind":"directory","directory":"scenes"}`
destination (distinct from a Scene record or Presenter selection). These are
GM-only tabs;
queries do not become navigation until the GM opens an exact result. Archived
records remain available to open read-only, missing records do not. The
Puzzles directory remains unavailable. Search/directory query drafts are local
UI state and do not change the campaign or its checkpoint solely by typing.
Actions:

| Action kind | Semantics |
| --- | --- |
| `open`, `focus`, `close`, `reopen` | Open or focus a stable destination (optional target pane), select a tab, close it, or reopen the latest available closed tab. Closing an empty leaf collapses its split. |
| `move`, `split`, `resize` | Move/reorder a tab at a pane's resulting index; move a tab into a new adjacent pane using horizontal/vertical axis and before/after side; resize a split by ratio (0.05–0.95). |
| `setPosition`, `setSidebar` | Remember per-tab scroll, map camera, selection, inspector, query/filter and item-catalog options; update the active GM arrangement sidebar; neither adds a history entry. |
| `setPresenterSidebar` | Independently set private Presenter-shell `open` and `width` (finite 200–400). Never edits the GM arrangement, its saved baseline, visit history, campaign data or Presenter output. |
| `navigate` | `direction` is `back` or `forward`; skip unavailable destinations and deleted layouts, optionally reopen closed tabs at their latest remembered position. Fresh visits truncate the forward branch. |
| `createLayout`, `saveLayout`, `saveLayoutAs`, `revertLayout` | Create a named empty arrangement, explicitly commit the working arrangement to the named baseline, save a copy under a new name, or restore the named baseline. |
| `switchLayout`, `renameLayout`, `deleteLayout` | Switch or manage named layouts; names are unique case-insensitively and the active layout cannot be deleted. |

Actions crossing layouts (including navigation/reopen) require an explicit
`disposition` of `save` or `discard` when the current layout is dirty;
`keepEditing` cancels without changing anything. Named Save commits the
arrangement baseline, not the campaign records; package persistence preserves
both the saved baseline and the unsaved working arrangement. Positions and
automatic focus changes from closing/moving tabs do not add visits. State is
bounded to 16 named layouts, 128 distinct destinations per arrangement, 16
levels of splits, 100 history visits, and 32 recently closed tabs.

The first workspace revision is returned after New/Open and monotonically
increases for accepted changed workspace actions and campaign switches.
No-ops, authoring edits, campaign saves, and rejected actions do not change the
workspace revision. Stale workspace revisions or mismatched campaign IDs
return `conflict`. Other invalid actions return `validation`; typed unknown
fields return `invalid_params`. An unsaved new campaign keeps workspace state
in memory; the first campaign Save commits its records and workspace together.
For an existing saved package, changed workspace actions persist immediately
in a separate transaction, without committing dirty record edits. A
persistence failure preserves the previous workspace, campaign/history, and
Presenter. Navigating in GM mode never changes the projector.

**Independent Presenter sidebar (v27).** An absent `state.presenterSidebar`
means the exact default `{ "open": true, "width": 256 }`; non-default
preferences appear as a strictly typed object containing those two fields.
Setting the default again omits the field. `setPresenterSidebar` uses the same
workspace revision and campaign ID guard as all workspace actions, changes
only that preference, never affects `layoutDirty`, and is independent of GM
layout save/revert/switch. No-op and rejected actions do not checkpoint or
advance the revision. A changed preference increments only the workspace
revision and the corresponding payload-free state event, never the
presentation/authoring revision. It is persisted immediately for a saved
package, even while Presenter is paused or campaign authoring is dirty;
verified Save Copy and fresh package Open preserve it without restoring or
starting player output. Native sidebar controls have separate [Linux interaction proof](native-sidebar-proof.md).

```json
{"method":"workspace.apply","params":{"campaignId":"campaign-id","expectedWorkspaceRevision":1,"action":{"kind":"setPresenterSidebar","open":false,"width":320}}}
```

Database v11 stores this checkpoint in `native_workspace_state`, separate from
the existing Dockview JSON in `workspace_state`. Version 19 adds the typed
Search/Archive directory and CreatureDefinition record destination variants
to the existing checkpoint JSON; version 22 adds the Scenes directory
variant to that same JSON; version 27 adds the optional independent Presenter
sidebar preference, with no table changes. Older checkpoints remain
valid and opening them does not migrate; older readers reject newer database versions
rather than misinterpret new data. A changed
workspace action upgrades the database atomically with its new checkpoint,
without saving dirty authoring records or changing Presenter. When no native row exists,
opening a package conservatively translates recognized named layouts, pane
order/selection, tabs, positions and bounded history from legacy data, without
writing or changing the original row. Unknown/unavailable legacy records and
obsolete prototypes are skipped. Supported detached views become ordinary
tabs; old floating/popout geometry, window layout, transient editor/drag state
and unknown renderer-specific fields are retained only in the original
Dockview document. An explicit workspace change or campaign Save persists the
native checkpoint; native authoring saves leave all existing raw legacy
workspace rows untouched. The updated legacy adapter can still edit its own
legacy Dockview data and preserves the separate native checkpoint independently.
A retained full legacy snapshot also preserves the new typed workspace tabs.
The older reference client does not author the native creature catalog. The
legacy adapter preserves the persisted definitions and instances (including
an empty catalog) on saves to an existing campaign, regardless of omitted
arrays or stale explicit echoes. Older databases without a catalog load as
empty; legacy payloads cannot import, overwrite or resurrect native records.
A new legacy Save As with nonempty native catalog fields is rejected; use
native Save Copy to retain native data. The existing legacy write restriction
for campaigns containing archived records still applies.
Missing records referenced by a persisted native workspace (for example after
discarding an unsaved new NPC) remain unavailable tabs that can be closed; the
navigation traversal skips them. Corrupt native checkpoint rows reject Open
rather than silently replacing data.

This contract covers the renderer-independent GM semantic state and private
Presenter sidebar preference. Native layout and tab interaction, sidebar
mode controls, keyboard wiring and screenshot evidence are verified separately;
this core contract alone does not qualify native UI or additional windows.

### Compound new location with atlas pin

The existing atlas Add pin workflow can stage a new location and parent
without creating an orphan dossier if the GM cancels placement. Use one
guarded private action after the normalized point is deliberately chosen:

```json
{"method":"map.pin.createWithLocation","params":{
  "mapId":"map-1",
  "location":{"name":"Harbor market","parentId":"region-1"},
  "pin":{"point":{"x":0.25,"y":0.75},"label":"Market","destinationMapId":"map-2"},
  "expectedRevision":12
}}
```

`location` requires a nonempty name and allows an omitted/null parent.
`pin` requires finite normalized `point`; label defaults to empty and
destinationMapId may be omitted/null. Map, optional parent and optional
destination are exact existing active IDs; missing IDs return `not_found`,
archived records `archived_record`, a self destination or invalid point/name
returns `validation`. Unexpected fields are rejected. Names/labels normalize
as existing location/pin authoring; IDs are never trimmed. The point is
accepted exactly—no implicit snapping, even when grid snapping is enabled.
A caller can use the existing read-only `map.snap` preview first, then submit
its chosen point with the current revision.

The result is `{revision,location,pin,map}` using the actual private domain
record serializers. Both new IDs are generated by the core. The location
is unknown to the party, its pin is hidden by default and the map receives
only the new placement, not a map-of-place attachment. The compound accepted
edit increases authoring revision once and records one Undo/Redo entry;
Undo removes both new objects and Redo restores the same identities. Nothing
is written or added on cancel (no mutation submitted), rejection, or stale
revision. No party position, visits, existing party knowledge, GM workspace or Presenter
changes occur; even explicit Save does not expose the private new pin.
Existing map fields, grid/fog configuration, artwork, tokens and overlays
are retained. Removing a placed pin later still preserves its location
dossier. Explicit Save, verified Copy and legacy adapter writes preserve
both ordinary records without a schema bump. Native provisional placement
UI integration follows separately.

### Map calibration, grids, snapping, and measurement

Product rules, recommendations, and open choices live in [Coordinates, scale,
grids, and snapping](map-requirements.md#3-coordinates-scale-grids-and-snapping)
and [Measurement and movement preview](map-requirements.md#4-measurement-and-movement-preview).
This section is the exact implemented contract.

All public map points are **normalized map positions**: `{x,y}` on `0..1` over
the image width and height, with the origin at the top-left. They use the same
convention as saved pins and party markers. A point converts to image pixels as
`(x * width, y * height)`; equal normalized x/y offsets are therefore not equal
image or physical distances on a non-square map. Grid `size` and `offset` values
are **image pixels**, not normalized coordinates or cell counts.

The Rust JSON boundaries use Serde JSON's `float_roundtrip` parsing feature
so arbitrary finite normalized coordinates survive serialize/parse, host
acknowledgements and package reopen at the exact `f64` value, rather than
drifting by one ULP. This is a numeric wire fidelity correction, not additional
snapping, rounding, or a map schema change.

Calibrate from two distinct normalized points and a positive known distance:

```json
{"method":"map.calibrate","params":{
  "mapId":"map-1","pointA":{"x":0.1,"y":0.5},"pointB":{"x":0.2,"y":0.5},
  "knownDistance":10,"units":"feet","expectedRevision":3}}
```

Calibration divides the Euclidean image-pixel distance between the two points
by `knownDistance`. For a 1000×500 image this example is a 100-pixel horizontal
segment, so the accepted map record contains
`"calibration":{"units":"feet","pixelsPerUnit":10.0}`. `units` is `feet`,
`metres`, or `miles`; it is a physical unit, never a cell count. Changing units through `map.configure` requires an existing calibration
and converts `pixelsPerUnit` so the same physical scale remains; calibration
itself sets the units, and recalibrating is what changes the intended scale.
Coincident points, invalid units or numbers, and stale revisions are rejected
without changing accepted state or history.

Configure the grid and snapping independently:

```json
{"method":"map.configure","params":{
  "mapId":"map-1",
  "grid":{"mode":"square","visible":true,"size":100.0,
          "offsetX":150.0,"offsetY":100.0,"orientation":"pointy"},
  "snap":true,"expectedRevision":4}}
```

`map.configure` replaces the complete grid object when supplied; omitting
`grid`, `snap`, or `units` preserves the current value. A supplied grid is a
complete replacement object: include `mode`,
`visible`, `size`, `offsetX`, `offsetY`, and `orientation`. `mode` is `none`,
`square`, or `hex`; `orientation` is `pointy` or `flat` for hex and is stored
even for other modes. `size` means square side length in image
pixels, or hex circumradius (centre-to-vertex). The offset is the image-space
centre of cell `(0,0)` for both square and hex axial coordinates. For square
grids, cell `(col,row)` has centre
`(offsetX + col*size, offsetY + row*size)` and spans half a cell around it. For
pointy-top hex axial `(q,r)`, the centre is
`(offsetX + sqrt(3)*size*(q + r/2), offsetY + 1.5*size*r)`; for flat-top it is
`(offsetX + 1.5*size*q, offsetY + sqrt(3)*size*(r + q/2))`. Query results return
grid identity plus `centerSpacing`; hex `centerSpacing` reports the axial basis
spacing (`sqrt(3)*size` by `1.5*size`, or the transpose for flat-top), and
`sizeMeaning` identifies the size as a circumradius. Clients do not infer radius
versus diameter. `visible` affects overlay display only: hidden grids still snap and
measure. `mode:"none"` makes snapping and cell metrics inactive regardless of
the stored snap preference.

Preview a position without moving anything:

```json
{"method":"map.snap","params":{
  "mapId":"map-1","point":{"x":0.24,"y":0.21}}}
```

```json
{"revision":5,"mapId":"map-1",
 "requested":{"x":0.24,"y":0.21},"effective":{"x":0.25,"y":0.2},
 "requestedImage":{"x":240.0,"y":105.0},
 "effectiveImage":{"x":250.0,"y":100.0},
 "snapRequested":true,"snapped":true,"cell":{"col":1,"row":0},
 "grid":{"mode":"square","visible":true,"orientation":"pointy","size":100.0,
         "sizeUnit":"imagePixels","sizeMeaning":"squareSideLength",
         "offset":{"x":150.0,"y":100.0},"offsetUnit":"imagePixels",
         "offsetMeaning":"centerOfCellZeroZero",
         "centerSpacing":{"x":100.0,"y":100.0}}}
```

An optional `snap` boolean overrides the saved preference for one query. Square
snapping chooses the nearest centre; a point exactly on a shared cell edge goes
to the larger column or row (east/south). Hex snapping chooses the nearest centre
and resolves an exact tie by the smallest `q`, then the smallest `r`. Snapped
centres outside the image are rejected rather than clamped. `snap:false` (or no
grid) returns the requested point unchanged with `snapped:false` and
`cell:null`.

Measure a straight segment or ordered waypoint path:

```json
{"method":"map.measure","params":{
  "mapId":"map-1",
  "points":[{"x":0.1,"y":0.5},{"x":0.35,"y":0.5}],
  "metric":"straight","snap":false}}
```

```json
{"revision":5,"mapId":"map-1","metric":"straight","units":"feet",
 "snapRequested":false,"snapped":false,
 "calibration":{"units":"feet","pixelsPerUnit":10.0},
 "points":[{"x":0.1,"y":0.5},{"x":0.35,"y":0.5}],
 "segments":[{"from":{"x":0.1,"y":0.5},"to":{"x":0.35,"y":0.5},
   "imageDistance":250.0,"distance":25.0,"units":"feet",
   "fromCell":null,"toCell":null,
   "diagonalSteps":null,"nextDiagonalCost":null}],
 "imageTotal":250.0,"total":25.0}
```

The default metric is `straight`. Without calibration it returns
`"units":"imagePixels"` and image-space totals instead of inventing a physical
scale. Explicit cell metrics are:

- `square-equal-diagonals`: each square step, including a diagonal, costs 1
  (`max(|dcol|,|drow|)`).
- `square-alternating-diagonals`: diagonals alternate cost 1, 2, 1, 2…;
  orthogonals cost 1. Each pair of diagonals costs 3, and the diagonal state
  carries across waypoint segments.
- `hex-steps`: axial hex distance
  `(|dq| + |dr| + |dq+dr|) / 2` per segment.

Cell metrics require a matching grid. With snapping enabled, endpoints are
snapped first. With snapping disabled, both endpoints must already be cell
centres (within a floating-point tolerance scaled to grid-relative coordinates
and coordinate-conversion precision); off-centre free-space endpoints are
rejected instead of being silently rounded. Per-segment `distance` and `total`
use the selected metric's units (`cells` for cell policies); `imageDistance` and
`imageTotal` remain image pixels. Repeated waypoints and zero-length segments are
valid and contribute zero. A path reports the sum of its segments, not endpoint
separation. Requests are limited to 256 ordered points.

Alternating-diagonal costs are computed arithmetically per segment, without
iterating across cells. Hex nearest-centre comparisons use cell-relative
distances, not a fixed pixel tolerance. Snapping/cell queries reject image
coordinates, alignment offsets, or relative coordinates whose magnitudes after
division by grid size exceed `2^40`, preserving fractional precision and avoiding
saturated cell indices. Increase the grid size or reduce its offset if this
limit is reached. Hex settings whose centre spacing overflows are rejected.

All public geometry values retain full `f64` precision. The API does not round
before summing; display rounding is a client concern. Nonfinite calculated
segment distances or totals return `validation`, not successful `null` values.
Inputs must be finite and
within `0..1`; out-of-map requests and snapped centres outside the image are
structured `validation` errors. Missing maps return `not_found`, and no active
campaign returns `no_campaign`. Read-only `map.snap` and `map.measure` read the
current in-memory campaign, including unsaved edits and undo/redo state, and do
not change revision, dirty state, history, assets, database, or WAL. All map
geometry methods are GM inspection/authoring endpoints, not player-safe
projections.

Map settings and token placements are additive fields inside the existing
`map_record` JSON; maps saved before these slices load with no calibration, grid
mode `none`, grid visibility off, snapping off, no tokens, and unchanged
pins/party positions. `map.update` preserves calibration/grid/snap and existing
token placements when an older update payload omits those fields; it rejects
placement changes so callers use `token.*`. Use `map.calibrate` and
`map.configure` for explicit configuration changes.

### Creature identities, map tokens, and movement previews

Product requirements and open decisions live in [Tokens, NPCs, bestiary, and
enemies](map-requirements.md#5-tokens-npcs-bestiary-and-enemies) and
[Token/movement core slice (this run)](map-requirements.md#tokenmovement-core-slice-this-run).
This section is the exact implemented contract.

This slice keeps four identities separate:

- **NPC**: the existing editable dossier.
- **Creature definition**: an immutable, campaign-local reusable source with a
  generated `id`, unique nonempty `sourceId` + `sourceVersion`, `name`, and an
  `NpcStatblock`-shaped tagged statblock. Token artwork, when present, is
  `statblock.tokenImage`.
- **Creature instance**: an individual with its own generated `id`, copied
  `definitionId`, source ID/version, statblock/artwork, display `name`, and
  plain `notes`. Three instances from one definition have distinct IDs.
- **Token placement**: a map-owned `id`, `sourceKind` (`npc` or `creature`),
  stable `sourceId`, normalized `x`/`y`, `anchor` (`center` only), and
  `footprint` (`1` only). NPC placements reference the existing NPC ID and never
  copy its dossier.

Create a reusable source:

```json
{"method":"creature.definition.create","params":{
  "sourceId":"goblin","sourceVersion":"2024","name":"Goblin",
  "statblock":{"fieldSetId":"dnd-5.5e","fieldSetVersion":1,
    "tokenImage":{"type":"img","url":"data:image/png;base64,..."},
    "data":{"armorClass":15,"hitPoints":7}},
  "expectedRevision":3}}
```

Definition source pairs are unique; a duplicate/conflicting pair is rejected
rather than overwriting the source. There is no in-place definition editing;
record lifecycle operations archive, restore or explicitly confirm permanent
deletion. Create independent individuals with `creature.instance.create` and
inspect or update only their name/notes through `creature.instance.get/update`.
Each instance keeps a copy of the source statblock/artwork so it remains usable
without a later library import.

Place a token with an explicit source and optional snap override:

```json
{"method":"token.create","params":{
  "mapId":"map-1","sourceKind":"creature","sourceId":"instance-a",
  "x":0.36,"y":0.29,"snap":true,"expectedRevision":8}}
```

The response is a lightweight identity, not a dossier or image payload:

```json
{"revision":9,"token":{
  "id":"token-a","mapId":"map-1","sourceKind":"creature",
  "sourceId":"instance-a","name":"Goblin Alpha","available":true,
  "hasArtwork":true,"x":0.35,"y":0.2,
  "anchor":"center","footprint":1,
  "definitionId":"definition-goblin","definitionName":"Goblin",
  "definitionAvailable":true,"sourceVersion":"2024"}}
```

`token.list` and `token.get` resolve names live by stable ID. If the NPC or
creature instance is unavailable, the placement is preserved with
`available:false`, `name:null`, its ID/source/coordinates, and whatever
definition provenance remains. Missing token artwork reports
`hasArtwork:false` without mutating the NPC or definition. Duplicate placements
of one source are allowed with distinct placement IDs and the same source
identity. `token.remove` deletes only the placement.

Preview movement with a path that includes the accepted start:

```json
{"method":"token.previewMove","params":{
  "mapId":"map-1","tokenId":"token-a",
  "points":[{"x":0.35,"y":0.2},{"x":0.45,"y":0.2},{"x":0.45,"y":0.4}],
  "snap":true,"metric":"straight"}}
```

The first point must match the placement within `1e-6` image pixels; otherwise
the request is rejected rather than prepended or replaced. The accepted start is
validated before snapping; `original` remains authoritative even if the effective
path snaps that first point. The response includes the current revision, resolved
`token`, and `movement` with `original`,
`requestedPoints`, effective `points`, `ghost`, `metric`, `units`, `segments`,
`imageTotal`, `total`, `snapped`, `snapRequested`, grid/calibration identity.
It reuses `map.measure` geometry, including all physical/cell metrics,
alternating-diagonal continuity, point limits, and numeric overflow rejection.
Previewing or discarding a proposal changes nothing; there is no preview ticket.

Commit the same proposal with `token.move` and `expectedRevision`. The core
recomputes the path and writes only the ghost endpoint in one labeled map-history
entry (`Move token`). A destination equal to the accepted position is a no-op.
Stale revisions after movement, calibration/grid changes, token removal, or map
changes fail normally. Undo/redo restores the exact placement in one step.
Cross-map transfer, speed/terrain/pathfinding, encounter/initiative/HP rules,
and NPC-from-creature conversion remain outside this slice. All token/creature
endpoints are GM-only; player markers are separately projected by the saved-map
visibility contract below.

### Historical story-thread origins

Version 18 adds an optional `originRef` to the existing story-thread JSON.
It is separate from written `origin` and `sourceLabel` and never changes
session notes, story beats, links, knowledge, visits or player output.

- `{"kind":"session","sessionId":"session-1"}` links to a session.
- `{"kind":"beat","sessionId":"session-1","beatId":"beat-1"}` links to
  an exact session/beat composite; another session's same beat ID is
  not equivalent.

`thread.create` starts unlinked. Include the originRef field in
`thread.update`'s existing revision-checked whole dossier to change
the link atomically with title, written context and notes. Omission
preserves the prior reference; explicit null clears it. An unchanged
historical reference is allowed even if its target disappeared or was
archived. Newly changed nonnull references must resolve to an existing
active session and exact beat. Invalid or stale updates reject without
mutation. A no-op has no history entry.

`thread.origin.get` takes threadId and returns revision, threadId,
originRef (nullable), and resolved (nullable). Resolution gives exact
sessionId, sessionTitle, sessionAvailable, sessionArchived and
sessionTitleTruncated; for beat origins it also gives beatId, beatTitle,
beatAvailable, beatTitleTruncated. A session-only origin has null beatId,
beatTitle and beatAvailable. Missing titles are null and title summaries
are limited to 512 UTF-8 bytes. The serialized response is capped at 1 MiB; exact IDs are never truncated and oversized responses reject. Archive preserves record availability and
flag separately. This is GM-only.

`record.references` / `record.backlinks` expose a threadOriginSession or
threadOriginBeat edge to the owning session. Beat edges carry exact typed
threadOriginBeat context and beatAvailable, but never beat titles, notes
or written origin. No reciprocal session-owned link is added. Deletion of
a beat/session retains the authored historical reference and unavailable
backlink until the GM explicitly corrects or clears it. Undo restores
the whole accepted dossier or target deletion as ordinary campaign history.
A generic `session.update` may not add a beat whose exact ID was absent
before the edit but is still referenced by any retained thread's exact
session/beat origin (including archived threads). This prevents accidental
historical reattachment. Existing beats remain editable/reorderable; the
same ID in another session and distinct whitespace-preserving IDs are
separate identities. Undo/redo can restore the accepted historical beat.
Explicitly clearing the last retained origin permits reuse; no tombstone
schema or implicit reference changes.


Older packages default to no link and upgrade on Save. Retained legacy
thread snapshots preserve the authoritative saved originRef despite
omission or stale echo; a new legacy thread cannot author one. Use native
Save Copy for packages with native origin links; copied state retains
both live and unavailable references.

### GM global record search

The read-only `record.search` accepts a required string `query` and optional
`kind` (npc, location, faction, thread, item, session, map,
creatureDefinition, creatureInstance, scene), `scope` (active by default, archived,
or all), `offset` (default 0), and `limit` (default 100, maximum 256).

Whitespace-separated terms use case-insensitive Unicode lowercase substring
matching against names or titles; all terms must match. Location ancestor
names also participate, so “Northern Market” can resolve Market within
Northern Coast. An empty/whitespace-only query lists records of the requested
scope/kind. Query input is bounded to 512 UTF-8 bytes and 32 terms.
Archive scope filters the hit itself, not its historical GM breadcrumb.

Results contain revision, offset, limit, total, nextOffset (null at end),
and ordered records. Each hit has exact `target:{kind,id}`, name,
nameTruncated, status (active/archived), locationPath (ancestor names,
empty for a root, null for non-locations), and locationPathTruncated.
Names and breadcrumb displays have a 512 UTF-8-byte cap; deep paths may
be truncated after 32 ancestors but search still matches full ancestry.
The serialized page is bounded to 1 MiB and may include fewer than the
requested number of results. Never truncate identities or silently skip
a match that exceeds the budget; report a validation failure when it
cannot fit on an empty page. Follow nextOffset and restart if revision
changes. Fixed kind and authored collection order do not depend on renames.

Only current working GM names/titles and ancestry are searched or exposed;
notes, descriptions, written origin, relationships, images, private body
content, and other campaign data are not included. The query does not
alter revision/history, archive state, workspace navigation, party knowledge,
or Presenter output. The GM may separately open an exact result in the
workspace; never forward this search to the player renderer. No schema
change is needed.

### General GM record connections

`record.references` returns outgoing authored edges for an exact
`{"kind":"npc","sourceId":"npc-1","offset":0,"limit":100}`;
`record.backlinks` returns incoming edges using `targetId` instead.
Kinds: npc, location, faction, thread, item, session, map,
creatureDefinition, creatureInstance, scene. IDs are exact (including whitespace
where supported by legacy records); empty IDs reject. Both queries read the
current working campaign without editing it and include its revision.
No new stored graph, inverse edge, or discovery is created.

The response has `revision`, `record`, `offset`, `limit`, `total`,
`nextOffset` (null at end), and ordered `edges`. Each edge identifies source
and target by kind/ID, current display name (null if unavailable), availability,
and nameTruncated, plus archived (true only for an extant archived record); it has a typed relation, explicitly authored optional
label and labelTruncated, and optional typed context. Context preserves map,
pin, token, session, beat and visit identity without treating a nested ID
as a global record identity. A visit's historical location edge remains
separate from its optional pin provenance edge. Pin availability refers
to the exact composite map/pin, not another map's same pin ID. Missing
records still return their retained authored backlinks.

Projection covers NPC associations/relationships, location parent and
associations, story-thread links and typed origin references, session links/beats/visits, map attachments,
pins/destinations/tokens, and creature-instance definition ownership.
It does not infer reciprocal or transitive links, inspect rich-text mentions,
or return GM dossiers, image URLs, pin labels, session beat titles or visit notes.
Authored edge labels and record names are GM-only; never send these queries
to the player renderer.

The generic outgoing relationship fields in `npc.update`
(relationships and locations), `location.update` (associated NPCs/factions)
and `thread.update` (people, locations, factions) preserve exact target ID
and label bytes. For a newly authored exact target within a field, the
record must exist and be active: `not_found` for missing and
`archived_record` for archived. Blank/whitespace-only IDs and duplicate
exact targets in one field remain validation errors. Retained historical
targets can be kept, relabeled or removed even if archived or missing.
A removed unavailable target cannot be newly re-added without restoring
the record (ordinary Undo can restore historical data). No target-ID
trimming, reciprocal edge, public relationship projection, party reveal,
or migration rewrite is introduced. This narrows new authoring only;
legacy stored associations remain readable/portable. Canonical NPC faction
affiliations, directed faction structure, thread origin, session links,
and map placements retain their own existing contracts.

Pages default to 100 edges, max 256; the actual serialized page is limited
to 1 MiB, so a page may contain fewer than its requested limit. Display
names and labels are bounded to 512 UTF-8 bytes and flag truncation; IDs
are never truncated. An exact identity/edge too large to fit is rejected
rather than skipped. Follow nextOffset (not the requested limit) and restart
on revision change. Order follows authored record, field and vector order,
not mutable display names. Session-specific endpoints remain available.

### Archive-first record lifecycle

The GM archives records by default. An archive is an undoable lifecycle
change, not a deletion or knowledge change. The underlying record, notes,
images, historical associations, map placements, session visits, and creature
provenance are preserved. Archived records are excluded from ordinary
`*.list` directories and active selectors, remain addressable through exact
kind/ID `*.get`, `record.lifecycle.get`, and reference/backlink inspection, and
are read-only until restored. `campaign.inspect` retains the entire GM
campaign and its separate `recordLifecycle.archived` identity collection.
Existing references can be retained or unlinked; new active links, placement
sources, and session places cannot target archived records. Map placements
remain GM historical context but archived source tokens cannot move until the
source is restored; removal of a placement from an active map is permitted.

Use `record.lifecycle.get` with `{"target":{"kind":"npc","id":"npc-1"}}`
or `record.lifecycle.list` with optional `kind`, `status` (active/archived),
`offset`, and `limit` to browse GM-only summaries. Absent filters include all
records. Pages use stable kind/collection order, at most 256 entries and a
1 MiB serialized budget; names use flagged 512-byte UTF-8 summaries, while
identity IDs are exact. Follow nextOffset and restart if the revision changes.
`record.archive` and `record.restore` both accept target and expectedRevision;
repeating the same state is a no-op without history or revision changes.

Permanent deletion is a separate, explicit destructive edit. Fetch
`record.deletePreview` with target before prompting, showing the bounded
record name, operation impact counts, and confirmation copy. The preview
does not mutate working data. After explicit user confirmation submit
`record.deletePermanent` with
`{"target":{"kind":"npc","id":"npc-1"},"expectedRevision":7,
"confirmation":{"target":{"kind":"npc","id":"npc-1"},"confirmed":true}}`.
The exact target and fresh campaign revision bind the confirmation; names
are for display, not identity. Delete is an ordinary compound undoable edit,
**not a privacy purge**: existing backups, bounded history and shared
immutable asset files may retain deleted content. A deletion does not
cascade to associated records. It removes operational map pins/attachments
for deleted locations, detaches their direct child locations to the root,
removes tokens for deleted NPC/creature instances, clears incoming shortcuts
for deleted maps, prunes affected marker visibility (including changed pin
links), and removes NPC/faction knowledge membership for the deleted ID.
Deleted maps remove their own contained placements; creature definitions
can be removed without deleting independent instance snapshots. Archived and
deleted targets retain authored historical relationship, thread, session
link, visit, and beat references where the model supports unavailable
targets. Item deletion never awards or removes party inventory or shared
field definitions. Undo restores the compound edit, including previous
archive status and operational placements.

The deprecated headless `item.delete` and `map.delete` compatibility methods
remain destructive (never reinterpret deletion as archive) but now require
explicit `confirmed:true` and expectedRevision; unconfirmed requests reject.
Use the new preview/confirm API for all new authoring, especially archived
targets. React/Tauri's existing separate legacy reference path remains a
compatibility baseline, not the new native archive UI.

Version 16 persists the campaign-owned, strictly validated lifecycle
singleton in `record_lifecycle`. Versions 1–15 default every record to active.
The legacy adapter may read archives but refuses writes to a package with
archived records, or an attempted legacy snapshot save containing archive
metadata; an old client cannot enforce archive semantics. Native Save Copy
preserves archive status, historical links and immutable assets. No archived
record can be deleted by old snapshot omission. On an unarchived legacy package,
actual record removal (including replacement by a new ID) marks held map
checkpoints invalid in the same transaction, so a future native Play cannot
re-expose removed historical markers. Ordinary legacy edits retain the
exact historical checkpoint.

### Persistent party knowledge and known directories

NPCs and factions start unknown. Locations retain their existing unknown,
known, or visited classification (visited does not create a session visit).
`knowledge.list` takes optional `kind` (npc, location, faction); it returns
GM-only `records` with target, name, state. `knowledge.get` accepts
`{"target":{"kind":"npc","id":"npc-1"}}` and returns revision, target and state.
`knowledge.set` takes the same target, `state` (unknown or known for NPCs
and factions; locations also accept visited), and expectedRevision.
Changes are undoable; no-ops do not change revision or history. Neither
navigation, session visits, selected cards nor Presenter state changes
implicitly classify a record. Native location.update and retained legacy
location snapshots preserve the accepted classification; use knowledge.set.

Stage a saved known-only directory through Presenter selection
`{"kind":"directory","directoryKind":"characters"}` (also locations or factions).
The player frame contains kind, directoryKind, and entries of only name,
public description and optional verified raster imageUrl; no GM record IDs,
private notes, banners, stats or unknown names. Faction entries may add only
separately authorized relationship kind and known counterpart name. Location
entries may add separately authorized `mapOf` or `appearsOn` summaries only
when the map has an explicit public title and, for `appearsOn`, the referenced
pin is visible on revealed terrain;
those summaries contain the public title only, never map or pin IDs,
coordinates, private map names or pin labels. Characters cannot carry link
summaries. Known records need not be on-screen; explicitly selected unknown
cards remain possible without marking them known. Item and thread catalogs
remain private.

Staging only uses saved membership and public fields. Saved directory changes
refresh an active Live directory, or Next while paused. Active Pause holds
its exact previous frame. Resume and Play from stopped always reproject a
directory against current saved records, so Discard or reopening a previously
held checkpoint cannot newly expose revoked entries. Stop does not display
any frame. The GM-only checkpoint/status may retain a historical frame.

Version 15 adds the singleton party_knowledge table for stable NPC/faction
IDs, default-empty when absent in older packages. Existing location fields
remain authoritative. Legacy snapshots cannot overwrite the retained
membership or existing locations' accepted knowledge, even if they echo
stale state; native Save Copy preserves the complete state.

### Private geometric map overlays

The GM-only `template.preview` takes `mapId`, an `origin` of
`{"kind":"point","point":{"x":0.4,"y":0.5},"snap":false}` (normalized
coordinates; omitted snap inherits map preference), or
`{"kind":"tokenSnapshot","tokenId":"..."}` (accepted position copied
once, never a continuing association), and a shape:

- `{"kind":"circle","radius":2,"units":"imagePixels"}`
- `{"kind":"cone","range":2,"units":"feet","directionDegrees":45,"apertureDegrees":60}`

The latter is an analytic circular sector: positive angles turn clockwise
from image-right, direction in [0,360), aperture in [0.000001,360).
Lengths are finite positive values in imagePixels, feet, metres, or miles;
physical lengths require calibration. Geometry is computed in image pixels
(to preserve actual circles on rectangular images), with normalized radii,
bounds and outline instructions. Radial lengths may not exceed 16 map diagonals.
Bounds may extend outside the image; renderers clip rather than rescale.
Preview returns the requested/effective origin and geometry without editing.

`template.create` accepts the same fields plus `expectedRevision`. It
returns a retained template (ID, accepted point, shape) and its geometry.
`template.list` takes mapId, returns templates and geometry in authored order;
`template.get` additionally takes templateId. `template.update` accepts
mapId, templateId, optional origin and/or entire shape, and expectedRevision.
Omitting origin retains the exact accepted point without resnapping.
`template.remove` takes the same IDs and revision. Each changed mutation is
one undo step; unchanged updates are no-ops. Up to 128 overlays per map.
Recalibration recomputes physical geometry; invalid retained geometry rejects
the entire edit. Generic map.update preserves overlays (unchanged echo only);
artwork/dimension replacement requires explicit removal first. Legacy snapshots
preserve retained overlays on existing maps. Use native Save Copy to copy them.

These are private fictional-map drawing aids only: no coverage/actor query,
combat rules, or player projection. The native [private decorative artwork
outlines](native-private-decorative-outlines-proof.md) editor deliberately
limits its UI to explicit generic image-pixel decorations and read-only
preview, confirm/cancel, edit and confirmed removal. It does not add direct
drawing handles, calibrated-unit editing, or player projection.

### Map fog, per-placement visibility and player-safe map publication

Database v12 adds a `visibility` field inside each `map_record` JSON without a
new table. Older maps and new maps default to fully concealed terrain, hidden
pins/tokens/party marker and a neutral public title (`Map`). This bounded first
slice is deliberately conservative; its mask resolution, public labels and
object-under-fog behavior are implementation defaults, not a final product
policy for all tactical scenarios.

- Terrain uses a fixed 256×256 normalized mask, independent of source pixel
  dimensions, tactical grid, camera and renderer. `map.get` / `map.list` expose
  the **GM-only** `visibility.fog.revealed` canonical base64 bitset (8,192 bytes,
  row-major, LSB-first; 1 = revealed). Never send it or the raw map record to a
  player renderer.
- `map.fog.paint` accepts `mapId`, `mode` (`reveal` or `conceal`), `rects` (1–128
  rectangles with finite `min`/`max` `{x,y}` in `[0,1]`, positive area), and
  `expectedRevision`. Reveal rounds inward to wholly contained mask tiles;
  conceal rounds outward to every tile intersected with positive area. One call
  is one history entry, and an unchanged mask is a no-op. Invalid rectangles
  reject the entire stroke rather than clamp or partially apply it.
- `map.visibility.set` independently shows/hides a target (`{"kind":"pin","pinId":...}`,
  `{"kind":"token","tokenId":...}`, `{"kind":"party"}`) on an existing map.
  It accepts `visible`, optional `publicLabel` (pin/token only), `mapId` and
  `expectedRevision`. Labels are trimmed single-line text, at most 120
  characters, and omission/null clears a label. `map.visibility.setTitle` sets
  or clears `publicTitle` with the same limit. The source record name and private
  pin labels are never fallback public text.
- Both terrain and object gates must pass for a public marker: explicit
  `visible` and revealed terrain at its normalized anchor. An anchor exactly on
  an interior tile edge requires every touching tile to be revealed. Raster
  pixels separately require their whole footprint to be revealed, so small
  low-resolution artwork may remain pixel-concealed under an explicitly visible
  anchor. Fog neither changes party knowledge nor reveals linked records.
- `map.visibility.reset` restores all hidden/default settings. Generic
  `map.update` preserves visibility; if the echoed `visibility` field is
  supplied it must equal the existing value. Changing artwork/dimensions with
  nondefault fog/visibility is rejected until an explicit reset, preventing
  accidental reveal transfer. Moving unchanged placements preserves settings;
  removing placements, reusing/relinking a pin/source/destination, and incoming
  destination relinks from map deletion prune the old overrides. Each compound
  edit is one undo step.

Example (use the current map ID and campaign revision):

```json
{"method":"map.fog.paint","params":{"mapId":"map-1","mode":"reveal","rects":[{"min":{"x":0,"y":0},"max":{"x":0.5,"y":1}}],"expectedRevision":8}}
{"method":"map.visibility.set","params":{"mapId":"map-1","target":{"kind":"pin","pinId":"pin-1"},"visible":true,"publicLabel":"Door","expectedRevision":9}}
```

After explicitly saving, stage `{"kind":"map","mapId":"map-1"}` through
`presentation.stage` with the independent presentation revision/campaign ID.
The player-only `presentation.live` frame contains exactly `kind:"map"`, public
`title`, `width`, `height`, `imageUrl` (fresh lossless WebP data URL), and `markers`
(generic pin/token/party coordinates, optional explicitly public labels). It
contains no private map name, record or placement IDs, source links, private
labels, names, stats, private artwork URLs, GM grid/scale or movement previews.
Player-only measurement/templates, automatic line of sight and combat behavior
are deliberately outside this slice.

The core decodes the actual still PNG/JPEG/WebP map bytes with image limits,
requires declared/decoded dimensions to match and rejects nonidentity Exif
orientation (normalize/remap artwork explicitly rather than silently changing
old fog coordinates). Every source pixel intersecting an unrevealed mask tile
is replaced with an opaque neutral color **before** fresh encoding. Visible
pixels are composited over the same neutral background, removing RGB hidden
under transparency. Source metadata/bytes are never forwarded as fallback;
redaction failure rejects the stage. The generated raster stays within the
current 10 MiB encoded asset limit; decoder limits are not a global memory cap.

Only saving a public change for an already selected active map refreshes its
frame; ordinary GM navigation, unsaved movement/reveal and measurements never
switch or publish it. Private-only changes and unrelated saves do not rerasterize
or change the Presenter revision, except explicit archived/deleted identity
changes that conservatively invalidate a historical map for future exposure. A relevant save that cannot safely redact the
selected map rejects the campaign save and checkpoint together (stage blank
explicitly if needed); deletion clears the affected selection. Pause freezes the
owned old raster/markers, while saves update Next only. Play from a stopped
checkpoint restores its previously shown frame exactly; Discard deliberately
restores that held frame, not a fresh projection of the latest fog, except
when archive/deletion has invalidated the checkpoint or a selected identity is
unavailable. Such maps reproject before any new exposure. Archived pin/location
or shortcut/map identities and archived or unavailable token sources are excluded from new
map projections without revealing names or IDs. Choosing Resume normally
promotes the prepared Next snapshot after validation.

Both Live and Next use immutable hashed redacted image assets, including a
frozen raster referenced by no current record. Open and verified Save Copy
rehydrate and validate actual lossless opaque WebP dimensions before accepting
the checkpoint. Legacy adapters preserve authoritative persisted visibility,
tokens and native tactical settings across retained-map snapshot saves (even
if old UI values are omitted or stale), prune removed/relinked placements and
reject unsafe artwork replacement. Use native Save Copy for new packages with
nondefault map visibility. This does not make concurrent stale legacy authoring
supported: the shared package lock still enforces one writer per session/save.

### History policy

There is one core-owned, chronological edit history per campaign session:

- bounded to 100 entries and 16 MiB of serialized changes; a single change larger
  than the byte budget is not retained for undo;
- updates store field diffs, so unchanged image payloads are not copied into
  every entry; creation/deletion store the record plus its list position;
- covers NPCs, locations, factions, inventory, items, item fields, story threads,
  game sessions, creature definitions/instances, and maps (including token
  placements and movement);
- no-op and rejected actions add nothing; a new edit after undo discards the
  redo branch; undo/redo conflicts if a record changed outside its history;
- cleared on New/Open and **not persisted**. A fresh process starts with no
  history, while saved campaign data remains;
- separately named and labeled from local text typing, workspace navigation
  history, and Presenter checkpoint actions.

`npc.undo`/`npc.redo` operate on the same stream and reject when the latest
campaign edit belongs to another record. `history.undo`/`history.redo` walk the
whole stream.

### Explicit campaign close

`campaign.close {expectedRevision,discardChanges?}` releases the active
campaign's writer lock and resets the in-memory campaign, history, native GM
workspace and Presenter. It leaves the host process alive, and returns the
normal empty inspection state (`campaign:null,path:null,dirty:false`).
Campaign, workspace and Presenter revision counters remain monotonic across
the close and later new/open, so callbacks from the previous session cannot
silently apply even when reopening the same package.

Close never saves, deletes, or implicitly stops presentation. It requires
an already stopped Presenter and explicit `discardChanges:true` if accepted
authoring changes are dirty. A rejected close preserves working state and
the writer lock. Closing an already empty host with the current revision is
an idempotent no-op. Saved independent Presenter and workspace checkpoints
remain part of the original package and can be reopened by another host,
or the same host after close. EOF remains process termination, not this
guarded workflow.

### Explicit item and story-thread public cards

Catalog and story-thread records remain GM-only by default. In v24 an
item or thread can carry a separate optional `publicCard` consisting only
of explicitly authored title, description and reveal permission. Never
derive the public title from the private item/thread name, use the
existing thread reminder as a public description, or fall back to the
private catalog description, image, custom properties, notes, links or
status. This initial slice is text-only.

```json
{"method":"record.publicCard.set","params":{"target":{"kind":"item","id":"item-id"},"card":{"title":"Public object","description":"Separately written text"},"expectedRevision":7}}
{"method":"record.publicCard.reveal","params":{"target":{"kind":"item","id":"item-id"},"revealed":true,"expectedRevision":8}}
```

`record.publicCard.get {target}` returns revision, exact typed target
(`item` or `thread`) and required nullable `publicCard`.
`record.publicCard.set` requires `card` (explicit null clears it);
configuration is hidden by default and editing existing public text
retains only its already granted permission. Title is nonempty single-line
text up to 512 UTF-8 bytes; description up to 64 KiB plain text. Reveal
requires separately configured text; hiding is explicit. These guarded
actions are ordinary one-record undoable edits with no-op/stale/archive
guards. No automatic inventory award, party knowledge, navigation,
checkpoint publication, or record/directory reveal occurs. Generic older
item/thread updates preserve omitted fields, reject changed injection,
and cannot configure, clear or reveal the card.

After explicit Save, deliberate Presenter selection
`{"kind":"item","itemId":"item-id"}` or
`{"kind":"thread","threadId":"thread-id"}` is allowed only for a
currently revealed active saved card. Both are supported as base and
spotlight, and base cards support normalized scroll framing. The player
payload has exactly `kind`, `title`, `description`; no record ID, reveal
metadata or private fields. No public catalog/thread directory or new
available-views category is introduced. Saving relevant explicitly public
text refreshes an already displayed card; private/unsaved edits do not.

Hide, clear, archive or delete becomes a publication revocation only
when saved. Running output removes that base (blank) or spotlight;
Pause holds exact prior Live and sanitizes Next. A held revoked card has
private durable invalidation metadata so even after re-reveal/restore,
Discard, Resume, Stop/Play or fresh process Play cannot resurrect it.
The GM must deliberately stage the now saved revealed card again.
Unrevoked independent layers and ordinary exact held Discard are preserved.

Database v24 adds omitted-by-default card fields to existing item
catalog/thread JSON and new typed checkpoint selections/frames; no new
table. Existing v23 packages open unchanged as unconfigured. The legacy
snapshot adapter preserves authoritative native card fields (including
absent or hidden), ignores stale echoes, rejects omission of a native
card source and refuses legacy Save As containing native cards. Verified
Save Copy and detached recovery retain explicit public text and permission;
a recovered detached campaign has no active Presenter. Public and GM
result schemas are generated from their actual closed DTOs.

### Canonical faction affiliation and structure

The NPC's `presentation.factions` is the only canonical affiliation vector.
Old exact IDs and verbatim labels remain intact. A legacy label equal to
`Member` ignoring ASCII case and surrounding whitespace is a member with
unknown (null) role; Friendly/Enemy are not members. Other old labels,
including role-like text, remain unclassified until explicitly authored.
No faction stores a second member array. Use the same guarded command from
either NPC or faction editors:

```json
{"method":"faction.affiliation.set","params":{"npcId":"npc-id","factionId":"faction-id","expectedRevision":7,"affiliation":{"label":"Member","classification":{"kind":"member","role":"Steward"}}}}
```

Classification is `member` with optional nullable role, `nonMember`, or
`unclassified`; `affiliation:null` explicitly removes the exact link.
Friendly/enemy labels cannot be classified as members. New authored labels
are bounded to 1024 UTF-8 bytes, roles to 512; unchanged larger legacy
labels are retained verbatim. New or changed links require active existing
targets; removing a retained missing/archived target is allowed.
One changed command creates one ordinary NPC history edit; exact no-ops
preserve revision. Native editing sets the omitted-by-default
`nativeFactionAffiliations` ownership marker, including when removing the
last link. Generic older NPC dossier updates may echo unchanged old
labels without native metadata, but cannot change that owned vector:
use the dedicated action. Old unowned ordinary affiliations remain
editable through the existing update interface.

`faction.members {factionId,scope?,offset?,limit?}` computes only members
from that vector, in NPC collection order: default active, optional
`archived` or `all` scope. It returns revision, exact faction/NPC IDs,
name/label with explicit UTF-8 truncation flags, nullable role, archive
status, pagination total and required nullable next offset. Each page
has at most 256 rows and 1 MiB serialized budget; exact IDs are never
truncated or silently skipped. Archive does not erase a member fact.

```json
{"method":"faction.structure.set","params":{"factionId":"faction-id","expectedRevision":8,"structure":{"parentId":null,"allies":[{"targetId":"other-faction","label":"Trade accord"}],"rivals":[]}}}
```

Parent, ally and rival are independently authored directed fields of the
source faction; no reciprocal link, membership, discovery or player
relationship is inferred. `structure:null` explicitly clears. New targets
must exist and be active; existing exact missing/archived links remain
historical and can be removed. Reject self-links, duplicate targets within
each group, cycles in the retained parent graph, excessive group size and
labels. Ordinary old faction updates preserve omitted structure and reject
changed injection. Generic GM references/backlinks now include
`factionParent`, `factionAlly`, and `factionRival`, preserving missing
target identity on permanent deletion and undo. No change to public
card allowlists, party knowledge, GM navigation or Presenter on authoring.

Database v23 adds the omitted-by-default fields to existing
`npc_presentation` and `faction` JSON; no new table. A v22 package with old
labels opens unchanged, then upgrades on Save. The retained legacy snapshot
adapter preserves authoritative saved vectors (including empty) and faction
structure, ignores stale echoes, rejects omission of an authoritative source
record and refuses legacy Save As containing native fields. Use verified
Save Copy or detached recovery to migrate those packages. New query and
mutation results advertise their actual typed schemas.

### Discoverable typed output schemas (incremental)

`system.describe` keeps its existing protocol version, `methods` input
schema map, and query/mutation lists. Its additive `outputSchemas` map
describes **successful JSON-RPC result values**, not the surrounding
JSON-RPC envelope or structured errors. Each advertised schema is generated
from the actual Rust serialization DTO using the Draft 2020-12 serialization
contract; nullable fields that always serialize are required, omitted fields
are not fabricated, and typed object fields reject unknown properties.

The first bounded batch covers `campaign.close`, `campaign.saveCopy`,
`recovery.checkpoint`, `recovery.inspect`, `asset.import`,
`asset.prepareImage`, `record.search`, `record.references`,
`record.backlinks`, `record.lifecycle.get`, `record.lifecycle.list`,
`record.archive`, `record.restore`, `record.deletePreview`,
`record.deletePermanent`, the compatibility `item.delete`/`map.delete`
acknowledgements, `history.status`, `presentation.heartbeat`, and
`thread.origin.get`. The second batch advertises `presentation.live`, the
public-only result: stopped is null; active results are the existing closed
base-frame variants or a composition with independently typed spotlight,
presence, hint and optional viewport. A composition always has nullable
spotlight, presence and hint fields, and omits an unset viewport altogether.
The schema is generated from the same borrowed serialization DTOs, with no
GM selectors or checkpoint records. The third batch advertises the typed
GM-only `presentation.status` and equivalent mutation results
(`presentation.stage`, `presentation.layers.apply`, `presentation.tabs.apply`,
`presentation.play`, `presentation.pause`, `presentation.resume`,
`presentation.discard`, `presentation.stop`, `presentation.new`).
Their status envelope requires campaign identity, semantic revision, playback
state, elapsed time, checkpoint pause flag, private selectors, and the same
strictly public Live/Next frame types. Default tabs and layer controls remain
omitted; when emitted, tab viewport is optional/non-null and active tab ID
and spotlight selector are required nullable. Configured layer controls
always include both hint timers, nullable if no hint is active. These
schemas describe result structure; cross-field timing/selection and
checkpoint invariants remain enforced by the core. This GM status envelope
must not be sent to a player. The fourth batch advertises the actual
complete `CampaignInspection` result used by `campaign.inspect`,
`campaign.new`, `campaign.open`, `campaign.save` and `recovery.restore`.
The envelope always has required revision, dirty, path and campaign fields;
path and campaign are nullable according to the active/saved state.
The complete GM-only campaign records use their existing typed
serialization, with strict object keys, required default-backed fields,
required nullable fields, and omission of unassigned `originRef`, old
workspace map `mapId`, and the empty `scenes` collection (nonempty when
present). The existing update input schema still accepts an explicit null
origin to clear it; legacy destination deserialization is unchanged.
Only intentional opaque JSON fields remain opaque: Plate rich-note nodes
(NPC notes, thread notes and session/beat note arrays), statblock
`data`, dynamic item `values`, and legacy Dockview `layout` and `panels`
values. The surrounding typed record/array/map structures are described,
but the schema does not invent closed schemas for raw extension data or
cross-record domain invariants. These complete aggregates include private
GM data and must not be forwarded to a player.

The fifth batch advertises actual record list/get DTOs for NPC, location,
faction, item, story thread, session, map, scene, creature definition and
creature instance; inventory get; workspace status/apply; knowledge
list/get/set; existing stateless NPC/location/faction/inventory previews;
and global history Undo/Redo. The record results reuse the complete typed
domain records, preserving their intentional opaque fields, archive-filtered
list versus exact historical getter behavior, and item fields on item list.
Scene list is its existing metadata-only summary (required nullable public
title; never scene image bytes); Scene get has the full scene record.
Workspace status/apply share the actual recursive typed State, including
pane/split tree, named arrangements, visits/recently closed, nullable
selection/index and full position defaults. The previews use actual strict
public serialization types with singleton discriminators; no raw dossier,
ID or private data is added. Knowledge is a GM-only inspection/mutation
result; global Undo/Redo includes label and actual typed history status.

The sixth batch advertises the actual ordinary record create/update
results, including map calibration/configuration/visibility authoring,
private session capture and visit/place edits, and creature/scene
authoring. Matching getter/mutation result shapes share the same
serializer type. Compound item edit still returns the accepted item
and shared field definitions, including a no-op. NPC update includes the
non-null record and repeated history record with nullable labels; the
compatibility NPC Undo/Redo result includes a label and both required
nullable NPC fields (undoing creation removes the record). These are
GM authoring results, not player publication.

The seventh batch completes the remaining exact successful result
schemas: session references/backlinks and place resolutions, existing
generic visual map/grid/measurement and retained drawing overlay
query/edit results, and token identity/list/movement replies. These are
GM-only shapes; no new geometry, targeting, adjudication or publication
logic is introduced. Required nullable historical names, pin/visit
provenance, optional cell/calibration, and update origin distinctions
retain the old wire. The DiscoveryResult itself now uses an actual typed
envelope with maps of `schemars::Schema` documents (object or boolean,
the intentional JSON Schema document representation) rather than an
untyped application-record placeholder; generating its own output schema
does not recursively invoke discovery.

### Local ordered state observation

The existing single GM-controlled stdio connection now has two read-only
methods, with no unsolicited frames or new transport:

- `state.subscribe {}` returns a baseline `{cursor:{hostEpoch,sequence},state}`
  at the current serialized request boundary. There is no server-side listener
  registration: this is an opt-in pull cursor on the current host.
- `state.events {hostEpoch,afterSequence,limit}` returns
  `{baseline,oldestSequence,nextCursor,resnapshotRequired,events}`.
  Use the exact canonical lowercase UUID epoch and sequence from the prior
  cursor; limit is 1–128. Each ordered event is `{sequence,state}`. The
  journal holds at most 256 entries with fixed-size scalar metadata; the
  response is bounded by the page size. `oldestSequence` is null before
  the first event. A valid empty page retains the requested cursor.
  The baseline is the **latest** state, not necessarily the state of the
  last event in a partial page; continue from `nextCursor` until caught up.

The state vector is exactly `campaignRevision`, `workspaceRevision`,
`presentationRevision`, `active`, `dirty`, and `saved` (an adopted package).
A request that actually changes this vector appends one event after its
accepted transition, even if a later acknowledgement fails, including
JSON-RPC notification mutations, campaign switches, saves, and independent
workspace or Presenter edits. Read-only calls, unchanged no-ops and rejected
unchanged transitions do not append. Heartbeat elapsed time and external effects that do not alter the vector (asset import, Save Copy,
recovery snapshot publication) are intentionally not semantic events; their
existing typed receipts and status queries remain authoritative. This is not
a durable operation/acknowledgement log or change-data feed. No campaign IDs,
paths, record contents, names, or player frames are included. Both methods
are GM-only; `presentation.live` remains the only live player projection.

An expired, future or different-epoch cursor returns `resnapshotRequired:true`,
empty events and a null next cursor; do not interpret it as successful replay.
Pause admission of mutations, capture a fresh baseline, read the authoritative
`campaign.inspect` and, if active, `workspace.status`, `history.status`,
`presentation.status` snapshots, then obtain another baseline. Adopt the
snapshots only when both cursors agree, otherwise repeat the read-only
snapshot. Timers may naturally advance without a semantic cursor change.
A host epoch is unique to an in-memory Session, not a package or durable
identity. The stream cannot reattach after EOF. Following ambiguous failure,
do not replay mutations. Close/reap the owned child, explicitly start a fresh
host and open a saved package or restore a verified detached recovery draft;
a new epoch requires a fresh snapshot. The old unsaved RAM cannot be recovered
from a terminated child. The event API does not itself implement native
restart/reopen or durable deduplication.

### Pure image preparation jobs

The existing synchronous `asset.prepareImage {base64}` still works without a
campaign and writes nothing. An explicitly requested asynchronous alternative
allows status/cancellation while the *pure preparation* worker is running:

- `operation.start {kind:"prepareImage",base64}` accepts compact base64 input
  (encoded length no greater than 13,981,016 bytes, decoded image limits and
  raster validation unchanged). Returns
  `{operation:{hostEpoch,operationId},state:{status:"running"}}` once a
  dedicated CPU worker thread is created. Running means accepted for work,
  not that an image has been validated or installed. There is no queue, and
  only this operation kind is supported. Start requires a response-bearing
  JSON-RPC request so the caller receives its identity; an absent-id
  notification is ignored (no response, no execution).
- `operation.status {hostEpoch,operationId}` observes the exact retained job.
  The state object is one of `{status:"running"}`,
  `{status:"cancelRequested"}`, `{status:"canceled"}`,
  `{status:"succeeded"}`, `{status:"failed",message}`,
  or `{status:"taken"}`. Error text is bounded. Status does not return
  the image bytes. The host epoch is the local state-subscription epoch;
  operationId is a unique UUID, unrelated to JSON-RPC request IDs.
- `operation.cancel {hostEpoch,operationId}` logically discards the result.
  While the codec still runs, reports `cancelRequested`; it cannot interrupt
  non-cooperative codec code and **does not** release the slot early.
  A subsequent poll can report `canceled` only after the worker has exited.
  If a finished success is still retained, cancellation discards it immediately.
  If failure has already been observed, or the result taken, cancel returns the
  unchanged terminal state. Subsequent status/cancel is safe for the same
  retained identity, but not a durable retry protocol.
- `operation.takeResult {hostEpoch,operationId}` succeeds only from
  `succeeded` and returns `{operation,image:{dataUrl,width,height}}`.
  It consumes the result and leaves a `taken` receipt. Absent-id notification
  takes are ignored (no execution), rather than silently losing the result.
  No second take or take of running, canceled, failed or unknown jobs is permitted.

An active worker (including cancellation requested) or unconsumed success
occupies the single slot; another start returns `operation_busy`. A next start
may replace the most recent canceled, failed or taken receipt, after which its
old identity is not retained. No job/receipt survives process termination.
Synchronous preparation returns busy while the explicit async worker runs
rather than waiting on the shared media conversion lock. Otherwise its
existing behavior and wire are unchanged. All RPCs are still serialized; a
separate long synchronous call can delay a subsequent status or cancel
request. Other image-heavy synchronous operations (including map redaction
and saved-scene validation) share the media conversion lock and may wait
until this worker actually exits, even after logical cancellation. The worker
has no campaign/Session/DB access; no job operation changes authoring/workspace/Presenter revisions, emits semantic journal
events, saves assets or publishes a player frame. A client must explicitly
use the returned prepared data in a later independent authoring action.

The async API does **not** offer cancellation of Save, Save Copy, recovery
checkpoint, publication or other persisted mutations. They remain synchronous
with typed completion/error receipts. Cancel before send is a client-local
action; after send, wait for the real acknowledgement. A deadline or lost
acknowledgement is uncertain, not rollback. Legitimately large committed map
projection/save requests exceeded the prior native 30s deadline in the
debug large-atlas study. Native source 488cd0f adds a bounded exact-method
policy (30s ordinary/90s frame/120s package), with one deadline spanning
write and response; focused delayed-child tests and independent review
passed. Actual X11 delayed Resume/Stop proof (42c9458) reports 35s reply
delay, immediate local closure and eventual authoritative stopped/null;
full current native regression and performance budgets remain separate. The
core job API itself does not change transport deadlines. No mutation, job start or one-time take is automatically
replayed; reconcile through authoritative read-only state or explicitly
request new pure preparation after a dead host is deliberately replaced.
Native job controls remain a separate integration milestone.

### Complete successful result catalog

All 141 discovered methods advertise their actual successful output
serialization schemas. Domain constraints and cross-field invariants
remain enforced by the core, and structured error envelopes are separate.
The successful-result catalog describes actual wire shapes; generating the
catalog itself does not change database contents or application state.

The Cargo registry regression checks exact coverage and required-nullable
fields. For standards-based consumer validation against a real default CLI
child, run the locked host build and test-only Python verifier (requires
`jsonschema` 4.x; no application dependency or network schema retrieval):

```sh
cargo build --locked -p campaign-cli --bin campaign
python3 crates/campaign-cli/tests/verify_output_schemas.py
```

The verifier validates Draft 2020-12 schemas and successful result instances
for every advertised method, including empty/nonempty pages, nullable
recovery source and origin, archived and historical unavailable records, and
actual public Live stopped null, every base-frame variant, all map marker
kinds, nonempty directory and inventory, both viewport kinds, spotlight,
anonymous/revealed presence, visible hint and exact paused hold/resume.
It also validates equivalent GM status and all semantic Presenter mutation
results, default omission versus configured nullable timers, tab controls,
and the nested shared public boundary. Campaign aggregate fixtures cover
no active campaign, New, Save, Open and detached Restore, preserving actual
opaque extension nodes and statblock JSON, plus an independently inserted
synthetic legacy Dockview row normalized by the real CLI on open. Malformed
consumer mutations remove required nullable fields, add private data,
change closed discriminants, use non-card spotlight, insert a null viewport
or introduce forbidden null/empty omitted aggregate properties. The latest
fixtures also exercise empty/nonempty record lists, exact archived getter
versus active list, scene metadata-only summaries, strict domain keys,
working-copy stateless public previews, knowledge state and history actions,
and recursive workspace split/pane/position/history serialization through
actual status/apply calls. Direct mutation fixtures exercise real changed
and no-op record results, compound item definitions, nullable NPC creation
Undo and restored Redo, private literal capture, historical visit and
beat plan edits, map display authoring and scene/creature updates.
The final fixture also validates historical reference/place descriptions,
generic visual grid/cell/measurement and circle drawing overlay outputs,
token identity and movement replies, and the discovery envelope itself
plus every advertised input and output schema document, with no network
reference retrieval. No new gameplay or geometry semantics are tested
or advertised by the schema migration. The discovery map remains a partial contract until the
remaining actual output DTOs are migrated.

### Storage and compatibility

- Campaign packages are folders containing `campaign.sqlite` and `assets/`.
  Turso may leave a `campaign.sqlite-wal` sidecar; keep the entire package
  together. Use the verified Save Copy operation for an open campaign.
- The Turso adapter reads database versions 1–30 and writes version 30. Missing
  collections default to empty; older packages upgrade on Save or explicit
  workspace/presentation checkpoint mutation. Version 30 adds an independently confirmed temporary image spotlight in private Presenter layers; v29 readers reject v30. Version 29 adds the typed private rich-note mention node and computed record.references/backlinks; v28 readers reject v29. Version 28 adds optional private GM faction banner and NPC banner/portrait normalized GM-only focal positions in the existing records; v27 readers reject v28. Version 27 adds optional independent private Presenter sidebar preferences in native workspace JSON, default omitted; v26 readers reject v27. Version 26 adds the player_link_reveals singleton and optional private held link evidence; v25 readers reject v26. Legacy authoritative saved permission is retained for surviving exact semantic edges and stale echoes cannot reauthorize them. Version 25 adds omitted-empty private Presenter navigation in checkpoint JSON; v24 readers reject the newer DB version. Version 24 adds separate explicit item/thread public cards and checkpoint frame variants. Version 23 adds canonical native faction affiliation ownership/classification and directed structure in existing JSON. Version 22 adds the typed Scenes workspace directory. Version 21 adds the scene_record table and explicit saved Scene cues. Version 20 adds default-empty private Presenter tabs and optional normalized Live/Next viewport in the existing checkpoint JSON. Version 19 adds typed Search/Archive directory and CreatureDefinition workspace destinations without changing existing destination meanings or record tables. Version 18 adds optional typed session/beat origin references in existing story_thread JSON. Version 17 adds default-empty independent layer composition within the existing presentation checkpoint JSON; Version 16 adds the lifecycle singleton; Version 15 adds the campaign-level party_knowledge table (NPC/faction IDs); existing location classifications are preserved. Version 14 adds default-empty retained geometric overlays in existing map_record JSON. Version 13 adds ordered session visits
  and optional planned beat places in existing `session_record` JSON; earlier rows
  default to empty visits/absent plans. Legacy snapshots preserve complete persisted
  native sessions, including omitted records. Version 12 adds map visibility as
  additive `map_record` JSON, defaulting to fully hidden for old maps. Version 11 adds
  `native_workspace_state`, retaining the original Dockview state separately;
  older packages import recognized legacy views lazily when no native row
  exists. Version 10 adds `presentation_checkpoint`;
  v1–v9 packages default to a blank stopped presentation. The updated legacy
  adapter preserves this table on campaign-record saves. Unknown or
  future versions are rejected without replacing the active campaign. Version 9
  adds `creature_catalog` for local definitions/instances; v1–v8 packages open
  with empty catalogs. Map calibration/grid/snap preference and token placements
  are additive `map_record` JSON fields; older maps load uncalibrated, gridless,
  unsnapped, and token-free with pins/party unchanged.
- The shared schema, domain types, validation, asset transformation, and history
  are used by the headless host and the temporary desktop `rusqlite` adapter.
  `commands.rs` stays in the desktop host; `migrations.rs`/`repository.rs` are
  behind `legacy-sqlite`.
- Images enter through record data URLs or `asset.import` and become immutable,
  content-hashed files under `assets/`. Loading verifies hashes and rejects
  missing, corrupt, or outside-package references. Unreferenced assets may remain
  after a failed save or unused import; cleanup is future work.
- Asset imports and both save adapters share the asset-directory containment
  check. An `assets/` symlink pointing outside the package is rejected before
  creating image files, including temporary files.
- Both adapters honor the advisory `.campaign.lock`; a second writer is rejected.
  The lock is not protection from arbitrary SQL tools or older app builds.
- The core links no network client. Behavior tests use local stdio, temporary
  directories, and real Turso; they do not enable replication, cloud, or
  experimental multi-process features.

#### Atomic first save and adoption

A new campaign remains an unsaved draft until its first successful
`campaign.save`, which requires an unused `.campaign` path under an existing
folder. A first save is not an in-place initialization of the requested folder.

The host creates a private hidden `.campaign-initial-*` staging directory
beside the intended destination, writes the campaign, referenced assets and
native GM workspace, closes the staging writer, and independently reopens the
staged package. It validates the normal typed records and checkpoint state,
verifies image hashes and compares the reopened logical records and workspace
to the intended saved representation (including canonical asset URLs). It
then closes all staging database and lock handles and atomically renames the
verified package into place without replacing any existing destination.
Linux, macOS and Windows use the same no-replace publication primitives as
[Save Copy](#verified-save-copy); current execution evidence is Linux only.

Validation, missing/corrupt assets, write failures, verification failures or
a destination appearing before publication cannot publish a partial package at
the requested path. They leave the unsaved draft, revision, edit history,
workspace and Presenter state untouched. Normal error paths clean private
staging best-effort; the destination may be retried after correcting the
failure or choosing a different unused path.

The host must reopen the published package and reacquire its ordinary writer
lock before adopting it. Another writer may reach the new folder first;
publication and acquiring that lock cannot be treated as one portable
operation. The host checks the adopted path and reloaded logical
campaign/workspace/checkpoint/version against the verified staged snapshot.
If adoption fails (including a busy or changed package), the JSON-RPC error
has `error.data.code: "published_not_adopted"` and
`error.data.publishedPath` identifying the published destination. The host
does **not** delete or overwrite that package, and the draft remains unsaved
with no active package path or revision change. The GM can choose to open the
published package explicitly after checking its contents/lock, or save the
retained draft to a different name. Save to the already published path is not
an implicit overwrite or adoption.

An abrupt process exit before the rename may leave a hidden, possibly
recoverable staging directory; an exit after successful rename can leave a
complete package even if the client did not receive its response. This slice
does not scan/delete abandoned staging, recover unsaved in-memory drafts,
guarantee power-loss durability, or choose automatic backup/retention policy.
The temporary React/Tauri adapter's separate first-save implementation is not
covered by this native core guarantee.

#### Verified Save Copy

The GM can create a backup without switching campaigns or saving working edits:

```json
{"method":"campaign.saveCopy","params":{"path":"backup.campaign","expectedRevision":12}}
```

The destination must be an unused `.campaign` path under an existing folder,
outside the source package. Save Copy needs a saved campaign and the current
campaign revision. An example successful result is:

```json
{"revision":12,"copyPath":"/path/to/backup.campaign","assetCount":3,"databaseVersion":13}
```

The revision still identifies the unchanged **source** session. Save Copy
includes the last committed authoring data, GM workspace and Presenter checkpoints
(including its last persisted elapsed timer and held Live/Next images), not unsaved drafts
or uncommitted timer updates. To include accepted but unsaved authoring changes,
Save first. The original remains open and locked; the copy can be opened in a
separate process, moved, or independently edited. Campaign and record IDs are
preserved. Save Copy does not create an edit-history entry.

The pinned Turso engine provides `VACUUM INTO` rather than SQLite's online
backup API. The operation compacts the committed database snapshot, retaining
its existing database version. It reads every row of the schema-defined raw
JSON columns, including legacy fields tolerated but not deserialized into the
current record model. It copies and verifies only those referenced assets
(deduplicated by path/content hash), then exercises normal typed campaign and
workspace/checkpoint reopen validation before publishing. Custom tables created by
external SQL tools are not part of the managed asset-reference schema, even
though the database snapshot preserves their rows. The staging folder is private and on the
destination filesystem. Publication uses an atomic no-replace directory
rename on Linux, macOS, and Windows; only Linux has been exercised here.
Unsupported platforms fail rather than overwrite. Existing destination paths
are never replaced, including an empty directory created during the copy.
Missing/corrupt referenced images fail with a storage error, leaving the
source untouched and the incomplete staging package cleaned up. Unreferenced
assets, including preparation-only imports, are not copied.

This is a verified committed snapshot, not crash recovery or protection from
other SQL tools that disregard the package lock. Process/power-loss durability,
stale staging cleanup after abrupt termination, automatic backups, retention
policy, ZIP export, and GUI file-picker wiring remain separate work.

### Explicit and automatic recovery of accepted dirty drafts

Recovery is a GM-only operation, separate from saving, verified Save Copy,
and Presenter checkpoints. It captures the accepted dirty authoring aggregate and
current typed GM workspace, including records, links, private notes and referenced
images. The unchanged v1 recovery format deliberately omits the independent
Presenter sidebar preference; detached restoration defaults it while the source
package and verified Save Copy retain it. It does **not** capture undo/redo
history, Presenter Live/Next/timing,
unsubmitted editor buffers or a package lock. The portable explicit checkpoint
is opt-in; a native client may schedule automatic checkpoints independently.

- `recovery.checkpoint {path, expectedRevision}` requires accepted unsaved changes
  and an unused explicit filename ending in `.campaign-recovery.json` in an
  existing directory outside campaign packages and the private automatic recovery
  store. It does not change revisions,
  workspace, history, Presenter, or the committed source.
- `recovery.autoCheckpoint {expectedRevision}` captures precisely the same
  accepted dirty authoring and GM workspace in the per-user automatic recovery
  store. The caller supplies no filename; it returns the same recovery summary.
  The host does not implicitly Save, advance revisions or change history.
- `recovery.autoList {}` returns `{snapshots, warnings}` containing up to five
  verified automatic snapshots, newest first by modification time, plus
  warnings for unverifiable candidates. Corrupt files are never restored or
  automatically selected. Listings do not open or switch campaigns; explicit
  confirmation must precede the normal digest-guarded `recovery.restore`.
- `recovery.inspect {path}` verifies the file and returns bounded GM metadata
  (`campaignId`, name/truncation marker, capture timestamp/revision, optional
  source package path and normalized saved-authoring SHA-256, integrity SHA-256,
  canonical recovery path, byte count). It does not open a campaign.
- `recovery.restore {path, expectedRevision, discardChanges?, expectedIntegritySha256?}`
  verifies a candidate before replacing active state. A guarded inspection
  workflow passes the exact `integritySha256` from `recovery.inspect`; the
  supplied value must be 64 lowercase hexadecimal characters (explicit null
  is invalid). The digest identifies canonical typed content, not formatting
  or a file path. The host compares against the same fully verified parsed
  snapshot it will restore, not a second read or unverified envelope. A
  valid replacement with a different digest returns `recovery_changed`,
  leaving the active campaign/history/workspace/Presenter untouched; inspect
  again before restoring. Malformed content remains a storage error.
  Old callers may omit the guard for compatibility; native inspect/confirm
  workflows must supply it. It rejects stale revisions, active
  playback, and dirty switching without explicit discard. Successful recovery
  creates a fresh campaign ID and timestamps; record IDs, historical links and GM
  workspace are retained. The recovered draft is dirty with no package path,
  empty undo/redo, default stopped Presenter and unpersisted workspace. Save
  requires a different unused `.campaign` package path. No source is opened,
  overwritten, merged, or deleted.

The version-1 recovery JSON has a SHA-256 corruption-detection digest over
canonical typed data (not a security signature). All authoring image nodes,
including opaque rich-note descendants, are inlined; managed assets are
hash-checked, resolved only inside the currently locked source package, and
bounded before reading. Individual raw assets are limited to 10 MiB, snapshot
serialized bytes to 112 MiB and summary to 1 MiB (including escaped text).
Restore validates format/version, typed campaign and workspace, digest and inline
asset encoding. The informational source path/digest never grants authority to
open or merge the source; the file is portable after moving or losing it.

Snapshot publication uses a private same-directory temporary file, flush/sync,
independent read/verification and an atomic no-replace hard link; a competing
destination is never overwritten, and unsupported filesystems fail safely.
This is private GM data, not a player-safe export: store it in a trusted private
folder. Automatic recovery on Linux uses the absolute `XDG_STATE_HOME` or
`$HOME/.local/state`, and a dedicated `ttrpg-gm-campaign-manager-recovery-v1`
subdirectory (mode 0700). Other planned platforms use the user Application
Support or Local AppData directory; those OS releases are not yet qualified.
The store rejects symlinked/public directories and serializes cooperating hosts
with an OS-owned lock released on exit; a busy store returns a storage error.
The five newest owned snapshots are retained globally, at up to 112 MiB each.
The sixth may briefly exist during verified publication; interrupted retention
and automatic staging-file cleanup are repaired on the next checkpoint. Explicit
recovery files, foreign filenames and symlinks are never pruned by automatic
retention. Explicit Save, Discard and normal exit do not silently erase prior
recovery candidates: these are bounded historical snapshots, not detection or
proof of a crash. The user must choose a candidate and confirm recovery as a
new unsaved fork; no original package can be reopened or altered implicitly.
No guarantee of power-loss durability, unsubmitted editor-buffer recovery or
automatic host-side polling is made; clients own capture scheduling. The CLI
journey tests abrupt host termination with an isolated per-user store, exact
accepted-state recovery, empty restored history and unchanged saved source.

The core accepts deterministic clock and ID implementations for tests; the host
uses the system clock and UUIDs. A CLI process owns its own session and does not
attach to the desktop app.

## Capability ledger and next work

**Proven by public-contract journeys and focused tests:**

- campaign creation, validation, first save, save-in-place, reopen in a fresh
  process, dirty-switch protection, failed-open preservation, stale-revision
  rejection with expected/actual revisions, and busy-package rejection;
- atomic first-save publication and lock adoption, rejected invalid/missing
  assets without a destination, unchanged unsaved draft/history/workspace on
  errors, no overwrite even when an empty destination appears during staging,
  isolated reopen verification, deterministic post-publication busy/changed
  package rejection with explicit published path, and a real retry/reopen journey;
- verified committed Save Copy across database versions 1–16 without migration,
  no overwrite on a destination race, quoted paths, deduplicated references,
  retained images in raw tolerated legacy JSON fields,
  rejected missing/corrupt checkpoint-only images without a destination,
  ignored unreferenced/dirty-only assets, unchanged source revision/history/
  working state, retained source lock, and opening a moved copy in a fresh host;
- a cross-record journey covering factions, a location hierarchy, NPCs with full
  presentation and links, party inventory, item fields/values, story threads,
  persistent game sessions with beats/notes/links, two maps with pins/party/links,
  map deletion/undo, hashed images, save, terminate, reopen, and a second
  save/reopen;
- campaign-wide history for creation, updates, item/inventory compound changes,
  session creation/update, map-deletion cascades, no-ops, rejection safety, redo
  truncation, bounded length, and non-persistence across restart;
- session reference resolution and computed backlinks across all five supported
  kinds, including duplicate display names, kind + ID isolation, live rename and
  undo/redo, missing targets, item deletion/undo, read-only state preservation,
  save/reopen, and active-campaign isolation;
- NPC/creature definitions and independent instances, token placements with
  resolved identity/artwork availability, duplicate-placement semantics,
  None/Square/both Hex movement proposals, snap on/off, physical/cell/alternating
  metrics, one-step commit/undo/redo, no-ops, stale/rejected writes, a
  creature-instance move leaving siblings/source/other placements/unrelated
  records unchanged, dangling source inspection, dirty-campaign database/WAL
  preservation, map deletion/undo, save/move/reopen, asset persistence,
  legacy-adapter parity, and active-campaign isolation;
- map two-point calibration with feet/metres/miles conversion, non-square image
  conversion, straight horizontal/vertical/diagonal/fractional/zero/waypoint
  measurement, None/Square/both Hex grids, deterministic snapping and tie cases,
  equal/alternating square-diagonal and hex-step metrics, visibility/snap
  independence, unchanged pins/party markers, read-only state/file preservation,
  undo/redo, save/reopen, and active-campaign isolation;
- player-safe Live/Next transitions, saved-only refresh, pause/discard/resume,
  stopping and restarting a moved package with frozen old portrait, revision
  and campaign ownership, timer semantics, checkpoint asset rejection and
  transactional rollback, and legacy checkpoint preservation;
- actual synthetic map rasters with full conceal/partial reveal, independent
  explicit marker gates and no private IDs/labels, bounded stroke/no-op/stale
  validation and undo/redo, grouped relink/removal cleanup, artwork guard, saved
  map refresh, frozen Pause and moved-package/backup restoration, redaction
  failure rollback, persisted raster rejection and legacy snapshot preservation;
- independent GM workspace actions, named layout save/discard/revert, typed
  tab/split/position/history, closed-tab restoration, stale request rejection,
  lazy Dockview migration, failed workspace transaction preservation, first
  save atomicity and restore without saving dirty records or changing Live;
- explicit session visit recording, correction, reorder/delete/undo, exact
  composite pin provenance, historical location preservation after relink/removal,
  GM-only plan/visit backlinks, old update compatibility and legacy snapshot
  retention, movement/knowledge/Presenter isolation, saved reopen and verified copy;
- v1–v30 database reads, v30 writes, v5/v6/v7/v8/v9/v10/v11/v12/v13/v14/v15/v16/v17/v18/v19/v20/v21/v22/v23/v24/v25/v26/v27/v28/v29 upgrades, a complex legacy package
  round trip through both adapters after moving the package, FK enforcement,
  transaction rollback, asset hashing/verification, and future-version rejection;
- JSON-RPC parse/request/method/parameter errors, notifications, CLI exit status,
  generated input schemas, and a real `run` workflow.

**Known limitations / deferred work:**

1. Player-safe projection and persisted playback cover GM-selected NPC,
   location, and faction cards, party inventory, explicit saved scene cues and selected saved maps with
   redacted fog/markers, known-record directories and persisted spotlight/presence/hint composition. Native composition controls/rendering,
   native tabs/framing controls, periodic heartbeat scheduling and full native map/player
   rendering remain separate work. `campaign.inspect`,
   `map.snap`, and `map.measure` are GM-only.
2. Native session visits/editor UI, puzzles, full bestiary import/provider synchronization,
   crafting, loot, and other brainstorm-only features are not implemented.
   Campaign-local creature definitions/instances now exist, but there is no
   shared/global library, import UI, conflict merge, update propagation, or
   NPC-from-creature conversion. The desktop Sessions UI remains a separate
   frontend prototype.
3. The headless core implements GM workspace/navigation actions and preserves
   the original Dockview JSON. Remaining Rune integration, actual tab docking,
   additional GM windows, Presenter workspace navigation, rich-editor
   replacement, and desktop cutover are future work.
4. Verified committed Save Copy and opening a copy are implemented, as is
   explicit immutable recovery of accepted dirty drafts into detached forks.
   Bounded app-owned recovery snapshots and explicit candidate discovery are
   implemented; unsubmitted native UI drafts, power-loss durability, broader
   backup/retention policy, ZIP export, stale package staging cleanup after abrupt
   termination, asset garbage collection, and native GUI wiring remain open.
5. The core prepares and validates image files using shared Rust conversion
   through `asset.prepareImage`, and imports already-encoded images through
   `asset.import` or accepted record edits. Native file pickers and asynchronous
   GUI wiring remain platform work.
6. A bounded headless fog/visibility and player-safe map projection is
   implemented. Private geometric overlays are available headlessly; initiative, player overlay publication, dynamic lighting/LOS, the native
   tactical canvas, and native session-place UI remain open. Core/CLI tokens support
   only one-cell center anchors; multi-cell footprints, token resize/rotate,
   renderer controls, movement budgets, terrain cost, elevation, pathfinding,
   and cross-map transfer remain future work.
7. NPC/location/faction/story-thread deletion is not implemented. Item and map
   deletion are implemented and undoable.
8. General GM reference/backlink queries cover supported directional authored fields; archive-first lifecycle and explicitly confirmed permanent deletion now apply across supported record kinds; arbitrary rich-text mentions, reciprocal relationship authoring, and a player-safe relationship projection remain open.
9. A bounded local pull subscription and a single cancellable pure image
   preparation job are implemented headlessly. Native consumption/job controls
   and deliberate recovery after a broken pipe remain open. Persisted writes
   cannot be canceled once sent. Requests are never automatically replayed;
   durable mutation retry/deduplication is not offered.
10. Historical compatibility uses representative generated fixtures, not an
    exhaustive collection of every real campaign package.
11. Turso Save Copy uses the tested `VACUUM INTO` committed-snapshot path, not
    SQLite's online backup API. Keep complete independent backup packages;
    production cross-platform and power-loss behavior still require evidence.

For each next capability: write a public-contract journey, implement the smallest
vertical slice, test rejection without unintended state/history changes, verify
save/reopen in a fresh process, run regressions, and update this ledger and the
acceptance map. Do not bypass the core with raw database edits.

## Private record mentions (v29)

A known rich-note container may hold a node
`{"type":"campaign-record-mention-v1","target":{"kind":"faction","id":"exact-id"},"children":[{"text":"historical label"}]}`.
The target is an exact kind-qualified record identity; the bounded label is
only the historical fallback. Existing arbitrary Plate URLs and opaque
future nodes are not interpreted. New occurrences require an active target;
existing exact historical occurrences may be retained or removed but not
duplicated or relabeled after archiving/deletion. No player field receives
mentions. Normal note owner updates, Undo/Redo, explicit Save, archive and
reopen retain the raw note.

`record.references` and `record.backlinks` compute one `noteMention` edge
per exact source document and target (including separate beat context).
Pass optional `noteMentionsOnly:true` to filter before pagination. The edge
reports the exact source and target, current names/lifecycle and
`context:{kind:"noteMention",field,beatId}`. No reciprocal persisted list
or index exists. The legacy writer rejects saving packages with recognized
mentions to prevent older editor data loss; unknown opaque nodes remain
unchanged. Use native Save or verified Save Copy.

## Temporary saved note image spotlight (v30)

`presentation.noteImage.preview` is a guarded GM read action with campaign
ID, expected campaign revision, expected presentation revision and a typed
`source:{owner,path}`. Owners are NPC, session main field, session beat or
thread field. The path is exact root/child indices through recognized note
containers; opaque nodes and arbitrary URLs are rejected. Authoring must be
explicitly saved first. The preview contains only a metadata-free prepared
still WebP, dimensions and digest bound to that exact source and raster.
The 4096 dimension / four-million pixel limit matches the native public
decoder. A WebP with ancillary metadata must be replaced by a safe import.

`presentation.layers.apply` with action
`{kind:"setNoteImageSpotlight",source,expectedSha256,expectedRevision,confirmed:true}`
rechecks the exact saved image and digest. No authoring revision, record,
Scene or history entry is created. The checkpoint owns a frozen standalone
raster; the public image variant contains only kind, imageUrl, width and
height. It deliberately retains no owner, note path, caption, alt text or
note body. This explicit publication is independent of subsequent edits or
archive/deletion of the source; use Clear to remove it.

Pause stages only Next, keeping exact held Live. Resume publishes Next.
Clear (dismissSpotlight) removes the spotlight from Next and, when not
paused, Live; it preserves the base, presence and hints. Clear while paused
does not alter the held frame until Resume. Stop blanks the player window
but retains the checkpoint; reopening does not open the player window.
Explicit Play restores the frozen held/Next state, including the image
until Clear/Resume; New Presentation resets layers. Save Copy includes
checkpoint assets. No implicit Scene or permanent library entry is created.
