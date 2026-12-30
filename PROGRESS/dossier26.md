# What has been checked for Sea Glass and statblocks?

[Progress](README.md) · [Q05](queue.md#q05) · [Q58](queue.md#q58) · [Field sets](../docs/architecture/statblocks.md) · [Before and after](controls26.md)

**Private editing and reopen ran on Linux with disposable fixtures. Mac visual and physical acceptance remain open.** Base `732db88`, Debian 13 x86-64-v3, Blood 0.0.26 (`9278c48e`, store `33f2e756`) and [locked packages](../package.lock) from `5e39bf1d`. The [private packet](controls26.md#retained-private-evidence) contains the rendered comparisons.

## Creature and encounter checks

| Revision and command | Evidence and limits |
| --- | --- |
| `5023be1` · `scripts/test.sh pkg/gmforms` | 106/106. Sparse and long fields, parked drafts, conflict, Cancel, repeated NPCs and separate current values. |
| `b7b6b59` · `scripts/test.sh` | 478/478 app, 11/11 driver, 2/2 planner. Linux excludes UI packages. [Owner tests](../pkg/engine/statblock_tests.blood) cover Undo, Redo, reopen, older free-form values, scoped history and exact receiver card pixels. |
| `b7b6b59` · `scripts/verify-models.sh` | 8/8 Presenter models. |
| `fab9278` · `scripts/test.sh pkg/desktop/token_inspect_tests.blood` | 2/2. Inspect NPC preserves both drafts, camera, held frame and reviewed Next. A delayed action cannot interrupt an armed or streaming reveal. |
| `1b93c47` · [mounted GM](../tests/native/README.md#private-editing-on-linux) | 12/12 in `run-6XXPkp5T` and 7/7 in `run-H8Qgie80`. The player stayed stopped during the two statblock trials. |

Use `scripts/test.sh --trial gm-offscreen` with one `--case` per name. The first run selected `statblock`, `stat-instances`, `initiative`, `record-fields`, `record-review`, `link-return`, `portrait-private`, `private-editing`, `map-note`, `maximize`, `held-style` and `history-window`.

The second run selected `focus-save-reopen`, `watermill`, `portrait-live`, `portrait-caption`, `held-edit`, `workspace-path` and `linked-save`. All 273 PNGs across both runs (168 and 105) matched their recorded SHA-256 digests and dimensions. Watermill stayed at revision 18 through the locked move refusal and reached 20 after unlock and move. The [portrait and held-frame checks](../tests/native/README.md#private-editing-on-linux) used the Linux receiver.

- At `19ffc84`, Save wrote revision 2 yet left the editor open. Canonical JSON changed field order. The [round-trip regression](../pkg/gmforms/stat_commit_tests.blood) failed first. `d19799e` writes in wire order and retains later typing. In the mounted rerun, Save closed the editor, Cancel restored 16 HP after typing 42, and switching NPCs, a fresh GM grant and a release CLI read all preserved 16.
- The second [walk](../tests/native/statblock_walk.blood) starts with two copies of Watchman at 16 HP. Edit one to 5, advance and save, then change the template to 99 through the CLI. After restart both copies still start at 16. Their current HP, initiative and conditions remain distinct.
- [Budget checks](../pkg/gmforms/stat_budget_tests.blood) accept eight large starting copies, reject nine and retain both drafts of an oversized group. Removing one record from the group restores a valid command. The limit applies to bytes across the request.

## Integrated checks

The joined UI selection at `1b93c47` passed 565/565 with no skips or verdict reuse. Run `BLOOD_NO_VERDICT_CACHE=1 scripts/test.sh pkg/gm* pkg/desktop pkg/launcher pkg/routing cmd/launcher` with [Linux Rune](rune-linux.md). It includes the [short Map correction](controls26.md#before-and-after), which had failed in the preceding 560/561 run. Seven lint advisories refer to unchanged lines from `732db88`.

Development `0a418ae` and release `fd0c3e4` used `BLOOD_JOBS=1 scripts/build.sh` with `dev` and `release` respectively. Release build 99591972 passed Linux archive checks and extracted CLI/owner save, restore, diagnostics and denials. Later changes affected GM code, test drivers and docs. Linux CLI and owner sources stayed unchanged. All seven build file hashes matched before integration. The release manifest SHA-256 begins `2d519e647ad5fa07`.

At `1b93c47`, the [external driver checks](../scripts/test.sh) passed 11/11 after the new walks were added. `scripts/test.sh --integration` exited successfully. The verifier accepted 228 case runs in 20 process runs, including both render sizes, 85 reveal checks and seven [generated witnesses](../tests/verification/README.md#process-witness). After the process runs, the [wrapper](../scripts/trial.sh) executed its extended checks in order. Both [commit crash sweeps](../pkg/storage/write_tests.blood) passed (2/2), followed by the [cold 4096² fog reopen](../pkg/engine/stream_tests.blood) (1/1) and [terrain fill](../pkg/engine/terrain_fill_tests.blood) (1/1). These results cover Linux only.

The first `scripts/test.sh --integration` attempt at `19ffc84` stopped at `render fog-large` during a concurrent UI run. In `run-sgsNgDOU` the receiver was still decoding 109 messages (20,666,532 bytes) at the last sample, 4 ms past the deadline. No ACK. Three quiet `scripts/test.sh --trial render --large` runs on the same build passed all three cases each. The six ACKs had 1,473–1,710 ms to spare. At `1b93c47` both large transfers in `run-zUinWshx` passed with 1,494 and 1,632 ms remaining. The deadline stayed fixed. The cause of the first failure remains open.

## Native follow-up

On an awake Apple Silicon Mac run the [visible trial](../tests/native/README.md#visible-private-editing) including `--case statblock --case stat-instances --case initiative`. Compare compact, wide and detached panes at ordinary and enlarged text. Check pointer, keyboard, VoiceOver, reduced motion, contrast, and the [full J1-G.4 workflow](../docs/architecture/journeys.md#j1-mac-editing). Inspect public pixels separately with a physical audience observer. Keep the [held checks](scope26.md#six-pending-requirements) separate.
