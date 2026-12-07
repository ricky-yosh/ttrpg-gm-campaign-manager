# Native private note clipboard images and confirmed removal

## Implemented boundary

The existing GM-only lossless note image editor has an explicit **Paste image**
button after selecting an exact supported root or column block and starting
Insert/Replace. This requests only the `image/png` MIME format using the
pinned Rune asynchronous clipboard worker. It does not read the clipboard as a
side effect of opening or rendering a note. Ordinary text-field paste is
unchanged. Clipboard text, local filenames, URI lists, HTML and unsupported
image formats are never interpreted as image input or automatically opened.
The existing Browse/Prepare path remains an independent explicit alternative.

Rune's native clipboard transport bounds the raw format read to 32 MiB; the
application accepts at most 10 MiB and checks the PNG magic. Shared
`campaign-media` still-image preparation then validates the decoded PNG
(including rejecting APNG), with the existing 40-million-pixel, 16,383-side
and 256-MiB decoder allocation limits, before producing canonical still WebP
off the UI thread. The preparation is private/local; it starts no host asset
or record RPC. The user must still explicitly insert/replace the prepared
candidate in the note, then apply/save the whole owner. The scope includes
host generation, exact campaign package and revision, record/field/beat
selection, editor and structure epochs, exact document/path, source kind,
and a unique preparation request. Discard, changed source, stale scope,
detached/IME input, Stop and remount cannot retarget a late answer.
A busy serial worker returns an explicit retry message, not an automatic
re-read or retry.

A recognized private image block (managed asset reference or supported
bounded embedded raster URL shape, with the conventional empty image void
text child) can be explicitly removed from a root or recognized column
block list only if the container remains nonempty. **Remove image block…**
opens a confirmation including the caption and attributes; **Cancel
removal** does nothing; **Confirm remove image block** takes one local
structural history step. The exact selected raw JSON node is retained in
bounded history, and local Undo/Redo restores/removes it exactly, without
rebuilding other siblings or unknown metadata. Unsupported or arbitrary
external images, opaque descendants, and last-sibling removal remain
protected. Removal never explicitly deletes an asset file or mutates another
record, and the normal owner Apply/Save remains the only persistence
boundary. The selected beat's existing aggregate history and owner payload
budgets cover this new removal step as well.

## Reproduce on Linux

Build the locked native application and compatible host. This standalone
verifier needs Xvfb, xdotool, an X11 WM, D-Bus/AT-SPI, GTK 3/GdkPixbuf and
Python/Pillow. It creates a fresh synthetic package and an isolated display,
session bus, XDG directories and synthetic GTK clipboard selection owner.
It does not read or write the user's desktop clipboard.

```sh
CAMPAIGN_HOST=/absolute/path/to/campaign \
CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native \
/usr/bin/python3 apps/campaign-native/scripts/verify-note-clipboard-x11.py \
  /tmp/new-note-clipboard-proof
```

The verifier uses real native X11/AT-SPI interaction and screenshot pixel
checks; real ordinary Ctrl+V with the image-only clipboard does not insert or
change the text field; a text-only clipboard filename is rejected even when
the file exists. Explicit preparation and cancellation leave the old raster
unchanged until Apply, then exact local history restores/replays distinct
old/new image pixels. Confirmed removal, cancellation, and Undo/Redo verify
the original image and its caption can be restored. A normal owner update
and Save alone persist the result. The synthetic source PNGs and clipboard
owner are removed before a separate native process opens and renders the
saved image. Independent CLI hydration compares the exact canonical WebP URL,
whole edited owner and untouched second owner, while both managed assets'
SHA-256 filenames and bytes match the independent preparation. Stateless
public NPC and stopped Live projection are checked independently; no active
or held projector, physical display, Wayland, Windows/macOS or broad rich
clipboard/Plate parity claim is made.

## Exact verified Linux run

The final standalone verifier exited 0 in
`/tmp/native-note-clipboard-final2`. It also froze only its own synthetic
GTK clipboard selection owner before the explicit Paste action, observed
the actual pending disabled Paste control through cached AT-SPI refs,
discarded while pending, then resumed the selection owner. The canceled
draft stayed closed and the original raster remained, before a separate
fresh explicit successful paste.

- Native executable SHA-256:
  `dbfa51915e642b8a19140f3341e35283e855cae5d1ddc2661f59f588515cc241`
- General v27 host SHA-256:
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`
- Final report SHA-256:
  `1fe004dd64985eb1a7800f47e1fa9eeae93ccffb65524053b7bde4acb0177cd1`

Independent source and final actual evidence review approved. The wire contains 23 successful replies, one whole NPC update, one explicit
campaign Save, no asset RPC, no workspace mutation, and no Presenter
mutation. The final independent CLI whole-owner readback, untouched owner,
canonical managed bytes, stateless public projection and stopped Live
assertions passed. Root fmt, locked all-feature workspace tests (299,
including 64 public CLI journeys) and strict all-target/all-feature Clippy
passed. Native locked default/all-feature tests passed 372 each, with one
pre-existing opt-in test ignored; both strict Clippy configurations, format,
and locked default build passed. The prior file-picker NPC note-image
replacement/undo/redo/save/reopen verifier also passed on the same exact
pair (`/tmp/note-clipboard-existing-npc-regression2`).

Actual synthetic screenshots:

- [Text-only clipboard filename rejected](../apps/campaign-native/evidence/note-clipboard-text-file-rejected.png)
- [Pending clipboard request discarded without mutation](../apps/campaign-native/evidence/note-clipboard-discarded-pending.png)
- [Prepared clipboard PNG; original raster unchanged](../apps/campaign-native/evidence/note-clipboard-prepared.png)
- [Explicit removal confirmation; both rasters retained before confirming](../apps/campaign-native/evidence/note-clipboard-remove-confirmation.png)
- [Exact original raster and caption restored by local Undo](../apps/campaign-native/evidence/note-clipboard-remove-undo.png)
- [Fresh native reopen; only new saved raster in edited note](../apps/campaign-native/evidence/note-clipboard-fresh-reopened.png)
