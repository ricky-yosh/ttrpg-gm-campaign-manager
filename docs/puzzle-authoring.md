# Author a Blood puzzle

[GM workflow](beta.md#run-a-private-puzzle) · [Runtime and security](architecture/puzzles.md) · [Builds](builds.md#reproduce-the-checks)

Share a **reviewed source directory**. Campaign GM compiles installed games into its restricted Mac helper. A GM can reuse a release in any number of [private setups](architecture/model.md) without copying code into a campaign. Installing a game requires a source build. Opening a campaign never installs or executes a puzzle.

For a working example, see [Nine Lanterns](../pkg/gamelanterns/game.blood) for toggle rules or [Rune Pairs](../pkg/gamepairs/game.blood) for hidden state and [glyphs](../pkg/gamepairs/puzzle.json). Both implement the same [API](../pkg/puzzlekit/game.blood).

## Make a game

Use a [prepared checkout](../README.md#build-from-source) with Blood v0.0.23. Create `build/author/gamethreekeys`. Put exactly the following four UTF-8 files there. Save each with LF line endings and a final newline. This example opens a lock when the GM presses three keys in order.

### package.blood

Use this one-line form. The directory, package and namespace share a name matching `game[a-z0-9]+`.

```blood
Package { name: "gamethreekeys", caps: [], deps: [Dep { name: "puzzlekit" }] }
```

### puzzle.json

```json
{
  "api": 1,
  "id": "three-keys",
  "version": 1,
  "title": "Three Keys",
  "instructions": "Press the keys from left to right. A wrong press resets the lock.",
  "button": "Key",
  "columns": 3,
  "rows": 1,
  "tiles": [
    {"label":"Locked","color":"314664","ink":"ffffff","glyph":[]},
    {"label":"Open","color":"90e3bc","ink":"121d30","glyph":["......",".....#","....#.","#..#..",".##...","......"]}
  ],
  "settings": [{"name":"In order","initial":0,"goal":7}]
}
```

### game.blood

Each launch creates a fresh `State`. The helper calls `start` once, then `play` once per validated move. The registry moves state between turns. Use `@derive(Copy)` for small values like this counter. A state that owns a bounded `Vec` can omit it. Keep hidden information in `State` and put only visible tiles in `Scene`. The GM's setup name, clue, answer, campaign IDs and result never enter this API.

```blood
namespace gamethreekeys

@derive(Copy)
pub struct State {
    priv next: u64 = 0,
}

pub fn start(config: puzzlekit.Config) -> State {
    let _ = config
    State {}
}

pub fn play(mut state: State, input: puzzlekit.Input) -> Option<puzzlekit.Scene> {
    if input.cell >= 3 { return .None }
    if input.cell == state.next { state.next += 1 } else { state.next = 0 }
    .Some(puzzlekit.Scene { board: (1u64 << state.next) - 1 })
}
```

### game_tests.blood

```blood
namespace gamethreekeys

test "a wrong key resets only this lock" {
    let preset = puzzlekit.Config { setting: 0, initial: 0 }
    let first = start(preset)
    let second = start(preset)
    for cell in 0..3 {
        let key = puzzlekit.Input { turn: cell + 1, cell }
        assert play(mut first, key) is .Some(s) && s.board == (1u64 << (cell + 1)) - 1
    }
    assert play(mut second, puzzlekit.Input { turn: 1, cell: 0 }) is .Some(a) && a.board == 1
    assert play(mut second, puzzlekit.Input { turn: 2, cell: 2 }) is .Some(b) && b.board == 0
    assert play(mut second, puzzlekit.Input { turn: 3, cell: 3 }).is_none()
}
```

## Register and run

Review **all four files before running tests or builds**. They contain native code, including the tests. Registration validates shape and pins, but cannot establish safety. Run only source you trust. Use a disposable checkout for development and synthetic campaigns for trials.

```sh
python3 -I scripts/puzzles.py --install build/author/gamethreekeys
python3 -I scripts/puzzles.py --check
scripts/test.sh pkg/gamethreekeys pkg/puzzlekit pkg/puzzle pkg/puzzlehost
```

The [registrar](../scripts/puzzles.py) copies the exact package to `pkg/gamethreekeys`. Review the [lock](../scripts/puzzles.lock.json), [display catalog](../pkg/puzzle/catalog.blood), helper [dependencies](../pkg/puzzlehost/package.blood) and [dispatch](../pkg/puzzlehost/registry.blood) alongside the new package. The compiler checks the typed API and capability boundaries. A new v1 game requires no owner, protocol, UI or runner edits.

On Apple Silicon macOS, rebuild the complete app and test the helper.

```sh
BLOOD_JOBS=1 scripts/build.sh dev
BLOOD_JOBS=1 scripts/build.sh release
scripts/test.sh --trial puzzle
scripts/test.sh --trial gate-h
```

In a disposable campaign, open **Puzzles → Three Keys → Start private game**. Press keys 1, 2 and 3. Expect three open keys and **Solved!**. Finish and discard the result. Start again and confirm all keys are locked. Use **New setup** twice with different clues. Play each separately, then reopen and check that only the saved setups persist. Check the [publication workflow](beta.md#share-only-a-reviewed-view) separately.

## API v1 limits

| Input | Contract |
| --- | --- |
| Release | `api` is 1. Use a stable `id` matching `[a-z][a-z0-9-]{0,47}` and an integer `version` from 1 through 65535. |
| Copy | Trimmed printable text in UTF-8. Title up to 64 bytes, instructions 256, button and each tile or preset label 32. Tile labels and preset names must each be unique. |
| Grid | 1–4 columns and 1–4 rows. Input cells count from 0 across rows from the top left. The GM sees numbers starting at 1. |
| Assets | 2–8 tiles in palette order. Use lowercase six-digit RGB for `color` and `ink`. A glyph is empty or six strings of six `.` or `#` characters. Ink paints `#`. The trusted 8×8 template supplies a one-pixel border. No external images, paths or URLs are loaded. |
| Presets | 1–16 entries. `Config.setting` is the zero-based index. `Config.initial` is the public board before turn one. Supply distinct valid `initial` and `goal` boards per entry. |
| State and moves | The game owns its state. `Input.turn` starts at 1. Every in-range press costs one turn. Return an unchanged scene for a harmless no-op. Returning `.None` terminates the game. |
| Board | Encode visible tiles as a `u64` in base `tiles.len()`. Cell zero is the least significant digit. For palette size `r`, cell `i` contributes `tileIndex × rⁱ`. Use `puzzlekit.tile(board, r, i)` to read it. Every board must be less than `r^(columns × rows)`. Equality with the preset goal marks the scene solved. |

The example's boards are 0, 1, 3 and 7. Only a reviewed board can reach players. Treat every palette entry, glyph and returned digit as potentially public. Keep work deterministic and bounded. Play allows five seconds to start, 100 ms per turn, 256 turns and 30 minutes total. See [helper limits](architecture/puzzles.md#beta-runtime) for CPU and sampled memory checks.

## Share and update

Share just the four files in the named directory, with the release ID, version, digest and usage rights alongside it. Include no campaign files or private answers. The recipient reviews and installs the same source, rebuilds and compares the lock entry. Each input or generated file is limited to 1 MiB. Use regular files, unique inodes and real directories without links or `..`. The registrar rejects extra files, duplicate keys, extra manifest fields, other dependencies and FFI declarations.

The release digest is SHA-256 over `package.blood`, `puzzle.json` and `game.blood` in that order. For each file concatenate its name, a NUL byte, its decimal ASCII byte count, another NUL and the exact bytes. Test-only changes do not change the runtime digest. A digest detects changes relative to an already trusted pin. It does not identify the author.

Treat the lock as reviewed source. Check its diff against the previous release. An install cannot rebind an existing ID and version. A build checks its current checkout, so a manual rewrite of both the lock and the package requires source review to detect. A different digest still cannot run an old saved setup or rewrite it.

- **Same release** — Reinstalling identical files is a no-op. `python3 -I scripts/puzzles.py --refresh` repairs generated outputs from checked pins. Neither operation opens campaigns or contacts the owner.
- **New release** — Keep the ID. Use a new integer version and directory/namespace, such as `gamethreekeys2`. Install alongside v1. Changing production bytes without changing the pin fails the build. Preserve old releases so saved setups keep working.
- **Missing release** — The GM can still open the campaign and see the saved entry. Reinstall the exact release and rebuild to play it. To switch an available setup to another preset or release, choose **Edit setup** and **Save setup**. Keep a separate setup if both are needed.
