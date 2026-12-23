# Session history trials

[History journeys](../../docs/architecture/journeys.md#j1-history-controls) · [Retention budgets](../../docs/architecture/history.md#retention-budgets)

Run from the repository root with the pinned Blood workspace and local campaign
binaries. Each case creates a fresh disposable campaign.

```sh
scripts/test.sh --trial history
BLOOD_NO_VERDICT_CACHE=1 BLOOD_JOBS=1 scripts/blood test --engine native --show-output pkg/engine/retention_tests.blood
```

The [process trial](../native/history.blood) uses `build/release/campaign`
and the inherited GM channel of `build/dev/campaign-lab-owner`. See the
[runner](../native/README.md) for alternate binary directories and the
per-run manifest with build hashes. `events.jsonl` records counters and
measured sizes. The owner test prints the group size, inverse size, cap
and receipt flag per case. Require a successful exit and every case before
crediting either run.

| Scope | Evidence |
| --- | --- |
| J1-H.1 | Reconnect through fresh CLI processes, preserve unrelated edits, reject overlapping Undo and Redo on separate fixtures. |
| J1-H.2–3 | Disconnect a watcher, clear Activity as the trusted GM, recover the hidden change through sync, Undo it, clear both stacks and retry before and after reopen. Compare data, receipts, map bytes, head, cutoff and stopped Presenter state. |
| J1-H.4 | One persistent CLI stream reaches 100/101 reversals, 500/501 Activity groups and 1,000/1,001 journal groups. Verify contiguous replay and explicit snapshot recovery. Native owner tests lower each byte cap separately to exactly two encoded note edits and add a third. |
| J1-H.5 | Native owner routing and bsqlite exercise one-byte-short budgets, independent expiry, `undoable`, exact and changed-key retries, reopen and a separate epoch restore. The tests set limits only on a disposable owner’s session. |

The byte trials bypass CLI transport. Check CLI display of an unavailable
reversal under [J2-S.1](../../docs/architecture/service-checks.md#contract-and-delivery).
Check final asset collection under [J1-S.7](../../docs/architecture/storage-checks.md#recovery-and-media).
GUI, player output and physical display behavior require separate trials.
