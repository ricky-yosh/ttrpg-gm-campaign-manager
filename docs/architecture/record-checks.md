# Can the GM check a link or review an offer without losing work?

[Linked-record cards](link-previews.md) · [Record proposals](record-proposals.md) · [Matrix](matrix.md#native-editing)

These are **acceptance plans**. Use disposable data and reset before each
case. Check the owner on Linux and macOS with the [real CLI and trusted test GM](presenter-checks.md#test-channels). Run window cases in the visible Mac
app. Record [comparable screenshots, interaction traces and assertions](verification.md#ui-completion)
including failures. Keep results by build and target in the [log](../../PROGRESS/log.md).

## The ferry fixture

Link *The Midnight Crossing* and *The Last Ferry* to NPC `npc:mara`
(name “Mara Venn”, text “Miller”), Old Watermill, the Millers’ Guild,
the Guild Ledger, *The missing apprentice*, a note on a third session and an encounter
with Mara first. Link Mara to the mill. Give her a Guild membership and a
friendly tie with role “Chair” to another faction. Give a second NPC the
same name but a different ID. Save private sentinels in a restricted target,
a note, a related field and encounter statistics. Include an unrelated draft
with marked text. Repeat in a second campaign with reused IDs and distinct
sentinels.

Run standalone and reopen cases with output stopped. Repeat the preview,
review and decision interactions with [ordered observations](presenter-checks.md#actions-and-oracle).
With A running and again paused with reviewed B, require no automatic
staging, approval, player delivery or change to Live.
Inspect Next, accessibility descriptions, denied replies and diagnostics for
forbidden values. Count safety signals separately. On restart or loss of
trusted control require [blank recovery](presenter.md#idle-and-reconnect).

## Preview a saved link

- **J2-C.1** Enumerate the [summary fields](link-previews.md#what-the-gm-learns) for all eight target types. Match an independently prepared allowlist, including a membership but no spurious roster entry for the Chair. Verify the correct namesake, turn actor and parent session. Hide one edge, endpoint or field per trial. Compare results with a fixture lacking that detail, including limits, ordering and counts. Reject link-only, history-only and cross-campaign access. Missing and forbidden targets must yield identical unavailable states.
  - Add a cycle, a long combining sequence, an emoji family across the truncation point and markup with a URL. Assert bounded plain text, intact graphemes, no recursion or network activity. Revoke access after request but before reply. Require no stale bytes or selectable target. Compare head, journal, receipts and stacks before and after every read.
- **J2-C.2** Reproduce [29](../design/README.md#d29) in the running GM window. Compare the Mara card in *The Midnight Crossing* and, separately, the Old Watermill → card → away → thread sequence in *The Last Ferry*. Retain captures around 0:03 and 0:06. At enlarged text and near a window edge, traverse onto the card without dismissal, linger, then press Escape. It must stay closed until a new trigger. Confirm that plain prose matching a name or ID does nothing.
  - Add a draft-only link to a saved record. Confirm the preview read contains no draft bytes, creates no saved edge and checks target access. Remove the link during resolution. Supply false source, relation and direction on saved-link reads. Require no unauthorized summary.
  - Move the trigger to a detached editor while a response is pending. Reuse the old host ID and reject the late card. Repeat by keyboard and VoiceOver without a pointer. Check the same summary, focus ring, dismissal, explicit Open and return. Make the target dirty. Preview only saved text, then Open the existing draft. Compare source draft bytes, selection, caret, scroll and group membership against a no-navigation control. Test the [response budgets](link-previews.md#resolve-against-one-committed-state) with a delayed owner and an unresponsive one.
- **J2-C.3** Race Mara → mill → Mara with reversed reply order. Commit a CLI rename, unlink, and valid unlink-plus-delete in separate trials. Lose authorization, switch campaigns, restore an epoch and reconnect with both retained and expired journals. Check only the currently authorized result can appear. Clear unavailable text and actions together. Require fresh intent after reconnect. Neither stale replies nor Back can reopen the wrong record.
  - Keep changing an input faster than summaries return. Verify bounded work and one deadline, then a successful fresh preview when the target stabilizes.
  - Repeat while composing a note. Send Return and Escape to the input method. Compare keystrokes, guards, composition, focus, camera and [draft state](sync.md#protect-the-draft) to a no-preview run. Save explicitly, reopen offline and require the saved links without a card, return point or leaked draft.

## Submit and decide

- **J1-R.1** Discover the [authorized proposal operations](record-proposals.md#who-may-act) on an ordinary CLI. Submit just Mara’s text “Head miller” from a standalone process. Let the last client and owner exit. Reopen offline as an authorized GM. Require the same ID, version, author scope, base, before and proposed values. Confirm the saved text is still “Miller”. Repeat with replacement, withdrawal and rejection before and after reopening under verified account continuity. Nothing pending, superseded or rejected changes content head, versions, journal, Activity, sync cursor or reversal stacks.
  - Drop a lifecycle reply after each transition. Reconcile the original key in the same epoch. Require one transition and the original result, even after another decision. A changed command under that key fails. Never infer current status from an old receipt.
- **J1-R.2** Offer a name and text change. In separate trials accept both, or keep the name and accept text only. Before confirmation require no saved changes. After confirmation expect the exact selected values, an explicit disposition for the omitted unit, one GM-origin content revision, one group, receipt and eligible reversal within budget. Preserve the original declaration separately. No rejected value may appear in the group. Undo and Redo restore only the accepted fields as fresh edits. Neither reopens the offer.
  - Make a membership friendly in one complete affiliation edit and verify the roster after reopen. Refuse partial edges, duplicate pairs, dangling or repeated links, empty results, unknown fields, permission changes, map commands and raw patches. Race replacement, withdrawal and rejection against acceptance in both orders. At most one transition from the reviewed version may win. Confirm the losing decision cannot affect a successor.
  - Move a note to the other session and replace its ordered links. Keep its text. Verify both inverse views after reopen. Repeat with explicit clears, omitted fields and a missing parent. The first two must remain distinct. The invalid parent must prevent the whole edit. Try to reuse a successful key with a different selection and require rejection.
- **J1-R.3** Change the target and change it back, remove a target legitimately or race an endpoint or membership collection change with acceptance. Require stale refusal, intact unrelated work and a fresh comparison after explicit revision. An unrelated note edit alone must allow acceptance. Repeat with [rollback and recovery](save.md#failure-semantics) at lifecycle write, content commit and lost reply.
  - After exclusive recovery accept only the complete old tuple (pending, old record, no decision receipt) or the complete new tuple (closed, new record, matching decision and Save receipt). Reconcile before retry. No second edit after a lost reply, even with the old review gone. Reopen clears session stacks. Restore to a fresh epoch rejects old references, receipts and requests. Run the [format refusals](migration.md#future-native-editing-data) including a broken decision link. Require quarantine and verify an older writer cannot alter the closed package.

## Authority and the GM window

- **J2-R.1** Compare CLI help, negotiated schemas and direct RPC. A proposal-only caller with permitted reads can offer but cannot write, decide, Apply or publish. A writer without proposal rights can still make a guarded direct edit. A claimed GM, another author, a stale binding and a stolen ID or key convey no additional rights. Probe lists, pages, hints, counts, receipts, retries and errors for hidden data. Revoke creator access, GM write authority or one referenced read after review, then separately before delivery. Fail closed. Exercise the [continuity limit](audit.md#filter-before-paging) across processes and owner changes.
  - Reopen as the same local account, then try a different installation, a copied binding and a scoped proof after owner restart. Only the first may continue a local submission. Require blocked decisions for unprovable authors, safe rejection by an authorized GM and no leaked proposal values. Two full local clients share one quota.
  - Exercise the [trial limits](record-proposals.md#reconnect-and-recover) at and one over capacity, including campaigns with multiple proven authors. Measure admission and list latency. A seventeenth summary needs another page. Require no eviction, partial decision or exposed count. At capacity reject or withdraw an existing offer and use the freed space. A malformed or stale continuation cannot disclose another page.
  - While paging the inbox, revise a hidden offer between pages. Compare hints, continuations and authorized results with an unchanged control. Revoking the reader's own grant must invalidate the page before delivery.
- **J2-R.2** Compare Mara’s [single change in 16](../design/README.md#d16) before review, during comparison and after confirmed Save. Use `text` for “Miller” → “Head miller”. Capture the comparison at 0:02 and confirmed result at 0:06. Check every derived copy of that value for staleness. Repeat with two units by keyboard and VoiceOver. Check exclusions, disabled acceptance, stale base/current/proposed values, rejection and Escape. Record delayed acknowledgement and failed Save independently. No premature success.
  - While typing, lose an inbox hint at unchanged campaign head. Reconcile on focus and periodic check separately. No forced navigation, cue or interrupted composition. Try Accept with a conflicting draft in a hidden tab, then in a detached window. Block both. Race a direct edit with a dirty target. Preserve [base, local and incoming](sync.md#protect-the-draft) separately from the offer. Resolve the draft explicitly, replace the stale offer, reconnect, review again, accept once and reopen. Compare the saved record and provenance with the CLI and authorized GM observations.

## Player isolation

- **J3-R.1** [Stage a public label](../../PROGRESS/proposal-loss25.md#identical-public-pixels) on Mara with “Miller” only in private text. Submit, inspect, revise and reject a change. Preserve the reviewed candidate and approval. Accept a fresh proposal changing private text on that captured record. Require identical public pixels but stale approval. Refuse promotion, stage again, review and explicitly Publish or Resume. Expect exactly one matching delivery with no private value or proposal metadata. Repeat with an unrelated record and require approval intact. [Lose control during review](../../PROGRESS/proposal-loss25.md) and reject every old action after reattach. Accept only after fresh review. Retry once, require one revision and keep the player blank.

Next → [Generated replay](presenter-checks.md#qualification-and-replay) · [Physical display](display.md#physical-checks)
