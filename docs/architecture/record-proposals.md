# How does the GM review a proposed record edit?

[Q57](matrix.md#q57) · [Design 16](../design/README.md#d16) · [Acceptance](record-checks.md#submit-and-decide) · **Accepted.** [Linux checks](../../PROGRESS/review25.md) cover part of the workflow. Mac verification remains open.

An agent can offer a private edit for the GM to decide later. In Records on Mac,
open Mara Venn and choose **Review agent proposal**. Compare **Current** “Miller”
with **Proposed** “Head miller” (0:02). **Reject** closes the offer. **Accept edit**
saves exactly the reviewed change. Use the private `text` field on `npc:mara`.
The pictured Occupation field and portrait remain illustrative. Linux stays headless.

This path is optional. [Direct CLI edits](../../cmd/campaign/README.md#edit-with-version-checks)
and Save keep their guards. Matching writes never accept an offer. [Structural map Apply](map-apply.md)
has separate transient plans. [Draft conflicts](sync.md#protect-the-draft) concern committed edits.

## What can change?

Submit named, typed replacements on **one existing record**. Preserve omitted
values on its guarded base. Show an explicit empty string or empty list as a clear.

| [Record](../../pkg/model/records.blood) | Selectable units |
| --- | --- |
| NPC, faction, location, item, thread or session | Name, text and the complete ordered links list, each independently. |
| Session note | Text, session reference and complete links list. Require a session. |
| Affiliation | The complete NPC, faction, kind and role together. Show the resulting roster change. |

A links replacement covers the [ordinary record types](../../pkg/catalog/proposals.blood).
If either list includes a map, use the [guarded map operations](map-access.md)
instead. Other proposal fields still preserve the entire saved list.

Apply [model](model.md) and [link checks](../../pkg/model/links.blood) to the entire result.
Reject blank names, repeated or foreign links, missing or mistyped endpoints and duplicate
NPC/faction pairs. Derive rosters from membership edges alone. Reject no-ops, duplicate or unknown
fields, arbitrary paths, inverse lists, access rules, public fields and owner metadata.
Creation, deletion, encounters, media, maps and puzzles stay outside this workflow.

**Scope for review.** Keep acceptance to one existing record. A batch could
link new records or combine unlinking with deletion, but would need group
comparison, explicit removal review and shared conflict handling. Revisit
that extension separately. A GM who needs a coordinated edit today can
still use [guarded group Save](save.md#commit-protocol).

## Who may act?

Extend the [catalog](rpc.md#private-editing-access) and CLI help. Bind discovery
and dispatch to current grants. A proposal-only connection has no direct write
capability. A direct writer can continue to edit without sending an offer.

| Caller | Operations and limits |
| --- | --- |
| Ordinary CLI | `proposal.submit`, `proposal.get`, `proposal.replace`, `proposal.withdraw` and `proposal.receipt` for its own offers. Require `record.propose` and independent `state.read` coverage. `record.propose` alone grants no read, content write or decision rights. |
| Trusted GM window | `proposal.inbox`, `proposal.review`, `proposal.reject`, `proposal.accept` and `proposal.receipt` for GM decisions. Require [inherited control](rpc.md#trusted-gm-calls) and current `state.read` and `state.write` grants on the linked GM data session. Deny GM operations on the ordinary socket, even to editors. |

Bind calls to the verified peer, session, owner nonce, package, campaign and epoch.
Recheck authority before lookup, comparison, each page, decision and retry. Cover the target,
affected fields, old and new references, derived effects and retained values under both
[original and current policy](history.md#historical-access). Withhold incomplete comparisons.
Filter before counts, hints and paging. Return the same unavailable result for missing and
hidden offers. IDs, keys, labels and declared actors grant no authority.

Record the verified author scope, grant and policy versions, origin channel and
declared actor (human, agent or unknown). Store no credentials. Use that same
scope for the per-author quota and [continuity checks](audit.md#filter-before-paging).

- **Full local account.** All full-grant ordinary clients authenticated as
  [local](../../pkg/runtime/sessions.blood) share one author. For continuity,
  require the same installation and independently checked OS account binding
  as at submission. Match a non-secret installation identifier from private
  local state and the [peer account](../../pkg/ipc/posix.c), never a package
  assertion alone. On reopen the fresh owner must rederive local grants under
  current policy, capped by the recorded scope. No per-agent isolation follows.
- **Restricted session.** Bind the offer to owner instance and scoped caller.
  Resumption requires the original proof and grant set. Exit alone preserves
  the offer while the owner retains the binding. Expiry, eviction or restart
  prevents reclaiming it, even by another session with identical grants.

Block acceptance if either party's authority is revoked or cannot be proved.
For an unresumable author, an independently authorized GM may close the
blocked version by rejection without receiving restricted values. Accepting
the intent requires a fresh authorized offer. No new grant revives an old review.

## Hand off and revise

1. Supply campaign, epoch, fresh operation key, target ID, replacements and expected
   [versions](../../pkg/model/edits.blood) from one snapshot. At one queue barrier the owner
   derives and checks all guards. Include the target, old and new references, affected
   membership and link collections, expected absence and every dependency of the effects.
2. Store an opaque offer ID, version 1, provenance, base values, guards, normalized changes,
   effects and digest. Return a **Pending** receipt with ID and version. The offer survives
   standalone CLI exit without an attached GM, owner shutdown and ordinary reopen.
3. The creator may replace the same target at its expected offer version with a complete
   newly guarded change. Advance the version and void older reviews even if values recur.
4. Creator withdrawal or GM rejection closes the exact pending version even when stale.
   The first valid transition wins. A late request cannot retarget a replacement or reopen
   an accepted, rejected or withdrawn offer. A fresh lookup reports the current status.

Keep a private decision record for the epoch with offer ID and version, author
and deciding scope, owner-assigned order, outcome, selected and excluded unit
names, digest and any content receipt link. Show the creator only authorized
status. Superseded versions retain lineage and receipt identity without old
proposal text. Do not use this ledger to reconstruct cleared Activity.

## Compare in Records

Show a quiet **Proposals** list and an entry on the affected record. Never steal focus,
reflow an active editor or trigger [Follow](follow.md). Show the source, declared actor, target,
version, current and proposed values, changed links and dependent effects on request.
Flag values that existing history grants would share. Expand long values in full. Use inert
text. Label clears, removals and states for VoiceOver. Provide visible focus, keyboard
controls and static feedback with reduced motion. Escape restores focus and leaves the offer pending.

Start with the whole change. Choosing **Keep current** on a unit requests a new
owner-validated candidate. Show the exact result and list every excluded unit under
**Will reject**. For example, keep Mara’s name and accept only her text. **Accept edit**
commits the candidate once and rejects the remainder in the same decision. No unit
saves separately. Disable acceptance for empty, invalid or incomplete results.

Bind a temporary review to the [host and editor lifetimes](windows.md), control and data generations, owner, package,
campaign, epoch, offer ID and version, guards, policy, selection, exclusions and digest of
exact effects. Closing, new choices and changed scope void the review. Block acceptance
while an overlapping draft is dirty, saving or uncertain in **any** tab, including hidden and detached editors. Recheck immediately before submission. Resolve the [draft](sync.md#protect-the-draft)
separately and review again. Never merge drafts into offers.

A changed guard makes the offer stale, even after an identical rewrite. Unrelated edits
leave it eligible. Show the permitted base, current and proposed values or a deletion notice.
Require explicit replacement against fresh versions and a new comparison. Never silently rebase.

## Save once

The [owner](owner.md) stores pending offers and lifecycle receipts in private tables in the
same database. Require a [new admitted schema](migration.md#format-and-compatibility).
The [current format](../../pkg/storage/state.blood) checks exact tables and one content receipt
per revision. Persist each submit, replace, withdraw or reject with its separate receipt
atomically. Leave records, revision, journal, Activity, reversal stacks and sync cursor intact.

Require a fresh key per mutation. Use a [Save key](save.md#commit-protocol)
for acceptance and a separate namespace for all other lifecycle operations
within a campaign and epoch. Bind each to the canonical command, authenticated caller and
authority class. Retain minimal results and digests for the epoch. After authorization check
receipts **before** live offer, review or version checks. Exact retries return the original
result. Reject changed input under a used key. A receipt never revives an offer.

Acceptance names the exact review, version and digest. For a new write, require a live
match. Inside the serialized [Save](save.md#commit-protocol), recheck both parties’ authority,
pending version, guards, full result, digest and [snapshot capacity](sync.md#large-replies).
Refuse any mismatch. In one transaction retire the offer, record the GM decision and
excluded fields, write changed rows and collection versions, advance one revision and append
one private journal group with both access classifications and one GM Save receipt.
Link that receipt to the decision and require GM authority on every lookup, including
exact retries. Discard superseded and closed offer payloads.

Show **Change accepted · Saved** (0:06) only after confirmation. Refresh derived summaries
when applying the [committed group](sync.md#committed-changes). The clip’s subtitle still says “Miller”.
Attribute the edit to the GM channel. Keep proposer attribution separate. Apply [session Undo](history.md)
limits. Undo never revives offers. Neither history clear alters them.

## Reconnect and recover

After a durable transition send a private hint. Refresh the authorized inbox on hints, attach,
focus and the existing [head check](sync.md#subscribe-without-a-gap) even at unchanged revision.
Bind pages to one authorized list version, scope and connection. Restart on
visible change. A hidden offer cannot trigger hints, skip positions or
invalidate another caller's page. Ignore late replies.
On loss suspend decisions and clear reviews. Preserve drafts and input state. Reconcile
receipts and catch up privately before fresh review. Data reconnect grants no control.

The [Mac window](../../pkg/desktop/proposals_store.blood) records a private receipt
query before sending a decision. The file holds only an opaque scope, the key and
whether this was an acceptance. It sits outside the package and diagnostics. The
scope binds the package, campaign, epoch, installation, OS account and GM role.
A fresh trusted window [asks the owner](../../pkg/desktop/proposals_control.blood)
for that receipt under current grants. It never resends the decision. A stale
query can confirm an earlier result. A confirmed absence requires fresh review.
A denied lookup stays **Unconfirmed**. Without the file the window starts with
the authorized inbox. An unreadable or mismatched file disables decisions and
leaves the file and drafts intact.

Rollback preserves offer and content. On a lost reply show **Unconfirmed** and suspend dependent edits.
On unknown storage outcomes stop and [recover exclusively](save.md#failure-semantics)
with sidecars intact. Validate offers, decisions and receipt links before serving. Only
confirmed absence allows a still-valid retry. After restart require fresh review for
an uncommitted acceptance. Denied lookup stays unknown. Protect offers in backups.
Restore and upgrade start a new epoch. Leave old offers, receipts and operations behind.

Trial limits are 64 open offers per campaign, 16 per author, 8 MiB combined, 256 KiB per
encoded offer including guards, 64 referenced records and 16 summaries per page.
Enforce [wire limits](rpc.md#wire-contract). Reserve room to close offers. Refuse excess work
before writing. Never evict pending offers to make room. Measure open time,
list latency, receipt growth and typing responsiveness under load. Fetch
details on demand. Coalesce inbox refreshes and cancel superseded reads.
Trial a 100 ms p95 for the first local summary page on a warm owner with
a full inbox. Never block keystrokes or delay a safety stop to finish review.

Keep proposal data out of ordinary snapshots, search, Activity, diagnostics, [Next and player output](presenter.md).
Acceptance invalidates only affected Next approvals. Live stays fixed even during Pause, subject to
safety stops. Publishing eligible content still requires fresh staging, review and explicit Publish or Resume.

## Design precedents

[Google Docs](https://support.google.com/docs/answer/6033474?hl=en) supports individual review
and previews. GitHub supports [batching suggestions into one commit](https://docs.github.com/en/pull-requests/how-tos/review-pull-requests/incorporating-feedback-in-your-pull-request)
and [dismissing stale approvals](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches#require-pull-request-reviews-before-merging).
Here unit choices produce one fresh comparison. This lets the GM keep a
preferred name without applying half an affiliation or racing a later edit
between two saves.
[RFC 9110 §13.1.1](https://www.rfc-editor.org/rfc/rfc9110.html#section-13.1.1) describes strong
preconditions and [RFC 5789 §2](https://www.rfc-editor.org/rfc/rfc5789.html#section-2) requires
atomic patching. We apply these principles through typed local JSON-RPC and epoch receipts.
