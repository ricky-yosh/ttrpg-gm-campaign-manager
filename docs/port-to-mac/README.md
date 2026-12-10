# macOS port research (temporary)

**Implementation and research packet — no native macOS execution or qualification.** The port branch `rust/macos-port` adds the cloud-verifiable platform boundaries and CI; the original research baseline remains recorded here. Baseline `dcf54a16964e6ea7e73c67429558cb18e780f8f2` on `rust/native-parity`, exact Rune revision `7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a`. This folder is a removable research packet; no other documentation depends on it. macOS is the primary intended local-use host for this plan; Linux remains the development and regression host. The previous Linux-first release evidence is unchanged. Apple Silicon is the proposed initial architecture (confirm actual owner hardware before setting the minimum OS/CPU); Intel and public distribution are separate decisions.

- [Compatibility matrix](compatibility-matrix.md): subsystem inventory, portability confidence, estimated work, acceptance and product requirements crosswalk.
- [Platform architecture](platform-architecture.md): reuse Rune and keep shared policy independent of macOS.
- [Core and data compatibility](core-compatibility.md): backend, RPC, CLI, media and copies.
- [Rune GUI compatibility](rune-gui.md): pinned upstream capabilities, concrete gaps and desktop acceptance.
- [Build and distribution](build-distribution.md): native host, stage and distribution boundaries.
- [Implementation and acceptance](acceptance-plan.md): milestones, verification, privacy and release gates.
- [Cloud verification record](linux-verification.md): exact test binary hashes, retained evidence, failures and retests.

Existing [native macOS preparation](../native-macos-preparation.md), [physical qualification](../native-physical-qualification.md), [parity assessment](../native-parity-requirements-status.md) and [cutover readiness](../native-cutover-readiness.md) provide established evidence and constraints. The current exact Linux registry completed 133 cases, 129 original passes and four separate corrected passes, not an all-green original aggregate. Neither that evidence nor an unsigned bundle demonstrates macOS readiness. Porting does not fix unrelated product gaps (rich editing, puzzle runtime, other partial features) or authorize replacing React/Tauri. Never use the only original campaign for testing.

## Handoff status

Cloud implementation and observed regression correction are complete. The optimized Linux candidate and retained exact verification are recorded in the [cloud verification report](linux-verification.md); the frozen 138-case aggregate was nonpassing with all five failed cases separately corrected and passed. The Mac CI workflow is configured but not dispatched and the Apple Silicon target graph resolves, not a native build. An installable Apple Silicon `.app` must be built on a native Mac/authorized hosted runner and qualified on physical owner hardware. Keep Tauri, original campaigns and the existing Linux qualification separate until all appropriate gates pass. No push or merge was performed.
