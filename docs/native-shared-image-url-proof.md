# Share immutable typed image URLs across independent campaign snapshots

The compact `campaign.open` response already avoids repeated inline media in
routine native discovery. It still loads and validates the complete campaign
and creates a separate saved snapshot. Previously that `Campaign::clone`
allocated a second large String for every typed image URL, even when the saved
and working record had identical media.

The private core `SharedImageUrl(Arc<String>)` lets clones share immutable
String payloads while retaining independent complete campaign graphs. Conversion
from an owned `String` moves the existing buffer into the Arc instead of copying
its bytes. Replacing a URL assigns a new immutable value and cannot mutate the
saved snapshot. This is private to typed `NpcImage` fields, including map art;
no public Rust field, JSON string, package format, image validation or Player
projection contract changes. The small Arc header/allocation can add overhead
for short URLs. This does not deduplicate separate URL allocations within the
freshly loaded Campaign, share arbitrary note `Value` image strings, implement
lazy package media, or remove the full validation/hydration cost.

## Verification

The exact isolated source completed:

- Five focused tests, including pointer sharing, independent replacement,
  retained String buffer pointer, exact JSON/string schema, real Turso
  save/fresh load and typed map read, and Player image projection.
- Locked all-feature headless workspace: 332 tests passed (233 core, 70 public
  CLI journeys, 23 media, and six other checks), strict all-target/all-feature
  Clippy and formatting passed; locked default-off debug and clean optimized
  Linux headless builds passed.
- Full optimized baseline/candidate `system.describe` results are exactly equal,
  including all 142 output schemas. Canonical describe SHA-256
  `df3e9862749aa20849185f097b8eb2c642c7d6f8b48f1525f4944773e5e4047e`.
- Preserved compile corrections only adapt private typed URL call sites.
  The added map asset test initially compared noncanonical raw input to the
  canonical defaulted map; the corrected fixture canonicalizes only that new
  map before retaining exact whole-campaign round-trip equality. No original
  assertions were relaxed. Independent source review approved.

## Controlled synthetic Linux benchmark

The baseline is the earlier [clean optimized frozen 81298de host](native-81298de-optimized-stage-proof.md),
whose headless source/lock are unchanged at the isolated patch base. The new
candidate was built clean with the same locked default-off release profile and
native target. Exact host SHA-256:

- Baseline: `0ee6d5705d9e8b1e550995e8f7d30f55f04786e710cbe472b0020029d91779ed`
- Candidate: `115cff5a0e224da6478324e3e3388ebd7b49f676d21a5cd4d4e4554dc733d770`

One baseline host generates a fresh synthetic campaign with 11 maps referencing
one deterministic 1800×1800 lossless PNG (approximately 142 MB total hydrated
inline URL strings). Six independent processes open byte-verified disposable
copies, alternating baseline/candidate order across three pairs. Linux child
`/proc/PID/status` VmRSS and VmHWM are read immediately after the compact Open
response, before any full map reads. The compact response is compared exactly
apart from the disposable package path; all 11 full map records and image URLs,
map summary response and null Live output match in every run. The source
package is rehashed and never reopened; database, WAL, lock and asset bytes
remain unchanged. No owner package is used.

| Trial | Baseline Open ms | Candidate Open ms | Baseline RSS KiB | Candidate RSS KiB |
| --- | ---: | ---: | ---: | ---: |
| 1 | 128.06 | 107.56 | 299,296 | 160,732 |
| 2 (candidate first) | 171.56 | 93.48 | 299,644 | 162,620 |
| 3 | 137.38 | 680.83 | 299,376 | 160,908 |
| Median | 137.38 | 107.56 | 299,376 | 160,908 |

Observed median retained RSS and high-water values both decreased by 138,468
KiB (46.25%, about 135 MiB). Median wire observation decreased 21.71%, but one
candidate trial was slower (680.83 ms), so this is **not** a general latency
promise or portable release budget. VmRSS/VmHWM are process-wide Linux
observations, not an allocation profiler or guarantees for other campaign
shapes/hardware. The deterministic pointer-sharing tests establish the specific
clone allocation constraint even if later timing varies.

Benchmark report `/tmp/native-parity-image-arc-v2/benchmark-evidence/report.json`
SHA-256 `7acb7f08318170b72785ef341c2f491ccf2781686b3e67c3423936d4b71693de`;
verifier SHA-256 `be2e40463347e7be4327c935e5c61173ddd56e5df98da2992f93443ab78b5b54`.
The harness caps each wire operation and uses only fresh private synthetic
packages. Reproduce on Linux with two exact optimized headless executables:

```sh
python3 scripts/benchmark-image-snapshot-memory.py /baseline/campaign /candidate/campaign \
  /new/disposable/evidence --seed-helper scripts/benchmark-campaign-loading.py
```

A full native release candidate, broader image-bearing campaign compatibility,
physical projector/hardware qualification and remaining source notice/distribution
review remain separate. This is a bounded headless representation optimization.
