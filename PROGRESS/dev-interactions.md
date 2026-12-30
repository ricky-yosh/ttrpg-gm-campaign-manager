# What passed after the first integration fixes?

[Progress](README.md) · [Combined run](dev-linux.md#combined-run) · [Remaining checks](queue.md#requirements)

**The Activity focus regressions passed offscreen.** These scoped
Debian 13 x86-64 runs use [Blood 0.0.23](dev-linux.md#baseline), pinned
by [the dev checkout](../AGENTS.md), and
synthetic fixtures. Keep [Mac comparisons](../tests/native/mac-comparison.md),
VoiceOver, physical puzzles and audience observations open. Local logs
below are in `dev-evidence/resume` unless a workspace is named.

## Private editors

| IDs | What ran and what changed |
| --- | --- |
| Q10, Q57, Q59 | The original four I/O failures used the Mac-only temporary root (`confirm1.log`). With the host root, `c8fd73bd` passed 23/23 offscreen checks in `confirm2.log`. Run `scripts/test.sh pkg/desktop/history_tests.blood pkg/desktop/proposals_tests.blood pkg/desktop/layout_store_tests.blood`. [Plans](../pkg/desktop/history_tests.blood) requests fresh eligible keys and confirms the displayed receipt, including on Redo. Keep native races and restart comparisons open. |
| Q21, Q58–59 | `c27dd57f` restored initial Activity focus and exposed the pinned list and the first Notes line at 1380 pt and at narrower and wider sizes. See `dev-studio/Q21-focused.log` (33/33). [Mounted checks](../pkg/desktop/window_tests.blood) ran again in `af7b93d5`, the merge tree committed as `bb4d3425`. The selection passed 75 UI and client checks, 35 CLI and engine checks and 10 driver checks (`activity-join.log`). |
| Q30–31, Q59 | `5537f958` withdraws queued puzzle actions on transfer and access loss. `a1b39059` preserved directional selection and composing text across host changes (16/16, `dev-games/selection-focused.log`). `3b20485a` explains blocked saves in a [dirty puzzle](../pkg/desktop/puzzle_hosts_tests.blood) (45/45, `dev-games/close-focused.log`). Cancel on a nested Quit prompt now preserves the covered editor prompt. `a2447b1f` passed 25/25 (`dev-games/focus-nested-focused.log`). Check Mac focus separately. |
| Q22 | `5187045c` reused an eligible private Map, protected composition and restored the original editor on Back. Seven mounted regressions and the broader 47/47 selection passed (`dev-studio/Q22-green3.log` and `Q22-focused.log`). The geometry and clipping correction `4a841047` passed 8/8 and 45/45 (`dev-studio/Q22b-green.log` and `Q22b-focused.log`). |
| Q55 | `920e7d85` added in-place source selection. A delayed choice could change the texture during a stroke. The guard now preserves the pressed source. Space, pointer and all 39 map checks passed in `texture-green3.log` after the failure in `texture-red2.log`. [Hover](../pkg/gmmap/hover_tests.blood) clips the preview to resident tiles. `889c391f` passed 42/42 including locks and hidden groups (`hover-green6.log`). |
| Q56 | `89794ab6` extends [saved links](../pkg/engine/preview.blood) to session parents and encounter actors. A composition guard and a Linux callback link failure surfaced during the rerun. After fixes, driver 10/10 and editor, catalog and engine checks 64/64 passed (`typed-green3.log`). |

On `2b4fd401`, run `scripts/test.sh` with the desktop preview and replay,
gmforms preview, gmmap hover and layer view test files. The joined selection
passed 30/30 (`joined-preview1.log`). Use the [graphics setup](rune-linux.md).

**Q56 keyboard** At `7128df66`, all three desktop preview tests passed
(`keyboard3.log`). Actual Rune Tab from dirty Notes reached the linked
record. Escape retained focus and the draft and caret survived. The
visible probe passed check and lint, then refused a Linux launch
(`keyboard-probe2.log`, `keyboard-mac-gate.log`). Keep VoiceOver open.

## Visible action labels

**Q58 Linux offscreen.** In `7128df66` the wrapping “Start blank”
control painted white type on the pale Table surface. Its intended
fill was on a text node, which draws only glyphs. At `a02730af`
[wrapping actions](../pkg/gmstyle/controls.blood) paint their own
backing. `scripts/test.sh pkg/gmstyle` passed 5/5 after the
regression failed (`ink-red1.log` and `ink-green2.log`).

On Mesa lavapipe, `offscreen-proof/run.py` mounts the desktop
and captures synthetic screens with Rune’s headless runner. Comparing
interior pixels in the Table captures, the foreground to background
contrast rose from 1.04:1 to 6.59:1. At 2× in high contrast it measured
10.72:1 (`ink-measurements.txt`). A single capture loop exceeded
the test deadline. Five independent scenarios passed at the original
deadline (`vis-linux5.log`). These samples leave Mac rendering, other
control states and [live token editing](../docs/architecture/matrix.md#q58) open.

## Owner and ordinary CLI

These are focused runs with explicit binary overrides. Use the manifest
in each workspace’s `build/evidence/native` to identify the driver,
owner and CLI separately. Use [matched builds](../docs/builds.md#reproduce-the-checks)
for qualification.

- **Q13, Q56** With release `62637958`, dev-pilot passed three media
  cases (`run-URCL3Bz9`) and discovery, edit, restore and fog
  (`run-L17OXwxx`) after the guarded create retry fix `41829d57`.
  A rebuilt lab owner passed [service preview](../tests/native/preview.blood)
  in `run-YQmWogHm`. See `retry-build.log` and `typed-service1.log`.
- **Q10, Q14, Q54–55** A missing reversal permission and a stale epoch
  surfaced in [Watermill](../tests/native/map_art.blood). The third
  service run passed in gm-dev (`run-ARanBVM1`, same release, `watermill3.log`).
  In separate engine checks, both corrupt and truncated contributing media
  allowed an inverse before `ae3758f8`. The two negatives and 18 focused
  checks passed after the fix (`terrain-red3.log`, `terrain-green1.log`).
- **Q56–57** `3f27f14c` passed 10/10 driver checks and the
  [linked review](../tests/native/record_review.blood) in dev-pilot
  (`run-9LlTH88U`, `record-native3.log`). Use
  `scripts/test.sh --trial proposals --case record-review`. The focused run
  overrode dev with the rebuilt preview owner and used the earlier release.
  A missing mill guard left no receipt. The complete CLI retry, GM decision,
  duplicate decision and release reopen produced one change. The
  [Mac case](../tests/native/README.md#visible-private-editing) passed Linux
  type and lint checks only (`record-check2.log`). Launch refused on Linux.

## Generated process checks

**Q28, J3-T.4** In dev-map the [Ferry and Watermill variants](../tests/verification/README.md#process-witness)
used release CLI `94435894` and the paired lab builds. Ferry `073173ea`
checked reader revocation and both outcomes of a replaced offer while
running and paused. Watermill `2d767749` paired twelve fresh owners.
A private placement move preserved approval. Changing included order and
undoing it still required fresh review. Every preview chunk and delivered
plane matched its independent pixel oracle.

The four-case run `run-3mh_0qtp` and strict replay `run-y241jh24` on
`073173ea-dirty` (changes committed as `2d767749`)
passed (`mill-replay2.log`). All 397 recorded driver and adapter inputs
matched the working files (`mill4-inputs.log`). This covers neither
[generated Live gestures](../docs/architecture/presenter-checks.md#qualification-and-replay)
nor a physical display.

## Live replay

**Q28, J3-T.5** Use the [generated trial](../tests/verification/README.md#process-witness)
with `--case live`. `72bd147b` exercised 16 generated paths including
movement, reveal, held packets, Pause, Blank, fresh publication and
portrait caption choices. `run-ksr5gqps` and strict replay
`run-gmunoe_1` passed on the staged driver and earlier Watermill pair
(`live-actual5.log`, `live-replay5.log`).

At `49c1046d` run `--case outside --case retired`. One receiver changed
an out-of-region byte. The other swapped a held image after Pause.
Both shrank, failed twice with the same signature and passed their clean
controls. See `fault-actual2.log`, `fault-replay2.log` and the archived
witnesses with tokens in `run-yzbok719` and `run-5g6rvyzc`. A changed
seed and both damaged tokens failed before adapter launch
(`fault-mutants2.log`). This used a staged driver, isolated laboratory
variants and the `bb4d3425` binaries. Repeat the same selection with
`--replay run-XXXXXXXX` on each matched build. No general scheduling,
visible frame or physical privacy claim follows.
