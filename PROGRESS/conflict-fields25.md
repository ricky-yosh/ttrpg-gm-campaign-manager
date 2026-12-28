# What changed in a conflicting field?

[Progress](README.md) · [Q18](../docs/architecture/matrix.md#q18) · [Resolve a conflict](../docs/architecture/sync.md)

**Compare the saved base, draft and incoming version before choosing.**
Each [Records card](../pkg/gmforms/conflicts.blood) names differences
from the base in text. Distinguish clearing a value from removing a
link. Absent and unavailable versions have separate labels.

## Compare the private walk

The [UX-45 reference](../docs/design/ux-activity.md#ux45) places two
values over a map. The [editing walk](private-edit25.md) is in Records.
Keep the open editor and show all three versions inline. On a narrow
surface, stack them in reading order with the same explicit actions.
In the first retake the saved base blended into the page. The second
gives it the same inset as both alternatives.

On Debian 13 x86-64 with Blood 0.0.25 and software Vulkan, repeat
`scripts/test.sh --trial gm-offscreen --case private-editing --case record-review`
against matched dev and release build 63790566. Use only synthetic fixtures.

- `e482af6c` and `9a1dba32` each passed both walks. Compare
  `gm-flow25/build/evidence/native/run-xcflOus9` and `run-5zw9zwYP`.
  Each trace checks 160 interactions, 53 PNGs and five CLI edits.
  Mara’s incoming change arrives at 5. Compare and rebase leave the
  head at 5 until an explicit Save at 6. See
  `dec28/studio/compare-fields25-{walk8,proof8,walk11,proof11}.log`.
- In `dec28/visual`, compare `sheets/mara-conflict25{b,c}.jpg` and
  `private-edit25c/recording.mp4` (32 captured steps at runner intervals,
  1180 × 760, 1×). The old manifest binds 298 sources. Repeat on the
  [fully fingerprinted tree](../tests/native/repro.blood) before integration credit.
- `scripts/test.sh pkg/gmstyle pkg/gmforms` passed 99 tests on the
  second retake. The [layout checks](../pkg/gmforms/layout_tests.blood)
  include 320 points, doubled text and long notes. See
  `compare-fields25-wrap11.log` for the existing copy advisory.

With [placement retries](placement-cut25.md) joined at `8bc0299d`,
`scripts/test.sh pkg/gmstyle pkg/gmforms pkg/desktop` passed 285 tests.
The offscreen `private-editing`, `record-review`, `history-window` and
`held-style` walks passed. See `gm-window25/build/evidence/native/run-uzoDKBoi`
and `dec28/studio/join-compare-place25-walkproof1.log` for the 27 window
checkpoints, 205 interactions and hashes of 76 images.

Keep [detached siblings](../docs/architecture/workspace-checks.md),
native Mac rendering and VoiceOver open.
