# Optimized Linux parity stage (95a53b9)

**Scope:** local synthetic engineering qualification of a clean locked/offline
release stage from immutable `95a53b90d4a5f0828fde48bc27a969f1c7bd33fc`
(`95a53b9`). The stage is `local-staging-only`, x86_64 Linux, release profile,
no default features and no opt-in development-diagnostics feature. It predates
later parity commits; it does not qualify current HEAD or public distribution.

Stage manifest SHA-256:
`d0ce82683df30d49378eb4de69ff1c8c658041876c3af9f430b86623e19cc207`.
Stage `SHA256SUMS` SHA-256:
`b856dd136991b5fc5255a74bbcd44aad9faf41784a4b6b82c9ffbdade8d83505`.
Packaged host SHA-256:
`d324d1e92ebbe2a3c5280e17c94670ad708585eba100c60457dc64c969354526`.
Packaged native SHA-256:
`839ffd9555b52831a0bf6fc351ac2fadc62f174738693d5d2f9741e67c7d0757`.
Both binaries match the manifest. Stage verification exited 0 and passed the
checksum/manifest audit, packaged CLI synthetic Save/Close/reopen, isolated X11
writer lock, traced exact sibling host launch and packaged startup with the
development fixture ignored. Startup log SHA-256:
`8585fcde0904a155976a9d6dd8a0a4fb8fc63fc1f0423e8a7e35c9d275393435`.

## Focused optimized checks

All checks below exited 0 except the first GM-thumbnail run. Its corrected
targeted rerun passed; the aggregate qualification remains **exit 1** because
the original failure is retained.

- **Passed on the stage pair:** lifecycle (`39594c8a…8911cf`), automatic
  recovery (`7bd947e8…6551b7`), temporary spotlight (`de1c71fd…f2bd1`), large
  aggregate transport (`cfad7f26…43f9c`), typed Item recovery
  (`2dd796b4…dc93`), note image/column widths (`8a92f7dd…a2ec9`), child
  Location (`0c15969d…128e0`), private artwork (`e7a92030…d6c`), Item catalog
  aggregate (`26b78730…10683`), benchmark (`85414f36…7bc12b`) and synthetic
  copy-only qualification (log/report `420e78ad…e2cd0b`). Full SHA-256 values
  and retained artifacts are under `/tmp/native-parity-release/qualification/`.
- **Large synthetic transport:** the separate full-fidelity compatibility
  query forms returned 142,763,845 bytes
  each for Open and Inspect; `map.list` returned 142,762,569 bytes, with 11 maps and one asset.
- **Loading benchmark:** full versus compact payload sizes were 142,757,377 vs
  2,130 bytes for Open/Inspect, and 142,756,134 vs 1,341 bytes for `map.list`.
  Observed wire times were Open 720.83 vs 132.46 ms (one observation), warm
  Inspect 953.40 vs 0.09 ms and `map.list` 709.24 vs 0.07 ms. These are a
  synthetic map-heavy workload and local timing observations, not portable
  performance budgets.
- **Synthetic copy-only check:** 8 source entries, schema version 30 and 4
  copied assets. Typed campaign, workspace and Presenter state digests matched
  through Save Copy, move and fresh reopen; the synthetic source tree remained
  unchanged. This checks typed semantic compatibility, not raw legacy rows or
  an owner campaign.
- **GM thumbnails:** the original staged run failed when an immediate
  read-only AT-SPI lookup hit `UnknownObject` during a view remount. The
  verifier was corrected to wait for the settled current tree; it does not
  repeat the UI action. The exact staged rerun passed 10 requests, with
  49,915–50,467-byte replies, four exact raster samples, identical held player
  pixels and unchanged source package. Corrected report SHA-256:
  `1ab776578f7417f4d8d76b5e766fa4219ae6876116bde9d293c0ba8d8938696d`. This
  targeted pass does not erase the original failure or change aggregate exit 1.

The staged proof uses private virtual X11 and synthetic data. It does not
establish a complete optimized regression, current-HEAD qualification, physical
projector/second-monitor or Wayland support, owner-backup compatibility, legal
redistribution/notice completeness, install/update policy, macOS/Windows
acceptance or release readiness. Keep those gates separate.
