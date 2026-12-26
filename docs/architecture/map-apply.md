# When does a structural map change commit?

[Map workflow](map-authoring.md) · **Proposed, unverified.** A structural drag or drawing ends in a private proposal. GM Apply accepts one complete change. [Token drags, fog strokes and ordinary CLI pin moves](map-edits.md) keep their current commit rules.

## Preview and decide

Only structural work enters this path. [Ordinary record offers](record-proposals.md)
have a separate durable lifecycle. [Layer edits](map-layers.md#guard-each-change)
and [terrain strokes](terrain.md#commit-or-cancel) use their own guarded GM
commands. A plan that assigns a structural drawing to an artwork layer
must also guard the destination, source, ancestors and membership. Recheck
locks and eligibility on Apply and reversal. Never turn placement into public
permission or let a layer operation edit a building's parts.

The GM's working strokes stay client-local. The [owner](owner.md) plans the same typed intent from Map or the [regular CLI](map-tools.md). At one consistent revision it records the before and after values, affected dependencies and version guards. The GM compares the result in place. Other edits can commit during review.

| Show the GM | Example for Mill Lane |
| --- | --- |
| Moves or stays | The bend, junction sign and new curbs move. The inn, memorial lamp and well stay. |
| Reconnects | The path changes at the fork. Highlight all users that retain an approach. |
| Needs a decision | A shop would lose access, a protected lamp collides or a bridge lacks support. Choose another repair, keep a deliberate break or cancel. |

Recompute and show a fresh plan after any choice, including declining a repair. Never silently drop a dependent edit. An accepted break records a blocked end without a dangling reference. Keep drafts out of Save, history, Stage and Live.

## Hand off a proposal

The owner holds bounded private proposals and temporary media. Give the creator an opaque reference and permitted effects. Require current authority and [scope continuity](audit.md#filter-before-paging) to inspect or revise. The reference alone conveys no access.

On submission, offer the attached trusted GM window a separate review bound to owner, campaign, epoch, window, plan ID, version and digest of the exact effects. Replacing the plan voids that review. Ordinary CLI exit leaves the offered plan available to that GM. Discard on creator revocation, lost GM control, cancel, expiry or [owner shutdown](owner.md#lifetime-and-authority). Without an attached GM there is no durable inbox. A data reconnect must recheck identity and access.

## Apply once

Propose GM confirmation over the trusted channel for structural Apply and reversals, even with no player display attached. An agent may propose, never self-approve. [Ordinary layer and paint authority](map-access.md) grants no structural approval. Ordinary writes and generic batches must not bypass this check. Map approval grants no Presenter rights.

1. Require current GM authority and check the [operation receipt](save.md#commit-protocol) first, even after a lost reply or expired plan. Bind the key to the exact reviewed command, version and digest. Return only the original commit result on an exact retry. Never replay the edit or revive the proposal. Reject changed input under that key. After owner restart, a missing receipt requires a new plan and review.
2. For a new write, require a live matching plan. Inside the serialized transaction recheck owner-derived guards on both sites, geometry, parts, assets, links, junctions, occupancy, exclusions and gate state. Guard membership and absence as well as existing rows. A shop attaching halfway along the old approach must invalidate its removal even if neither endpoint changed. An unrelated note need not conflict.
3. Recheck all constraints. On mismatch reject the whole plan, explain permitted conflicts and require a fresh comparison and Apply. Never silently refit at commit. Bound the request, media, affected set, result and complete reversal before writing. Reject over-budget plans and ask for a smaller edit.
4. Use the existing immutable media and [commit protocol](save.md#commit-protocol). Persist the accepted placements and repairs together. One revision, receipt, journal group and session reversal. On success retire the plan and its review. [Undo](history.md#structural-map-edits) uses the retained reversal. Update [open GM views](sync.md#committed-changes) once. Only affected Next approvals go stale. Live stays held subject to [safety stops](presenter.md#idle-and-reconnect).

Next → [Guarded Undo and Redo](history.md#structural-map-edits) · [Race and retry checks](map-authoring-checks.md#apply-and-reverse)
