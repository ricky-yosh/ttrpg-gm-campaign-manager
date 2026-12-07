# Native private explicit cross-paragraph plain-text replacement

The bounded canonical-root copy view now offers **Replace text across these
paragraphs…** on each eligible adjacent paragraph run. Editing does not
infer anything destructive from Rune's cross-node selection or flattened
clipboard copy: Rune omits zero-length selection endpoints. Instead the
replacement draft presents two separate read-only paragraph text fields.
Choose the actual paragraph, move a collapsed caret with pointer or
keyboard, and press explicit **Set Start caret** and **Set End caret**.
The chosen paragraph number and exact UTF-8 byte position are shown. A
noncollapsed selection or invalid text boundary is refused. Both endpoints
must be ordered within different paragraphs of the same bounded canonical
root run. No opaque, image, column/list, unknown metadata or marked-empty
leaf is traversed; zero-length direct marked leaves in the affected span
are deliberately refused rather than guessed.

**Paste plain text** issues one asynchronous OS clipboard request for
`text/plain;charset=utf-8` (Rune's pinned platform backend may recognize
equivalent plain-text aliases). No HTML, rich text, image, URI/file, format
enumeration or application fallback is read. The accepted input is
nonempty strict UTF-8, maximum 16 KiB raw payload and 32 LF-separated
paragraphs. GTK's MIME transport can encode LF as CRLF; only CRLF pairs
are explicitly converted to LF before preview, with a visible conversion
notice. Bare CR, NUL, other unsupported controls, invalid UTF-8 and
oversized payloads are rejected. Tab and LF otherwise remain literal.
The clipboard preview is read-only; ordinary paste cannot directly
replace the raw note. Failure or denied/canceled callback does not insert
anything; a previous explicitly accepted paste, if any, is retained with
an explicit status.

Press **Review replacement** to see the exact text that would be removed
(including paragraph breaks), the resulting paragraph text and the
unmarked insertion rule. **Confirm local replacement** is a separate
explicit action. The local raw patch replaces a bounded exact root slice:
surviving prefix/suffix leaves are cloned intact or split only at the
chosen UTF-8 boundary while retaining exact original boolean mark values;
new text has no inherited marks. LF separates new canonical root
paragraphs, including canonical empty inserted lines. No adjacent leaves
are merged and no other raw root, opaque node, image, unknown value or
record is reconstructed. The before/after exact raw slices and full
document fingerprints support one bounded local structural Undo/Redo
entry; diverged documents cannot replay history. Created-node
eligibility in the replaced span is conservatively retired (unaffected
later paths shift, exact prior eligibility returns on Undo). Existing
whole-note depth, root, leaf, document and history bounds apply; selected
beat candidates also pass the existing aggregate whole-session
preflight before installation.

The range draft is pending private input and blocks owner Apply/Save,
navigation and unrelated edits to that note until explicit Confirm or
Discard. Its owner/path/revision/editor/structure epoch, GM mode,
layout/pane/tab/mount, authority generation, exact baseline fingerprint,
explicit endpoints and pending request identity must still match.
Authority revocation, late input/IME, stale or denied callbacks and
cancel do not replay or automatically read again. On invalidation an
already accepted replacement preview can remain retained privately for
explicit discard; no old pending bytes are merged. One local Confirm
does not submit or save the owner. The ordinary explicit owner Apply
and separate Save remain the only campaign write boundary.

## Reproduce (Linux X11)

With locked compatible host/native binaries and private Xvfb, xdotool,
an X11 window manager, D-Bus/AT-SPI, GTK3 and ImageMagick:

```sh
CAMPAIGN_HOST=/absolute/path/to/campaign \
CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native \
/usr/bin/python3 apps/campaign-native/scripts/verify-note-range-replace-x11.py \
  /tmp/new-note-range-proof
```

The verifier creates two disposable synthetic NPCs and a private X11
session. A separate GTK clipboard owner supplies actual text/image
payloads only on that display. It chooses exact caret endpoints by
physical keyboard, checks AT-SPI Unicode offsets and displayed UTF-8
byte endpoints, rejects a highlighted (noncollapsed) caret, wrong
clipboard format and a deliberately stalled selection owner canceled
while pending. It checks actual pasted and reviewed text, explicit
Discard, local Confirm/Undo/Redo, one whole NPC Apply and separate Save,
unchanged opaque/unknown siblings and other owner, fresh native reopening,
fresh independent CLI whole raw campaign/public readback, and identical
held player pixels.

The scope is cross-paragraph private canonical root text replacement
through an explicit picker/clipboard/review. It does not implement
arbitrary direct WYSIWYG range editing, rich HTML paste, cut/delete,
nested column/list ranges, unknown mark interpretation, or every
desktop-platform clipboard/release behavior.

## Verified Linux evidence

Final standalone actual private verifier exited 0 in
`/tmp/native-note-range-replace-final`, on the exact executable pair:

- Native SHA-256:
  `fafee4dcada52047563911c2a7911aaadeaa86ed08c58608e6d960c31e860e4c`
- General v27 host SHA-256:
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`
- Report SHA-256:
  `045c11de5c11b5e3418db07809b9694f17a292a215d0055158c8434776c6920c`

Root formatting, locked all-feature tests (299 passed including 64 actual
CLI journeys), and strict all-target/all-feature Clippy passed. Native
formatting, locked default/all-feature tests (419 passed each, one
pre-existing opt-in test ignored), both strict all-target Clippy
configurations and locked default build passed. Regression runner tests
passed 4/4.

Independent source and final actual evidence review approved. All 53 native wire requests had successful paired replies. Actual
keyboard caret movement exposes exact AT-SPI Unicode offsets 6 and 5,
then explicit chosen UTF-8 byte endpoints 7 (paragraph 2) and 6
(paragraph 4); the actual noncollapsed selection was refused. The
separate unknown/opaque paragraphs could not be joined into this run.
Real image-only clipboard had no plain response and no replacement.
Only the synthetic GTK owner was frozen to hold its real reply; explicit
Discard while that request was pending retired the old draft before its
callback. No owner update, Save or workspace write occurred in any
pending/canceled/preview phase.

The actual GTK plaintext MIME payload contained transport CRLF, visibly
converted to LF before review. The exact selected old text was
`XSTART\nMIDDLE\nEND β`; replacement was `NEW γ\nline` and reviewed
result was `left αNEW γ\nline tail kept` (newlines literal). The first
review was discarded; the second explicit local Confirm and one local
Undo/Redo changed/restored the exact expected raw leaf values without
host wire. The owner Apply sent exactly one `npc.update` with the intended
notes, unchanged public presentation and no unrelated identity update;
a separate `campaign.save` persisted it. Full independent fresh CLI
campaign and both owner documents matched the expected raw JSON,
including original prefix/suffix mark booleans, untouched opaque/unknown
siblings and second owner. Fresh native reopen showed saved text.
All three held player PNGs (before, after Apply, after Save) were
byte-identical, SHA-256:
`94d25e48f69001d823716fa5448165a05733984abb81542f84a592809208a90d`.
Public NPC endpoint unchanged, no private canary, stopped Live null.

Earlier evidence is retained:

- `/tmp/native-note-range-replace-first`: actual range picker mounted;
  verifier incorrectly queried the AT-SPI caret property as a method.
- `/tmp/native-note-range-replace-second`: corrected property name but
  queried immediately before the asynchronous key events settled.
  The final verifier waits for the independently exact property without
  retrying physical movement.
- `/tmp/native-note-range-replace-third`: same initial source
  `685144db313d164a9a668ce1db78eada96deef79522065b9f3c77e99956bb72a`
  verified both exact physical UTF-8 endpoints, noncollapsed refusal,
  image-only refusal and real pending cancel, then rejected a normal GTK
  MIME multiline payload. Independent isolated GTK raw probe showed the
  exact `text/plain;charset=utf-8` target converts LF to CRLF, while
  `UTF8_STRING` retains LF. Rather than read/fallback to a second format,
  the corrected application explicitly converts only CRLF pairs before
  its labeled review. New tests reject bare CR/other controls, invalid
  UTF-8 and oversize; the final exact native reruns all assertions.

Actual synthetic screenshots:

- [Original private raw text editors](../apps/campaign-native/evidence/note-range-original-edit.png)
- [Exact collapsed caret endpoints](../apps/campaign-native/evidence/note-range-exact-endpoints.png)
- [Discarded real pending clipboard request](../apps/campaign-native/evidence/note-range-pending-discarded.png)
- [First review, canceled before local mutation](../apps/campaign-native/evidence/note-range-review-canceled.png)
- [Exact removed/result preview and CRLF notice](../apps/campaign-native/evidence/note-range-review-before-confirm.png)
- [Confirmed local raw replacement](../apps/campaign-native/evidence/note-range-confirmed-local.png)
- [Exact local Undo](../apps/campaign-native/evidence/note-range-local-undo.png)
- [Exact local Redo](../apps/campaign-native/evidence/note-range-local-redo.png)
- [Held player before](../apps/campaign-native/evidence/note-range-held-before.png)
- [Held player after Apply](../apps/campaign-native/evidence/note-range-held-after-apply.png)
- [Held player after Save](../apps/campaign-native/evidence/note-range-held-after-save.png)
- [Fresh native saved owner reopening](../apps/campaign-native/evidence/note-range-fresh-reopened.png)

Actual X11 proof is one NPC note field. Shared Session/Thread and selected
Beat adapter and aggregate preflight are source/unit covered, not claimed
as additional actual owner-field or Wayland/macOS/Windows release proof.
