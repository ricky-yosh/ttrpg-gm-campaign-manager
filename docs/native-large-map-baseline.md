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

## Lossless player-raster encoding effort follow-up

Player-map projection now first encodes its already-redacted, fully opaque
RGBA pixels with lossless WebP compression effort 20 instead of 100. An
otherwise successful output over the unchanged 10 MiB limit is dropped before
one lossless effort-100 retry on the identical redacted pixels. Empty output or
encoder/decoder error fails closed, never retries with or exposes original
image data. The output still has no forwarded source metadata, and the
checkpoint decoder's actual lossless, opaque raster validation is unchanged.
Fresh projections can have different encoded bytes; decoded pixels are exact,
and an existing saved or held frame is not re-encoded as part of checkpoint
loading.

To isolate the code change, we ran the same benchmark twice with optimized,
locked, offline general-purpose CLI builds (`--release --no-default-features`)
on the same Linux executor: the
historical distribution source above and an immutable archive of exactly that
source with **only** the `crates/campaign-media/src/redact.rs` change. Source
revision: `4606265caf565b13e3830faee5804d873547ebc6`. The changed source file
had SHA-256 `64cca0edf37f8c0a7a3dcc2d508f1a1c61d2e071e5706911bc4559392031d611`.
The baseline CLI SHA-256 was
`f6dd6c3faeb2d909d31f7f801d3bffbd12312f9ef0863f622478d0a9773890e6`;
the patched CLI SHA-256 was
`decdd0d4a619a252765bb57c69b9caa23f240529c64bebfe6d21348aa707e0bf`.
Both completed all fixture assertions, including exact held Pause, concealed
half raster, private field checks and fresh reopen.

| Operation | Effort 100 | Effort 20 + bounded fallback |
| --- | ---: | ---: |
| Stage | 3,149.74 ms | 1,881.60 ms |
| Resume | 3,206.61 ms | 1,974.96 ms |
| Save, maximum | 4,170.42 ms | 2,433.18 ms |
| Play | 16.57 ms | 24.28 ms |
| Public Live, median | 3.13 ms | 6.17 ms |
| Public Live, maximum reply | 933,383 B | 1,289,339 B |
| Stage, maximum reply | 1,826,525 B | 2,551,533 B |
| Max child RSS (Linux `ru_maxrss`) | 343,228 KiB | 279,660 KiB |

In this single pair, the three frame-generation-heavy operations improved by
roughly 38–42%, at the cost of a roughly 38% larger peak public Live reply.
This is a historical same-source comparison, not an optimized build of the
current migration branch or a controlled latency/memory experiment. Concurrent
load was not controlled; the increase in other observed reply timings and the
larger reply sizes matter as well. Do not infer a guaranteed speedup, memory
reduction or bounded render frame time.

A separate encoder-only release scratch probe with the same WebP/image
library versions verified complete RGBA equality on synthetic opaque
4,096 × 3,072 atlas patterns and a more diverse synthetic color pattern.
For the half-revealed atlas, effort 100 took 1,493.8 ms (7,776 B) and effort 20
478.6 ms (35,178 B). For the diverse half-revealed raster near the cap, these
were 3,528.8 ms (10,414,114 B) and 2,570.5 ms (10,410,698 B). The diverse
fully revealed raster exceeded 10 MiB at both effort levels. These raw
encoder probes exclude source conversion, JSON-RPC and storage, and do not
establish the performance of arbitrary source images.

Media tests verify actual decoded pixel equality and clean opaque lossless
WebP for both primary and real fallback encodes (using a smaller injected
test budget), explicit release of the oversized allocation before one retry,
and failure on either empty or unsuccessful retry. A varied RGBA fixture
checks transparent compositing and every concealed pixel, including identical
encoded bytes for otherwise different hidden terrain. A separate historical
CLI-to-patched-CLI synthetic checkpoint proof saved a paused Live/Next pair
with effort 100, reopened it with the new encoder, and verified byte-identical
saved Live and Next while the stopped public endpoint remained blank.

## Remaining acceptance

Image conversion and especially full public-frame regeneration are measurable
multi-second operations even on the historical optimized host. Keep them off
the UI thread and verify responsive native input/Stop at representative loads;
do not treat the low read-query timings as renderer performance proof. The
closed budget, a current-branch optimized run, more representative diverse
bounded images, large native canvas movement/viewport/frame timing, memory on representative
Linux hardware, and physical projector tests remain release gates.
