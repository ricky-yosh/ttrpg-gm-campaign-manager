# What passed on the joined 0.0.25 build?

[Progress](README.md) · [Compiler inputs](blood25.md) · [Initial qualification](qualification25.md) · [Queue](queue.md)

**Linux headless only.** `26fee729725a9908777051b69e3706c1ec8b343e`
includes [Records and window work](windows25.md). Later changes to pickers
and probes require their own runs. See `dev-evidence/dec28/` beside
the checkout. Use the [repository commands](../docs/builds.md#reproduce-the-checks)
with disposable synthetic fixtures. Keep [native and physical gates](../docs/architecture/gates.md)
open.

## Debian 13

`joined25/status` records every exit code. Both offline locks matched.
`scripts/test.sh` passed 459 app and 10 external driver tests.
`scripts/verify-models.sh` passed 7 tests. Both builds used
`BLOOD_JOBS=1`. See `combined.bash` and `noble/suite.bash` for the
environment and exact commands. The [integration run](../scripts/trial.sh) passed
192 process cases across 20 invocations, including the large render
repeat. Count the six IPC and six generated-driver tests and the four
extended storage and engine checks separately. Smoke repeats 13 cases.

### Evidence by requirement

Use the manifest and trace under `gm-join25/build/evidence/native/`
for each run. `joined25/integration` indexes them all.

- Q09. Recovery `run-fJXIGYIm` passed all 34 cases,
  including J1-S.6-restore. See `run-erptQKMB` for media. The [release CLI](../cmd/campaign/README.md)
  passed six PNG vectors, P6 preservation, explicit reimport, export and
  restart checks in `alpha-joined25.log`.
- Q14, Q54–55. `run-wObyhSOR` on Debian and `run-M635wn82` on Ubuntu
  passed `service access` and [`service map-art`](../tests/native/map_art.blood).
  They exercise Watermill layer order, scoped callers, stale strokes,
  repaint and erase. The [large terrain fill](../pkg/engine/terrain_fill_tests.blood)
  ran separately. The native editor and projector still need comparison.
- Q26, Q35, Q38, Q60–61. `run-0qs9P2gO` passed 62 reveal cases.
  [Portrait](../tests/native/portrait.blood) in `run-Zt7hlh1O` covers
  J3-V.6 image-only, name and alias, stale review and return at the
  receiver. It cannot establish Escape, visible focus or a physical cut.
  `joined25-readback.log` checks both 2048² RGB planes in
  `run-WEryPsGD`. Each has 128 ordered chunks and 12,582,912 RGB
  bytes. Two swaps, four acknowledgements and the final blank matched.
  This was a shared host. [Timing and physical checks](../docs/architecture/live-checks.md) remain separate.
- Q27–28. `run-qbtNkaIp` passed seven generated process cases. Strict
  replay into `run-XD4lzQKW` passed the same seven. Keep `joined25-traces.log`
  and both input, manifest and event files. Scheduled cases leave general
  interleaving coverage open.
- Q45–48. See `run-DaylCLgE` for diagnostics and `run-DrzYGOOP` for
  Debug. `joined25/{package,verify}` records the unsigned headless archive,
  checksum and checks of the extracted CLI and owner.

## Ubuntu 24.04.5

The same x86-64-v3 checks passed in a network-isolated guest, including
459 app, 10 driver, 7 model and 192 process cases, smoke and extraction.
Use `noble/qualified/joined25/status` and its sibling logs. Recovery
`run-IdX0QKqE`, reveal `run-eDfI8Q1x`, portraits `run-LRfoE99f` and
large render `run-oJ0qC2JK` are under `noble/qualified/evidence/native/`.
The guest shares the host kernel. Neither run measures a Mac.

The first guest stored synthetic fixtures on `tmpfs`. The
[storage guard](../pkg/vault/posix.c) refused that filesystem.
`ubuntu/storage-difference.log` compares the same binary on both mounts.
The second run used a disk-backed working directory and installed the
missing `file` utility only in the guest. Neither permissions nor trial
deadlines changed.

## Build identity

Both release manifests identify build `81286858` with Blood 0.0.25
store `e480e909`. Match artifacts to the individual run. The archive
SHA-256 starts `b5469e53` on Debian and `c044331a` on Ubuntu.
`joined25-verify.log` checks the ordered integration case lists,
manifests, traces and binaries for both runs. It covers smoke separately.
`noble/qualified/guest.tgz` retains the guest artifacts. See
`noble/qualified/archive-contents.sha256` for full digests.

Next → [Private editing](windows25.md) · [Headless process scope](../tests/native/README.md)
