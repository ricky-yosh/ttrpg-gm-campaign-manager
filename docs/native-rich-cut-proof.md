# Native reviewed rich Cut of an exact private range

The constrained private note range editor now offers **Review rich Cut**
and **Confirm local Cut**. This is the same explicit ordered, collapsed
UTF-8 caret selection model as the existing private native rich
copy/replacement controls. It does not bind a global Ctrl/Cmd+X shortcut
or infer an arbitrary cross-column/nested range.

The review is distinct from Delete or Paste. It first validates the exact
canonical rich fragment (including supported boolean mark values), the
plain fallback, and the existing lossless range deletion candidate. The
review presents those exact clipboard bytes as native fragment JSON,
literal removed text and resulting paragraph text. Opening, reviewing
or discarding this range does not touch the clipboard or note.

Confirm dispatches Rune's `copy_formats_then` with the native private
fragment MIME and plain UTF-8 fallback as one offer. No text is deleted
while the clipboard acknowledgement is pending. Only a successful
backend acceptance followed by revalidation of the exact current
range, owner/mount, document fingerprint, ticket/purpose, endpoints,
review and compound owner budget may commit the local deletion patch.
A rejected/superseded clipboard write, stale callback, changed note,
changed mount or later denied owner admission leaves the note untouched.
A clipboard write may already have succeeded before a later local
scope/admission failure; the app does not claim to retract it. It never
retries a failed or stale Cut automatically. Explicit re-review is
required. Dedicated ordinary Delete remains clipboard-free.

The successful operation is exactly one local structural Undo/Redo
entry. Unknown/opaque surrounding nodes and literal surviving marks
remain unchanged. The accepted owner baseline, campaign Save, host edit
history and Presenter output are unaffected until the usual separate
explicit owner Apply and campaign Save. Existing owner draft/recovery and
private policy continue to apply; there is no public publication inferred
from a Cut or clipboard operation.

The scope is deliberately limited to the existing canonical root range
and native clipboard format bounds. Arbitrary nested WYSIWYG selections,
keyboard-driven integrated cross-block Cut, HTML/RTF clipboard
interoperation, complete composite rich-text undo and physical-platform
IME/accessibility qualification remain separate parity work.

## Reproduce

Against a matching native/host pair in private virtual Linux X11:

```sh
CAMPAIGN_HOST=/absolute/path/to/campaign \
CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native \
/usr/bin/python3 apps/campaign-native/scripts/verify-note-rich-cut-x11.py \
  /tmp/new-native-rich-cut-proof
```

The verifier uses synthetic notes with Unicode, supported true/false
marks and neighbors with unknown marks/opaque content, isolated Xvfb,
AT-SPI, GTK clipboard clients and a separate player preview. The proxy
captures the real host's typed requests/replies (no synthetic
acknowledgement injection). It checks both actual OS clipboard formats,
exact note structure and local Undo/Redo, separate explicit owner
Apply/Save, fresh independent CLI readback and the held player pixels.

## Exact verified Linux evidence

The final synthetic private X11 journey exited 0:

- Report `/tmp/native-rich-cut-proof1/report.json`, SHA-256
  `22d730159b535385b779cd4a589d38f19ec2f9d9d5f557bfd03e9953795580df`.
- Exact combined development native and general v30 host SHA-256:
  `5f91ab8f85f539b698854975dc9b1fdeac2e7eafd6d95886a749c0d2590359a8`,
  `a14ca5654306eec0e6680e659ca8dcd4dd4e7d1c4be81f897d22d456104f428b`.
- Actual UTF-8 caret selection in three adjacent canonical paragraphs:
  **Start paragraph 2 byte 7**, **End paragraph 4 byte 6**. Noncollapsed
  endpoint was refused. Review displayed the exact marked fragments,
  removed literal `XSTART\nMIDDLE\nEND β`, and resulting text
  `left α tail kept`. Review / Discard preserved the prior independent
  system clipboard sentinel and complete original note.
- Confirmed Cut removed only the reviewed local range; independent GTK
  client read both actual clipboard formats. Clipboard readback
  `clipboard.json` SHA-256
  `51ece4560411968aac8a4ef69038aa29e0f50ebad3de5848e089b76a58c82d4a`;
  the native fragment preserves bold true, italic false, code true and
  underline true along with exact text and line breaks.
- Local Undo restored every original leaf, and Redo restored the exact
  merged note; no record update, Save or workspace mutation before those
  local operations. One explicit NPC owner Apply and separate campaign Save,
  followed by fresh native/CLI reopen and exact full campaign/owner readback,
  verified preserved unknown marks, opaque blocks, other owner, and public
  card. All 73 request/ACK pairs succeeded, including four exact automatic
  recovery receipts; zero workspace mutations. Full raw wire SHA-256
  `4c8597602f22ba2cfeb966f3a8c6bc7629c4456cae3b55733ecb1e036c60ac56`.
- The three actual held player PNGs before Cut and after explicit Apply
  and Save were byte-identical (SHA-256
  `94d25e48f69001d823716fa5448165a05733984abb81542f84a592809208a90d`);
  explicit Stop and independent CLI stopped/null Live verified.

Focused regressions cover distinct Cut versus generic Delete/Paste review,
stale and duplicate ticket, changed document and mount, wrong callback
purpose, failure/superseded acknowledgement, exact local history, and actual
Rune Runtime dual-format clipboard acceptance. The latter injects a real
Rune memory backend write rejection before successful explicit re-review,
verifying an unchanged prior clipboard, unchanged note, no undo entry and
a visible error. The final combined native default/all-feature suites each
passed 452 tests (+ one pre-existing ignored), strict all-target all-feature
Clippy, fmt and locked build passed. Independent source and final actual evidence reviews approved.

Synthetic screenshot artifacts in the proof directory:
`cut-review.png`, `cancelled-cut.png`, `confirmed-local-cut.png`,
`local-redo.png`, `fresh-reopened.png`, `held-before.png`,
`held-after-apply.png`, and `held-after-save.png`. These demonstrate
bounded actual X11 clipboard operation, **not** physical clipboard/IME,
Wayland, cross-platform or continuous rich-document editing parity.
