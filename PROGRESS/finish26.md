# What passed together on Linux?

[Progress](README.md) · [Sea Glass](gallery26.md) · [Remaining checks](scope26.md) · [Builds](../docs/builds.md#reproduce-the-checks)

**The full rerun passed on `a3545220`, build 56723926.**
On 29 December 2026 we ran disposable synthetic fixtures on Debian 13
x86-64-v3, kernel 6.18.64. [Blood 0.0.26](blood26.md)
reported `9278c48e`, store `33f2e756`. Both offline locks matched `644e6e59` and
963 SDK files matched the pin. That run used the former SDK preparation script,
`BLOOD_JOBS=1` and the wrappers below. The Ubuntu and Mac runs remain open.

| Check | Observed | Logs after `t05-` |
| --- | --- | --- |
| `scripts/test.sh` | 472 app and 11 driver tests passed | `app`, `names` |
| `scripts/verify-models.sh` | 8 passed | `models` |
| `scripts/build.sh dev` then `scripts/build.sh release` | Both passed, release manifest SHA-256 starts `58b0b872` | `dev`, `release`, `preflight` |
| `scripts/test.sh --integration` | 228 executions in 20 runs, 227 distinct suite and case pairs. Only `render lanes` repeated at two sizes | `whole-integration`, `integrated`, `bind` |
| `scripts/test.sh --smoke` | 13 checks passed again | `smoke`, `extra-bind` |
| [Package and verify](../scripts/ci/distribution.py) | Extracted unsigned `b48bdd96` passed. Only CLI, owner, license and manifest | `archive` |

The wrapper also passed six IPC, six generated driver and four extended
storage and engine tests in the integrated run. See `results`. Native test
counts come from executed verdicts. Four app tests had no separate timing.

## What failed?

`run-Iv9FAcjL` stopped in [ordinary CLI search](../tests/native/cli.blood)
at line 212. One of two searches for private puzzle text exited nonzero.
The assertion retained no error category. The unchanged run
`run-SJkBMlMh` passed on byte-identical inputs. A separate driver with
failure-only category logging passed 12/12 with the same product binaries.
The failed CLI run had at least 172 MiB of sampled temporary space.
Keep the [mounted stop](gallery26.md#recheck-the-evidence) separate.
See `cli-stop` and `cli-compare`. At `34ffa85b` a denied command
returned an unexpected error kind at line 127 (`t04-catalog-stop.log`).
**Both intermittent failures remain unexplained.** No assertion,
timeout or product retry changed.

## Which boundaries ran?

- **Q09, Q14, Q54–55.** `J1-S.6-restore` passed. Six PNG vectors, P6,
  reimport and failed destinations passed with the release CLI.
  `run-cn1mg3Tm` covered 44 edit, Undo and Redo sequences, ten nested,
  and reopened at revision 134. Original and restored copies matched
  across 34 tile digests and 557,056 texels. See `mill`, `fork`, `alpha` and `png`.
- **Q57.** `run-5ei8b8h0` covered 89 grant request and reply pairs and ten
  restricted CLI calls. The owner refused a stale review and replayed
  an authorized direct edit. See `offers` and `offerlabel`. Keep the
  [held revocation](scope26.md#six-pending-requirements) open.
- **Q26, Q35, Q60–61.** The 85 reveal cases passed. Each 2048² Publish
  and Resume in `run-K8oqzLhF` matched 128 chunks, 12,582,912 RGB bytes,
  digest and order. Pause, private edits and review sent no frame bytes.
  `run-byT1f8xz` covered six portrait deliveries and two held frames.
  See `lives`, `portrait` and `readback`.
- **Q27–28.** `scripts/test.sh --trial generated --replay run-4FFjCC8x`
  reproduced all seven witnesses in `run-P77B6qJA`. The three reduced
  [counterexamples](joined26.md#generated-replay) matched, including
  failure class, seed, actions and reduced token. See `replay` and `witness`.
  [General exploration and cross-target replay](../docs/architecture/verification.md)
  remain open.

The [Linux archive](../docs/builds.md#linux-headless) passed creation,
stale edit, reopen, backup, restore and offline diagnostics. It refused
publication and Debug. Local logs are `dev-evidence/dec29/blood26/joined/t05-*.log`.
Trace IDs below `gm-finish26/build/evidence/native/` belong to this run.
Use [fresh fixtures and matched builds](../tests/native/README.md) on another host.
