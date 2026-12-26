# Where does private puzzle play end?

[Audit](README.md) · [Q31](../architecture/matrix.md#q31) · [Private play](../architecture/puzzles.md#private-play) · **Source at `11a7071`.** The Puzzles page has one temporary game, a campaign setup editor and a separate result draft. [23](../design/README.md#d23) illustrates control and staging with a mill lock. It depicts neither bundled game.

## Reachable workflow

1. [`draw`](../../pkg/gmpuzzle/view.blood) switches between library, setup, startup, board and result. [`presets`, `library`, `editor`](../../pkg/gmpuzzle/library.blood) list Nine Lanterns and Rune Pairs, play a preset or let the GM name a private setup with clue and answer. Saved rows require a matching release and preset. Unavailable rows show a label. There is no in-app package installer. [Package registration](../puzzle-authoring.md) belongs to the build.
2. [`load`, `save_setup`, `write`](../../pkg/gmpuzzle/setup.blood) guard the selected version. Setup typing lives in local fields until explicit Save or ⌘S. A changed setup offers Keep as new setup or Discard. The ordinary CLI can edit setup records. Play, press, status and finish require the [Puzzle control port](../../pkg/desktop/control.blood).
3. [`update`, `poll`, `reply`](../../pkg/gmpuzzle/game.blood) handle startup, cancel, turns, pending input, expiry and failure. [`idle_call`](../../pkg/desktop/transport.blood) continues polling away from Puzzles. [`board`](../../pkg/gmpuzzle/board.blood) renders labeled buttons and decorative glyphs. Clue and answer stay in the GM view. The [owner](../../pkg/engine/puzzles.blood) resolves the saved setup. The [temporary helper session](../../pkg/puzzlerun/session.blood) runs the game.
4. [`source`](../../pkg/puzzle/status.blood) excludes startup, no session and turn zero. **Stage puzzle still** uses the current session and turn. The [Presenter](../../pkg/desktop/view.blood) requires separate review and explicit Publish or Resume. Further moves leave the staged image and Live alone. Finish, failure or selected setup change revokes that puzzle's unpublished still. Safety stops override Pause and require fresh blank recovery.
5. Deliberate Finish after play offers editable text. Save note targets one saved session and checks its version. Discard leaves no result edit. Preserve [`dirty`](../../pkg/gmpuzzle/game.blood) in close handling. The client draft count alone misses setup and result typing before submission.

**Future layout.** Give each private editor its own focus and unsent fields. Keep a single game lifecycle and explicit staging source per owner. Switching tabs cannot start, duplicate, finish, resume or publish a game. Never persist a helper session or recover a player frame through layout restoration.

## Existing probes and outstanding evidence

[Setup tests](../../pkg/gmpuzzle/setup_tests.blood) include “changing the setup in flight discards the board and all late replies”. [Game tests](../../pkg/gmpuzzle/game_tests.blood) include “finish discards the game and only an explicit Save makes a new private note with session guards”. [View tests](../../pkg/gmpuzzle/view_tests.blood) inject actions into Rune controls. [`play_puzzle` and `publish_puzzle`](../../tests/gm/window.blood) drive Nine Lanterns against synthetic routing. [`rune_pairs` and `saved_puzzles`](../../tests/native/puzzles.blood) exercise the process boundary.

Keep [earlier Mac observations](../../PROGRESS/native-puzzles.md#integrated-mac-checks) tied to those builds. [J3-P.1 and J3-P.2](../architecture/puzzles.md#puzzle-checks) require separate [Q30](../architecture/matrix.md#q30) confinement and cleanup checks, failure and loss before and after review, exact board pixels, unchanged private drafts and one guarded result. Visible keyboard, VoiceOver and board comparisons remain open. Respect [physical qualification limits](../../PROGRESS/native-puzzles.md#qualification-limits).

Next → [Window and Live controls](shell.md) · [Drafts and recovery](collaboration.md)
