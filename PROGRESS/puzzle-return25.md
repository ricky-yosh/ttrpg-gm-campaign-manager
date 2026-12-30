# Can a puzzle window come back through an interrupted close?

[Progress](README.md) · [J3-P.2](../docs/architecture/puzzles.md#puzzle-checks) · [J2-U.6](../docs/architecture/workspace-checks.md#native-hosts)

**The returning editor kept its selection and marked text while the
other puzzle accepted a turn.** This tests the private desktop in two
headless Rune windows, with injected owner replies and synthetic input.

1. Enter `Tea`, scroll the setup 24 points and detach it. Select `ea`
   backwards and start composing `ゆき`. Keep Live paused with a different
   reviewed Next.
2. Press a cell in the other pane. Hold the reply. Request Close on
   the setup, then Quit. Refuse the window return for this turn.
3. Deliver the turn and a late startup reply. Only the matching reply
   advances the board. Choose Keep editing. Reject the delayed Leave.
4. Close again. Transfer the setup and resume input only when trusted.
   Ignore Discard and Close from the retired mount. Commit `雪` once.
   Require `T雪` with both endpoints at byte four. Check the confirmed turn,
   unchanged player state and no queued write or publication.

## Reproduce

Use [these cases](../pkg/desktop/puzzle_hosts_tests.blood), Debian 13
x86-64 and Blood 0.0.25. At `b6fae714` run

    scripts/blood test --engine native pkg/desktop/puzzle_hosts_tests.blood
    scripts/test.sh pkg/desktop/puzzle_hosts_tests.blood \
      pkg/desktop/hosts_return_tests.blood pkg/desktop/hosts_shield_tests.blood \
      pkg/desktop/hosts_siblings_tests.blood pkg/desktop/hosts_tests.blood pkg/gmpuzzle

The focused run passed 23/23. The wrapper passed check, lint and
71/71 tests. Keep
`dec28/studio/puzzle-return25-fit2` and `puzzle-return25-wrapped1`.
`puzzle-return25-names1` and `puzzle-return25-names2` bind each list of
names to the retained native run and timing hashes. The first helper
attempt put the window capability on the wrong function. Two refusals
at `1b788b3a` receive no credit.

The [joined run](edit-page25.md#joined-run) repeats both host tests
alongside Records. Repeat on Mac with native Quit, input methods and window reuse.
This case exercises neither host loss nor the [helper and physical
display gates](../docs/architecture/gates.md).
