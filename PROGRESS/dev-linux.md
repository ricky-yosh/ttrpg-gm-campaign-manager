# What ran after recovering the dev workspaces?

[Progress](README.md) · [Queue](queue.md#requirements) · [Mac procedure](../tests/native/mac-comparison.md)

**Linux evidence only.** Started from `3ec78849`, preserving each
uncommitted tree before review. Use [the current run](#combined-run)
for integration status and the [follow-up checks](dev-interactions.md) for
reviewed branches. An earlier pass covers only the recorded slice.

## Baseline

Debian 13 and Ubuntu 24.04 x86-64 used Blood 0.0.23, build
`304e45c1`, store `ce5d0f30`, SDK `f3fc22cb`, offline locks, native engine,
one build job and no verdict cache. Only disposable synthetic packages.
Both [setup and build sequences](../docs/builds.md#reproduce-the-checks)
passed through app 445/445, driver 10/10, models 7/7 and both binaries.
Integration stopped at ordinary Debug denial. See local
`dev-evidence/{incoming,ubuntu/incoming}/status` and adjacent logs.

## Reproductions and fixes

Run the [named native suites](../tests/native/README.md) with the matching
release and development builds. Focused Debian comparisons here retained
the original release build `94435894` unless noted. Local artifacts are
under `dev-evidence/resume/` with native manifests in the named workspace’s
`build/evidence/native/`.

| IDs | Observed boundary and result |
| --- | --- |
| Q14, Q45 | An ordinary setup requested GM publication authority. `c458ed1d` seeds privately, then checks the real direct denials and absence of side effects. Debug 10/10 and the preview case passed in `boundary-more.log`. |
| Q05, Q10 | J1-S.4 failed on map recalibration. Exercise each missing incoming guard and require atomic refusal, then calibrate, edit the encounter, Undo, Redo and reopen. Seven campaign cases passed in dev-pilot `run-AfVGoerp` (`0e5ba4d8`, tree committed as `89316f45`, `encounter2.log`). All five history cases passed in gm-dev `run-2F7nvc9q`. |
| Q54–55 | `5a21ed05` rechecks inverse operation rights. `41c2d34a` checks stale bindings before named artwork calls. See `map2.log` and `binding1.log`. Recheck scope and undone work through Watermill on combined builds. |
| Q26, Q35, Q60–61 | `500091d3` and `9357c4e4` exercise guarded transforms and writer-only receipts. gm-dev `run-dsCxaDNb` passed 62 reveal cases including 34 Live checks. `run-Qq9Psr84` passed four render cases including portrait pixels. See `prejoin-reveal.log`. Large fog failed separately. |
| Q56–57 | With that driver, `run-f2KpKTER` passed seven proposal cases and `run-SkIeA9rQ` ten authority cases. These observe the owner and RPC clients. Test hover, dismissal, keyboard and accessible comparison separately. |

## Generated checks

In dev-pilot, [generated](../tests/verification/README.md#process-witness)
ran paired lab owners. A planted Stage delivery shrank from ten actions
to Stage B alone, token `bt1_12_presenter-v1_4_1_0`. Two fresh replays
matched and the clean control stayed quiet. See `profile2.log` and
`replay2.log` at `1c9c8d4a` (run `run-g2jfmp6J`).

At `4d16c28b` (`cbcb9254` tree), reuse the verified owner pair with the
updated native driver. From 682 seeds, 675 supplied no new site.
Seven selected walks plus a fog Undo variant completed all 12 required
sites. The driver rejected input and token drift before launching.
See `coverage4.log`, `coverage5.log` and `run-j92dg32y`. Repeat on the
combined revision. [Gate E](../docs/architecture/gates.md) needs both
targets and distribution checks. See [Ferry and Watermill](dev-interactions.md#generated-process-checks) for J3-T.4.

## Mounted editors

[Offscreen Rune](rune-linux.md) with the private Linux headers exercised
Records and Map selection, composition, shared styling and a local override
at `46a9f472` (47/47, `studio1.log`). Save As clears image eligibility.
Puzzle transfer initially lost preedit. `ece2a101` passed 36 focused checks
(`dev-games/recover-focused.log`). Expanding to window tests passed
46/48. Activity failed on initial focus and at the wide layout. The
separate studio run reproduced both (10/12). See [the subsequent focus fix](dev-interactions.md#private-editors).

The precommit merge `4813d4ee` (tree committed as `88aeeb4d`) passed
50/50 in `puzzles-joined.log`. This covered desktop appearance, hosts and
puzzle hosts, gmforms editors, gmpuzzle and gmstyle. It excludes the two
window failures. Keep the native interaction checks open.

## Large fog

[Render with both planes](../tests/native/README.md) using
`scripts/test.sh --trial render --large`. The 128-chunk transfers have
a fixed deadline. Before `f84b9898`, gm-dev `run-3cTYMfhf` missed it
(`checkpoint-render.log`).
With the original release and a rebuilt dev-map receiver, `run-bWtH7WWr`
and `run-CfaBUbkw` passed 3/3 each. In `run-xccnH7uw` under concurrent
compilation, the swap was 234 ms late. The receiver blanked. See
`fastframe1.log` and the two attempts in `fastframe2.log`. Retest matched builds under
load and alone. **Q38 remains open.** No timing or power claim for Mac.

In `run-d6k0pJVm` on the matched pair below, the receiver acknowledged
the first 128 chunks in time. The observer subsequently lost the lease.
Separate diagnostic runs using a timing-only driver also caught a real
two-second safety stop during transfer. In `run-wBZq0iXo`, with other
compilers idle, the receiver blanked after 107 complete chunks. See
`large-timing5.log`. Preserve both deadlines and check both planes.

In `run-r8nTH88O`, the observer missed its next status request
after an in-budget acknowledgement. Capturing took 464 ms, the pixel
oracle 409 ms and writing the archive 1,767 ms, including 1,516 ms
serializing the wire (`large-timing6.log`). Moving archival after Stop
in dev-map `d8d22c68` passed four standard cases (`run-xh3ztdeg`,
`archive1.log`). Both large attempts still failed on Resume.
`run-CmtNK1nd` stopped after 62 chunks. In `run-SZpolaNo` Publish
swapped within budget (`swappedMs` 432673193). After Pause the
second 128 chunks reached the receiver, but Resume stopped at
`before-swap` after 2,380 ms (`readyMs` 432681395, deadline 432681017,
`swappedMs` 0). See `profile-archive2.log` and the final event in
`events.jsonl`. Keep both observer and receiver checks.

**Quiet comparisons, December 27 UTC.** The driver archives after Stop
(`aa8f4630`). Under concurrent compilation Publish first failed before
the last chunk (`run-p7ps5oDC`). With [bounded receiver assembly](../pkg/presenter/receiver.blood)
the check reached all 128 chunks but missed the swap deadline by 411 ms
(`run-3RrqvLJR`). Both stopped safely.

With compilers idle both `--trial render --large` runs passed 3/3.
`run-7ZdBL95l` used the `bb4d3425` pair. `run-w7asy4iz` changed only
the lab owner to the `4cce991c` build. Each retained 278 ordered wire
rows, two complete 12,582,912-byte RGB images across 128 chunks each,
four acknowledgements and a final blank. Independent archive readback
matched both digests. See `resume/profile-archive{5,6}.log` and
`resume/large-proof/arc{5,6}-2048.txt`. The builds ran sequentially.
Do not infer a speedup or a load guarantee. Repeat with matched binaries.

## Combined run

The precommit merge `4ea99583` (tree committed as `c9db575b`) passed
Presenter 31/31, models
7/7, native driver 10/10 and generated driver 2/2. Campaign 7/7 in
`run-CBRJD1VH` used the `88aeeb4d-dirty` driver and earlier binary pair. See `driver-join-case.log`.
[The following merge](dev-interactions.md#private-editors) passed its focused selection.
On Debian 13, `bb4d3425` passed the [build sequence](../docs/builds.md#reproduce-the-checks)
through 451/451 app, 10/10 driver, 7/7 model checks and both builds.
Smoke and the distribution archive and extraction checks passed.
**Integration failed.** See `dev-evidence/pass1/{status,binaries,integration,rest-status}`
and the adjacent command logs.

The matched run passed driver, CLI, 34 recovery cases including
J1-S.6-restore, runtime, 10 Debug, 62 reveal, seven campaign, seven
proposals, ten audit, five history, seven media and nine service cases.
After the access failure, separate runs against the same binaries passed
nine diagnostics, IPC, six vault, four render and four extended storage,
fog and terrain checks. Generated cases did not run on this pair.

| ID | Failure and focused rerun |
| --- | --- |
| Q14, Q54 | `run-5EHXfQMU` rejected an admitted map link. The first fix still allowed a grouped edit with no source grant (`link-red6.log`). With the owner from `e93d3031` and the above release, dev-service `run-KWngyPuJ` passed access and map-art (`link-green7.log`). Five permission tests passed (`link-native7.log`). |
| Q09, Q12 | `run-QgO0VeJd` expected collection of a held upload. `e5007e05` proves retention first, then releases and checks fault and rollback. `run-4lfugfbr` passed on the staged owner with the original probe and release (`collection4.log`). |
| Q02 | The storage probe called the retired write API. `09fee6ed` uses authorized writes and checks receipt identity. All three crash and future-WAL cases passed in dev-map `run-bsiUMpUa` (`storage1.log`). |
| Q38 | [Large fog](#large-fog) remains unqualified. |

Repeat affected dependents on the joined revision. No
offscreen run qualifies a visible Mac, native window transport, VoiceOver,
hardware puzzles, projector routing or power consumption. Use
[the equipment checks](../docs/architecture/display.md) before making
those claims.
