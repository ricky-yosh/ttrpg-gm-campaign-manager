# How does a public gesture end exactly once?

[Architecture](README.md) · [Q60](matrix.md#q60) · [Eligibility](live-play.md#approve-a-bounded-scene) · [Delivery checks](live-checks.md#ordering-and-loss)

**Target behavior.** Keep transient output ordered and expendable. A durable edit has its own key, transaction and outcome. A receipt alone can never grant public output.

## From press to release

1. Capture an explicit action on the [trusted GM path](rpc.md#trusted-gm-calls). Bind control and data sessions, host and editor lifetime, gesture ID, current settled public revision and reviewed bounds. Refuse stale generations, pending replacement, missing audience confirmation, missing edit rights or mismatched current versions. Keep the immutable start plane and the validated source. Reset the gesture if its host loses focus, capture or connection.
2. Serialize checks with edits and safety events at the owner. Keep sample numbers increasing within one gesture. Carry absolute approved poses or cumulative accepted coverage. Validate the full path before coalescing. Missing required input cannot be interpolated through a hidden area. Cancel on an irreconcilable gap. Duplicates and regressions have no effect. A late sample after any terminal event is inert.
3. Deliver only independent approved results. **First proposal** uses the existing bounded complete RGB frame path with one in flight and one replaceable pending sample. Reserve priority for fences, lease and stop. Bound work and bytes before allocation. Drop intermediate superseded output, never required path validation, a terminal state or safety work. If overload prevents safe progress, cancel and confirm rollback or blank. No unchecked backlog or “release only” fallback. [Measure](../research/live-map-benchmark.md) before choosing optimizations.
4. Recheck versions, access, current gesture and capacity on release. Use one [normal guarded commit](map-edits.md#commit-and-reverse) for a changed move or one reveal stroke. Reconcile a lost reply from its receipt before retry. Serialize settlement with the decision. Only the matching successful release may advance the pinned public basis by that **exact** allowed delta and its own version changes. Invalidate any older Next or return that depended on the changed versions. Do not recapture the current database. Revoke the old transient authority. An unrelated write cannot become part of the result.

## Saved and visible are different outcomes

Use the release input as the final fully validated target, even if it differs from the last sample. While the write is unresolved report saving. After a successful commit show saved and separately report display pending. On a still-authorized running route send a terminal plane with the committed pose or mask and no measurement. Require matching application and acknowledgement before marking it settled, even for identical pixels. Block another gesture until settlement. Use the same acknowledgement rule for an ordinary running cancellation back to the start.

If the terminal plane wins the swap, Pause holds it. If a fence wins, retire that plane, report the actual hold or blank independently of the receipt and never release the queued result later. A confirmed earlier hold may differ from saved data. Restoration then requires fresh review and Resume or Publish. An unconfirmed outcome requires a safety stop.

## Cancel, fence or stop

- Escape, invalid target, capture loss, refusal, stale object or dependency before submission closes the gesture without a write. In running mode settle back to the exact safe start with no measurement or brush. A private change may veto the gesture, never substitute its new pixels. If the retained image is no longer safe, revoke and blank. For a no-op restore the start without history. After submission resolve by key even if capture ends. A failed write restores the start only on a confirmed running route.
- Fence the receiver by generation, public revision, gesture and output sequence. Apply complete planes only, acknowledge the applied identity and digest, and reject older or incomplete work. The receiver must invalidate queued and pending swaps before acknowledging a hold, cancel or blank. A canceled sample cannot appear after the fence. Lost identity, failed settlement, ambiguous delivery, failed lease or expired acknowledgement forces [independent blanking](presenter.md#independent-blanking).
- [Pause](presenter.md#serialized-transitions) fences the **last visible** frame, including an intermediate pose. Hold it even when it differs from the settled start. Discard subsequent samples. Blank hides and Stop terminates. A pending release ordered first can still commit once. If the fence won before submission, reject release. Never send a rollback into a hold, resurrect output from a delayed receipt or replay private work on return. An unknown storage outcome triggers the [owner safety stop](save.md#failure-semantics).

Next → [Clue and gesture tests](live-checks.md) · [Independent display evidence](display.md)
