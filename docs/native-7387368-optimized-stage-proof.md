# Optimized Linux stage qualification — 7387368

**Local engineering candidate only.** This clean optimized Linux stage completed all 20 focused qualification cases in one frozen run (aggregate exit 0). The separate 110-case frozen registry remains nonpassing; the separately frozen 113-case registry is complete but nonpassing (104 first-run passes). This stage predates the subsequent Session note-leaf recovery product change. It is not full feature parity, representative owner campaign compatibility, physical display verification, macOS/Windows qualification, distribution clearance, or release authorization.

## Exact stage and checks

- Source `73873680a3bac1415cc3ff6e9ee28548e0902a4c`, clean Git archive, x86_64-unknown-linux-gnu; Cargo/rustc 1.100.1, release, locked, offline, default features disabled, no additional features. Both package license metadata and supplied LICENSE are Apache-2.0.
- Staged `/tmp/native-parity-7387368-stage/manager`; campaign 37,010,664 bytes SHA-256 `81407c1add045586efe42cc2c4178544fd91972ea2bd00e86f99a0558df29205`; campaign-native 70,156,368 bytes SHA-256 `48c73e015b66eacf6b53ca714125b7dd6975b0b4a5574c542ce6944b41a330e3`.
- Manifest SHA-256 `4fd297a91105e3e96067a24ed938801cfa7a2cfaed04bd8a1e700f2bacaea750`; SHA256SUMS digest `6b27840270dddf31bbaa0f504230d20b95fd627e81503fbfb85c0f983126b06a`; build-evidence index `fffea4aeb9c60a4bd077a9ebdddf3a52bce2449433f6567cbc9e761b01fc58ff`. All staged checksums independently verified.
- Stage, schema, inventory, qualification aggregate and all 20 per-case markers exit 0. Actual packaged CLI Save/Close/Open, isolated X11 startup/open with writer lock, exact sibling host trace and ignored development fixture passed. Stage verification log `8585fcde0904a155976a9d6dd8a0a4fb8fc63fc1f0423e8a7e35c9d275393435`, startup PNG `cce37f8dde65dc9bda3a2d0df8e52433abaefe65ab4678ff8556b10f40937402`. CLI schema consumer checked 397 successful actual replies against all 142 advertised Draft 2020-12 schemas; log `866a22c847dbe32eeb4a3d304849476842bda3b21197d2ce19d9586ec8c442f7`.
- Qualification sequence SHA-256 `945bd684adf6c50f4639deeb52ab14bfee8b56a16b81676caf7508e1baddca00`, individual logs, exit markers and evidence under `qualification/`.

## Complete focused qualification

All 20 passed: packaged stage verification, lifecycle, Session Quick Capture recovery, directory links, recognized nested rich notes, direct and nested private column ranges, keyboard split retention, Session beat-title recovery, canonical H2 and H1/H3 continuous editing, automatic recovery, note-image spotlight, large campaign transport, GM thumbnails, multi-point ruler, Thread player reminder recovery, selected map Location, passive Presenter workspace heartbeat guard, and loading benchmark. The actual journeys and exact semantic, privacy, storage and rendering assertions apply only to their named synthetic scopes.

## Loading benchmark

The exact optimized CLI used one synthetic package of 11 maps referencing one asset. The benchmark retains full and compact transport paths with data validation. Wire payload and timings are:

| Method | Full bytes | Compact bytes | Full wire ms | Compact wire ms | Samples per mode |
|---|---:|---:|---:|---:|---:|
| campaign.open | 142,757,383 | 2,136 | 673.29 | 161.90 | 1 |
| campaign.inspect | 142,757,383 | 2,136 | 532.44 | 0.08 | 3 |
| map.list | 142,756,134 | 1,341 | 541.34 | 0.06 | 3 |

The reported values are medians except the single Open observation. Report SHA-256 `826b7204d1402c878e1e0a3a370aa061a52ba459b003377c8cf9d13ec80623f8`; exact host hash remained identical before seeding, after seed, and around both benchmark modes. This is strong evidence for removing repeated large media payloads on the measured read path, not a general latency or physical-device guarantee.

## Remaining gates

The exact stage manifest says local-staging-only; build evidence is local-review-only. The inventory is not proof of linked/shipped dependencies or legal clearance (see [notice/source triage](linux-notice-triage.md)). Independent review confirmed the exact candidate identities, checksums, 20 passing markers, schema and benchmark metrics, and the limited scope. The [frozen 110-case aggregate](native-regression-dispositions.md#separately-frozen-21b9b7f-110-case-registry--targeted-dispositions) remains immutable and nonpassing, with separate targeted retests. The separate exact 113-case registry for 7387368 is [complete and nonpassing](native-regression-dispositions.md#separately-frozen-7387368-113-case-registry--in-progress-targeted-dispositions), with 104 original passes and nine failures. The later Session note-leaf recovery has its own [individual exact debug proof](native-session-note-leaf-recovery-proof.md) and will need subsequent optimized qualification. Real backed-up owner copies, physical projector/monitor, macOS and Windows, distribution notices/source/redistribution, signing/install/update, puzzle runtime and remaining documented parity requirements are not cleared. Preserve React/Tauri and original campaign data.
