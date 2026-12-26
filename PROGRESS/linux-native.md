# What did Blood 0.0.23 pass on Linux?

[Runs](README.md) · [Compiler and SDK](log.md#linux-toolchain-and-race-controls) · [Reproduce](../docs/builds.md#reproduce-the-checks)

**The full Linux suite passed locally on both targets.** On 2026-12-26 UTC we tested
`b39c7f31c132d9e6eeb650eb987a29aa16bebcf1`, build `70698682`.
We used the [native driver](../tests/native/README.md), matching dev and
release binaries, disposable synthetic fixtures, `BLOOD_JOBS=1` and
`BLOOD_NO_VERDICT_CACHE=1`. Both runs used Linux 6.18.64 x86-64.
The Ubuntu container shared the Debian kernel.

## Checks per target

| Command | Expected and observed |
| --- | --- |
| [Bootstrap and preparation](../docs/builds.md#development-checkout) | Starter in both modes, pinned SDK, both offline locks unchanged, puzzle sources and catalog matched |
| `python3 -B -m unittest discover -s scripts/ci` | 28/28 infrastructure tests |
| `scripts/test.sh` | 319/319 application, 8/8 driver. Four existing application lint suggestions |
| `scripts/verify-models.sh` | 7/7, including all three from `--focused`. The [still model](../tests/verification/README.md#evidence-boundary) asserts 188 states and 3,958 edges |
| `scripts/test.sh --smoke` | 13/13 in five reports, also exercised in the full run |
| `scripts/test.sh --integration` | 136/136 case executions in 18 reports, including repeated map lanes. Also 5/5 release IPC, one storage crash simulation and one cold fog reopen |
| [Package and verify](../scripts/ci/distribution.py) | The extracted CLI and owner passed save, stale write rejection, reopen, private read and denial of Publish and Debug. Unsigned archive held only owner, CLI, manifest and license |

Blood reported zero skips or refusals in these selections. On Debian we also ran
[73 offscreen tests](rune-linux.md), ShellCheck 0.11.0, actionlint 1.7.12
and zizmor 1.33.1 offline (four suppressed). See the separate
[library findings](linux-dependencies.md) before using any binary.

## Journey limits

- **J1** exercised [recovery](../tests/native/recovery.blood), storage races,
  save and reopen. Power loss and physical durability remain open.
- **J2** exercised the [service](../tests/native/service.blood) and GM cache
  reconnect. A visible Mac window preserving focus and drafts needs its own run.
- **J3** passed [28 fixed cases](../tests/native/reveal.blood) across steps
  1–7 (1, 8, 2, 3, 8, 2, 4). The headless oracle used `clue-v1`,
  `presenter-v1`, `host-v1`, protocol `1.0`, [spec](../docs/architecture/presenter-checks.md)
  blob `f2e793133903018e434d85f4e1ab2e066726b031`. These stills do not
  exercise [deliberate Blank or portraits](log.md#approved-player-controls).

Both 2048² captures contained 128 chunks per publication. The two targets
agreed on the RGB digests, swaps, ACKs and final blank on Stop. The longest
of four [`ackCaptureNs` intervals](../tests/native/README.md#large-render-captures)
was 1,855 ms from issuing Resume to reading the ACK on Debian. The local
`fog-summary` starts later, at the first chunk read. Keep the two-second
safety limit and the
[intermittent failure](render-renewal.md) visible. These timings cannot
qualify real output or predict battery use.

## Identify each run

| Target | Tools | Local log directory and release archive SHA-256 |
| --- | --- | --- |
| Debian 13 | glibc 2.41, Clang/LLD 19.1.7, Python 3.12.14 | `debian-closure` · `fa3cf7e36f7a57fe684fa2c76483839c341ab1a411ad4e2c17e98087eb3100d5` |
| Ubuntu 24.04.5 | glibc 2.39, Clang/LLD 18.1.3, Python 3.12.3 | `ubuntu-closure` · `678ca03df662841de09f44e7435e9f9c01f978944673f1f9f97ce9807af1f8b3` |

From the private sibling directory `gm-blood23-evidence/log`, run
`sha256sum -c local-native.sha256` to check 341 files. The index SHA-256 is
`ba35d0244c3c2b3ca0b940ea192042899f96f96ec647f42f0d290476cdc27712`.
Each target has `status`, `target`, `native-reports.json` and `retained/`.
We matched all 23 reports per target to the expected cases, source and
binary hashes and rechecked [traces](../scripts/ci/integration.py) under
`retained/evidence/native`. Keep fixtures and reports out of support exports.

Continue the [native UI foundation](../docs/architecture/milestones.md#native-ui-foundation).
Check two Mac hosts and late callbacks before integrating detached windows.

Next → [Earlier render failures](render-observer.md) · [Race limits](../docs/audit/concurrency.md) · [Matching CI](../docs/architecture/verification.md#what-counts) · [Open Mac, replay and display gates](../docs/architecture/gates.md)
