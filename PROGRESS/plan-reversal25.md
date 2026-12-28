# What happens when a map reversal gets stale?

[Progress](README.md) · [Q10](queue.md#q10) · [Header races](reversal-window25.md) · [J1-G.5](../docs/architecture/journeys.md#j1-mac-editing)

**Plans uses the same guarded confirmation as the header.** The
[window](../tests/gm/plan_history.blood) keeps one unsaved session
draft parked. The [driver](../tests/native/plan_history.blood) checks
what actually changed through a separate connection to the release owner.

1. Submit a synthetic private junction through the ordinary CLI. Apply
   through the window at revision 2. Cancel Undo. After a new review,
   change an unrelated item before confirmation. The stale Undo writes
   nothing at 3. Review again and undo at 4.
2. Cancel Redo, race it at 5 and review again. Redo at 6 restores the
   original scene. Changing its parent map at 7 rejects the old Undo and
   removes its eligibility. No other edit takes its place.
3. Apply a second junction at 8 and Undo at 9. Neither touches the map
   backlink. Review a valid Redo, cancel it and clear five Undos and one
   Redo in Settings. Return to Plans. Both action buttons are gone.
   Return to Records. The full draft, selection, caret, scroll and
   composition state survive every step. Only navigation changes the
   parked route. On owner reopen check rows, Activity and empty stacks
   at 9 separately. The unsaved draft check ends before close.

Use Blood 0.0.25, [matched products](joined25.md#build-identity),
Debian 13 x86-64, adapter `d1437fd4` and
`scripts/test.sh --trial gm-offscreen --case plan-history --case history-window --case linked-save`.
`gm-qual25/build/evidence/native/run-bNlUo7V4` passed. In `dec28/studio/`
see `plan-history25-{run8,proof8-complete,driver8}`. After completion the
proof matched 288 source files, six binaries, driver, release manifest and
802 events. All 194 interactions and 70 PNG hashes agreed across the three
cases, including 31 Plans frames. All ten driver checks passed.

Repeat on an awake Mac with `--trial gm-visible --case plan-history`.
Check [26](../docs/design/README.md#d26) and keyboard behavior there.
The player was stopped. These checks give no evidence for the separate
[Activity replay after clearing](../docs/architecture/journeys.md#j1-history-controls),
or approval for [structural generation](../docs/architecture/matrix.md#q41).
