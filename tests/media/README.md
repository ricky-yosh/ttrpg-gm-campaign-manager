# Media transfer and retention trials

[Storage checks](../../docs/architecture/storage-checks.md#recovery-and-media) · [Old map images](../../docs/architecture/history.md#old-map-images)

Run from the repository root on Linux or macOS with the pinned compiler and
[matching builds](../../docs/builds.md#build-and-run) of the CLI, owner and lab owner.
The lab uses inherited GM control and an ordered test receiver. The trial
closes the Debug channel without using it.

```sh
BLOOD_JOBS=1 scripts/test.sh pkg/engine/chunks_tests.blood
scripts/test.sh --trial media
```

The [process trial](../native/media.blood) uses `build/release` and `build/dev`.
See the [runner](../native/README.md) for alternate binary directories.
Each case creates its own disposable package.
The remaining [Python helpers](trial.py) support the [Mac incident comparison](../native/mac-comparison.md).

- Use `--case asset-uses` to [reopen independent placements](../../PROGRESS/asset-uses26.md)
  after transfer, hide, reversals, detachment and collection in two disposable campaigns.
- Transfer a 4096 × 2048 P6 image in 97 chunks. Reject malformed, oversized,
  reordered and cross-connection requests. Compare every byte and verify
  that no campaign revision changed.
- For J1-S.10 and J1-M.14, import and attach separate synthetic PNG, JPEG
  and P6 fixtures with the release CLI. Check canonical bytes, permissions,
  export, occupied names, reopening and backup. Verify the restored map
  and file in a fresh epoch and refuse a write bound to the original.
  [Repeat failed copies](../../PROGRESS/overlap25.md#refuse-a-copy-and-retry)
  before each success. Keep a neighboring private stage intact.
- In [alpha-overlap](../native/overlap.blood), import two translucent
  drawings through scoped CLI grants. Check [exact RGB planes](../../PROGRESS/overlap25.md)
  with private artwork above and below. Repeat after restart and restore.
- For J1-S.7, replace a map with readers open, with stale staged artwork,
  and after a backup. Check each collection against the actual file hashes.
  Verify that the old digest remains in Activity after the last required
  reference goes away. Check the replacement, receipt and Activity on reopen.
- The backup case briefly stops its own child during staging to test lock
  exclusion in both directions. Missing that interval fails the run.

Require exit zero and eight passing cases in the [run manifest](../native/README.md#evidence).
Check the binary and harness hashes, platform and outcomes there.
The event trace records inventories and receipts. The headless receiver
cannot qualify a physical projector or real GUI.
