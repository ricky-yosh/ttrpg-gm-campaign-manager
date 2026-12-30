# Can a failed cleanup remove artwork?

[Progress](README.md) · [Q09](queue.md#q09) · [J1-G.6](../docs/architecture/journeys.md#j1-mac-editing)

**Yes.** The [GM window](../tests/gm/artwork.blood) warned that some
artwork might already be gone. The [driver](../tests/native/artwork_settings.blood)
found the unused file gone and the map image intact.

- Start two disposable campaigns, each with a synthetic 4×4 P6 image
  referenced by a map and a released 2×2 upload. Cancel removal in
  Settings. Open it again, then rename an item through the ordinary CLI.
  The stale confirmation disappears. Both files survive both checks.
- Confirm again. The release owner reports one removal. The separate
  [lab fault](../tests/vault/faults.c) fails directory sync after unlink.
  It reports an unconfirmed outcome. Neither path changes the saved rows,
  revision, Activity or stacks. Read the retained bytes through the normal
  CLI and recheck inventory, bytes and state after release reopen at 2.
  The new session has empty reversal stacks.

## Repeat

Blood 0.0.25, Debian 13 x86-64, [matched products](joined25.md#build-identity)
and adapter `2d8ed8dc`. Run `scripts/test.sh --trial gm-offscreen
--case artwork-clean --case artwork-loss`. Both passed in
`gm-flow25/build/evidence/native/run-Kwyj4QwU`. See `dec28/studio/` logs
`media-settings25-{run1,proof1,driver1}`. Proof matched 297 source files,
seven binaries, driver, release manifest, 269 events, 32 interactions and
12 PNGs. Driver checks passed 10/10.

Repeat on an awake Mac using `--trial gm-visible` and both cases. Linux
refused the visible route. The player was stopped. See the separate
[media holds](../docs/architecture/storage-checks.md#recovery-and-media)
and [paused receiver and diagnostics](../tests/native/collection.blood)
checks for wider coverage.
