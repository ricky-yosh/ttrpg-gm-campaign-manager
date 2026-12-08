# Archived native application guide through PR #1

> **Historical snapshot.** This is the full native application guide as it stood
> before consolidation. Its milestone descriptions and evidence chronology are
> historical, and links are rebased for this archive. Use the current
> [native application guide](../../apps/campaign-native/README.md),
> [migration checklist](../rust-migration-checklist.md), and
> [native requirements audit](../native-requirements-audit.md) for current
> workflows, status, and gates.

---

# Campaign Native — Rust migration

This incremental native Rune GM application uses the real Rust
`campaign serve` JSON-RPC host. The backend owns campaign state, validation,
persistence, Presenter transitions and player-safe projections. No React or
Tauri runtime is required by this nested workspace.

## Current workflows

- **New / Open / Save:** start with no campaign; create a named campaign or open
  an existing `.campaign` package through the labeled folder-path input. The
  first save requires an unused package folder; later saves always write the
  active package, never the Open-path input. Unsaved working changes and local
  text drafts are protected by explicit Save / Discard / Cancel choices on
  switching or ordinary window close. Failed opens retain the current working
  state and draft.
- **NPC authoring:** create/select NPCs, edit public descriptions, apply to the
  working copy or discard drafts, and save. The backend validates revisions.
  GM-only notes use the shared lossless text-field and explicit structural editor described below.
- **GM workspace:** the host's semantic tab and pane tree is rendered with
  Rune-kit TabStrip and recursive SplitPane. Open NPCs, maps and the Characters/Maps
  directories, select tabs, drag to reorder, split the active tab horizontally
  or vertically, drag dividers, move tabs between panes, close/reopen, and
  use Back/Forward. Named arrangements support create/save/save-as/rename,
  switching with Save/Discard/Keep Editing, and confirmed revert/delete.
  Working layout changes checkpoint separately from campaign authoring.
  Reopening restores the accepted working arrangement and focused tab.
  The focused NPC editor owns the current draft; other split panes show
  read-only summaries. A dirty description blocks focus-changing workspace
  actions until applied/discarded, and ordinary workspace navigation never
  changes the Presenter.
- **Maps:** the Maps directory and focused map tab query the real host. The
  GM canvas decodes saved/imported artwork, draws actual GM pins, party and
  token anchors, supports fit/zoom/middle-drag/pinch with independently
  checkpointed camera state, and selects markers. A token drag requests the
  authoritative preview; Confirm movement commits one revision-checked
  move, or Cancel leaves the token unchanged. Bounded half-map reveal/conceal
  and selected-marker show/hide controls edit the working map. Save commits
  those edits before publication. The GM sees original artwork; use Presenter
  Live/Next to inspect the separate fog-redacted public rendering.
- **Private session and story authoring:** sessions open in Read mode over
  accepted working notes. Quick Capture explicitly appends one literal private
  paragraph to What happened, as one revision-checked undoable edit; it
  neither saves nor publishes. Nonempty capture text blocks mode/focus/save
  changes until explicitly captured or discarded; Edit mode uses the full
  guarded session draft instead. Thread editing includes an optional historical
  session or exact session/beat origin selected from active accepted sessions,
  preserving unknown or archived historical references until deliberate Set or
  Clear and applying together with other thread edits. Written source labels,
  opaque rich-note trees, links, beat places and visits remain unchanged.
  Neither story workflow is a Presenter staging source.
  Open **Planned places / recorded visits** from the active session's Read
  mode for explicit beat-place Set/Clear and ordered visit Record, Edit,
  Reorder or Remove. Choices use exact map/pin pairs or locations from the
  accepted active registry; note-only changes preserve historical location
  and pin provenance even if the source has since been relinked. Review
  and Confirm each edit individually before saving; local place drafts
  block mode/focus/save changes and are never implicitly submitted. These
  operations do not move the party, reveal knowledge, or publish. Archived
  sessions retain their existing read-only record summary; restore them
  before using the dedicated authoring panel.
- **Private record links:** the focused active NPC, location, story thread or
  session offers **Private record links…**. Edit the owner's explicit
  relationship fields, search and page through active targets, choose exact
  target kinds for mixed session links, and add, relabel or remove links.
  Archived and unavailable historical links remain visible and can be
  relabeled or removed deliberately. IDs (including legacy padding) and label
  whitespace are preserved; no reciprocal association or public announcement
  is inferred. NPC faction membership is edited separately by the canonical
  faction workflow. Apply updates the working owner only; Save separately.
  A dirty relationship draft blocks implicit Save and focus changes, and an
  uncertain or detached input remains recoverable without re-submission.
- **Explicit player relationship permissions:** focused active faction and
  location dossiers can read their exact accepted canonical organization/member
  or map-of/appears-on edges. Each edge starts private. Authorize or revoke it
  explicitly, then Save separately. Reveal requires active known endpoints
  (known/visited location), and a map with an explicit public title; an
  appears-on edge also requires the exact visible pin on revealed terrain.
  No party knowledge, record link, pin, navigation or Presenter staging is
  changed by this editor. The independent player window uses only strict
  public relation/name summaries, never private labels, IDs or roles; Pause
  holds its accepted Live frame and the core filters revoked historical
  permissions before re-exposure. See [the actual Linux proof and screenshots](../native-player-links-proof.md).
- **GM item catalog:** query active items and typed shared field definitions
  at the accepted campaign revision. Name search, property sort, visible
  columns, selected item and table scroll checkpoint independently in the
  semantic GM workspace. Opening a detail uses a neighboring pane when
  possible. Create a name-only record; edit its name, description, private
  notes and text/number/checkbox/choice values, with zero and false distinct
  from unset. Stage new field definitions with their values and Apply as one
  revision-checked, undoable core mutation. Discard affects only the local
  draft, not an already accepted initial create. A dirty draft blocks focus
  changes until Apply or Discard; Save/close/switch and failed acknowledgements
  use the same guarded record transaction as the other editors. Artwork and
  existing definitions remain unchanged. Lifecycle controls, image editing,
  per-tab dirty drafts, advanced filters and legacy catalog view-parameter
  import are not yet provided by this native slice. Items are GM-only and
  do not award inventory or stage any player content.
- **Presenter:** save the campaign, explicitly stage the selected **saved NPC
  or map** or a blank frame, and Play to open a separate independent player window.
  Pause freezes Live while staged changes and saved edits update Next. The GM
  sees one clearly labeled preview at a time (View Live / View Next), defaulting
  to Next on Pause and Live on Resume/Stop; this choice does not publish.
  Resume publishes Next, Discard Next returns to held Live, New presentation resets
  the checkpoint, Stop or closing the OS player window performs the same
  persisted Stop action. Opening a package restores its stopped checkpoint;
  Play restores the saved Live frame (including a paused checkpoint). GM NPC
  selection does not change player output.
- **Player safety:** the player window receives only an owned, strictly decoded
  `presentation.live` frame. It never receives a GM record, selection IDs,
  campaign metadata or Presenter status; an unsupported frame shape fails
  closed. Current known public location/faction/inventory frames have textual
  renderers for restored checkpoints. Maps render a separate, validated inline
  WebP projection and allowlisted public markers only, never the original GM
  artwork, private names, linked IDs or package paths.

- **Host work:** startup, typed JSON-RPC, image decoding and compound refreshes
  execute on a dedicated serial worker. One command is outstanding at a time;
  the GM sees a pending status and authoring controls are inert until its
  acknowledgement. The elapsed-time-only Presenter heartbeat is an exception
  for local workspace text entry: it keeps existing editor focus and draft
  input without admitting concurrent host mutations. GM preview selection and
  explicit Stop remain responsive.
  Stop immediately clears/closes the independent player window, then sends
  the guarded host Stop after any in-flight command is acknowledged. A delayed
  Play/Save cannot publish after this sticky local Stop. Acknowledged data
  remain accepted even when a follow-up query fails. Structured rejections
  preserve recovery metadata (including published-but-not-adopted paths);
  unsupported acknowledgements require an explicit, read-only host refresh.
  An uncertain pipe/response outcome clears output and blocks further
  mutations; no automatic retry. Review retained drafts, then close/reopen
  explicitly.

The root Rust workspace and its CLI tests remain independent of the GUI's
pinned Rune/graphics dependency graph.

## Build and launch

From the repository root:

```sh
cargo build -p campaign-cli --locked
cargo build --manifest-path apps/campaign-native/Cargo.toml --locked
cargo test --manifest-path apps/campaign-native/Cargo.toml --locked
cargo clippy --manifest-path apps/campaign-native/Cargo.toml --locked --all-targets --all-features -- -D warnings
apps/campaign-native/target/debug/campaign-native
```

Set `CAMPAIGN_HOST` to the exact `campaign` executable if the host is built in
a different directory. By default the app looks for a sibling executable,
then the repository's root `target/debug/campaign`. Production packaging
and native file pickers remain separate work.

## Synthetic development evidence

Default builds do not contain the former automatic synthetic fixture.
For reproducible development-only UI checks, build with the explicit
default-off feature:

```sh
cargo build --manifest-path apps/campaign-native/Cargo.toml --locked --features development-fixture
apps/campaign-native/scripts/verify-headless.sh
apps/campaign-native/scripts/verify-workspace.sh
python3 apps/campaign-native/scripts/verify-map.py
python3 apps/campaign-native/scripts/verify-worker.py
python3 apps/campaign-native/scripts/verify-presenter-layers.py
```

The feature does not seed unless `CAMPAIGN_DEVELOPMENT_FIXTURE_PATH` explicitly
names a **new, unused** synthetic package folder. Existing paths are rejected.
Do not enable the feature in distributed builds. The headless verifier
creates its own separate temporary packages and exercises both ordinary
New/Save/Open input, the saved synthetic Presenter journey, and the actual
workspace split/reorder/navigation/restore journey. The workspace verifier
also opens its disposable packages in an independent CLI process to assert
the checkpoint tree and split ratio, rather than trusting rendered state.

Set `CAMPAIGN_NATIVE_BIN` if the GUI is built elsewhere. The verifier requires
Python 3 and a functioning Rune graphics adapter (Linux Mesa software Vulkan
is sufficient). It captures screenshots and element/accessibility trees to a
temporary directory by default; pass an output directory to retain artifacts.
Use only disposable synthetic packages for verification, never original GM
campaigns.

Actual screenshots from the current slice:
[empty startup](../../apps/campaign-native/evidence/lifecycle-default.png),
[dirty switch confirmation](../../apps/campaign-native/evidence/lifecycle-pending.png),
[reopened campaign](../../apps/campaign-native/evidence/lifecycle-reopened.png),
[paused GM inspecting Next](../../apps/campaign-native/evidence/presenter-paused-gm.png),
[paused GM inspecting Live](../../apps/campaign-native/evidence/presenter-paused-live-gm.png),
[held player frame](../../apps/campaign-native/evidence/presenter-paused-player.png),
[resumed player frame](../../apps/campaign-native/evidence/presenter-resumed-player.png),
and [native X11 OS-close result](../../apps/campaign-native/evidence/presenter-x11-closed-gm.png).
Workspace captures:
[actual native X11 split and resized focus](../../apps/campaign-native/evidence/workspace-x11-split.png),
[dirty draft guarded during tab navigation](../../apps/campaign-native/evidence/workspace-draft-guard.png),
[named layout switch confirmation](../../apps/campaign-native/evidence/workspace-layout-confirmation.png),
[vertical layout with independent live Presenter](../../apps/campaign-native/evidence/workspace-final.png),
and [fresh GUI reopen](../../apps/campaign-native/evidence/workspace-restored.png).
Map captures (real imported synthetic raster and real X11 pointer input):
[verified drag ghost and GM/Next split](../../apps/campaign-native/evidence/map-x11-preview.png),
[held player map](../../apps/campaign-native/evidence/map-x11-held-player.png),
[resumed player map](../../apps/campaign-native/evidence/map-x11-resumed-player.png),
[paused GM Next](../../apps/campaign-native/evidence/map-next-gm.png),
and [camera zoom checkpoint](../../apps/campaign-native/evidence/map-camera-gm.png).
Transport captures:
[delayed Play permits independent GM preview interaction](../../apps/campaign-native/evidence/worker-delayed-play-gm.png),
[actual X11 immediate Stop before Save acknowledgement](../../apps/campaign-native/evidence/worker-x11-immediate-stop.png),
[actual X11 acknowledged Stop](../../apps/campaign-native/evidence/worker-x11-stopped.png),
and [accepted Save with uncertain follow-up refresh](../../apps/campaign-native/evidence/worker-uncertain-refresh.png).
The worker verifier uses a synthetic-only proxy forwarding real CLI requests,
delaying or dropping responses to verify that no mutation is retried.

Composition captures (actual native X11 pointer input and two distinct windows):
[saved-source controls](../../apps/campaign-native/evidence/presenter-layers-x11-controls.png),
[held composed player frame](../../apps/campaign-native/evidence/presenter-layers-x11-held.png),
[GM Next after independently staging inventory](../../apps/campaign-native/evidence/presenter-layers-x11-next.png),
[resumed inventory with fresh available-views cue](../../apps/campaign-native/evidence/presenter-layers-x11-resumed.png),
[expired cue with presence retained](../../apps/campaign-native/evidence/presenter-layers-x11-expired.png),
and [acknowledged Stop](../../apps/campaign-native/evidence/presenter-layers-x11-stopped.png).
The real-host composition verifier exercises the saved directory, explicit
spotlight, anonymous/public presence, hint categories and counted expiry,
Pause, independently staged Next, Resume and Stop; a separate CLI process
checks the persisted checkpoint. It does not use the development fixture feature.

Item catalog captures (Rune scripted input against real CLI host packages):
[typed item detail](../../apps/campaign-native/evidence/item-detail.png),
[saved catalog](../../apps/campaign-native/evidence/item-catalog-saved.png),
[reopened search and column preferences](../../apps/campaign-native/evidence/item-catalog-reopen.png),
[pinned Name during horizontal scrolling](../../apps/campaign-native/evidence/item-catalog-horizontal.png),
and [reopened horizontal/vertical scroll offsets](../../apps/campaign-native/evidence/item-catalog-scroll-restored.png).
Run `python apps/campaign-native/scripts/verify-item-catalog.py /tmp/item-evidence`
from the repository root after building the host and native app. The verifier
creates only synthetic packages and checks actual host calls and a separate
readback of the saved item, definitions, inventory and Presenter checkpoint.

Private story captures (real Rune scripted input and CLI readback):
[private captured paragraph while Presenter is paused](../../apps/campaign-native/evidence/quick-capture-paused.png),
[accepted historical composite beat origin](../../apps/campaign-native/evidence/thread-origin-set.png),
and [explicitly cleared origin](../../apps/campaign-native/evidence/thread-origin-clear.png).
Run `python apps/campaign-native/scripts/verify-quick-capture-origin.py /tmp/story-evidence`.
The verifier seeds a paused NPC checkpoint and synthetic story records, types
through a deliberately delayed time heartbeat, checks that Save remains inert
while the focused private text still accepts input, then captures, undoes,
redoes and saves. It separately reopens, sets and clears the exact composite
origin and reads the complete records and public checkpoint from a fresh CLI.

Session place captures (real Rune scripted input and CLI readback):
[accepted historical visit and exact planned place](../../apps/campaign-native/evidence/session-places-saved.png)
and [fresh package reopen](../../apps/campaign-native/evidence/session-places-reopen.png).
Run `python apps/campaign-native/scripts/verify-session-places.py /tmp/places-evidence`.
The verifier uses duplicate pin IDs on different synthetic maps, a relinked
historical pin, archived target rejection, each explicit authoring action,
undo/redo and a second CLI process to verify the complete saved session,
remaining campaign records, party placement and paused public checkpoint.

The map verifier uses a new synthetic package for each capture; Pillow verifies
both decoded public WebP and actual player screenshot pixels. No fixture feature
is required for the map journey. The earlier feasibility captures remain
historical evidence.

## Explicit limits

The owned child transport limits each NDJSON request to 16 MiB, each response
to 128 MiB, pipe write/receive deadlines to 30 seconds, and graceful shutdown
to a bounded wait. The worker never waits on the UI thread. This is not
automatic crash recovery: after uncertain outcomes the GM must explicitly
review retained drafts and reopen; no mutation is replayed. The transport
terminates only its owned child, not an arbitrary descendant process tree.
Serialization/deserialization CPU cost, duplicate decoded raster allocations,
and cloning large accepted UI snapshots remain performance work. Path inputs
are the initial lifecycle UI, not native file pickers.
Bounded public card/portrait pixels are now decoded on the host worker from
only embedded PNG/JPEG/WebP player frames; unsupported, over-budget or invalid
images are placeholders, never filesystem or external URL lookups. The
composition layer catalog is built only from acknowledged clean saved/open
state and remains separate from unsaved working records. Hints expire through
a guarded host tick; busy or recovery/Stop guards can defer expiry, and an
uncertain or inconsistent tick is not automatically retried.

There is no continuous full-featured rich-note caret/editor, complete GM asset import workflow, complete linked
record authoring, drag-to-edge/center cross-pane docking, native compact searchable
layout switcher and shortcuts, persisted non-map view scroll rendering outside the item catalog, sidebar resize and independent
Presenter-mode workspace, full map creation/import authoring UI, arbitrary fog
painting/overlay, grid/calibration controls, pins/party editing, token source
placement, physical monitor targeting, complete Presenter tabs/framing or
animated cue fade yet. Map RPC and decode now run on the worker; the 1.0–1.5 second measured
blocking from the earlier synchronous map increment is historical evidence,
not current UI behavior. Full large campaign/map performance parity remains
unverified. Do not retire the existing
reference frontend until documented parity gates pass.

See [native feasibility plan](../rune-native-feasibility.md).

## Record search and archive

Search and Archive are persisted semantic workspace destinations. Use Search
for explicit name/title/location-ancestry discovery with kind and lifecycle
filters; select a result to open its exact kind/ID. Archive is the primary
removal workflow on focused records. Archived records offer Restore and a
bounded GM-only read-only text summary with historical links; archived maps
do not mount the editable canvas. Creature definitions and instances are
separate destinations and currently read-only. Permanent deletion requires
reviewing operational effects and a second explicit confirmation; it is an
undoable destructive edit, not a privacy purge.

Run `python3 apps/campaign-native/scripts/verify-record-lifecycle.py /tmp/record-evidence`
after building the host and native app. It creates only synthetic packages,
exercises actual Rune controls and real host actions, and checks saved records
and unchanged Presenter frames through independent CLI readback. See the
[Archive directory](../../apps/campaign-native/evidence/record-lifecycle-archive-directory.png),
[archived NPC](../../apps/campaign-native/evidence/record-lifecycle-archived-npc.png),
[deleted record tab](../../apps/campaign-native/evidence/record-lifecycle-deleted.png),
[archived map](../../apps/campaign-native/evidence/record-lifecycle-archived-map.png), and
[archived creature definition](../../apps/campaign-native/evidence/record-lifecycle-creature-definition.png).

### Explicit item and story-thread public cards (v24)

Open an active item or story-thread dossier and choose **Separate public
card…**. The public title and description are initially empty, regardless of
private dossier content or an old thread player reminder. **Apply public text**
changes only the separate working card. New cards start hidden; use the
independent **Reveal card** / **Hide card** control, or explicitly confirm
**Remove card…**. The generic Save and navigation paths refuse an unresolved
card draft; no card edit implicitly applies other record fields, stages a view,
or saves the package. Archived records remain read only.

After an explicit **Save**, only active saved cards with granted reveal
permission appear as eligible Presenter base cards or spotlight sources.
The player renderer accepts strictly typed literal title/description text
(no record IDs, private metadata, image URLs, links or dossier fallback).
Item catalog and session notes remain GM-only. Saved revocation cannot be
used for a new exposure; a currently Paused Live frame is held exactly while
the safe Next is separately staged, then Resume exposes that Next. Both the
independent player window and persisted checkpoint are exercised.

Reproduce the actual Rune and owned-host synthetic journey (requires compatible
graphics adapter; no development fixture is used):

```sh
cargo build --locked -p campaign-cli
cargo build --locked --manifest-path apps/campaign-native/Cargo.toml --features development-fixture
python3 apps/campaign-native/scripts/verify-public-cards.py
```

The verifier checks separate Configure/Reveal/Hide, Save/Stage admission,
archived exclusion, all unrelated private records and thread legacy reminders
through independent CLI reopens, two-window held pixel equality before/after
saved revocation, resumed story base/spotlight, and malformed/dropped
acknowledgements without replay or publication. This does not make the private
item catalog or story thread dossier itself public.

Evidence: [GM public-card editor](../../apps/campaign-native/evidence/native-public-card-gm.png),
[held item card after revocation](../../apps/campaign-native/evidence/native-public-card-held.png),
[resumed story card and spotlight](../../apps/campaign-native/evidence/native-public-card-resumed.png).

Verification: native locked default and all-feature test suites passed 180
tests each with strict Clippy; the complete real Rune verifier passed against
a stable v24 host including all three uncertainty cases. The earlier native
story editor journey also passed with unrevealed card staging disabled.


## Private rich-note structure and formatting

The NPC private notes, four session note sections in Edit mode, and two
story-thread note sections share the same **Structure & format** controls.
Select a sibling block to insert a paragraph, H2 heading, quote, bulleted or
numbered list, or root two-column group; classic lists also accept a direct
new item. Move an exact raw sibling up/down without reconstructing it. A
recognized safe text block requires explicit confirmation before deletion
unless it was newly inserted in the exact unchanged local structure. Unknown,
media, metadata-bearing and last-sibling content is never removed by these
controls. Selected simple text blocks can change paragraph/H2/quote style.
Select an editable text field to explicitly apply or clear bold, italic,
underline, strikethrough or code across the field or its exact retained
single-field text selection. No cross-field selection or mark typing is
implied.

The editor preserves the accepted raw note separately from its local working
structure and text fields. Structural undo/redo is local, bounded and exact;
intervening divergent text edits must be undone in their field before a
matching history entry can apply, and remounts do not implement a continuous
rich-text undo stack. Unfinished IME composition blocks structural changes and
submission. Stale callbacks retain private input for explicit copy/discard
instead of retargeting a new block or owner. Apply or ordinary Save submits one
guarded owner edit, not separate structure/format RPCs. Unknown JSON, caption,
image metadata, column widths, links and unrelated record fields roundtrip.
No note operation publishes player output. Image blocks still use explicit
placeholders; insertion/replacement via picker and in-note image rendering
are separate work.

See [native structural note verification](../native-rich-structure-proof.md).
