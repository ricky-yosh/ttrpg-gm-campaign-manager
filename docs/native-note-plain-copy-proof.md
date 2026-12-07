# Native private plain-text cross-paragraph note selection

The editable GM rich note view has an explicit **Copy text range** action.
It opens a temporary read-only selection projection of the current local
materialized note (including any valid unsubmitted literal text edits), not
a new editable document. Pointer dragging, Shift+arrow caret navigation,
Ctrl/Cmd+A and Ctrl/Cmd+C are ordinary Rune native selection operations.
Close copy view returns to the ordinary exact leaf editors. No owner Apply,
Save, history entry, publication, clipboard read, or paste occurs simply
because selection mode opens. Ordinary paste while focused in this view
does not alter the note.

The bounded first scope accepts only adjacent canonical root `p` blocks
whose raw properties are exactly `type` and `children`, with direct string
text leaves and no properties except `text` and the recognized boolean bold,
italic, underline, strikethrough or code marks. Adjacent recognized leaves
are concatenated literally inside a paragraph, selected bytes have exact
UTF-8 boundaries, and selected adjacent paragraphs join with exactly one
newline. Formatting is deliberately not put on the clipboard; the original
raw marks, unknown metadata and all original nodes remain unchanged.
Separate selectable groups never combine across an unsupported block.
Unknown marks/metadata, inline links, lists/columns/headings, images,
opaque nodes, empty/whitespace-only paragraphs, unsupported control
characters and oversized paragraphs form explicitly labeled barriers,
not omitted material inside a range. Oversized contiguous runs are refused
whole rather than truncated. Bounds: at most 4,096 root blocks considered,
16 KiB per paragraph, 128 paragraphs and 64 KiB per run, and 512 paragraphs,
256 KiB and 512 sections for the complete selectable projection.

The native copy provider revalidates the exact selected element keys,
UTF-8 ranges, text lengths and authored slices against its bounded local
projection, and checks that the nonempty selected paragraphs are
contiguous with complete intervening endpoints. It always answers Rune's
copy provider, including fail-closed empty results for stale/invalid
selection, and explicitly returns no HTML representation; there is no
automatic drawn HTML, image, URI or external-data fallback. The view
requires the exact current private owner, package/revision/editor and
structure epoch, GM mode/layout/pane/tab/mount instance, no unresolved
detached input/IME/image draft and editable note admission. A shared
state-owned authority epoch invalidates old rendered providers during modal
open, mount or mode changes, Stop, exit, reconciliation or dedicated
private surface changes, even if a transient modal closes before the next
poll. Closing or replacing the local projection independently revokes
its lease. Old input callbacks cannot write the frozen projection, and
actual detached late text/composition is retained and revokes selection
instead of being merged. A harmless focus-loss borrow of a retired field
does not discard the user's projection.

## Reproduce (Linux X11)

With locked native/host binaries, private Xvfb, xdotool, an X11 window
manager, D-Bus/AT-SPI, GTK3 and ImageMagick:

```sh
CAMPAIGN_HOST=/absolute/path/to/campaign \
CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native \
/usr/bin/python3 apps/campaign-native/scripts/verify-note-plain-copy-x11.py \
  /tmp/new-note-plain-copy-proof
```

The script creates two synthetic NPC owners and a private X11 display/session
bus. A separate GTK process reads the actual system clipboard only in that
private display. The verifier checks exact pointer-selected cross-paragraph
text, physical keyboard interior endpoints (including UTF-8), Ctrl+A
scoped to one run, ordinary Paste ignored, barrier separation, exact local
dirty candidate text and Cancel, modal revocation, clean typed navigation
to another owner and Back, and Stop while copy mode is active. Every
clipboard read must advertise only plain-text targets, not HTML, image or
URI. Independent fresh CLI readback checks the entire unchanged campaign
and both raw owners, exact workspace navigation, player-safe public
projection and stopped/null Live. Actual held player pixels must remain
identical before and after private note selection.

Cross-paragraph editing, cut, plain or rich pasted replacement with
explicit review and structural Undo/Redo, mixed unknown marks, empty
paragraph endpoints, nested column/list ranges and complete rich editor
parity remain separate. This is a consciously narrow copy-only milestone;
no destructive range replacement is inferred from a native selection.

## Verified Linux evidence

Final standalone actual private verifier exited 0 in
`/tmp/native-note-plain-copy-final`, on the exact executable pair:

- Native SHA-256:
  `b52f49326b8671488bba567de8aefd9641892947a550d477cb923c2651728b88`
- General v27 host SHA-256:
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`
- Report SHA-256:
  `5b707703576d613f9048758114c5277e1042d8b727738991741d10fa27c32eb2`
- Actual clipboard report SHA-256:
  `d3008c2477103d4c4c443ae578f248a7d2c5d8b4456ac47bd5ab26779cbc9266`

Root formatting, locked all-feature testing (299 passed, including 64
actual CLI journeys), and strict all-target/all-feature Clippy passed.
Native formatting, locked default/all-feature testing (410 passed each,
one pre-existing opt-in test ignored), both strict all-target Clippy
configurations, and locked default build passed. Regression runner tests
passed 4/4.

Independent source and final actual evidence review approved. All 44 native wire requests received successful paired replies; the only
workspace writes were a typed exact same-pane Open of the second NPC and
one Back. No `npc.update`, owner Save, asset mutation, relationship write,
or incidental workspace position update occurred. Nine separate GTK
reads of the actual private X11 clipboard proved exact UTF-8 text.
For example, physical keyboard selection across two marked paragraphs
copied exactly `alpha trail\nsecond β` (the newline is literal and the
second endpoint is interior UTF-8), with only text MIME targets. Ctrl+A
returned the first run only, never the opaque barrier or next run.
An ordinary Ctrl+V did not change the selected text or note. A changed
local leaf in the explicit draft copied as part of the exact unsubmitted
paragraph, then survived closing copy mode and was explicitly canceled.
A clean Search modal revoked the old copy mode; reopening had a fresh
mount key. The second exact owner displayed/copied its own text only.
Stop while copy mode was open revoked the view without altering the
user's previously copied clipboard value.

The independent fresh CLI campaign, both raw NPC owner documents (all
known marks, unknown properties, opaque nodes, links and empty paragraph)
and final exact workspace destination matched the starting synthetic
data. Stopped Live was null; the private canaries never appeared in the
player accessibility tree or public NPC endpoint. Actual held before and
after PNGs are byte-identical, SHA-256
`d8bcce49413d37d16e33d0ce2bde62b3cfcb6625e4919fb47702b804d26fedf3`.

Earlier actual proof `/tmp/native-note-plain-copy-first` passed the pointer,
keyboard, run separation, Paste refusal and target-format checks, but
failed when opening copy mode from a dirty focused leaf: Rune can request
the previous edit model merely to retire focus, and the first implementation
revoked the copy projection on every such stale borrow. The corrected
source retains the harmless stale borrow in the existing detached sink
without closing the view, then revokes on actual detached text or
composition instead. The final proof explicitly repeats the dirty
transition and all prior assertions with no retry of an owner action.

Actual synthetic screenshots:

- [Explicit copy mode and unknown barriers](../apps/campaign-native/evidence/note-plain-copy-copy-mode.png)
- [Pointer-selected cross-paragraph range](../apps/campaign-native/evidence/note-plain-copy-pointer-selected.png)
- [Keyboard interior UTF-8 endpoints](../apps/campaign-native/evidence/note-plain-copy-keyboard-interior.png)
- [Separate canonical run](../apps/campaign-native/evidence/note-plain-copy-second-run-selected.png)
- [Local draft copied without Apply](../apps/campaign-native/evidence/note-plain-copy-local-draft-copy.png)
- [Exact other-owner view](../apps/campaign-native/evidence/note-plain-copy-other-owner-copy.png)
- [Stop revokes copy view](../apps/campaign-native/evidence/note-plain-copy-stop-revoked.png)
- [Held player before copy](../apps/campaign-native/evidence/note-plain-copy-held-before.png)
- [Held player after copy](../apps/campaign-native/evidence/note-plain-copy-held-after.png)

Actual native X11 verification is for one NPC note field; the shared owner
adapter is also used for the existing Session/Thread and selected Beat
note editors, but no additional actual owner-field copy or physical
Wayland/macOS/Windows/release claim is made.
