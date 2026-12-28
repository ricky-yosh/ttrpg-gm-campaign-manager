# Which change does the header reverse?

[Progress](README.md) · [Q10](queue.md#q10) · [J1-G.5](../docs/architecture/journeys.md#j1-mac-editing)

**A newer head stopped all four stale confirmations.** The mounted
[window](../tests/gm/reversals.blood) sent the reviewed request before
consuming the next hint. The [owner trial](../tests/native/reversals.blood)
compared logical state before and after each refusal.

- Keep Night watch dirty. Cancel Undo and Redo independently. Neither
  cancellation writes. An intervening CLI edit to an unrelated row or
  the reviewed row leaves the new head intact at 3, 4, 6 and 7.
- Review again. Undo at 5 and 8 and Redo at 9 each add one GM group.
  The Redo review identifies the actual Undo at 5 or 8. Ordinary receipt
  reads fail. Reopen at 9 with empty stacks. The draft stayed in the
  editor during the races and was never saved.

## Repeat on a synthetic campaign

Use Blood 0.0.25, Debian 13 x86-64, [matched products](joined25.md#build-identity)
and adapter `6f5ff772`. Run `scripts/test.sh --trial gm-offscreen
--case history-window --case linked-save --case record-review`.

All three passed (`gm-qual25/build/evidence/native/run-S5H9sU35`).
See `dec28/studio/history-window25-` logs. `proof2` matched the dirty
build to 285 source hashes, six binaries, driver, release manifest,
688 events and 60 PNGs. All 19 header frames kept one draft and the
same field with caret and anchor at 15. `driver2` passed 10/10.

The visible route refused Linux. On an awake Mac repeat with
`--trial gm-visible --case history-window`. Check [Plans](../docs/architecture/history.md#which-reversal-does-the-gm-confirm)
and cleared stacks separately. These runs started with the player stopped.
