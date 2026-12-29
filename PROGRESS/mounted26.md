# What did the mounted Linux runs establish?

[Progress](README.md) · [Open checks](scope26.md) · [Matched owner](joined26.md) · [Visual comparisons](sea-glass26.md)

**53 of 55 registered offscreen cases passed on this build.**
Four repeat executions bring the total to 57. Two cases were held,
`watch-pressure` and `watch-overflow`. Keep the [unidentified prior
operation](inspect29.md#what-remains) isolated. No credit for either hold,
native Mac appearance, VoiceOver or a physical player display.

## Reproduce with disposable fixtures

Use [Rune on Debian 13](rune-linux.md#reproduce), x86-64-v3, Blood 0.0.26,
revision `d830f6f2`, build 87671215, driver `d9fd3633`, window `169f4161`.
Run `scripts/test.sh --trial gm-offscreen` with one `--case` for each
entry in that run’s `manifest.json` in order. Each directory below is
under `gm-blood26/build/evidence/native/` beside the checkout.

| Run | Log group | Passes | GM PNGs | Scope |
| --- | --- | ---: | ---: | --- |
| `run-6nF6IVg3` | live21 | 21 | 176 | Movement, Reveal, snap, edges and loss |
| `run-LQaQLLQn` | held10 | 10 | 42 | Save, Watermill, held edits, theme, watch |
| `run-K597THpv` | portrait4 | 4 | 51 | Private and Live portraits, review and theme |
| `run-zASWuP3Q` | edits6 | 6 | 92 | Stale history, planning, initiative, linked Save and collection |
| `run-jkSu7Yu2` | revisits8 | 8 | 91 | Workspaces, Maximize, links, review and theme |
| `run-XEzBgcVO` | watch7 | 7 | 26 | Idle, disconnect, replay, gap, sibling and Save |
| `run-G98YzmS2` | edit1 | 1 | 32 | Private editing, replay, conflict and close |

## Evidence boundaries

- **Q17–18.** In `watch-gap` 999 commits crossed the missing interval.
  Installed revision 1022, then caught 1023. The input digest matched
  the uninterrupted control. Validate [attachment and control replacement](../docs/architecture/journeys.md#j2-observe-an-agent)
  separately. The digest alone cannot establish the meaning of each field.
- **Q57–59.** The single-field review repeated 22 identical PNGs.
  The [shared and local radius change](windows26.md) ran three times.
  Across repeats, differences in the style and watch control frames were
  confined to the GM timer at x 128–136, y 60–69. No player image is
  inferred from a GM screenshot.
- **Q26, Q60–61.** The receiver trace shows two swaps around Pause and
  Blank in the reconnect control. In the [Live cases](boundaries26.md)
  check payloads, ACKs and termination independently of the GM images.
  Named portrait delivery is a receiver check. The full mounted caption
  workflow remains open.

See `../dev-evidence/dec29/blood26/joined/` logs `<group>-1.log`,
`<group>-1-proof.log`, `group-checks26c.log` and `group-delta26.log`.
Three original trace checkers stopped on outdated expectations. The
retained `-proofb.log` files for held10, portrait4 and watch7 check the
same runs including the fifth style frame, portrait sizing and the
additional input witness. 510 image hashes and dimensions matched.
`focus-save-reopen` and `held-edit` have trace evidence only.
