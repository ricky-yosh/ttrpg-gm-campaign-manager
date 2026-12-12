# Latest local optimized Linux qualification (5a7f37e)

**Evidence scope:** staged release binaries from source `5a7f37e41d2bdc934b922e02f79aecc308e9c781` (x86_64-unknown-linux-gnu; locked offline optimized build; Cargo/rustc 1.100.1). Stage manifest SHA-256 `5d829e48f3cc76c1b1df61a85817f06bf8671f915df62fe69a8202af71e31445`. Exact CLI SHA-256 `7b87b81a2fca6b43184860cbb65d8ba7d39f3e6c7f11c56dbb3be2b775354a52`; GUI SHA-256 `cbcbea5546a24626d24b5870c750692f2db23cdc0166960c2e2a71329b915fc1`.

## Qualification result and correction

The initial optimized qualification aggregate is **exit 1**, because its `rich-nested` subtest invoked the staged release GUI with development-only `--script`/`--realtime` control arguments. The binary returned usage error (“Launch accepts one campaign folder … or --open PACKAGE.campaign”). This was a harness/mode mismatch; it is not evidence that the interactive nested-column workflow failed. Preserve this original result and disclose the mismatch.

The other **nine** focused stage runs exited 0: `stage-verify`, `lifecycle`, `quick-capture`, `directory-links`, `recovery`, `spotlight`, `large-aggregate`, `gm-thumbnails`, and `benchmark`. `stage-verify` separately confirmed packaged CLI synthetic save/close/reopen, actual isolated X11 packaged GUI startup/open and writer lock, sibling host launch trace, and ignored development fixture. These are targeted Linux evidence, not a complete qualification suite.

The nested-column journey was subsequently exercised separately through actual native X11/AT-SPI input, with no `--script` or `--realtime` flags. `/tmp/native-parity-final-stage/qualification/rich-nested-x11/report.json` is `passed: true`, hashes the same exact staged host/GUI binaries and stage manifest, records raw saved-data equality and exact undo/redo, and contains six screenshot hashes. Report SHA-256: `dff63ad0504a4d9b31d21dfc0097ef3327986ef3d00785ebcb29362c80602b56`; captured RPC wire SHA-256: `100a52b224e7559c816a4efa6c9bc44009577658af3ebc265286f42f9bf7dfef`. This is a separate corrected focused proof; it does not convert the original aggregate exit 1 into success.

A portable repository verifier (`verify-optimized-nested-columns-x11.py`)
subsequently passed the same exact stage at `/tmp/native-parity-final-stage/manager`,
including manifest hash above, complete paired wire receipts, exact one Session
Update and explicit Save, and independent raw campaign readback. Report SHA-256
`1328a576cc40e4d3058c4317297b2721008c82d31263175c91c51ae8201492b9`;
verifier SHA-256 `3cf635f8e2bb6388f3c4f5da7271d44bf23b67acf4d42ca57c606a9d31f27973`;
wire SHA-256 `4da38bdc2accdb3f09b39021496c590f2f524ed76b16dd0b072bf410f0032abd`.
Retained evidence `/tmp/native-parity-final-stage/optimized-nested-retest/evidence`.

## Benchmark (synthetic map-heavy package)

`benchmark/report.json` SHA-256: `69daa464d82a4d954e9f609da314d60b54b8022c845c0790f6a166ba5e7d7a00`. It names the exact staged CLI hash above and reports 11 map records and one asset. The full replies were about 142.76 MB. Compact replies were 2,134 bytes for `campaign.open`/`campaign.inspect` and 1,341 bytes for `map.list`.

| Method | Full wire / parse | Compact wire / parse |
| --- | ---: | ---: |
| `campaign.open` (one observation) | 781.22 ms / 325.38 ms | 131.99 ms / 0.07 ms |
| `campaign.inspect` (3-observation median) | 546.96 ms / 316.11 ms | 0.06 ms / 0.03 ms |
| `map.list` (3-observation median) | 799.34 ms / 422.75 ms | 0.04 ms / 0.01 ms |

The report scopes this to independent host processes and a synthetic package; open has one observation per mode, while inspect/map-list report warm medians. Timing depends on host load and disk/page cache. It is not a physical-hardware performance qualification.

## Remaining boundaries

The separately frozen 103-case registry (101 non-fixture and two fixture) was in progress at this stage snapshot and is now complete. Its [original aggregate and targeted dispositions](native-regression-dispositions.md#separately-frozen-4ae4bae-registry--completed-original-run-targeted-dispositions) are separate evidence from these staged `5a7f37e` results. Later same-column range work is not part of this frozen stage or its binary hashes. No full-parity, all-suite pass, macOS/Windows, physical hardware, owner-backup, or public-release claim follows from this proof. The stage remains marked `local-staging-only`.
