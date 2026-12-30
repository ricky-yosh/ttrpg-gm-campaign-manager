# Can an old display confirm the new display's frame?

[Progress](README.md) · [J3](../docs/architecture/journeys.md#j3-reveal-a-clue) · [Q26](../docs/architecture/matrix.md#q26)

**A matching frame number and digest are insufficient.** Lose the
display while the ACK for clue B is pending. The replacement must
start blank and require a fresh Stage, Review and Publish. Withhold
its ACK for the same B on frame 1.

## Debian 13 x86-64

Use Blood 0.0.25 and synthetic `clue-v1`. Keep the logs under
`dec28/studio/ack-order25-`.

- At `2ed3878a`, `scripts/verify-models.sh` passed 8/8. See `model3`
  and `names1`. The [order generator](../tests/verification/replacement_tests.blood)
  exhausted 231 prefixes, 230 edges, depth 8. It inserts an ACK and
  a synthetic private row edit into all 56 positions around the six
  ordered actions. Each order ran on the in-memory owner and receiver.
  In the eight swaps while frame 1 was pending, giving the current ACK
  first confirmed B early. The old bytes still failed. This explores
  only those orders. [General schedules](../docs/architecture/matrix.md#q53)
  remain proposed.
- At `6225d517`, `scripts/test.sh --trial reveal --case J3.6-ack`
  passed with the [lab owner and ordinary CLI](joined25.md).
  `run1` and `proof1` cover `gm-qual25` run `run-eGLqhQT5`.
  The [relay](../tests/native/replacement_ack.blood) sent old, current
  and old ACKs in sequence. The unrelated CLI note committed at revision 2.
  Owner status stayed pending before current confirmation and running
  afterward. Both generations delivered B exactly once and blanked.
  `proof1` matched 86 sources, driver, five binaries, release manifest,
  224 events and 24 player observations.
- On the same sources the focused models passed 3/3. Run `reveal` with
  one `--case` per name for `J3.3`, `J3.5`, `J3.6`, `J3-V.4-applied`
  and `J3-V.5-blank`. All 15 passed (`run2`, `run-NqtK3p99`).
  `proof2` checked the same replacement interval again.

These are fixed process and generated in-memory results. Keep
[generated process replay](../docs/architecture/presenter-checks.md),
Mac runs and [physical blanking](../docs/architecture/display.md) separate.
