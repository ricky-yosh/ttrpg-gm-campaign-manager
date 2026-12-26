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

Order the Pause fence against the **receiver swap**, independently of the commit or the arrival of its reply. If the complete terminal plane wins, confirm and hold that publication. If Pause wins, retire the unswapped plane and hold the retained publication from before the gesture, even if a sample was visible. Confirm the applied sequence and digest at the fence. If they cannot be established, stop safely. Show any saved-but-undisplayed result privately until fresh review and Resume or Publish. Never drain it into a hold.

## Cancel, fence or stop

- Escape, invalid target, capture loss, refusal, stale object or dependency before submission closes the gesture without a write. In running mode settle back to the exact safe start with no measurement or brush. A private change may veto the gesture, never substitute its new pixels. If the retained image is no longer safe, revoke and blank. For a no-op restore the start without history. After submission resolve by key even if capture ends. A failed write restores the start only on a confirmed running route.
- Fence the receiver by generation, public revision, gesture and output sequence. Apply complete planes only, acknowledge the applied identity and digest, and reject older or incomplete work. The receiver must invalidate queued and pending swaps before acknowledging a hold, cancel or blank. A canceled sample cannot appear after the fence. Lost identity, failed settlement, ambiguous delivery, failed lease or expired acknowledgement forces [independent blanking](presenter.md#independent-blanking).
- [Pause](presenter.md#serialized-transitions) removes transient results at the fence and holds the last applied publication. Keep it independently of the sample queue. [Blank](presenter.md#serialized-transitions) hides even an already applied publication, discards every unswapped plane and keeps the session open. Stay black until fresh review and explicit Publish. Stop terminates the session.
- Order the **write** separately. A release submitted first can still commit once. Reject a release submitted after the fence. A late receipt reconciles private history only and cannot authorize a swap. An unknown storage outcome triggers the [owner safety stop](save.md#failure-semantics).

Next → [Clue and gesture tests](live-checks.md) · [Independent display evidence](display.md)
