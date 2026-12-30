# Which private workflows reached the combined build?

[Progress](README.md) · [Remaining work](scope26.md) · [Map comparisons](inspectors26.md) · [Queue](queue.md#requirements)

**The combined source is `b6d4667b`.** The focused runs below used
Blood 0.0.26 on Debian 13 x86-64 and synthetic fixtures. Each result
belongs to the listed revision. Linux Rune used llvmpipe offscreen.
Keep visible macOS, VoiceOver and physical output separate.

## Start and recover

- **J1-G.1 and J2.5.** [Launcher](../cmd/launcher/main_tests.blood) and
  [private control](../pkg/desktop/presentation_tests.blood) tests at
  `911183a7` passed with [Quit](../pkg/desktop/quit_tests.blood), 31/31
  in `pass2-drive.log`. Duplicate Create preserved the package and name.
  A fresh chooser and Finder path validation selected its original identity.
  Cancel restored the unsent selection. Leave sent no Save. Private data
  replay alone could not authorize a delayed Start.
- **J2-U.4–6.** [Delayed input](../pkg/desktop/host_reuse_tests.blood)
  belongs to its original editor and host generation. Keep dirty returns,
  [lost slots](restore26.md) and [sibling editors](../pkg/desktop/hosts_siblings_tests.blood)
  distinct. `reopen2.log` at `17272761` passed `workspace-path`,
  `record-fields` and `record-review` in `run-A7ExvOyq`. The workspace
  walk compared saved and restored geometry in fresh processes.
- Still run [both starts and channel replacement](../docs/architecture/journeys.md#j2-observe-an-agent)
  on a Mac, including Finder delivery, stale input, lost monitors, Quit,
  private window routing and the [native callbacks](../docs/architecture/workspace-checks.md#native-hosts).

## Edit and review

- **J2-C.3 and J2-R.2.** [Linked previews](../pkg/desktop/link_resume_tests.blood)
  preserve marked input on replay or snapshot. Late denied actions stay
  closed. [Proposal decisions](../pkg/desktop/proposals_tests.blood)
  stay with the editor through a switch or return. Compare conflicts,
  failure, late receipts and repeated clicks against the saved values.
  `wave3b-unit.log` at `ff1d774f` passed 60/60 including adaptive portraits.
  [Owner grants](inspect29.md#what-remains) and visible input remain separate.
- **J2-U.1 and J2-U.7.** Check the [shared style and single override](../pkg/desktop/appearance_tests.blood)
  during a paused, dirty edit against the [mounted trial](mounted26.md).
  For the new [large-text Map walk](../pkg/gmmap/scale_panel_tests.blood)
  keep keyboard selection, value and texture after changing scale. See
  [the panel results](inspectors26.md#input-and-pixels).

## Reproduce

See `dev-evidence/dec29/blood26/joined/` beside the checkout. For local
units run `scripts/blood test --engine native` with the linked files.
Run `scripts/test.sh --trial gm-offscreen` with one `--case` per named
walk. These early walks paired the listed window and driver source
with release build 87671215 from [the earlier joined run](joined26.md).
Use the [native guide](../tests/native/README.md#private-editing-on-linux)
for current matched builds.
