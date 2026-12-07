# Native explicit canonical cross-paragraph deletion

The focused ordinary private rich-note editor offers an explicit
**Review deletion** in its existing canonical cross-paragraph range
draft, beside the existing bounded plain-text paste/review operation.
Choose two ordered collapsed carets in recognized adjacent canonical
root paragraphs using the existing exact UTF-8 endpoint picker. Unknown
paragraph metadata, unsupported marks, empty marked leaves, opaque
blocks, whitespace-only barriers and oversized/out-of-bounds ranges
remain outside this operation. The picker never infers mutation
endpoints from a flattened copied selection.

Deletion is a separate typed operation. Empty clipboard contents still
fail the existing nonempty paste validator; no clipboard read or write
is made by the deletion path. A prior pasted preview, if any, remains
visibly uninserted, not a replacement inferred by the deletion review.
Review shows the exact text removed (including paragraph breaks) and
the resulting merged paragraph, with no inserted text. If all selected
paragraph content is deleted, one explicit empty canonical paragraph
remains; it is labeled in the review. A separate **Confirm local
deletion** applies only the exact typed reviewed deletion; a
replacement confirmation cannot apply a deletion or vice versa.
Discard range draft leaves the original raw document untouched.

The raw patch retains each surviving original boundary leaf with all
understood literal boolean marks, and every outside root—including
opaque records/unknown marks—unchanged. Partial original boundary
leaves preserve their marks; no fabricated mark is inherited. Local
Undo/Redo uses the existing exact reversible root-range patch. The
existing full-document identity, owner/mount/lease/epoch, UTF-8
caret, pending ticket, detached-input/IME and owner aggregate-note
preflight guards all remain. Changing/re-setting an endpoint retires
its reviewed operation; stale or wrong-kind confirmation is refused.
Only the existing explicit whole-owner Apply and campaign Save write
the record. This does not change player-visible data or presentation.

Cut is not implemented: Copy and explicit reviewed Delete are separate
operations. No clipboard ownership-durability claim or automatic
deletion after clipboard activity.

## Exact final native evidence

- Native default SHA-256
  `bed31b676eb5f8696fc75e5252f9c66ddcb98030151783dc392e7f67dddcac56`;
  stable general CLI SHA-256
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
- Verifier SHA-256
  `e0f1bf6ea2a47d0efc7ef8220019ab872de835ce3cf6406d4f56b3cce4c704a4`.
- Actual private X11/Rune `/tmp/native-note-range-delete-final` PASS
  first run. Report SHA-256
  `728f92ec76dc5122e866a8f18783f88e5045cfdee9c1d437d5a34e6ac0f539ef`;
  wire SHA-256
  `bdb33f93b9bafda238219d556987b38d580d3cc79cf30f0f64fa9ed06449f4d6`.
- Physical keyboard caret offsets 6/5 are exact UTF-8 byte offsets
  7/6 in the fixture, with a deliberately highlighted noncollapsed
  endpoint refused. Review removes exactly `XSTART\nMIDDLE\nEND β`
  and results in `left α tail kept`. First review Discard leaves
  all original leaves, then fresh explicit review/Confirm changes
  only the local root range. Owner Apply cannot bypass an unresolved
  review; local Undo then Redo restore exact original/result leaves.
- Independent actual GTK clipboard owner holds synthetic sentinel
  `SYNTHETIC clipboard retained α`. Every external read observes
  the exact same text, sorted MIME/selection targets and no image
  across ten stages: before, review, discard, local Confirm, Undo,
  Redo, Apply, Save, stopped and fresh native reopen. Clipboard
  evidence SHA-256
  `6db185ff77c85db37de0d187aed6475b71186a10bf170cdc5bcfad2a1f4520dc`.
  No clipboard operation is requested by Delete.
- 61/61 paired successful RPCs; 23 elapsed checkpoints used for
  synchronized single UI gestures (no retries). Exactly one
  `npc.update` with the exact expected raw notes, one explicit
  campaign Save, zero workspace writes or other record mutations.
  Independent fresh CLI full campaign changed only the intended
  owner's raw notes and updated timestamp, with other NPC/opaque
  roots/unknown marks/known surviving marks and public endpoint exact.
  Fresh native reopen confirms all exact resulting leaves.
- Held actual public player image before, after Apply and after Save
  is byte-identical SHA-256
  `94d25e48f69001d823716fa5448165a05733984abb81542f84a592809208a90d`;
  final stopped Live null. No private range text is published.
- Native 440 passed default/all-features each + one separately passed
  actual stable-host opt-in; native fmt/both strict Clippy/default
  and all-feature locked builds passed. Root 299 passed incl 64 real
  CLI journeys, fmt and strict Clippy. Focused raw deletion and typed
  local guard tests 2/2; tests cover wrong kind, empty clipboard,
  pending ticket, stale endpoint review, exact inverse, full empty
  paragraph and newline-only merge. Independent source and final
  actual evidence review APPROVE.

Actual synthetic screenshots:

- [Exact marked caret endpoints](../apps/campaign-native/evidence/note-range-delete-exact-endpoints.png)
- [First review later discarded](../apps/campaign-native/evidence/note-range-delete-review-canceled.png)
- [Exact deletion review before explicit Confirm](../apps/campaign-native/evidence/note-range-delete-review-before-confirm.png)
- [Confirmed local merged paragraph](../apps/campaign-native/evidence/note-range-delete-confirmed-local.png)
- [Exact local Undo](../apps/campaign-native/evidence/note-range-delete-local-undo.png)
- [Exact local Redo](../apps/campaign-native/evidence/note-range-delete-local-redo.png)
- [Fresh reopened record](../apps/campaign-native/evidence/note-range-delete-fresh-reopened.png)
- [Held player before](../apps/campaign-native/evidence/note-range-delete-held-before.png)
- [Held player after Save](../apps/campaign-native/evidence/note-range-delete-held-after-save.png)

Reproduce with actual private X11, system Python Gio/GTK, Xvfb,
xfwm4, xdotool and ImageMagick:

```sh
CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native \
CAMPAIGN_HOST=/absolute/path/to/campaign \
/usr/bin/python3 apps/campaign-native/scripts/verify-note-range-delete-x11.py \
  /tmp/new-range-delete-proof
```

This is private synthetic Linux X11 evidence, not physical display or
IME hardware, Wayland, macOS or Windows qualification.
