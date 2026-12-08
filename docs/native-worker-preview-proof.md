# Native worker preview and Stop regression (A5)

The explicit GM/Presenter workspace split moved the GM's single Live/Next
preview into Presenter mode. It also accidentally disabled this local-only
preview choice whenever the serial host worker was busy. Separately, the
compact Stop control was unavailable during an accepted initial Open until the
new package was acknowledged.

The existing worker regression now explicitly enters Presenter mode before
Play and preserves its original busy-Next and queued Stop checks. No saved
records, private fields, projection permissions, or host mutation admission are
widened.

- A local Live/Next callback is bound to the exact current host generation,
  mode generation, package path, campaign revision and accepted Presenter
  campaign/presentation revision. The only busy exemption is a normal
  outstanding serial worker ticket. Startup, projector placement, dialogs,
  failure, Stop, reconciliation, dirty/recovered drafts and other active modal
  surfaces retain their guards. The composition toggle and all host-mutating
  commands continue using the original admission.
- The local preview choice changes only what the GM inspects; it does not stage,
  publish, or send a host RPC. A same-package, same-playback result may preserve
  a local choice; a different package cannot inherit a stale selection.
- Explicit Stop is available while an accepted worker action is outstanding,
  including initial Open. The existing sticky queue immediately revokes local
  output and guards the subsequent authoritative Stop against the current
  host campaign. If no campaign opened, or the exact host already reports
  Stopped, the reducer sends no Stop mutation. No automatic reopen or replay
  is introduced.

## Actual synthetic verification

```sh
CAMPAIGN_HOST=/absolute/path/to/campaign \
  CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native \
  python apps/campaign-native/scripts/verify-worker.py /tmp/native-worker-proof
```

The original exact 56578d2 stable binary reproduced both regressions with the
mode-aware script: the actual delayed Play tree contained a disabled
`preview-next`, `LIVE • checkpoint`, and a pending worker, so the original
Next assertion failed; unsupported delayed initial Open produced only two
inspection queries (startup and explicit Refresh), lacking the expected
queued-Stop readback. Neither assertion was relaxed.

The corrected actual Rune journey proves:

1. Play is sent once and its acknowledgement withheld by the synthetic
   pass-through proxy. The actual GM control remains focusable, changes to
   `NEXT • staged`, and shows `Working…`; the wire still ends at the one
   delayed Play with no preview RPC.
2. A second run clicks Stop while the delayed Play remains outstanding. The
   actual tree shows "Player cleared immediately. Waiting for authoritative
   Stop…"; one Play and one authoritative Stop follow, and the final GM
   state is Stopped.
3. Both dropped Save acknowledgement and dropped post-Save refresh retain
   uncertainty and no retry; one actual Save is sent and independent CLI
   reopen reads the persisted authoring exactly.
4. During the delayed unsupported initial Open, the Stop control is focusable;
   a second tree shows sticky local Stop before acknowledgement. The exact
   readback and subsequent explicit Refresh yield Stopped with at least three
   inspections, one Open, and no unnecessary `presentation.stop` mutation
   because the accepted host was already stopped.

The deterministic actual Rune worker test also verifies that local preview
selection during an outstanding serial ticket does not change the ticket or
create a Player projection; a stale frame callback is rejected, as are
failure/Stop/reconcile/startup. Same-scope adoption retains the local selection
but a different package does not. Separate initial inactive Stop admission
test uses the actual serial worker and a hostless reducer to prove no mutation
when no campaign opened.

All journeys use disposable synthetic packages and an owned CLI child. This
is a native headless Rune input/rendering acceptance test, not physical-monitor
qualification.

Verified with the exact locked native default binary SHA-256
`043d22555c50bd7b6d8f5428180cfd159370ad49c0f2cc5aefb2d955d72c2840`
(final rebuild byte-identical), and the stable v26 host SHA-256
`bc504398a4a64ac68e2d3dfbe7c71c7f9806327472e00b448982ccb19cbd5713`.
All 310 native default and all-feature tests, strict all-target all-feature
Clippy, fmt, locked build and the full verifier passed. Independent source,
actual input trees, wire, screenshots and fresh stopped/null-Live CLI readback
were reviewed and approved.

Synthetic screenshots:
[busy local Next](../apps/campaign-native/evidence/native-worker-preview-busy.png),
[stopped](../apps/campaign-native/evidence/native-worker-preview-stopped.png),
[reconciled initial Open](../apps/campaign-native/evidence/native-worker-preview-reconciled.png).
