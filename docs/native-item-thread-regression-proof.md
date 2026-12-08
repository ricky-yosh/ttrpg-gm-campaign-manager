# Item and Thread verifier-only regression follow-up

The earlier historical broad exact native suite at 689dc52 completed 53/63;
Item catalog and capture-origin failed. Those results remain historical and
are not overwritten. Catalog replay used a prior process's epoch-scoped
viewport key, while capture-origin sampled only one distinct text prefix
during the actual delayed second heartbeat. Subsequent native Item/Thread
read-default/explicit Edit/Apply semantics and local elapsed-only Edit
admission required the existing authored journeys to use the current UI.

No product source, schema, campaign data, RPC proxy or original semantic
assertions are changed in this verifier-only follow-up. The direct individual
runs use disposable synthetic packages and exact immutable default-off native
from source 1bb55b1, SHA-256
`3954b95c98f823a37ebedc4cd8b1bf0f781cd9b56a99f554bcc3e31411a59f90`,
v27 host SHA-256
`cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
Software Vulkan uses the existing private Mesa ICD. The four rc0 direct verifier copies differ from the merged scripts only
by temporary absolute app-path binding and explanatory comments. For
note-images, the final read-key correction has the distinct retrospective
proof described below; no skipped cases or assertion weakening.

Passing direct results in `/tmp/item-thread-current-batch`:

- **item-catalog** 78s: Explicitly enter Item Edit; after reopen enter Edit
  to retain original exact input assertions. Replay previous real wheel
  deltas at the center of each actual measured clip rectangle, not a stale
  epoch key. Table [284,748,694,191]; pinned Name x284 unchanged, property
  x464→398, row y964→814, and exact reopen equal. All original exact
  compound item update/creation, active filter, columns/sort/selection,
  archived hiding and no inventory/public projection assertions pass.
  Saved trace 1 item.update, 1 item.create, 2 Saves, 13 workspace actions;
  separate x and y traces each one workspace checkpoint.
- **story-editors** 85s: Explicit Thread Edit, return to whole dossier top,
  Apply, then separate Save; reopen explicitly enters Edit to assert same
  title/notes inputs. All original exact combined NPC dirty draft guard,
  saved owner/create/update/readbacks and live player privacy assertions
  pass. Saved trace exactly one each NPC/session/thread update, one each
  session/thread creation, 5 Saves. Dirty NPC trace no update.
- **quick-capture-origin** 77s: Literal typing interval increased from .31
  to .42s per character; sampling 41→61 actual frames extends the same
  original assertions across the real held second heartbeat. Ten distinct
  busy focused non-inert text prefixes while Save is inert (original
  threshold unchanged at >=2). Exactly one session.capture, Undo, Redo, and
  Save; no session.update. Paused NPC remains exact, no private output.
  Enter Thread Edit explicitly for historical origin set and after reopen
  clear; original archived, draft exact composite session+beat, raw whole
  owner/session and privacy readbacks all pass, one thread.update and
  Save in each separate set/clear trace.
- **rich-structure** 151s before the coordinated pause: Four original
  cases pass, including dirty NPC retained structure with no mutation,
  exact NPC/Session/Thread owner saved structural edits, old raw
  preservation and no Presenter publication. Thread now enters Edit,
  explicitly returns to the top for Apply, then separately Saves; its
  original precise list structure, marks and other owners remain asserted.
  Exactly one corresponding owner update and Save in each saved case.

## Note-imagery follow-up: distinct retrospective proof

The full note-images temp run lasted 175s, exit **1**, and was not
rerun end-to-end. NPC and Session cases emitted their full passing results.
The Thread case also passed all original local image preparation, retained
draft/navigation guard, image Apply, structural Undo/Redo, caption input,
campaign owner update/Save (exactly one each), independent raw records,
saved asset bytes, privacy and edited raster assertions before launching the
fresh native process. The fresh process produced its full JSON and PNG
successfully. Only the subsequent lookup of the old editable raster key
`thread-current-image-1` failed; the new read-default page renders at
`thread-read-current-image-1`.

Corrected final verifier uses that exact accepted Thread read key, preserving
the pixel and caption assertions. An independent retrospective check on the
unchanged captured fresh actual artifacts reused the original verifier's
pure `element` and `pixels` functions (extracted without executing its
top-level GUI or host code), required a unique content-addressed saved
synthetic image asset at 96×48 and checked the same color tolerance and
>=60% bounded pixel threshold plus the original exact private caption.
Result PASS: corrected raster rect [286,908,96,48], actual prepared color
(229,46,151,255), exact asset SHA-256
`2de166eba3cd23c75efe5d206e41a8afc53a36c7bdb723f65f6aa7e8b973e825`.
No rerun, record mutation, screenshot replacement or weakened assertion.

Exact retrospective input/output evidence:

- Fresh `thread-reopen.json` SHA-256
  `99a6410461bbebab3fdd138a36e6ff3c0a070d216b1acfc0e0c107935b21ce86`;
  matching `thread-reopen.png`
  `4824ecdaae4383fea902f52905e62e49135679590ae8df8d3198a419dc6adc17`.
- Prior Thread authoring wire SHA-256
  `e8d8a492516f0210d8b91d2981e9c61db1f77d4f87c78b2d7dbcb581f24e8dbb`.
- Audit script in the local evidence directory
  `/tmp/item-thread-regression-adapt/audit-note-images-thread-reopen.py`,
  SHA-256
  `e42f1aab312c291632dff4aae38c3aea18064d8ed077736344c497a4cedb747e`.
- Original full note-images failed result log SHA-256
  `6b91f6782072e0b25b892112be231994612fd698424eccd0a2b83bc63fd5ab80`.

Independent reviewer approved this distinct semantic/pixel retrospective
follow-up. **Four of five direct scripts completed with rc0.** Note-images
did not complete with rc0; its two fully passing owner cases and Thread's
authoring checks plus corrected-key retrospective fresh raster acceptance
are recorded separately. A clean end-to-end run of the final portable
note-images verifier remains part of the broader current pin regression.

## Evidence hashes and scope

The direct launcher status log
`/tmp/item-thread-current-batch/status.log` SHA-256
`29f11b068e15258c632aed5b7f53cf43e7a7f704f830a9888e4f586cc5ce0b44`
includes the explicit coordinated pause after completed rich-structure,
while another agent ran a private X11 proof; its logged interval is
therefore not the rich-structure elapsed runtime.

| Verifier | Exact local direct result log SHA-256 | Final portable script SHA-256 |
| --- | --- | --- |
| item-catalog | `a0126d0df97c8c6aac34788b65e93b43841a91e496a6d3c431c4fdbb1459d46e` | `c3adb4f4836f9f3d6da429802d83a033b1d90563b94117a1f15ef8f449143f0f` |
| story-editors | `62114ac09e82dd0cb7cd13f27f5fe92eeee8bb6beb47f8239f3c4d16b07a2c50` | `27f3490c91b7b9338c5ddedbcbdcc3f37d6aab1859ab2d9e03622a8071a746e1` |
| quick-capture-origin | `a11d6fc8236081f037694203aba332005edb3841bdf9ccdfa05cc3ca79543ab8` | `5c6d41570dc544c0e6272bfffde304ff40ec5e412eea33a1cca591430c7a671d` |
| rich-structure | `04626cb23300219b85324d381645d63045125efbb536132580471be1d5a39466` | `117f845dc598a7d25f9a32686d79b67c117a61abfa8027435e1e5928bd904294` |
| note-images (rc1, then retrospective above) | `6b91f6782072e0b25b892112be231994612fd698424eccd0a2b83bc63fd5ab80` | `de62e4d14ea693f88e5400e0591ccd474525468ae7671c3d6dd044ac12985f87` |

Five portable scripts passed Python syntax and diff checks. Source and
actual evidence reviewed independently. No new fixed-suite runner was
started, no other broad historical failure is superseded, no source
build or release qualification is implied.
