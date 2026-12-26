# Did the Blood upgrade preserve the Presenter races?

[Q53](../architecture/matrix.md#q53) · [Verification](../architecture/verification.md#concurrency) · [Mac upgrade record](../../PROGRESS/log.md#blood-v0023)

**Both serial orders and both planted failures survive for the two specified races.** The upgrade lost an independent comparison of library schedulers. Neither version schedules real threads or verifies physical output.

## What the tests actually assert

Compare [before #28](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/b6cb04b/tests/verification/schedules_tests.blood) with [the migrated test](../../tests/verification/schedules_tests.blood) at `11a7071`. In “Both serialization orders preserve privacy with and without schedule reduction”, `race` still calls the same [model.advance](../../tests/verification/model.blood). Two one-shot actors are initially enabled. The first actor finishes, leaving the other as the only choice. No blocking, extra preemption or clock step is possible.

| Starting state | Actor 0 then 1 | Actor 1 then 0 | Mutant for 1 then 0 |
| --- | --- | --- | --- |
| Paused A, reviewed B | Resume promotes B pending ACK. A later dependency edit cannot recall it. | Dependency edit makes B stale and unreviewed. Resume leaves A paused. | Clears staleness and restores approval. Expect `stale.resumed`. |
| Same start after Resume | ACK clears pending, then Loss stops and blanks. | Loss stops and blanks. The late ACK runs only its cancelled guard. | Recreates a pending B and accepts ACK. Expect `loss.revived`. |

Previously `explore_dfs` asserted two schedules and four steps per clean pair with a three-schedule cap. `explore_dpor` had to agree, including on mutants. `shrink_choices` replayed actor choices, enabled sets, events and tag. The v0.0.23 [library change](../research/blood-verification.md#what-changed) removes that API.

Now explicit orders must equal `reduced_orders`, which recognizes just these action pairs and runs the same `race` again. It prunes nothing. Both enabled sets, the reverse cancellation flag and final-state failure tags are checked. `RaceJudge` locks the failure ID, shrinks the count-prefixed tape `[2,1,0]` to `[1,1]`, then replays the first actor with the forced second. Trace equality includes action, cancellation and post-step view. This covers neither generic conflict detection, scheduler bounds and progress accounting nor schedule-specific shrinking. Both paths share a transition function. A common error in the intermediate trace can pass. Replies and delivery intervals are outside this race oracle.

**Process counterpart.** The [J3.3-edit and J3.3-resume selections](../../tests/native/reveal.blood) call [reveal_race](../../tests/native/loss.blood). One leaves the data reply ready but unread before the stale Resume. The other holds the ACK during a later fog edit. These test controlled serializations across real channels. The data request here is a framed `fog.edit`, separate from testing the executable CLI. Neither case establishes arbitrary interleavings or the new public gesture boundary.

## What would change the verdict?

Keep both exact orders and mutants in [the focused suite](../../tests/verification/README.md). A third actor, blocking, retries, a new cancellation point or non-atomic step invalidates the two-order argument. Re-enumerate the enabled graph independently before trusting any reduction. Compare every reply, interval, cancellation and generation with [the real queue and ordered sink](../architecture/journeys.md#j3-reveal-a-clue). Add public sample versus Pause, loss versus final commit and old ACK versus replacement to the expanded model. A transient leak followed by a correct final state fails.

The [Mac report](../../PROGRESS/log.md#blood-v0023) records the bounded test on build 98745495. Its local evidence directory is absent from this checkout. [Linux, recorded histories](../../PROGRESS/queue.md#q53), extended Live Play and [physical D](../architecture/display.md) remain open.
