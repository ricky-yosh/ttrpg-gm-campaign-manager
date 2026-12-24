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

## Integrated Mac checks

Clean revision `07e0dfd7cf7f410f3245cc0ab61c2cca64ce1a3e` produced build `70303297` on the Mac above with Apple Clang 21.0.0. The [build steps](../docs/builds.md#reproduce-the-checks) used the prepared SDK, unchanged offline locks, one job per checkout and disabled verdict caching. Builds and trials ran without Node or npm on PATH.

| Check | Observed on this build |
| --- | --- |
| Source export | All 519 tracked files matched. `scripts/test.sh` passed 390 app tests and six driver tests. `scripts/verify-models.sh` passed all seven Presenter checks. No skips or refusals. All 28 infrastructure tests passed. |
| Game rules | A separate workspace using identical rule sources passed 17 tests in both dev and release. Three optimized properties ran 256 seeds apiece covering 65,536 Lantern moves, 131,072 Pairs moves and 1,024 board and frame samples. |
| Signed helper | A separate local check sent 11,672 Lantern and 4,096 Pairs moves through the sandbox. All 64 helpers exited cleanly. Classic center returned turn 1 and lights 186. All 4,608 normalized replies matched the original fingerprint. |
| Smoke and integration | `scripts/test.sh --smoke` passed 13 cases in five runs. `scripts/test.sh --integration` passed 180 native cases in 24 runs, the extended storage crash test and the applicable [Mac references](../tests/native/mac-comparison.md). Smoke overlaps the full profile. |
| Puzzles | `run-rk4kpJBh` passed nine cases. Two setups in one campaign and a matching setup ID in another kept their own clues, presets and private answers. Reinstall and refresh left campaign state and reviewed pixels intact and caused no delivery. |
| Failure and cleanup | The optimized helper rejected ten invalid launches or input sequences and completed one normal run. Startup cancellation allowed a fresh start. Finish, timeout and crash each ran before Stage and after Review. The driver confirmed cleanup of eight helper processes, including after player and GM control loss. No failed session saved a result. |
| Sandbox | `run-XcCyk2a8` matched the Python development probe on all 29 exits, output lengths and input and output hashes. The probes used the same game pins and policy. |
| Native GM | `run-fDkuDXmG` drove the [hidden Metal window](../tests/gm/window.blood) with test-only [screen geometry](../tests/gm/route.m). The trial created a setup, played a turn and used Stage → Review → Publish. During Pause it played again, then used Stage → Review → Resume → Stop. A CLI edit revoked play. Replaying the revised setup and separately saving a private note produced revision 6. |
| Presenter | The GM trial captured exactly two 24×24 frames, an amber cross then an unlit board. Each followed the lease observed after Review and before Publish or Resume. Each had one ACK. Stop blanked the receiver. `run-wN69lxqu` passed 28 Presenter cases. `run-b9e9KJpi` passed owner, lease and route loss. Replaying a revoked generation produced no swap. |
| Distribution | The signed app and extracted archive passed file, signature, linkage, Debug exclusion, AppKit startup, owner and CLI checks. The test route marker was present in the GM fixture and absent from release executables. `Campaign-GM-0.1.0-macos-arm64-07e0dfd7.zip` has SHA-256 `908b79c57fb4e04ba4af53892c1db2be60dc916a1f83d09eb0a0ceb747331bb7`. Signing was ad hoc. |

The first run in the isolated source export passed 388 of 390 app tests inside the development sandbox. The [launcher](../cmd/launcher/main_tests.blood) and [desktop](../pkg/desktop/window_tests.blood) both failed their first open-window assertion. The full rerun above used Mac window services and unchanged files. Both logs are retained. The dedicated helper still required its own sandbox. It rejected the direct unconfined launch.

Among eight development executables, `nm` found game and registry symbols only in `campaign-puzzle`. The [release helper](../cmd/puzzle/main.blood) links only `libSystem`. Its SHA-256 is `dd01b8ebf09a526f3923904980c147992e8cbb28d36ef88bc712a8962550c8b1`. The [sandbox policy](../pkg/puzzlerun/process.c) hashes to `3e2718470b981baf277306552116507e8c6ae4ef3483fa4e89b95300c6252f60` and the [puzzle lock](../scripts/puzzles.lock.json) to `46274eda341486ccc540b7162685389a3a942bd126350c7e93b8f99a90993f3c`. The puzzle bridges passed Clang syntax checks with warnings as errors for Mac deployment targets 15 and 26.

Blood emitted LLVM IR for the headless owner and CLI using `scripts/blood build <entry>.main --target <triple> --emit ir -o <dir>`. For each of `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`, Clang compiled 273 owner modules, 268 CLI modules and the freestanding puzzle stub to relocatable ELF objects. This covers code generation only.

Luna's follow-up review prompted the post-review lease check and matching raw packet checks. In a separate replay both drivers accepted the original GM capture and rejected 13 mutations. Those included early delivery before either lease, an extra frame, changed pixels, an injected private field, a stale ACK, noncanonical bytes and a missing blank.

## Reproduce the supplemental checks

Run the larger rule sample in a prepared checkout after normal app checks.

```sh
unset BLOOD_DB
export BLOOD_SRC="$PWD/build/blood-src"
BLOOD_NO_VERDICT_CACHE=1 BLOOD_JOBS=1 scripts/blood test --release --engine native --seeds 0:256 \
  -k 'generated games follow' -k 'generated picks agree' -k 'each installed preset accepts' \
  pkg/gamelanterns/game_tests.blood pkg/gamepairs/game_tests.blood pkg/puzzle/game_tests.blood
```

The supplemental signed check used the [shipping sandbox profile](../scripts/check-puzzle.py) and actual release pins. Find shortest paths from zero by breadth-first search, toggling lamps at Manhattan distance zero or one from each press. Visit all 512 positions in numeric order. From each position press each cell twice to test the change and its inverse. Restart from Classic before a sequence would exceed 256 turns. Check every reply's turn and board, then normalize only the turn of each first press to 1 for comparison with the original digest. For Rune Pairs, use each of eight starting cells on both layouts. Check visible cards after each of 256 turns with `cell = (start + turn × (turn + 1) / 2 − 1) mod 8`, starting at turn one.

The workspace lint suggests deriving `Copy` for the generated registry. The registry transfers ownership so games can keep non-copyable state. In the isolated Three Keys example, v3 kept accepted cells in a `Vec<u64>` and cleared the list on a wrong press. All three versions built together, passed 14 focused tests and returned the expected 777 replies across six confined sessions. No example code shipped.

Actionlint and the CI ShellCheck targets passed. Standalone ShellCheck on `scripts/trial.sh` reported the same five SC2155 warnings on the baseline and this branch. Both documentation validators and five coverage regression tests passed. Raw synthetic evidence stays local under `build/evidence`.

## Qualification limits

- [Gate H](../docs/architecture/gates.md) requires per-target isolation and cleanup review. The shipping binary enforces an OS sandbox plus a typed channel. Denial probes use a separate development executable with the same profile. Memory checks sample resident usage and peak RSS. No hard allocation ceiling or general safety for unreviewed native code is claimed.
- One active Mac display was available. A hidden Metal window and the lab receiver exercised the GM controls, reviewed frames, silence and loss. [Gate D](../docs/architecture/display.md) requires a safe independent projector, physical observation and separate distribution and lab captures.
- Only the local arm64 Mac ran the app. Linux target C headers were unavailable (the POSIX bridge could not find `errno.h`), and this host had no Linux runtime. No Linux link or execution, other macOS version or hosted CI result is claimed. Linux supports headless editing and rule tests. Interactive puzzles and projection remain Mac-only.
