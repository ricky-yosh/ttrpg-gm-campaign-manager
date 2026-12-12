# Accepted Session beat read details and private mentions

An accepted Session read page now opens and closes private story-beat details
without entering Edit. The ordered collection is browsable in 16-row pages
rather than a title-only summary capped at 256 rows. Duplicate names are
distinguished by the stable exact beat ID; at most one clean accepted note
is mounted in the read browser, regardless of the number of visited pages.

Selection and page changes use a closed, read-only event type with the exact
accepted owner/mount, host generation, campaign/path/revision, editor epoch,
selected beat nonce and current visible page. They refuse a dirty or composing
editor, stale owner or invisible row. Edit/read mode transitions replace the
editor incarnation and revoke stale controls. A read selection prepares the
valid note before replacing the old clean mount, preserves raw accepted JSON,
and has no authoring, Undo/Redo, Save or Presenter mutation. Unknown note
nodes remain retained; bounded accepted title/status fallback is available
if the native beat browser cannot mount.

The selected read-only note uses the existing private rich-note renderer,
with actual private raster loading and exact clickable typed mentions. The
selected read note can receive only its exact worker-produced image cache;
the mutable image/notes authoring accessor remains Edit-only. The cache
receipt checks host/path/campaign/Session/revision/selection nonce and
editor/structure epochs, and the bound cache still checks exact source
descriptor. No player image is staged or published by reading; the separately
confirmed temporary spotlight workflow remains its own action.

## Verification

The full current default native test executable passed **488 tests** with
two opt-in tests ignored
(`/tmp/native-parity-build/fourth-native-default-full.log`). The added
regressions browse 273 accepted beats, including beyond the old 256-row
summary cap and editable mounting bound, verify at most one clean read
note and unchanged accepted candidate, reject stale or wrong mount and
invisible rows, and prove no mutable note lens in read mode. A prepared PNG
cache test checks stale revision, nonce and editor-epoch refusal and
actual Rune rendered private raster. The existing read capture Rune
fixture now taps Expand/Collapse and retains its original composition
and literal capture assertions. Independent review found and corrected
the Render acknowledgement path that initially could bind but not install
a read-only beat raster; the corrected exact cache-only path was
independently approved before rebuild and actual verification.

The synthetic private X11 verifier runs against exact sibling binaries:

```sh
/usr/bin/python3 apps/campaign-native/scripts/verify-session-beat-read-x11.py \
  /path/to/pinned/campaign-native /tmp/session-beat-read
```

It seeds 19 same-title beats, distinct private text, an exact same-name
Faction mention and a synthetic accepted image. Actual Play first confirms
the Presenter mode; explicitly return to GM, Pause, expand/collapse the
first beat, navigate the next page and expand the exact second duplicate
beat. The private raster is verified in actual GM pixels. The inline
mention opens the exact Faction rather than its namesake; Back returns to
the Session. Neither reading nor navigation changes the paused held
player PNG or accepted campaign. Independent fresh CLI inspection validates
the whole unchanged campaign, exact `beatNotes` backlink context, no
namesake backlink, stopped/null Live, and only the approved public NPC
card fields.

## Observed exact actual proof

Actual private X11 input and independent no-proxy sibling host verification
passed on the immutable development pair in
`/tmp/native-parity-fourth-pair`, before/after binary hashes equal:

| Artifact | SHA-256 |
| --- | --- |
| General host | `647603eab6e113dff1515f3a6cbe1c221b37db5b5475df9da17c27b9335e00c9` |
| Native GUI | `47663afdd9a0f7cd8cf7e9bd2dfa879ac3a6ee1fa45bd370c1f6ad3cabb07312` |
| Verifier | `85cd9648c8bbf7ce005d2cbd87909a417ab5653b62d01e539cf7eb4354595831` |
| Shared X11 helper | `ca12e58800f15d6a01472f107510e41a740cf52d06ca729611ce4fc1abed993e` |
| Presenter mode proof helper | `92e9ed1e904501576f23693406128f0e19871fdb834667fba1128315e2802092` |
| Actual report | `82aa0ab53a8d4c25cdd49e6d9d2494996476314e4d09b4d5bee0dfe0a0ddfd27` |
| Full fixture baseline | `2aee2a0f9b22bab7aa192499c141af696de5892045d88f0d0d1edd27c4e62fd0` |
| Fresh whole-record and public readback | `ebb6a9073efe8e28310b5ba0e3e3d64b2451342816fa3fc0363ebe5acf2ad070` |
| Held player PNG before and after (identical) | `b96b13025c7337129e8f31aa681e572966fe28232b0573c7fcdb66a4919a7139` |

Evidence: `/tmp/native-parity-session-beat-read-fourth`. The successful
actual screenshot recorded 10,800 pixels of the synthetic accepted
private image; both screenshot and exact mention navigation evidence
are bound to the report. The accepted image/document including unknown
node was preserved in full fresh campaign readback. Independent
artifact/evidence review also confirmed the same hashes and exact source
and public readbacks. This bounded proof does not establish continuous
editing of every nested opaque document, owner campaign compatibility,
or physical projector/platform qualification.
