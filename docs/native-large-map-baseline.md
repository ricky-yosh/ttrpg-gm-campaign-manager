# Synthetic large-map headless baseline

This is an observational baseline for M10, **not** an agreed performance
budget, smooth native interaction evidence, or a release qualification.
No real-world map or real campaign is used. Generate the fixed synthetic atlas
and run the full private temporary-package journey through the ordinary local
CLI with:

```sh
CAMPAIGN_HOST=target/debug/campaign python scripts/benchmark-headless-map.py
```

Python 3.11+ and Pillow are test-only dependencies; assertions must be enabled.
The script emits JSON including executable SHA-256, fixture parameters, wall
time and response sizes. It creates and cleans only its own temporary package,
never accepts an existing campaign path, and launches fresh host processes.

## Fixture and evidence

- Synthetic opaque 4,096 × 3,072 non-square atlas, 148,912-byte patterned PNG,
  converted by `asset.prepareImage` and imported as an immutable image asset.
- 256 landmark pins, 32 explicitly public marker settings; both terrain and
  marker visibility must pass. Hex display grid, 40 repeated snap and
  256-waypoint geometry queries per method; each 255-segment result checked.
- Two independently explicit 128-rectangle fog reveal batches, left then
  right; 257-waypoint request rejected with identical campaign and history.
- The entire concealed half of the first actual WebP raster has the exact
  opaque fog color; no GM marker identities or private text are serialized.
- Pause retains the exact Live frame through the second fog edit and Save;
  Resume exposes the saved second half and 32 public markers. Fresh host opens
  the saved 256-pin atlas and exact stopped public checkpoint, Live endpoint
  remains null until deliberate activation.

## Observed Linux x86_64 wall-time baseline

Two real invocations on the shared cloud executor, with background work not
controlled. The default debug host was copied from the v24 migration build;
its exact executable SHA-256 was
`76f2af6770736b4cfc31b0c955a57338ba90da30682fc32c4f16fb4af790eb9a`.
The optimized host was the independently verified **historical** distribution
source `4606265caf565b13e3830faee5804d873547ebc6`, SHA-256
`f6dd6c3faeb2d909d31f7f801d3bffbd12312f9ef0863f622478d0a9773890e6`.
These observations are not a controlled A/B comparison of the same commit.

| Operation | Debug observed | Historical optimized observed |
| --- | ---: | ---: |
| Prepare image | 8.41 s | 0.95 s |
| Repeated snap, p95 | 0.26 ms | 1.13 ms |
| Repeated 256-waypoint measurement, p95 | 13.90 ms | 15.54 ms |
| Two fog edits, max | 9.80 ms | 19.00 ms |
| Save including relevant Presenter refresh, max | 23.13 s | 3.80 s |
| Presenter stage | 22.81 s | 5.59 s |
| Presenter play | 436.01 ms | 21.15 ms |
| Presenter resume | 22.78 s | 3.18 s |
| Fresh open | 3.22 s | 139.58 ms |
| Max child RSS (Linux `ru_maxrss`) | 358.7 MiB | 335.2 MiB |

Largest measurement response: 77,771 bytes; largest public Live response:
933,383 bytes. Full status/actions with both frames reached approximately
1.87 MB. Wall time includes JSON-RPC pipe encoding/decoding; p95 is a
nearest-rank statistic, not a guarantee. Single observations of stage/play/resume
are not distributions. RSS is the maximum child-process peak reported by the
OS, excluding Python's image/assertion memory. The patterned synthetic source
is intentionally compressible and does not establish worst-case diverse-photo
behavior.

## Remaining acceptance

Image conversion and especially full public-frame regeneration are measurable
multi-second operations even on the historical optimized host. Keep them off
the UI thread and verify responsive native input/Stop at representative loads;
do not treat the low read-query timings as renderer performance proof. The
closed budget and a same-revision optimized run, more diverse bounded images,
large native canvas movement/viewport/frame timing, memory on representative
Linux hardware, and physical projector tests remain release gates.
