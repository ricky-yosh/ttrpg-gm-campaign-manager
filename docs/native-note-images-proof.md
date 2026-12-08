# Native private note images

## Implemented boundary

The native NPC notes, four top-level session documents (including accepted
Session Read mode), and two private story-thread documents share the existing
lossless Plate raw document and local structure history. In GM Structure &
format, select an exact root or recognized column block, then choose **Insert
image before…**, **Insert image after…**, or **Replace image…** on an existing
recognized image. A filename can be chosen through Browse or entered
literally. Preparing is a separate bounded worker step; it reads only the
explicit local regular file and uses shared `campaign-media` still image
preparation. The filename never enters the document. Browse, cancellation,
and Prepare do not persist or publish anything.

The resulting note image insert/URL-only replacement must be explicitly
applied to the local note. This becomes one existing bounded structural
history entry; separate local Undo/Redo restores the exact raw document.
Captions are existing editable private Note text leaves. Replacement changes
only the URL; width, alternate text, caption shape and marks, children,
identity and unknown metadata survive. Ordinary owner Apply/Save remains
the only record persistence boundary. An incomplete private image draft is
dirty and blocks owner submission and navigation; explicit discard or
insertion is required. Stale filename/picker/preparation callbacks retain
input only at the exact old owner or detached recovery sink, never retarget.
Pending queued local actions are canceled when the scope changes.

Private render requests and decode execute on the same serial worker, with
no additional host request. One bounded cache is scoped to the exact active
GM owner, campaign host generation/package/revision and each mounted note
editor/structure epoch, block path and embedded raster source. A source must
be an explicitly supported embedded PNG/JPEG/WebP raster; accepted saved
managed assets are verified/hydrated by the core. There is no local filesystem
or arbitrary URL resolution in the renderer. The worker uses bounded value,
encoded, slot (32), pixel (4 million per image, 16 million total),
dimension (4096), and decode allocation limits. Invalid/unsupported,
oversized, stale or residual managed sources render a safe placeholder. The
cache never supplies Presenter, a recovery view, another owner, or a new
scope. No campaign database or player state is written by the image worker.

## Reproduce synthetic verification

From the repository root, build the native debug executable with locked
dependencies, and use the compatible general host. Then run:

```sh
CAMPAIGN_HOST=/absolute/path/to/campaign \
CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native \
python apps/campaign-native/scripts/verify-note-images.py /tmp/new-note-image-proof
```

This verifier creates fresh synthetic packages and two synthetic still rasters
only. It uses actual Rune scripted pointer/text input and rendering. Its
NPC journey opens the native file-dialog request with image-only filters,
supplies a synthetic dialog response and cancels a second dialog (not a
physical OS portal certification); the session/thread journeys enter the
literal path. It proves explicit Prepare does not insert, dirty navigation
cannot escape the draft, explicit replacement/insert, local structural
Undo/Redo, caption editing and owner Save. NPC captured pixels distinguish the
old raster, new raster, restored old raster and redone new raster; fresh
native sessions and CLI readback prove the saved private document and
independent renderer receive the exact intended image. The CLI preparation
provides the expected canonical still WebP bytes, and the saved managed asset
file is verified by SHA-256 filename and byte equality. Every other raw NPC,
session and thread field is compared exactly, and the wire must contain one
owner update, one campaign save, no asset RPC or unlisted mutation. Private
canaries and image data are absent from the NPC stateless player projection,
and actual Live is null on independent reopen. The test does not claim an
active physical player window or held active Pause interaction.

The evidence does not claim arbitrary image deletion, beat-note image
authoring (pending the separate full beat editor), full Plate widget parity,
arbitrary URLs, all accepted image sizes rendering in the bounded preview,
clipboard image paste, physical display/portal acceptance, or release
qualification. Legacy application and campaign data are unchanged.

## Verified run on Linux synthetic packages

The exact executable pair was held unchanged under ignored
`apps/campaign-native/target/native-regression-note-images/`:

- Native SHA-256: `5506c0c3c866fe00054a48e81772259870c588cb25c50d94e59df264872f4921`
- General v26 CLI host SHA-256:
  `bc504398a4a64ac68e2d3dfbe7c71c7f9806327472e00b448982ccb19cbd5713`

Root format, locked all-feature workspace tests (295 passed, including 63
public CLI journeys), and all-target/all-feature denied-warning Clippy
passed. Nested format, locked default/all-feature tests (308 each), both
strict all-target Clippy configurations, and locked native build passed.
The existing native rich-structure NPC-saved verifier also passed against
this exact pair. Independent review found and corrected stale path callback,
typed owner identity, and stale completion error hazards; reviewed the
exact history replay and cache boundary and approved the source/verifier.

NPC actual sampled screenshots:

- [Prepared candidate; old raster unchanged](../apps/campaign-native/evidence/note-image-npc-prepared-old.png)
- [Explicit replacement](../apps/campaign-native/evidence/note-image-npc-replaced.png)
- [Exact old raster restored by local Undo](../apps/campaign-native/evidence/note-image-npc-undone-old.png)
- [New raster restored by local Redo](../apps/campaign-native/evidence/note-image-npc-redone.png)
- [Saved package reopened with new caption and managed raster](../apps/campaign-native/evidence/note-image-npc-reopened.png)

Session actual screenshots:

- [Saved Session Edit](../apps/campaign-native/evidence/note-image-session-saved.png)
- [Fresh Session Read with private caption/image, other documents unchanged](../apps/campaign-native/evidence/note-image-session-reopened.png)

Thread actual screenshots:

- [Saved thread Current Situation](../apps/campaign-native/evidence/note-image-thread-saved.png)
- [Fresh thread with exact private raster/caption and unchanged possibilities](../apps/campaign-native/evidence/note-image-thread-reopened.png)

The complete three-case verifier exited 0 in
`/tmp/native-note-images-final` on this exact synthetic pair. All three
fresh-native reopen raster samples and independent CLI full-record/asset
comparisons passed. The session and thread actual journeys cover one
explicit note field each; typed scope mapping of the other fields and
recognized column structure are exercised by the focused tests.

Later, explicit PNG clipboard preparation and confirmed recognized private
image deletion received separate actual Linux X11 acceptance; see the
[clipboard and image removal proof](native-note-clipboard-proof.md).
