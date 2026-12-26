# When can the remaining Python trials retire?

[Process trials](README.md) · [Manual gates](../../docs/architecture/gates.md)

See [local Apple Silicon results](../../PROGRESS/native-tests.md#apple-silicon-comparisons).
These nine pairs preserve migration evidence for hidden or synthetic runs.
No pair qualifies [multi-host routing](../../docs/architecture/audience-route.md),
active gestures, portrait return or a visible frame. Keep the old comparisons
reproducible. Add [new cases](../../docs/architecture/live-checks.md) under
their own IDs and pair them with [physical observations](../../docs/architecture/display.md#physical-checks).

Keep each reference until its replacement
agrees on the same checkout, compiler, app builds and synthetic inputs.
Use an unprivileged account with Metal and both [builds](../../docs/builds.md#build-and-run).
Run from the repository root with `PYTHONOPTIMIZE` unset.

Run `scripts/test.sh --trial` followed by the first column. Then run the
reference. Keep both observations, including negative cases and timeouts.

| Native selection | Original command | Compare |
| --- | --- | --- |
| `debug --case release-artifacts` | `PYTHONPATH=tests python3 -B -m unittest -v lab.test_debug.Debug.test_j2_s6_release_artifacts` | Signed files, package registration, hashes, symbols and linkage |
| `diagnostics --case emitter` | `python3 -B tests/diagnostics/test_offline.py` | Platform, architecture, build, closed fields and private default path |
| `incident` | `python3 -B tests/diagnostics/trial.py` | Denied asset write, intact data, matching offline reports and restored permissions |
| `gm` | `python3 -I tests/gm/run.py build/dev build/release` | External CLI edit, focus, draft, private puzzle setup, reviewed Publish and Resume, exact receiver pixels and note save |
| `player` | `python3 -B tests/player/run.py` | Owner, lease and route loss |
| `render` | `python3 -B tests/render/run.py` | CoreText cards and unsupported glyph refusal. Repeat both with `--large` for delivery |
| `puzzle` | `python3 -B tests/reveal/run.py --case J3-P.2` | Classic reviewed still and separate private result edit. Additional setup, fault, pin and shipping helper cases run in Blood |
| `gate-r` | `python3 -B scripts/check-ui.py` | Both build modes, hidden surfaces, composition and blanking |
| `gate-h` | `python3 -B scripts/check-puzzle.py` | Pinned helper and preview, all 29 scenarios and cleanup |

For `render`, compare the two 960×540 card cases with matching delivery
settings, including the Mac-only `橋` label. The original map lanes and
fog trials already matched on Linux. Only the native command still runs
those, including 2048² fog in the large run.

The last row uses the synthetic development probe. Run the native command
first to build its two binaries. Both drivers use `sandbox-exec`
with the [shipping profile](../../pkg/puzzlerun/process.c). The separate
[shipping helper case](puzzle_helper.blood) drives the optimized binary directly.
Use only synthetic input.

Record OS, compiler, hashes, failures and captures under the [evidence rules](../../docs/architecture/verification.md#what-counts).
A skip earns no credit. Retire shared helpers only after their last caller
passes. The [Mac CI job](../../.github/workflows/campaign.yml) pairs the
bundle checks on every run. The [full profile](../../docs/builds.md#choose-a-run)
also runs the remaining applicable pairs. Compare their actual observations
before retiring any reference. Physical routing and confinement remain separate gates.
