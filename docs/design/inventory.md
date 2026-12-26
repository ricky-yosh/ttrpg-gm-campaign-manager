# How can a reference be recovered?

[Catalog](README.md) · [Decisions](revisions.md) · [Every original path](sources.tsv)

**One physical file per distinct SHA-256.** The import base is `11a70719fb1ae37f2b573441db28fd0af06e0599`. All 267 additions to the existing 61 were tracked. No loose input, ZIP, PDF atlas or compilation had to be imported.

| Media | Original count | Original bytes | Canonical count | Canonical bytes | Exact aliases |
| --- | ---: | ---: | ---: | ---: | ---: |
| PNG | 192 | 414,653,374 | 131 | 278,175,110 | 61 |
| MP4 | 136 | 186,307,432 | 109 | 138,754,148 | 27 |
| Total | 328 | 600,960,806 | 240 | 416,929,258 | 88 |

- The studio export script deduplicated bytes across editions, put older cuts in separate revision folders and kept two before/after comparison reels in the compact bundle. Its final inventory reported 132 PNGs and 146 MP4s. The checkout contains **118** organized stills, **41** loose stills and **33** original catalog stills. All 24 organized v2 images match original paths and 37 loose v3 images match organized paths. The remaining four loose revisions are the earlier v3-17, 27, 50 and 55. v6 has 18 physical stills for 20 logical roles, including [shared output](revisions.md#what-to-compare).
- **81** individual numbered studies survive in full. Foundation 7, Additional 1, v4 39, v5 17, v6 16 and v6.1 1. All 27 imported original clips match existing paths. The existing [35](README.md#d35) is separate. The archive counts include other revisions and comparisons. No file-by-file export manifest was present to establish every difference. No missing approved workflow follows from subtraction.

## Read the mapping

Paths in [sources.tsv](sources.tsv) are relative to this folder. For **every row**, recover the exact source with `git show "11a70719fb1ae37f2b573441db28fd0af06e0599:docs/design/$original"` into a separate scratch file. Verify byte length and SHA-256 against the row. The canonical file also has those exact bytes. `keep` identifies the representative. An `alias` is a redundant source path, never another copy or a redirect chain. Retain this import as a closed set. Review any future import separately with its own recovery point. The frozen inventory digest in [coverage](../../scripts/check-coverage.py) covers sorted original path, length and hash triples separated by tabs with LF endings.

The revision is the import collection. `catalog` denotes a pre-existing path. Disposition applies **only to the comparison in the referenced row**. Approved covers the stated behavior, proposed means optional, superseded preserves earlier evidence, conflict flags a contrary depiction, and evidence pending describes a missing witness. Consult the [matrix](../architecture/matrix.md) for actual feature scope and the [queue](../../PROGRESS/queue.md) for runtime status.

## Review beyond hashes

Shortlist by mean absolute RGB channel difference on 64 × 40 thumbnails and nine evenly spaced video frames per clip, then inspect the states. Examples retained after inspection include single-pane v3-09 versus Maximize v3-16 (Restore action), v3-26 versus E2 (destination context), plain village versus paused token, and the separate measurement overlays. UX-73/74/75 share initial movement but differ at release, Escape and Pause. UX-68/69 distinguish local undo from reopen. No similarity score authorized deletion.

The Linux x86-64 audit of the retained hashes decoded all 131 PNGs and 109 MP4s with 33,464 frames (849.52 s). Stills include 126 at 1600 × 1000, three at 1585 × 992 and two at 1586 × 992. Of the clips, 108 use 1600 × 1000 and one uses 1584 × 992. The clips include 81 at 30 fps and 28 at 60 fps. These checks establish readable reference material only.

For a new review, fully decode each PNG and read width and height. Use `ffprobe -v error -select_streams v:0 -show_entries stream=width,height,duration,nb_frames,r_frame_rate FILE` on each MP4. Require positive dimensions, duration and frame count. Decode through EOF with `ffmpeg -v error -xerror -i FILE -map 0:v:0 -fps_mode passthrough -f null - -progress pipe:1`. Compare the last frame count, then inspect intermediate and final states against [the procedure](../architecture/verification.md#ui-completion). Keep sampling sheets outside the repository.

Next → [Revision precedence](revisions.md) · [Catalog maintenance](README.md#maintain-a-reference)
