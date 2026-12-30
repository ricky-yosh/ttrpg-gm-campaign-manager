# Does a saved stroke match the brush?

[Progress](README.md) · [Q55](../docs/architecture/matrix.md#q55) · [J1-M.12–13](../docs/architecture/map-art-checks.md#stroke-oracle)

**Both saved tiles match the independent raster.** Repeat the
[Watermill test](../tests/native/stroke_pixels.blood) with a fresh synthetic
package, [matched products](joined25.md) and Blood 0.0.25 on Debian 13 x86-64.

    scripts/test.sh --trial service --case stroke-pixels
    scripts/test.sh --trial service

The [ordinary CLI](../tests/native/map_art.blood) paints a 256 × 128 map.
Check the full big-endian RGBA16 samples using distance to the segment
and a three-color strip. A retrace matches a single pass. A second
stroke raises half coverage from 32768 to 49152. Test the hard edge,
complete erasure, Paint and Erase over blue, both leaves and cold reopen.

Only GM data can fetch the tiles. For each stroke, Undo and Redo,
check the bytes against the resulting row or require denial for a
removed tile. The test initially read a missing key after clearing
both tiles (`c91e34ef`). It now requires both to be absent.

## Recorded results

Keep `dec28/studio/stroke-bytes25-` logs and `gm-qual25/build/evidence/native`.

- `first2` passed in `run-3Ce2YVwi` at `a7f44410`. `mill1` passed both
  cases in `run-33Y8J6RG`. `service1` passed all 13 in `run-3VVozvWE`.
  `raw3` matched 85 test source hashes to `a7f44410`, the driver, six
  binaries, release manifest and 10,607 events. The external decimal
  check reproduced 20 tile digests from 327,680 texels. All 54 ordinary
  tile requests in this case failed closed.
- `driver1` passed 10 tests. `native2` passed 27 selected tests at
  `c774cfc8`. The [batching check](../pkg/artwork/terrain_tests.blood)
  varies input boundaries on both tiles and compares both successive
  blends against separate full strokes.

The two map cases passed again with the [reading page](session-page25.md)
at `51af9f6a`. See `gm-window25/build/evidence/native/run-RMnB2bHv`,
`join1` and `join-proof1`. All 6,645 events, source and product hashes,
tile digests and permission counts matched the archive checks.

Check [delivery](seam25.md) separately. Repeat the oracle on Mac.
Check [J1-M.13](brush-copy25.md) for a second campaign, texture
replacement, an unrelated note and remaining recovery and access cases.
