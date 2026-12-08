# Current optimized native Linux candidate proof

> **Historical artifact:** this report covers `43cf2fc`. The
> latest focused optimized stage and its exact evidence are recorded in the
> [consolidation audit](native-consolidation-audit.md). All remaining notice
> and release limitations continue to apply.

**Status: verified local candidate, not approved redistribution or full legacy cutover.** Exact candidate checkout `43cf2fcc7fe965617ff3caf8854a8381c4c12024` on `rust/native-migration`, with native feature source frozen at `3dc8f06`. This supersedes the [historical `74a9de3` candidate](native-optimized-linux-candidate-proof.md), which predates the first-Save correction and later native workflows. No legacy code or original campaign data was removed.

## Exact artifact

The clean committed Git archive built the locked, offline, default-off optimized `x86_64-unknown-linux-gnu` general CLI and Rune GUI in 5m27s and 11m30s, respectively. Both SHA256SUMS sets passed. The stage is the same six-file allowlist and contains no `campaign-debug`/fixture binary. Separate local build evidence is not included in the payload.

| Evidence | SHA-256 |
| --- | --- |
| General host `campaign` | `676806bc40e21ccdcfa362b5b71b697b1f03734cb618cbdf1485bf97b46d5f62` |
| Native `campaign-native` | `a7f9badb3224b91024e10cc35645d2132b59a21bf2f9a46fb3a65b5a01e4204c` |
| Stage manifest | `af15dbd1a32750114dfbcf4098225353f46ad3e186beb4d14a5d6717826d594d` |
| Stage SHA256SUMS | `29d130cd82b9bdb1cee442074c0535e49b9761540c9054c9b902953c9f3609a6` |
| Build evidence.json | `3fad1a58e323cd2ee8d9ce46e28a8c52ab78ce75cf694f105c1d49476567445b` |
| Build evidence SHA256SUMS | `d1eb2ae0155d0a88348ab06153b2817ca77f9720ddc1929871167dbd448cb8cd` |
| Startup execve trace | `e930c45a303f40c3d2dca5abc33ae16b59125d0f7e44f1d275f5db64f84e72e3` |
| No-proxy GUI acceptance report | `39892e9964de9e3631e22719829b2c67f7053bf6cbb1c6d26f30899357982f48` |
| No-proxy combined first-Save report | `3d54c0f6b4d93b9f10e35826b82d7dfa9636fbb99207783dd153877ac423232e` |

Local directories: `/tmp/final-linux-candidate-43cf2fc/manager`, `manager-evidence`, `startup-proof`, `actual-candidate-proof`, `first-save-proof`; stage and test logs in their parent. These are local review artifacts, not distributed downloads. Use unused paths with existing private parents and the documented pinned Rust toolchain plus private Linux X11/software Vulkan environment:

```sh
python3 scripts/stage-linux-native.py --revision 43cf2fc --offline --jobs 2 \
  --output /tmp/new-candidate/manager --evidence /tmp/new-candidate/manager-evidence
python3 scripts/verify-linux-native-stage.py /tmp/new-candidate/manager
python3 scripts/verify-linux-native-stage.py /tmp/new-candidate/manager \
  --gui --trace-sibling --evidence /tmp/new-candidate/startup-proof
/usr/bin/python3 apps/campaign-native/scripts/verify-optimized-candidate-x11.py \
  /tmp/new-candidate/manager/campaign-native /tmp/new-candidate/actual-candidate-proof
/usr/bin/python3 apps/campaign-native/scripts/verify-first-save-x11.py \
  /tmp/new-candidate/manager/campaign-native /tmp/new-candidate/first-save-proof
```

## Actual optimized acceptance

All four commands passed: packaged CLI synthetic Save/Close/Open, actual isolated X11 startup with exact sibling `campaign serve` execve and ignored development fixture, no-proxy actual optimized GUI journey, and the combined first-Save regression on the exact optimized sibling pair.

The general GUI journey used ordinary application launch from an unrelated private caller working directory with private HOME/XDG and `CAMPAIGN_HOST` unset. It verified Cancel/edit/Apply/Save, old saved public Next before Save, new Next only after Save, and exact held player pixels through Apply and Save (all three PNGs SHA `9f98b74279343381c7bc236fac782ee56e1db7d2980de45c0b13252494f5b2d1`). Explicit Resume/Stop, private canaries excluded, normal native and owned host exits and independent whole raw CLI readback and fresh GUI reopen passed. The separate first-Save journey used literal blank ordinary launch, mixed NPC public/private draft **combined first Save without Apply**, later retained draft Cancel on Open and combined Save, exact whole raw independent CLI after normal exits and fresh GUI reopening. Both reports record unchanged exact staged sibling hashes, launches and screenshot hashes. Independent reviewer approved both checksums, trace, reports, child identities, raw deltas, held screenshots and normal fresh reopen.

| Actual current screenshot | Evidence |
| --- | --- |
| [Packaged startup](../apps/campaign-native/evidence/current-optimized-startup.png) | Ordinary optimized synthetic startup |
| [Held player](../apps/campaign-native/evidence/current-optimized-held-before.png) | Byte-identical through Apply and Save |
| [Next before Save](../apps/campaign-native/evidence/current-optimized-next-before-save.png) | Old saved public greeting |
| [Next after Save](../apps/campaign-native/evidence/current-optimized-next-after-save.png) | New public greeting only after explicit Save |
| [Resumed player](../apps/campaign-native/evidence/current-optimized-resumed.png) | Explicit Resume publishes the safe snapshot |
| [Fresh GM reopening](../apps/campaign-native/evidence/current-optimized-reopened.png) | Saved owner restored |
| [Local draft before first Save](../apps/campaign-native/evidence/current-optimized-first-save-before-first-save.png) | Ordinary unsaved campaign combined edits |
| [First Save result](../apps/campaign-native/evidence/current-optimized-first-save-first-save.png) | Clean exact accepted dossier; no recovery |
| [Retained draft Save](../apps/campaign-native/evidence/current-optimized-first-save-retained-save.png) | Explicit Save after canceled switch |
| [Fresh first-Save reopening](../apps/campaign-native/evidence/current-optimized-first-save-reopened.png) | Exact persisted owner |

The separate [current candidate notice correlation](linux-current-candidate-notice-review.md) verifies exact compiled inputs, matching embedded assets and immediate ELF metadata without establishing redistribution clearance. No proxy wire-level action count, override rejection, all-workflow optimized acceptance, physical projector placement, other OS, or external release qualification is claimed. Current unit and actual selected debug acceptance, retained failures, owner decisions, representative old package and physical/legal gates are summarized in [cutover readiness](native-cutover-readiness.md) and the detailed [migration checklist](rust-migration-checklist.md).
