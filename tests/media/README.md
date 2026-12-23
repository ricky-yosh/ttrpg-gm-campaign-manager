# Media transfer and retention trials

[Storage checks](../../docs/architecture/storage-checks.md#recovery-and-media) · [Old map images](../../docs/architecture/history.md#old-map-images)

Run from the repository root on Linux or macOS with the pinned compiler and
the local CLI, owner and lab owner. The lab uses inherited GM control and an
ordered test receiver. The trial closes the Debug channel without using it.

```sh
BLOOD_NO_VERDICT_CACHE=1 BLOOD_JOBS=1 scripts/blood test --engine native pkg/engine/chunks_tests.blood
python3 tests/media/trial.py
```

Use `--release DIR` for the directory containing `campaign` and `campaign-owner`
and `--dev DIR` for `campaign-lab-owner`. The default directories are
`build/release` and `build/dev`. Record the actual build profile separately.
Each case creates its own disposable package.

- Transfer a 4096 × 2048 P6 image in 97 chunks. Reject malformed, oversized,
  reordered and cross-connection requests. Compare every byte and verify
  that no campaign revision changed.
- For J1-S.7, replace a map with readers open, with stale staged artwork,
  and after a backup. Check each collection against the actual file hashes.
  Verify that the old digest remains in Activity after the last required
  reference goes away. Check the replacement, receipt and Activity on reopen.
- The backup case briefly stops its own child during staging to test lock
  exclusion in both directions. Missing that interval fails the run.

Require exit zero and four passing cases in `build/evidence/media/trial.json`.
It records binary and harness hashes, platform, call order, outcomes,
inventories and receipts. The headless receiver cannot qualify a physical
projector or real GUI.
