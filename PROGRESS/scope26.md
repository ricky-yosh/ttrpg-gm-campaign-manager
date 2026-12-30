# What remains after the private editor and Map changes?

[Progress](README.md) · [Queue](queue.md) · [Matrix](../docs/architecture/matrix.md) · [Gates](../docs/architecture/gates.md)

**Six of the 22 tracked requirements remain pending.** At `a3545220`,
16 have workflow code or an executable acceptance case. The
[matched Debian run](finish26.md) leaves two [CLI failures](finish26.md#what-failed)
unexplained. Full qualification remains open.

| Count once within each line | Implemented | Pending | Manual |
| --- | ---: | ---: | ---: |
| 49 accepted requirements | 37 | 6 | 6 |
| [22 tracked since the checkpoint](inspect29.md#what-remains) | 16 | 6 | 0 |
| Their 65 distinct direct prerequisites | 59 | 3 | 3 |
| 111 accepted numbered cases | 93 | 2 | 16 |

## Six pending requirements

- **Q03 and Q16** need [gate R](../docs/architecture/gates.md) and
  [J2.5](../docs/architecture/journeys.md#j2-observe-an-agent).
  On an awake Mac run both launch orders, replace private control and
  check native host teardown, stale callbacks, draft recovery and routing.
- **Q57** has [one held check](inspect29.md#what-remains) in J2-R.1.
  Revocation before delivery of an offer reply remains unverified.
  J3-R.1 has a runnable isolation case. Its J2-R.1 prerequisite still
  blocks qualification. Do not repeat the unidentified operation.
- **Q26, Q60 and Q61** have only manual checks directly outstanding.
  Repeat [Pause with a CLI edit](../docs/architecture/presenter-checks.md),
  [Live gestures](../docs/architecture/live-checks.md) and
  [portrait return](../docs/architecture/npc-projection.md) with
  a separate audience observer. The receiver alone cannot prove those pixels.

The other six manual rows are Q27–29, Q37–38 and Q50. These include
exploration and cross-target checks as well as physical qualification.
[The two held watch trials](gallery26.md#recheck-the-evidence) have no passing credit.

## On an awake Apple Silicon Mac

Use [matching builds](../docs/builds.md#build-and-run) and fresh synthetic data.
Run [`scripts/test.sh --trial gm-visible`](../tests/native/README.md#visible-private-editing)
on the private built-in display alone. Then compare [native input,
VoiceOver and motion](../docs/architecture/verification.md#ui-completion).
Keep [extended display checks](../docs/architecture/display.md#physical-checks),
[physical puzzles](../docs/architecture/puzzles.md#puzzle-checks) and
[unplugged measurements](queue.md#q38) separate.

## Recount

The [private host and editor cases](arrival26.md) and
[Map cases](inspectors26.md) account for the 16 newly linked executable
cases. Q05, Q09, Q14, Q54–56, Q58 and Q59 now have implementation
coverage across their direct checks. Follow indirect and manual
dependencies before making any verification claim.

Filter `PROGRESS/queue.md` to accepted scope. Count Q rows separately
from numbered J cases. Take the union of the direct `Needs` for the
22, including R. Count J3 and its seven steps separately. Of the 61
requirements ten are proposed and two deferred. Of the 125 numbered
cases twelve are proposed and two deferred. Check
`python3 scripts/check-coverage.py --focus Q54` and repeat by ID.
