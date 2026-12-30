# What survives importing a transparent drawing?

[Architecture](README.md) · [Q09](matrix.md#q09) · [Q54](matrix.md#q54) · [Q55](matrix.md#q55) · [Scoped access](map-access.md) · [Source audit](../audit/maps.md)

**Accepted, qualification pending.** Keep PNG alpha through private import,
placement, painting, storage and reopen. The [importer](../../pkg/imageimport/load.blood)
preserves straight RGBA8 for supported PNGs. Existing canonical P6 stays opaque and byte-identical,
including previously flattened imports. Lost transparency requires explicit
reimport from the original, followed by explicit adoption per use.

## One immutable source

**Trial representation.** Alpha preservation, sanitized pixels and old
P6 compatibility are required. Qualify the following byte format and
[compositing rules](map-layers.md#draw-in-a-reproducible-order) on both targets.

1. Only the importing client opens a selected local file. Apply the same
   bounded decode and normalization in CLI and GUI. Preserve stored
   dimensions and orientation. Interpret RGB as sRGB and alpha as linear
   coverage. Use straight RGBA8 for supported PNG, including partial alpha.
   Reject unsupported precision instead of silently dropping alpha bits. Set RGB
   to zero wherever alpha is zero **before** hashing, caching or upload.
   Strip metadata, paths, filenames, profiles, thumbnails and trailing
   payloads. Reject ambiguous, malformed or unsupported encodings. Preserve
   the opaque JPEG-to-P6 and canonical P6 paths.
2. Hash canonical bytes with SHA-256. For RGBA include an unambiguous format
   and version tag, dimensions and tightly packed top-to-bottom RGBA rows
   in the identity. [CGMRGBA1](../../pkg/artwork/raster.blood) starts with the eight
   ASCII bytes `CGMRGBA1`, followed by width then height as unsigned 32-bit
   big-endian integers. Pixel bytes begin at byte offset 16. The owner independently verifies type, dimensions,
   checked length, zeroed hidden color and digest before durable installation.
   Reject malformed canonical uploads. Never accept an arbitrary PNG as
   already normalized or infer the format from the filename.
3. Deduplicate identical canonical bytes within the package only. Keep
   [independent IDs](map-assets.md#originals-and-placed-copies), immutable
   versions, provenance, use restrictions and permissions separately.
   A new reimport command creates a new version even on a byte hit. Its exact retry cannot. No implicit update
   to any placement, underlay, stroke, retained inverse or other campaign.
   Guard adoption and replacement against exact old and new versions.
4. Apply [format admission](migration.md#future-native-editing-data),
   [retention](history.md#old-map-images) and [scoped transfers](map-access.md).
   Validate required bytes on reopen and restore. Quarantine damage. Never
   downconvert silently for an old reader, export or transfer cap. Support an authorized lossless export or report unsupported. Label any
   explicit opaque derivative separately and leave its source untouched.

Keep the beta input bound of 64 MiB, 4096 pixels per side and 8,388,608
pixels. At that area RGBA8 needs 33,554,432 bytes **before** the header.
The [shared limit](../../pkg/contract/media.blood) is 33,554,448 bytes in
parts of up to 262,144 bytes, with up to 67,108,896 bytes reserved by pending
uploads across all connections. The [owner](../../pkg/engine/chunks.blood)
checks the complete digest and canonical pixels before installation.
Refuse excess work before allocation or mutation.
[Export](../../pkg/imageimport/export.blood) returns a metadata-free PNG for
CGMRGBA1 or the original P6 bytes. Validate package and wire admission,
backup, caches and measured budgets on both targets before qualification.

## Where alpha ends

Convert to linear light before premultiplication. Use the [same source-over rule](map-layers.md#draw-in-a-reproducible-order) for underlays, placements
and [texture samples](terrain.md#one-footprint-at-every-zoom). Keep alpha
through composition. A transparent texel leaves its destination alone.
GM preview may show a checkerboard. Never bake that preview into the asset.

Construct [public pixels](presenter.md#editable-maps) separately from
individually eligible versions over safe opaque ground. Exclude private
inputs before layout or sampling. Mask unknown ground and concealed pixels
opaquely or refuse. Deliver only approved flat pixels. Never send source
bytes, alpha planes, hidden colors, metadata or private caches. [Live Play](live-play.md)
can use only its pinned approved material. Imports and edits never update it.

## Transparent import checks

- **J1-M.14** [Partial Linux evidence](../../PROGRESS/overlap25.md). Reuse the [three-pixel PNG](../../pkg/imageimport/load_tests.blood)
  with RGBA samples `(21,13,5,0)`, `(255,0,0,128)`, `(8,6,4,255)`.
  Expect canonical pixel bytes `00000000 ff000080 080604ff`. With the
  `CGMRGBA1` header the SHA-256 is
  `33f3f922a67680e8f838cd80a1b4f98cce42851e5dc0f31511d07f0554f1cac1`.
  Check [all transfer entries](../../pkg/artwork/linear_tests.blood) against
  the direct sRGB equations rounded at 60 decimal digits. Compare
  independent encoding, digest and reopened bytes with CLI import on Linux
  and Mac and visible GM import on Mac. Vary metadata, compression and
  zero-alpha RGB. Require the same stored bytes with independent versions.
  Change partial alpha, visible color or dimensions and require distinct
  identity. Check existing P6 hashes, JPEG opacity and explicit reimport.
  - Compare an imported preview over opaque blue at native scale. Expect
    blue, RGB8 `(188,0,187)` and `(8,6,4)`. Confirm transparent edges do
    not expose hidden RGB while scaling. Compare reopened and restored copies.
  - Test exact and over-limit sizes, bad tags, lengths, hidden RGB,
    truncated chunks, corrupt media, interrupted installation, revoked
    reads, old writers and a lost adoption reply. Compare disk references,
    retained versions and receipts after recovery. No partial adoption or
    silent flattening. Record blocked runs until the format, transfer and
    [permission checks](map-access.md#scoped-map-checks) are implemented.

**Reuse the vector.** In additional [J3-M.3 and J3-M.4 runs](map-art-checks.md#player-pixels) place or paint it over eligible blue. Keep the original opaque oracles. At brush coverage 32768 the middle texel over blue gives linear RGBA16 `(16448,0,49087,65535)`. Vary private material under transparent pixels. Require identical public output and metadata, opaque fog and no delivery from private actions. Compare movement, erasure, Undo, Redo and reopen on each applicable path.

Next → [Backups](storage-checks.md#cli-artwork-and-backup) · [Layer and paint oracle](map-art-checks.md)
