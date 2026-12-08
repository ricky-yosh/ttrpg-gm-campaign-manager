# Native map authoring: artwork and fictional marker placement

This bounded native milestone extends the original Rune GM map viewer. The
headless Rust core remains the source of truth for map records and map
history. The native renderer only handles generic normalized positions on
fictional map artwork; no new traversal, measurement, combat or targeting
rules are implemented here.

## Workflow

1. Open an actual `.campaign` package, open Maps, then choose **New map**.
2. Enter a map name/kind and optional active attached locations. Browse with
   the native PNG/JPEG/WebP image dialog (or enter an exact UTF-8 path).
3. **Prepare selected image** explicitly. The worker reads a bounded input
   (10 MiB maximum), invokes the real typed
   `asset.prepareImage {base64}` method, and retains the oriented dimensions
   and prepared WebP in the local creation draft. Selection and preparation
   do not create an asset or map, save the campaign, checkpoint background
   scroll, or stage Presenter output.
4. **Create map** is a separate guarded action. It uses `map.create` with
   the prepared image and active location IDs. The worker validates exact
   host-assigned identity and the new map's hidden visibility, default
   grid/calibration/snap, empty pins/tokens/overlays, and exact dimensions.
   The map becomes a working record and opens as a semantic workspace tab.
5. **Edit map** opens name/kind and attached-location editing. Map updates
   submit the entire core writable map fields, preserving authoritative
   fields that this editor does not author.
6. To place a generic fictional pin, choose an active location, optional
   destination map shortcut and label, then arm **Place pin** and click on
   the artwork. **Place party** similarly stages a local party-marker
   position. Existing pin/party drags use the same geometry and ghost path.
   The accepted map stays unchanged until **Confirm placement**.
   Cancel removes the ghost without a host mutation; Save refuses to
   implicitly apply an unconfirmed ghost. Existing pin edit/removal and
   party removal also require an explicit staged confirmation.
7. Follow the selected accepted pin's exact location or map shortcut via
   the semantic workspace. Archived/unavailable links cannot create new
   placements or switch implicitly. Archived map tabs are read-only until
   explicitly restored through the existing lifecycle controls.
8. **Undo last campaign edit** and **Redo last campaign edit** invoke the
   actual campaign history commands (not local map snapshots), require
   clean local drafts, and verify the acknowledged cursor/label/revision.
   They are global campaign history commands, not a history rewrite
   targeted only at a map. Save persists working changes and the normal
   existing saved-only Presenter lifecycle applies.

The GM's private artwork/record never enters the player renderer; the
existing independent redacted typed public map frame remains the only
player input. The new-map visibility starts entirely hidden.

## Guard and acknowledgement boundary

- UI creation and map authoring are local `State` drafts. Worker operations
  receive immutable typed requests and return exact acknowledgements.
- Map responses retain the complete raw map alongside the typed GM canvas
  projection; updates verify full raw equality, including untouched
  unknown fields and only the core's expected per-placement visibility
  pruning on relink/removal. Core canonical name/label trimming and unique
  generated pin/map identities are checked.
- Canvas scopes capture exact campaign/map/revision/draft epoch/tool mode
  and render geometry. A stale/reopened tab, mode change, off-map release,
  canceled gesture or changed camera cannot silently alter a draft. The
  new map tab has its own surface mount even at an identical viewport size.
- Accepted authoring ack is retained before follow-up refreshes. The worker
  validates the same campaign/path/revision and exact same-revision raw map
  readback, failing closed for uncertain or unsupported mutation outcomes;
  no automatic retry. Late image path/record drafts are retained rather
  than silently erased by an in-flight acknowledgement.
- Image reads are local-path advisory file checks and bounded handle reads
  on the worker; actual decoding/validation stays with the core. This is
  not a sandbox for an adversarial concurrently modified local filesystem.

## Reproduce

Use the compatible headless host build and native Rune build with a graphics
adapter:

```sh
cargo build --locked -p campaign-cli
cargo build --locked --manifest-path apps/campaign-native/Cargo.toml --features development-fixture
python3 apps/campaign-native/scripts/verify-map-authoring.py
python3 apps/campaign-native/scripts/verify-map.py
```

The authoring verifier generates synthetic PNG artwork and a new disposable
package containing active/archived locations and an active/archived map.
It drives actual Rune file-dialog, pointer and text events; checks separate
Prepare/Create, metadata edits, an unconfirmed ghost Save refusal,
confirmed and canceled markers, authoritative Undo/Redo, exact saved raw
record/current content-hash file, separate GUI reopen, linked location/map
navigation and archived read-only inspection. The source and target are
synthetic; no original campaigns are used.

Evidence: [saved map with both accepted markers](../apps/campaign-native/evidence/native-map-authoring-saved.png)
and [archived map read-only inspection](../apps/campaign-native/evidence/native-map-authoring-archive-readonly.png).

The original redacted-map verifier uses a taller real GM viewport to keep
the shared lifecycle and fog controls visible, and exercises the independent
token preview/confirm and held-live/Next/Resume paths.

## Remaining scope

This is not the complete visual map editor. Artwork replacement, larger
searchable location/map pickers, improved compact/scrolling control layout,
all map grid and overlay editors, token creation/removal and performance
under large maximum-size images remain separate work. The core's current
map image conversion and storage rules are unchanged; saved content-hashed
assets are hydrated to data URLs through the host.
