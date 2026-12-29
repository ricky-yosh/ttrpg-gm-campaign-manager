# How much implementation and testing remains?

[Progress](README.md) · [Live queue](queue.md) · [Matrix](../docs/architecture/matrix.md) · [0.0.26 Linux results](joined26.md)

**Eleven accepted requirements still have implementation or test gaps beyond manual checks.**
This is the snapshot at `d830f6f2`. A direct check can be shared.
An implemented check has code or a runnable trial. Qualification requires
evidence on each applicable target. No gate has a full pass.

| Count once within each line | Implemented | Pending | Manual |
| --- | ---: | ---: | ---: |
| 49 accepted requirements | 29 | 14 | 6 |
| [22 followed since the checkpoint](inspect29.md#what-remains) | 8 | 14 | 0 |
| Their 65 distinct direct prerequisites | 42 | 20 | 3 |
| 111 accepted numbered cases | 75 | 20 | 16 |

Of the 14 pending requirements, Q26, Q60 and Q61 have only manual
checks directly open. The other eleven are Q03, Q05, Q09, Q14, Q16
and Q54–59. The separate six manual rows include generated exploration
as well as physical tests. Mac execution by itself cannot close them.

Since this snapshot the [J2-S.10 trial](prepared26.md) was added.
The numbered cases now split into 76 implemented, 19 pending and
16 manual. The requirement totals and the 22 are unchanged.

## Where the 20 pending cases were

- Eight for [layers and terrain](../docs/architecture/map-art-checks.md),
  [transparent sources](../docs/architecture/source-art.md) and
  [scoped operations](../docs/architecture/map-access.md#scoped-map-checks)
  — J1-M.10, .11, .13, .14, J2-M.7–9 and J2-S.11.
- Six for [windows and editors](../docs/architecture/workspace-checks.md)
  — J2-U.2, .4–7 and [J2.5](../docs/architecture/journeys.md#j2-observe-an-agent).
- Three for [previews and proposals](../docs/architecture/record-checks.md)
  — J2-C.3 and J2-R.1–2. Keep the [held check](inspect29.md#what-remains) separate.
- Two for [launcher and Map with notes](../docs/architecture/journeys.md#j1-mac-editing)
  — J1-G.1 and J1-G.3.
- One [prepared edit](../docs/architecture/service-checks.md#record-commands)
  — J2-S.10 under Q13, outside the 22.

## Recount

Filter the queue to accepted scope. Group requirements and numbered cases
by state separately. The [125 cases](../scripts/check-coverage.py) include
12 proposed and two deferred. Count J3 and its seven steps separately.
For the 22 use the union of direct `Needs`. This includes gate R and
excludes J2-S.10. Both R and the hosts prerequisite remain pending.
See `dev-evidence/dec29/blood26/joined/score26.log` beside the checkout.
