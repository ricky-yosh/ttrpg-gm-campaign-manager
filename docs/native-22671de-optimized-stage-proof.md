# 22671de optimized candidate — independent stage audit

**Disposition: approve the local optimized staging/packaged-startup
qualification, not a final public release.** Source-only evidence review
and independent hash checks; no test rerun or original package access.

Exact source `22671de5f3e28ce58dd4b616777c0f3f9c82a3ce`; the frozen
checkout and source.commit agree and its Git status is clean. Staging
built from immutable Git archive, Rust/Cargo 1.100.1, x86_64 Linux GNU,
release profile, locked/offline, no default features and no feature
additions. The two recorded Cargo argument lists explicitly select only
`campaign-cli --bin campaign` and `--bin campaign-native`, respectively.
No legacy app, campaign data, debug CLI, development fixture or debug
replay binary is included in the stage. Build log records optimized
headless 5m52s and native 11m53s; these are build observations, not
application performance measures.

Artifact: `/tmp/native-parity-final-candidate/manager`. Independently
checked exact six regular filenames and manifest executable modes/byte
lengths, all stage and separate build-evidence checksum entries, matching
build/manifest/ELF executable identity, both source lockfile hashes and
verbatim Apache-2.0 LICENSE from the pinned Git revision. No discrepancy.

| Evidence | SHA-256 |
| --- | --- |
| campaign (36,963,968 bytes) | `586b3fa090f6dd42223746cca044489c352e64c72564b99a73259d3a4b2b5e24` |
| campaign-native (70,700,656 bytes) | `682b63b9d2f2dfbb7849d196203a08bb46b6e82301b440f297383b625a7608a4` |
| manager/manifest.json | `0f82dfc4c360cb01b2159e7a3470ad18e54343ade25df7eee2d820673f57100c` |
| manager/SHA256SUMS | `53ad65673af0df4acefc553e61399465199117943086103a1227ca341214518d` |
| build-evidence/evidence.json | `a9313954a3cbd41b3577a0393c2c028cb9724347e7ee84df99306f048093fb2b` |
| build-evidence/SHA256SUMS | `cb388faf3dddfa9884c313f3d4ed17167d7eb8e0713ee13a1d732215ab6ad865` |
| stage.log | `f88b472bf81872d570808baae5304ad324bf0f628c962b4c2e4cc4813752975a` |
| schema.log | `c7196abc9c88890026beb68b6d70fdd2528295b7f82a1a4957524ddb3e6427cf` |
| qualification.log | `8585fcde0904a155976a9d6dd8a0a4fb8fc63fc1f0423e8a7e35c9d275393435` |
| qualification/startup.png | `dca6886460661e1cbbe8236cedab478b2000ea2e1a0f2e9799998823ad9aade9` |
| qualification/startup-execve.log | `67e1692452283e7c1fc27ee83a00e27b1fe1f515964b084f97925b86c0a053f4` |
| source headless Cargo.lock | `9882f6a3227bf875ca0c0278cccdec8da20017793550f713c54a68e713efb94f` |
| source native Cargo.lock | `0062f6b83d44782530eda944fe8a9b7f79c36d28882395583e6c923ed37ca36c` |
| source/staged LICENSE | `c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4` |

Exit markers stage/schema/qualification all 0. Actual packaged host
schema consumer validated **398 successful replies against all 142
advertised Draft 2020-12 schemas**. Packaging verifier passed synthetic
CLI Save/Close/reopen, actual isolated X11 GM startup/Open holding the
exact package writer lock (second host busy; reopened after owned shutdown),
no development fixture created and the exact sibling launch. Inspection
of strace shows one `execve` of staged `campaign-native` followed by
one staged sibling `campaign serve`; cleanup signals recorded are the
verifier's owned shutdown, not a normal-close UI behavior proof. Actual
1280×900 screenshot visually confirms Packaged startup (synthetic),
exact synthetic package path, Synthetic witness roster, GM directories,
workspace/lifecycle and stopped Presenter status. Separate qualification
profile HOME/XDG isolation recorded by orchestrator; startup log empty.

The compiled input/ELF evidence records local Cargo build inputs and link
requests, not exact shipped dependencies, embedded assets, dynamically
loaded host libraries, notice clearance or legal review. Preserve that
distinction. This exact optimized stage supersedes 10787c1 only for its
specific stage/packaged-startup/schema scope, not retroactively for
historical focused GUI or broad regression results. Dedicated nonshipping
debug-replay/fixture builds and the **133-case frozen registry are still
pending** at this audit. No new whole-current regression, performance
budget, physical/projector, owner-copy, installation/association,
third-party distribution, or later Windows/macOS qualification claimed.

## Separate development profiles and compact-loading benchmark

The first guarded qualification chain retained a nonzero outcome: the
development-fixture Cargo build completed, but its post-completion reserve
check reported 1,542,156,288 available bytes, below the unchanged 1.5 GiB
threshold (fixture-build exit75, binaries/build qualification exit1).
No registry case ran. After lossless archival of inactive historical
generated executable artifacts, the exact same locked feature build was
repeated under the same guard, without source or fixture binary changes.
The successful retry verified the exact pre/post fixture executable hash,
separate pairs, cleanup and unchanged frozen checkout. The first failed
chain's independent markers remain intact.

| Nonshipping profile | Host SHA-256 | Native SHA-256 |
| --- | --- | --- |
| Debug replay (default-off) | `586b3fa090f6dd42223746cca044489c352e64c72564b99a73259d3a4b2b5e24` | `74ada87303c6597b97d32080ce6ad53d59708f1c8c0bb65b9bcfd19b8bd45929` |
| Development fixture | `586b3fa090f6dd42223746cca044489c352e64c72564b99a73259d3a4b2b5e24` | `60cd6cdd2f88b2efa4792f0590e6485000facb50f81e89cdb53e94a48da4ec05` |

The exact release host also passed the synthetic eleven-map/one-managed-asset
compact-loading benchmark. Both independent full/compact host processes
retain the same asset identity, full image read on demand, exact compact
map summaries and stopped/null presentation. Benchmark report
`f59718e5608d8de2f39818ef48700adbff3a05c837fe0446ad18d27a2396f2ee`,
`/tmp/native-parity-final-candidate/loading-benchmark/report.json`.

| Typed method | Full/compact response bytes | Full/compact observed wire ms |
| --- | --- | --- |
| campaign.open | 142,757,379 / 2,132 | 806.77 / 87.33 |
| campaign.inspect | 142,757,379 / 2,132 | 480.61 / 0.09 |
| map.list | 142,756,134 / 1,341 | 495.45 / 0.12 |

Open is one independent observation per mode, Inspect/map.list are three
warm observations per mode (medians); timing depends on host and disk/page
cache. Response sizes and functional assertions pass; this is not a
supported-hardware FPS, memory, or sustained latency budget qualification.
Retry binaries/build qualification/benchmark exit0. The frozen 133-case
registry remains a separate gate, not part of this bounded stage claim.
