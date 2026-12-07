# Native optimized Linux candidate proof

**Status: historical local development distribution verified on private Linux X11.** This candidate predates the later combined first-Save correction (`689dc52`) and subsequent native milestones; a new exact current candidate is required. This is not a redistribution, final release, physical projector or legacy cutover approval. The exact candidate source is `74a9de3f55c6b07ae1727a6c0bab86d4678b0d1d` on `rust/native-migration`; later evidence-only commits do not alter that candidate. Original campaigns and React/Tauri reference remain untouched.

## Exact build and verification

The clean committed source was archived and built with locked, offline, no-default-feature release builds for `x86_64-unknown-linux-gnu`, using Rust/Cargo 1.100.1. Headless build took 5m46s and GUI build 11m49s. The root package and native package metadata are Apache-2.0. Both checksum sets were verified independently; the six-file stage contains only `campaign`, `campaign-native`, `LICENSE`, `README.txt`, `manifest.json`, and `SHA256SUMS` (no development binary). The separate local evidence folder is intentionally not included in the payload.

| Evidence | SHA-256 |
| --- | --- |
| Optimized general `campaign` | `5696cecda5be861e9dce85641fbf63fc622bf1f0a0e0bae53d33bca6dcb68e2d` |
| Optimized GUI `campaign-native` | `a8bf43859828c41edf5ed77abb9e691740f83149414d76a00e4bd542b981cf9e` |
| Stage manifest | `68887c7cd49a05cfa0978bb9b0db8aeea1fd6b1788c5fffa5b4a5a9aca315147` |
| Stage SHA256SUMS | `91b56ddb30bb2def15df24997c6bbddb27e88aebf25fcf4cfb4f2a3c07c3b860` |
| Build evidence.json | `7df4128863531f8ee2b76dae606ac29c3d1933984ff6bc1045653a0a61a801aa` |
| Build evidence SHA256SUMS | `ae8a3bebf775580f268b6c4f4f9d75e0bef606aff0bcc4a4e13c127683ec7d72` |
| Standalone actual GUI report | `4b11ded27d6e1142fd057c6edf736eab819c94ef15f6a558778ef9a68d52a99a` |
| Standalone actual GUI verifier | `c08fae28833eb253114590a1746c3af4ff602a8cb3786870390ba1732b5d76a5` |

Local artifact and proof directories (not release downloads): `/tmp/final-linux-candidate-74a9de3/manager`, `manager-evidence`, `startup-proof`, `actual-candidate-proof`. The stage log is `stage.log` in the same parent. Reproducible commands from the repository, with exact pinned Rust toolchain and existing private X11/software Vulkan environment:

```sh
python3 scripts/stage-linux-native.py --revision 74a9de3 --offline --jobs 2 \
  --output /tmp/new-candidate/manager --evidence /tmp/new-candidate/manager-evidence
python3 scripts/verify-linux-native-stage.py /tmp/new-candidate/manager
python3 scripts/verify-linux-native-stage.py /tmp/new-candidate/manager \
  --gui --trace-sibling --evidence /tmp/new-candidate/startup-proof
/usr/bin/python3 apps/campaign-native/scripts/verify-optimized-candidate-x11.py \
  /tmp/new-candidate/manager/campaign-native /tmp/new-candidate/actual-candidate-proof
```

Use new output and evidence directories with existing private parents. See [distribution](linux-native-distribution.md) and [build evidence capture](linux-final-build-evidence.md) for setup/limitations. `CAMPAIGN_HOST` was unset for the candidate proof; it does not test rejection of an explicit override.

## Actual application acceptance

- Packaged CLI synthetic campaign Save/Close/fresh Open passed, twice (headless then GUI smoke). The real packaged X11 GUI opened the exact synthetic writer lock, and `strace` confirmed the actual sibling `campaign serve` launch. The development-fixture environment canary was ignored and did not create a package. No developer binary or tooling flow was used.
- Separate **no-proxy normal-application** test launched the optimized sibling pair from an unrelated private caller working directory, with independent HOME/XDG, private X11/AT-SPI, verified exact owned child identities and normal close/child exit. It used ordinary GUI controls, real keyboard/pointer and independent CLI from the same packaged executable.
- Synthetic NPC draft Cancel and exact private/public edits; Apply without Save leaves public Next old, explicit Save updates Next, Pause keeps the old player image, Resume shows updated public content but no private note. Fresh CLI after Stop reconstructs the entire raw campaign exactly except the deliberately changed owner fields and advancing timestamp; unrelated NPC, workspace layout, and public card remain exact. Fresh optimized GUI reopens the saved owner; normal close and second independent CLI readback match. No proxy wire counts or absence of every transient host operation are claimed.
- All three actual held PNGs (before, after Apply, after Save) are byte-identical SHA-256 `9f98b74279343381c7bc236fac782ee56e1db7d2980de45c0b13252494f5b2d1`; actual Resume differs. Both exact executable hashes were unchanged throughout. Independent reviewer checked both checksum manifests, trace, report, raw readback, screenshots, sibling and normal-exit assertions and approved the bounded proof.

| Actual screenshot | Description |
| --- | --- |
| [Startup](../apps/campaign-native/evidence/optimized-candidate-startup.png) | Packaged normal synthetic startup |
| [Initial GM](../apps/campaign-native/evidence/optimized-candidate-initial-gm.png) | Opened synthetic NPC |
| [Edited draft](../apps/campaign-native/evidence/optimized-candidate-edited-draft.png) | Local owner edits before Apply |
| [Held player](../apps/campaign-native/evidence/optimized-candidate-held-before.png) | Paused frame, exact through Apply and Save |
| [Next before Save](../apps/campaign-native/evidence/optimized-candidate-next-before-save.png) | Old saved public greeting |
| [Next after Save](../apps/campaign-native/evidence/optimized-candidate-next-after-save.png) | New public greeting only |
| [Resumed player](../apps/campaign-native/evidence/optimized-candidate-resumed.png) | Explicit Resume publishes new safe card |
| [Reopened GM](../apps/campaign-native/evidence/optimized-candidate-reopened.png) | Fresh process exact saved owner |

## Gates not established by this candidate

This is verified on private Linux virtual X11 with software Vulkan, not on the owner's physical multi-monitor/mixed-DPI/Wayland environment. No installer, default file association, signing, update policy, external redistribution, physical projector acceptance or Windows/macOS verification is claimed. Third-party compiled-unit/embedded-asset/notice/source/system-library review is separate from code functionality; legal clearance and the final NOTICE/source bundle remain open. Owner's representative legacy package acceptance requires verified copies only; do not remove or modify originals, nor retire the legacy reference. Puzzle runtime approval, recovery retention/history policy and artwork focal/banner decisions remain pending as noted in the [decision register](product-readiness/decisions.md); remaining bounded native functionality is tracked in the [migration checklist](rust-migration-checklist.md).
