# Native Blood puzzle migration

[Progress](README.md) · [Queue](queue.md#physical-output-and-puzzles) · [Architecture](../docs/architecture/puzzles.md) · [Authoring](../docs/puzzle-authoring.md)

**Local Apple Silicon checks, 2026-12-24 UTC.** Q30 and Q31 are implemented. The observations below apply only to the listed revisions. Full H, physical D and hosted CI remain open. All campaigns, answers, captures and injected failures used disposable synthetic data.

## Baseline

Before editing, `5849b663962047ef1a77facc5231fa55c234ba7f` passed 36 focused native tests, three focused Presenter checks and both documentation validators. Dev and optimized release built on macOS 27.3.1 (26C91), arm64, with Python 3.14.4 and Blood v0.0.19 (`54f5e63e`, store `c0ae8ad1`). Compiler SHA-256 was `32d3a8daea9302f9bef714a485a422583c6639af40398ab4aebd96c79e736ca8`.

- Build `88465204` passed the native J3-P.2 still (`run-2Iw8VHlv`), the 16-case development probe (`run-mZ0ghrjk`) and the hidden GM check (`run-OAyUzrrV`). The paired Python commands also passed. The first probe attempt (`run-E8Coxr9q`) could not select Node under an empty home. Selecting the existing Node 24.14.1 executable fixed that baseline run.
- The original bundle had SHA-256 `3f713d859fbfbf93cf4afd267dc825b5f8fabaece90b7248316244054d5943e0`. For each initial board 0–511, in order, evaluate presses 0–8 from that state at turn one. Concatenating each compact `{"turn":1,"lights":N}` response and LF gave SHA-256 `e637bb90d8e4a349007cff6ab98cfaf809d260a9340c44e1a6af36746a216a36`. The [Blood regression](../pkg/gamelanterns/game_tests.blood) checks all 4,608 responses and the reverse press. Classic center is 186.
- The [native rules](../pkg/gamelanterns/game.blood) passed the original headless still and private note workflow through a confined helper (`run-BgcKpZzc` in the isolated core checkout) before removal of the script runtime.

## Integration checks

Independent models compare generated moves with [Lantern masks](../pkg/gamelanterns/game_tests.blood) and [visible cards](../pkg/gamepairs/game_tests.blood). [Protocol checks](../pkg/puzzle/game_tests.blood) exercise the installed presets, canonical frames, termination and exact still construction. [Setup tests](../pkg/model/records_tests.blood) cover version pins, unavailable releases, UTF-8 byte limits and rejection of public fields and progress.

During integration, the isolated checkout had uncommitted sources with SHA-256 `e5f1cb00154d2050990275562ef07eac9759260079a7d70b4448bd8fe5f5d541`. Its dev and optimized build `95238277` passed all nine [puzzle cases](../tests/native/README.md#mac-comparisons) in `run-625sX5Ho`, including 11 direct optimized-helper exchanges. The hidden GM workflow passed with those binaries in `run-5e3HOJvv`. The [worked example](../docs/puzzle-authoring.md#make-a-game) was extracted into a separate checkout. Its four files installed, 12 selected tests passed and a rebuilt restricted helper returned boards 1, 3, 7 and then 1, 0, 1, 3, 7 in two fresh sessions. A second version used its own namespace with the same ID. Reinstalling v1 and refreshing preserved both bindings. Both versions played the same sequences in the restricted helper. No example files went into the distribution.

Luna reviewed the helper boundary, setup privacy, registration and integration coverage. The registration review led to build and test pin checks plus bounded file reads. Follow-up review confirmed the owner checks for a changed setup before replying to an edit. A regression sends Finish immediately after the edit and checks rejection before touching Presenter. An isolated compiler run stalled during concurrent work in its store. Separate reruns completed. The [reproduction commands](../docs/builds.md#reproduce-the-checks) use one build job and sequential process suites.

## Qualification limits

- [Gate H](../docs/architecture/gates.md) requires per-target isolation and cleanup review. The shipping binary enforces an OS sandbox plus a typed channel. Denial probes use a separate development executable with the same profile. Memory checks sample resident usage and peak RSS. No hard allocation ceiling or general safety for unreviewed native code is claimed.
- A hidden Metal window covers GM controls. A synthetic receiver covers reviewed frames, silence and loss. [Gate D](../docs/architecture/display.md) requires a safe independent projector, physical observation and separate distribution and lab captures.
- Only the local arm64 Mac was available. No hosted jobs, other macOS versions or Linux machines ran as part of this migration. Linux supports headless editing and rules tests. Running the helper and projecting to players remain Mac-only.
