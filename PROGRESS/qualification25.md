# Which Blood 0.0.25 app boundaries ran on Linux?

[Progress](README.md) · [Exact toolchain and limits](blood25.md) · [Reproduction](../tests/native/README.md)

**Partial process evidence.** The first [build](blood25.md#first-build)
used matched `311fa55b` binaries on Debian 13 x86-64. Read
`dev-evidence/dec28/migrate1/integration` in order. For each ID below use
the manifest and events in `gm-upgrade/build/evidence/native/run-<ID>/`.
All inputs were disposable synthetic fixtures.

## Owner and ordinary CLI

- Q09, Q14, Q45. CLI discovery, edits and restore passed in `NWJt1nCm`.
  Recovery passed 34 cases including J1-S.6-restore in `SczgbmYP`.
  Debug passed 10 in `b2VRLN4i`. Collection, IPC, six vault and three
  storage checks passed. See [storage checks](../docs/architecture/storage-checks.md).
- Q05, Q10, Q56–57. Seven campaign, five history, eight proposal and ten
  audit cases passed. The [service run](../tests/native/map_art.blood)
  passed 12 in `FuvNWrvS`, including scoped Watermill map-art. Nine
  diagnostics passed in `R1Y2ylS9`. Check native focus, private comparison,
  consent and recovery separately.
- Q54–55. Seven media trials passed in `uCj2VDZr`. The additional storage,
  stream, terrain and reimport checks passed in `migrate1-extended.log`.
  The [full layer, stroke and player oracles](../docs/architecture/map-art-checks.md)
  and [shared editor paths](../docs/architecture/map-access.md) remain open.

## Transparent sources

For J1-S.10 and [J1-M.14](../docs/architecture/source-art.md#transparent-import-checks)
run `python3 -IB checks/alpha-v5.py /absolute/path/to/build/release` from
the private evidence root. Check the CLI and owner against `migrate1/binaries`.
Six RGBA8 vectors matched the independent canonical bytes, digest and
decoded export. The PNG had only IHDR, IDAT and IEND. Reimport preserved
identity. Opaque P6 stayed byte-identical and the generated grayscale
JPEG gave black P6. CLI replies omitted the source marker and fixture path.

Occupied targets and a 1 KiB file-size limit on the copy process gave
`storage.write_failed`, unchanged sources and no staging debris for
backup and restore. The exact failing system call is unknown. Restore
created a fresh epoch and rejected the old write. Re-export and reimport
preserved the baseline asset. Earlier probes raced owner shutdown and
observed a sidecar or `owner.busy`. Take the offline inventory only after
the owner releases its lock. See `alpha25-release{3,4,5,5b}.log`.
Verify visible import, scaling, compositing, revocation and the Mac separately.

## Publication and replay

- Q26, Q35, Q38, Q60–61. Reveal passed 62 in `VSEfICS8`. Render passed
  four in `HJfXcnff` and three with `--large` in `pheHEEfn`. Independent
  readback in `migrate1-readback.log` matched both 12,582,912-byte RGB
  planes, 128 chunks each, swaps, ACKs and final Blank. No physical credit.
- The [generated probe](../tests/verification/README.md#process-witness)
  refused an outdated injection point. `1180f0c3` targets the decoded
  frame after digest verification. With the same binaries, the updated
  harness passed 7/7 in `q9YQk6v3` and strict replay 7/7 in `SIeNp1Hu`.
  Keep the original and reduced tapes, actions, clean controls and traces.
  See `witness25-a{,-replay}.log`. This covers the planted Stage,
  one-pixel and retired-packet failures. General exploration stays open.

Next → [Visual comparisons](sea-glass25.md) · [Gates](../docs/architecture/gates.md)
