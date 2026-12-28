# Can both Mara editors replay a move during a conflict?

[Progress](README.md) · [J2-U.8](../docs/architecture/workspace-checks.md#editors) · [Activity](../docs/architecture/journeys.md#j2-live-comparisons)

**Both editors can inspect the same agent move and return to their own
input.** Keep the detached draft on its original version through rewatch.
A link to the same record gives neither editor authority to merge the other.

## Repeat the mounted check

In the [two-editor fixture](../pkg/desktop/hosts_activity_tests.blood),
save Main while the detached Mara text has a selection. Repeat with a lost
reply. Freeze both drafts after the incoming change. Move Mill from
(2, 3) to (5, 5) as an agent and then to (6, 6) as a human.

1. Inspect the agent move and choose Show on Map twice from each editor.
   Check one Map tab, the saved camera of the other host and unchanged
   paused content, reviewed Next and delivery count. Return with Back.
2. At 820 × 800 the controls cover the old pin. Require coordinates
   and a visible outside-view explanation without overlay or pan.
   At 1360 × 800 require both labels. Check selection, focus, scroll,
   the third revision’s movement, head 4 and the unresolved draft.
3. Repeat [pinned Activity](../pkg/desktop/activity_tests.blood) with
   a scrolled composition at 940 and 1380 points. Compare the no-edit,
   human and agent frames. Only the matching move joins the agent list.

## Evidence and limits

On Debian 13 x86-64 with Blood 0.0.25, `8a7e2c5b` passed 235 tests via
`scripts/test.sh pkg/desktop pkg/gmactivity pkg/client`. See
`dec28/studio/mara-replay25-{wrap10,names10}.log` for individual test IDs,
including [link return](../pkg/desktop/preview_tests.blood) and
[overlapping offers](../pkg/desktop/proposals_tests.blood). Early tests
expected overlay over controls and compared canvas sizes across an
intentional panel move. Compare both bookmarks after moving the panel.

The final run checks the explanation’s bounds and both directions of
camera isolation on each replay and after Back. This is a mounted test
with synthetic events. See the [owner receipt](detached-save25.md) and [CLI walk](private-edit25.md)
separately. Repeat on Mac with real focus, marked text, VoiceOver,
clipping and an independent player observer.

## Integrated retest

On `b316a002` (same tree as `a5b4c01d`), run `scripts/test.sh` on
`pkg/desktop pkg/gmactivity pkg/client pkg/gmforms pkg/gmstyle pkg/maps pkg/gmmap`.
All 430 tests passed, including both editor directions and pinned Activity.
The runner reported 426 individual timings. The trial driver passed 10 tests.

The [two Save cases](detached-save25.md) passed again in
`gm-window25/build/evidence/native/run-l5sjL9kl`. Checked 34 rows at
each barrier, six frames, two swaps per session and 1,536 input hashes.
The [four private Map walks](edge25.md) used byte-identical driver and
Rune binaries with the same `849ba037` products. See
`dec28/studio/join-mara-edge25-{names1,driver1,sibproof1,mapproof1}.log`.
Mac and physical checks remain open.
