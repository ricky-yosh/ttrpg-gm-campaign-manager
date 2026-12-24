# When would a fog mask beat JSON spans?

[Live map research](live-map-updates.md) · **Binary masks are candidates. Linux byte proxy only.** Start with [one JSON span list](../architecture/map-edits.md#preview-and-release). A contiguous half-map reveal used 3,641 bytes. Fragmentation made a smaller selection cost far more.

| One private GM request | Whole map | Changed cells | Changed spans | Packed selection in JSON |
| --- | ---: | ---: | ---: | ---: |
| One cell | 7,297 | 177 | 180 | 11,092 |
| Right half, 32,768 cells | 7,284 | 313,768 | 3,641 | 11,092 |
| Checkerboard, 16,384 cells | 227,883 | 156,968 | 222,503 | 11,092 |

Each column uses the same envelope, guards and LF. The first carries a complete resulting map with an image digest. The others carry only the edit. Adjacent spans merge in the half-map snapshot. Totals over 64 KiB would fail the [codec experiment](codec-wire.md#challenge-both-endpoints). The [beta uses different limits](../architecture/sync.md#large-replies). This measures no replies, journal, inverse, rendering, player frames, timing or power.

## Reproduce the size comparison

A disposable CPython 3.12.14 script used compact UTF-8 JSON with no spaces, plus one LF. Use this illustrative request, replacing only the final `runs` field for each column.

```json
{"jsonrpc":"2.0","id":"q1","method":"fog.edit","params":{"campaign":"c1","epoch":"e1","key":"k1","map":"m1","expected":{"geometry":"3","fog":"7"},"value":1,"runs":[[10,130,131]]}}
```

Start each trial with columns 0–127 revealed on a 256 × 256 raster. Reveal (row 10, column 130), all columns 128–255, or just the cells there with even row + column. Sort by row then column.

- `snapshot` contains `image` (64 lowercase a’s), `grid` `[0,0,8]`, `pins` `[["p0",0,0], …, ["p255",255,255]]`, `tokens` `[["t1",8,8]]` and `fog` (maximal revealed spans **after** editing).
- `cells` contains changed `[row,column]` pairs. `runs` contains maximal changed `[row,start,endExclusive]` spans.
- `mask` selects cells to set to the common `value`. Pack rows [high bit first](https://www.w3.org/TR/png-3/#7Scanline) with zero padding, 1 for change, 0 for untouched. [Padded Base64](https://www.rfc-editor.org/rfc/rfc4648.html#section-4) turns 8,192 bytes into 10,924 characters regardless of selection. Decoding each representation gave the same final cells.

## Adoption test

Only try a negotiated mask for dense, fragmented fog that repeatedly exceeds safe limits or misses the [Mac budgets](live-map-benchmark.md#decision-rule) in representative play. Keep sparse edits as spans. First pack the selection inside JSON. Reject unsupported versions, wrong geometry, length, invalid padding or excessive set bits. Require identical changed cells, canonical retry identity, complete reversal and safety checks. Measure journal and inverse sizes separately. A raw field removes 2,732 Base64 bytes before framing. Require evidence that this overhead itself matters before considering binary transport.

Next → [Stroke acceptance](../architecture/map-checks.md#owner-commands) · [Measurement](live-map-benchmark.md)
