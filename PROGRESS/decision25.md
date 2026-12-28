# Can the GM compare one change without losing the decision buttons?

[Progress](README.md) · [Q57](../docs/architecture/matrix.md#q57) · [Design 16](../docs/design/README.md#d16) · [J2-R.2](../docs/architecture/record-checks.md#authority-and-the-gm-window)

**The values and decision share one short sheet.** Compare Current,
Proposed and Result. Keep the field choice distinct from rejecting or
accepting the whole offer. Long comparisons scroll above the decision
controls. The [view](../pkg/desktop/proposals_view.blood) uses the
existing sheet, text and state styles. A decorative prompt icon
stays out of the tab order.

## Repeat with a synthetic campaign

Run `scripts/test.sh pkg/desktop/proposals_tests.blood pkg/gmstyle/symbols_tests.blood`
and the [mounted review](review25.md#repeat-with-the-window).
Compare `dec28/visual/sheets/proposal16-{before25a,after25b,after25c}.jpg`.
The first revision separated actions from values. The next crowded the
name. In the last capture the full title is visible. The fixture uses
Mara’s private notes and retains an unrelated draft. The reference
occupation and picture remain [illustrative](../docs/architecture/record-proposals.md).

On Debian 13 x86-64, Blood 0.0.25, the original layout test failed
on `2b7a7904`. On `03b1262e` check, lint and all 23 tests passed.
One test expands 80 lines and scrolls at 232, 1180 and 1600 pt.
Both actions stay in bounds and stationary. At 1180 × 760, 1×, Rune
offscreen `gm-window25/build/evidence/native/run-AWHMzBEx` passed.
Matched 266 sources, six binaries and driver, 158 events and 13 captures.
Both selection endpoints stayed at 16 across acceptance. See
`dec28/studio/proposal-sheet25-{before,long2}.log` and
`proposal-joined25-{run12,confirm8}.log`.

## Joined check

On `2ab35e21`, `gm-qual25/build/evidence/native/run-5wcl61EB`
matched 273 sources and the same comparison PNG byte for byte. An
independent reviewer repeated the check. Seven owner cases in
`run-IHjeOZSa` passed with 878 events, including the paused Map
dependency. Capacity was outside this run. See `dec28/studio/` logs
`records-sheet25-{window1,owner1,confirm1,confirm2}.log` and
`dec28/visual/sheets/proposal16-joined25c.jpg`.

Keep the [public label and lost control](../docs/architecture/record-checks.md#player-isolation),
Mac input, VoiceOver, enlarged text and native appearance open.
