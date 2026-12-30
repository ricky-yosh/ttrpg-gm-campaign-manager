# How can the GM preview a linked record?

[Q56](matrix.md#q56) · [Acceptance](record-checks.md#preview-a-saved-link) · **Accepted.** [Mounted Linux evidence](../../PROGRESS/review25.md) covers the saved NPC. [The Last Ferry](../../PROGRESS/ferry25.md) adds the location and thread. Mac verification remains open.

While running a session, the GM can check a [linked record](matrix.md#q05)
without leaving the sentence. In [design 29](../design/README.md#d29),
hover *Mara Venn* in *The Midnight Crossing*. In the clip for *The Last Ferry*,
hover *Old Watermill*, move onto its card (0:03), then check *The missing
apprentice* (0:06). The session stays in place.

Use the same behavior for **Linked records** rows, incoming links, roster
entries and inline labels rendered from those same typed references. Bind
the label to the target ID when rendering. Authoring arbitrary links inside
prose is outside this scope. Never parse names or ID-like text as links.
The pictured layout, portraits, generated decoration, rich text editing and
[map pin hover](../design/README.md#d14) remain outside this decision.

## What the GM learns

[World Anvil](https://www.worldanvil.com/learn/bbcode-tutorials/tooltips)
offers article previews and custom snippets.
[Kanka](https://docs.kanka.io/en/latest/features/mentions.html) resolves mentions
by ID, limits nested expansion and substitutes plain text for inaccessible targets.
Use saved excerpts so the GM maintains each fact in one place.
Related names stay inert to prevent cycles. [Foundry journals](https://foundryvtt.com/article/journal/)
distinguish entry, page and secret content. Resolve each displayed field
and relationship independently here, including the target's heading.

Show **GM only**, the kind and the saved name where present. Use only these
[record fields](../../pkg/model/records.blood) and [relationships](model.md).

| Target | Context below the heading |
| --- | --- |
| NPC | Excerpt of `text`. Show a linked location and a membership faction when available. Show a role only with its affiliation. |
| Faction | Excerpt of `text` and members from committed membership edges. Friendly, enemy, unclassified and role-only ties confer no membership. |
| Location | Excerpt of `text` and directly linked NPC names. A link alone implies no residence. |
| Item, story thread or session | Excerpt of `text` and names from `links`. Never infer ownership, status, checklist progress or a current objective. |
| Session note | Use “Session note” as the heading. Show its parent session name and an excerpt of `text`. |
| Encounter | Show whose turn it is from `participants[turn].actor`. Omit statistics, conditions and token details. |

Show up to two related names, in stored link order or stable ID order for
derived sets. Filter before choosing names. Require access to the source
relation and target identity before showing a saved link. Omit empty or inaccessible
details without counts or placeholders. Limit the whole summary to 512 UTF-8
bytes, including ellipses. Preserve the heading first. Truncate plain text
at grapheme boundaries. Never expand a second card, load media or fetch URLs.

## Inspect or open

Use the [W3C hover and focus criteria](https://www.w3.org/WAI/WCAG22/Understanding/content-on-hover-or-focus.html)
for persistence, pointer travel and dismissal. Test [keyboard navigation](https://support.apple.com/guide/voiceover/tab-key-vo2753/mac)
and [VoiceOver](https://developer.apple.com/help/app-store-connect/manage-app-accessibility/voiceover-evaluation-criteria/)
separately. Apple explains why Tab alone can miss elements on a Mac.

- **Inspect.** Hover one link for 300 ms. Keyboard focus via Tab or Shift-Tab
  with keyboard navigation enabled skips the delay. Expose a visible focus
  ring, accessible link name and the same summary or status as a description.
  Provide a VoiceOver **Preview** action independent of pointer position.
  Never take focus. The card has no controls or extra tab stop.
- **Stay.** Keep one card inside the originating private GM host. Bind it to the tab, editor and host generation. Dismiss on transfer, concealment or workspace change. Ignore stale callbacks. Preserve a continuous
  pointer path onto it. Keep it open without a reading timeout while hovered
  or focused. Reposition or shorten it before covering the trigger, focus
  ring or caret. Keep text legible at enlarged sizes. Use no motion or fades
  with Reduce Motion.
- **Dismiss.** Escape cancels a pending or visible card without moving focus.
  Suppress reopening until fresh entry, focus or explicit Preview. Dismiss
  when neither trigger nor card is active, on window deactivation or when
  the anchor leaves view. A new trigger replaces the previous one.
- **Open.** A click, Return on the link or VoiceOver activation rechecks
  access and opens the record directly, even before the card appears.
  **Back** returns to the source, restoring its draft, focus, selection,
  caret and scroll. If the source disappeared, keep any conflict for review
  and fall back to Records. Keep one [return point](../design/README.md#d30) for the initiating editor. A [destination chooser](../design/ux-editors.md#ux34) is proposed.

Preview never changes the route, focus, scroll, group selection, draft bytes
or guards. During input method composition hide the card, let the input
method handle Return and Escape and defer navigation until a fresh action.
Keep [local and incoming edits](sync.md#protect-the-draft) distinct. For a
dirty target label the preview **Saved version**. Opening it resumes the
existing draft in the chosen editor. With several dirty copies, identify the destination before changing focus. Preserve all other buffers. Draft-only records stay available through the draft editor.

## Resolve against one committed state

Use a bounded read on the GM data connection under the
[owner's current read policy](rpc.md#private-editing-access). For a saved
link send source ID, relation, target ID and expected source version.
The owner resolves the relation at one queue barrier, including its direction
and membership evidence. A note’s parent label requires its saved `session`
edge. Each encounter actor label, including the current turn, requires
an NPC in its saved `participants`. Check that field and the target identity
independently. Keep the session picker separate from Open and Preview. For a locally added link request the saved target
alone. The client checks the draft link before and after the read. Never
send the draft or infer a stored relationship. Both paths require independent
target access. Return only the bounded summary and a validity handle tied to
the consulted rows, collection versions and policy. Keep hidden IDs out of
the result. Recheck before return, display, activation and retry. A link,
public label or history grant conveys no read access. For missing, deleted,
cross-campaign or forbidden targets show only **Record unavailable**.
Clear stale labels, accessible descriptions and actions together.

Bind each request to the package, campaign, epoch, owner instance, connection
generation, source link, target ID and a fresh request sequence. Match the
versions of all rows and collections used against the current committed
state before display. Reject late results even on A → B → A. On a relevant
[commit](sync.md#committed-changes), immediately clear the old description
and refresh in place. Coalesce further invalidations into one latest request
without extending the deadline. After timeout wait for a new trigger.
Cancel requests and clear cards on unlink, lost access, stale data
or changed binding. Require a fresh trigger after [catch-up](sync.md#subscribe-without-a-gap).
Isolate old drafts and return points across campaigns and epochs.

**Trial budgets.** The dwell and summary limits are provisional.
Measure from focus, explicit Preview or the end of pointer
dwell. Show content or **Loading** within 100 ms. Cancel unresolved work
at two seconds and show **Record unavailable**. Never block input.

Inspection and navigation never write records, add Activity or Undo entries,
stage, approve, publish or resume. Exclude cards from logs, Next and player
messages. Hide on uncertain routing. [Presenter](presenter.md) still handles
changed dependencies and safety stops.

## Implementation and verification

The [owner](../../pkg/engine/preview.blood) resolves `record.preview` for
the authenticated GM data session. It binds the validity handle to the
current policy, request, owner and committed revision. Using the whole
revision also refreshes a card on unrelated commits. The
[data worker](../../pkg/gmdata/preview.blood) runs one read at a time and
keeps its local request ticket separate from Save receipts.

[Records](../../pkg/gmforms/details.blood) binds each link to a
[private host](../../pkg/desktop/preview.blood). A
[card](../../pkg/gmforms/link_card.blood) and the original
link’s accessible description use the same saved summary. The
[VoiceOver action](../../pkg/routing/preview.m) passes only a node ID back
to that host. [Read notes](../../pkg/gmforms/view.blood) still expands a
field. The ordinary CLI has no preview command. Linux stays headless.

The [owner tests](../../pkg/engine/preview_tests.blood), [form
tests](../../pkg/gmforms/preview_tests.blood) and [process
trial](../../tests/native/preview.blood) cover different parts of the
contract. Keep the [running Mac comparisons](verification.md#ui-completion)
and VoiceOver checks separate from headless evidence.
