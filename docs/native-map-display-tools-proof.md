# Native fictional map display tools

The Rune GM map viewer now has a separate **Display tools** panel. The host
remains authoritative for artwork scale, grid configuration, and visibility;
the native canvas provides only generic visual coordinates and local
previews for fictional artwork.

## Workflow

- **Grid / units** edits the accepted grid mode (none, square, hex), display
  flag, size and alignment in image pixels, orientation, existing calibrated
  unit conversion and host snapping preference. **Confirm change** invokes
  `map.configure` once; no local placement snapping or route adjudication is
  introduced. Accepted visible grids are drawn on the GM artwork, bounded to
  2,048 visual lines. Dense or numerically unrepresentable visual grids
  report a display limitation rather than block the renderer.
- **Calibrate artwork** chooses two actual reference points on the rendered
  artwork, a known reference distance and units. **Confirm change** invokes
  `map.calibrate`; the revised scale is adopted only from an exact
  authoritative acknowledgement.
- **Ruler (read only)** selects two artwork points and explicitly calls
  `map.measure` for the straight, unsnapped generic visual result. The
  returned label is a read-only host result, not a campaign mutation,
  workspace checkpoint, movement command or player publication.
- **Reveal fog brush** / **Conceal fog brush** stages a rectangular brush
  of 3.5% normalized artwork half-width/height, with at most 128 sampled
  rectangles. The renderer previews the staged local rectangles over the
  accepted GM-only translucent fog mask. A canceled, off-map, stale or
  oversized stroke cannot partially commit. **Confirm change** invokes
  `map.fog.paint` as one semantic history command. **Cancel** erases the
  draft without any host mutation; ordinary Save refuses to implicitly
  confirm the draft.
- **Show accepted fog overlay** is a local GM display toggle. The player
  renderer never receives the GM artwork, grid overlay, ruler, brush preview
  or fog-mask visualization itself. Only the existing typed redacted public
  projection enters the player window. Working visibility changes do not
  expose new artwork until the normal saved-only Presenter flow; a paused
  Live frame remains held even while a saved Next frame refreshes.

These tools remain separate from map metadata, pins and party authoring,
record lifecycle and Presenter navigation. Archived maps remain read-only.

## Guarding and verification

The native worker uses immutable typed submissions and validates the exact
whole-map acknowledgement and revision, including no-op responses and every
untouched raw field. Same-revision raw map readback must agree before replacing
the GM canvas. The core and native manifests enable exact JSON float roundtrip
so arbitrary normalized visual geometry survives both transport boundaries.

Rune drag scratch carries a unique full-width gesture identity across pointer
phases. Each tool captures map/campaign/revision/draft epoch and the exact
viewport/camera. Old drag IDs, changed view, cancellation and Stop cannot
submit or append to a newer local stroke. Lower-priority background heartbeat,
workspace scroll and camera checkpoints wait until an active pointer gesture
finishes; independent player Stop remains immediate. Uncertain host outcomes
remain fail-closed with no automatic retry.

Reproduce using a compatible headless host and Rune build with a graphics
adapter:

```sh
cargo build --locked -p campaign-cli
cargo build --locked --manifest-path apps/campaign-native/Cargo.toml --features development-fixture
python3 apps/campaign-native/scripts/verify-map-display-tools.py
```

The verifier creates disposable synthetic packages with a generated fictional
map, drives actual Rune pointer and keyboard input, commits square-grid and
nontrivial calibration settings, queries the read-only ruler, cancels a fog
stroke, refuses Save with an unconfirmed stroke, confirms a second bounded
stroke and saves. It observes the paused Next preview before/after Save,
captures the actual held and resumed independent player windows, and reopens
the package with a separate CLI process to check exact persisted settings,
conservative revealed/hidden terrain, unchanged raw authored records and public
raster pixel/marker differences. Host wire logs verify exactly one explicit
configuration, calibration, fog mutation and Save, and one read-only ruler
query. No original packages are used.

Real Rune evidence: [GM controls and grid](../apps/campaign-native/evidence/native-map-display-gm.png),
[held player output](../apps/campaign-native/evidence/native-map-display-held-player.png),
and [resumed player output](../apps/campaign-native/evidence/native-map-display-resumed-player.png).
Both locked default and development-fixture native test runs passed 127 tests;
strict all-targets Clippy and the existing map authoring GUI regression also passed.

## Limitations

The visual brush is deliberately bounded and currently uses a fixed normalized
brush size. Long strokes exceeding the sample limit cancel rather than
partially apply. Grid and controls are presented in the existing scrollable
map panel; compact layout/adjustable brush size and large-image memory and
visual-rendering performance remain further polish. The native ruler is
restricted to generic straight visual reference measurement; it does not
introduce traversal, combat, targeting or automatic rule calculations.
