# Native continuous private paragraph editing — focused proof

**Status:** verified bounded real-host Linux private X11 slice on
`rust/native-parity` (RN-02/RN-05/RN-06/RN-09). This is not complete
Plate parity, physical IME/projector acceptance, or a release claim.
Only a disposable synthetic campaign was used.

## Exact supported behavior

The pinned Rune `TextEdit::rich` model now edits one contiguous run of
canonical root paragraphs as a single native multiline rich input.
The existing lossless leaf/structural/media editor remains available.
Direct keyboard/caret selection, typing, native Cut, HTML/plain clipboard,
five basic marks, hard paragraphs and soft LF breaks, local Undo/Redo and
IME state are handled within the run. Explicit **Keep rich edit in owner
draft** installs one checked owner-local structural transaction; Discard
retains the unmodified owner draft. Owner Apply and explicit campaign Save
remain separate. Pending continuous work and composition prevent owner
candidate creation; stale mount callbacks leave retained private review
input, never a replacement-owner edit. Review recovery fields remain
separate from accepted authoring data.

Canonical paragraphs contain only understood boolean marks and direct
literal text leaves. Explicit false marks, empty marked leaves, unknown
metadata/nodes, mentions, links, images and nested layouts remain barriers.
The exact original raw run is retained for no-op edits; unchanged
canonical-equivalent root prefix/suffix blocks retain their original leaf
segmentation. All roots outside an admitted run are preserved. Bounds:
4096 root nodes, 64 separate choices, 64 KiB/128 lines/1024 leaves per
run, 16 KiB per paragraph. The structural history checks the complete
document fingerprint, original raw range and epoch before a patch; the
existing compound beat-owner preflight additionally checks session bounds.

Rune originally strips rich paste to plain whenever its input budget is
active. The application now explicitly admits a bounded HTML/plain
clipboard pair, verifies the supported parsed model and matching literal
text, then pastes on an isolated exact editor clone with its budget
temporarily cleared. The candidate must pass UTF-8/paragraph/leaf/mark
validation before reinstallation with the budget restored. Unsupported
recognized links/blocks/marks, oversized content or contradictory plain
fallbacks are refused without consuming the original selection/history.
A mark-free HTML `<br>` is a soft break, not silently converted to a hard
paragraph. This is a narrow supported HTML model, not arbitrary imported
markup or RTF fidelity.

## Focused unit checks

Fresh locked nested native test command:

```sh
cargo test --manifest-path apps/campaign-native/Cargo.toml --locked --offline continuous -- --nocapture
```

**6 passed**, including an actual Rune Runtime cross-paragraph selection,
keyboard formatting, native clipboard copy/Cut/Undo, external marked HTML
paste, IME preedit/commit, Keep and exact owner-local Undo/Redo. Additional
tests cover no-op raw preservation, false/empty/opaque barriers, stale
lease and detached input retention, supported soft LF round-trip, and
atomic bounded clipboard rejection.

- Test executable SHA-256
  `97c7702e54990f513b38c9f03fb8c68276ae562bdb87486b325d71604673e832`
- Local test log `/tmp/native-parity-rich/unit-continuous-rechecked.log`
  SHA-256 `4debf8cebf403db8c5aabfc08254279f7a46d67d21e02cb2a2fd2534881b3c94`

The independent source reviewer found the mark-free HTML soft-break
fallback issue; the supported parser probe and forced validated parse were
corrected, independently re-reviewed and verified by the tests above.

## Actual X11 production-mode proof

The candidate was built from isolated committed base
`16d4edad2592eb88106989d23eb265c8cdae4360` plus the exact reviewed
rich-note product paths only. It was not a build of other simultaneous
parity work. The real sibling general host was used, with no development
fixture or host proxy. Both process identities and the before/after binary
hashes were checked.

```sh
/usr/bin/python3 apps/campaign-native/scripts/verify-note-continuous-x11.py \
  /tmp/native-parity-rich-pair/campaign-native /tmp/native-parity-rich/fixed
```

| Evidence | SHA-256 |
| --- | --- |
| Host `campaign` | `647603eab6e113dff1515f3a6cbe1c221b37db5b5475df9da17c27b9335e00c9` |
| Native `campaign-native` | `74c05e7134ef43f9cf63fbbc405e73ff5036af58eb52d0ecf2af6ebff0007a03` |
| Verifier | `3aa213aea9d53d7e069c0eab295a49c8e2a86a8b9572c29abb98335a71e88341` |
| Shared X11 helper | `5b73689861b88d448988df01c19831a4996f73a8abc2308bc21a20e9ff53c259` |
| `fixed/report.json` | `575bb466659863999550493574ed45ca66f68d6f819ae4c528973cd2e59393ff` |
| `fixed/clipboard.json` | `650b8385e6b2afa168ae5f7570a56a574f421fdee91acdd2fdd460da452df67f` |
| Both independent exact fresh readbacks | `d388fa4d9e5d0317c1ce85f4c5f7a1e34b3faecaa91a2b2eed1740d0af6d7409` |

**PASS, exit 0.** Actual private X11 UI input replaced two paragraphs and
explicitly discarded to the original raw leaves. Selecting both paragraphs
in the native input, Ctrl+U and Ctrl+C produced actual OS clipboard data
read independently by GTK:

```text
PRIVATE Alpha omega
Beta β
```

```html
<p><strong><u>PRIVATE Alpha </u></strong><u>omega</u></p><p><em><u>Beta β</u></em></p>
```

Actual Ctrl+X removed both paragraphs from the local input, Ctrl+Z restored
the exact text, and Ctrl+V pasted the marked HTML back. Keep produced one
owner-local history action; explicit Undo/Redo and one owner Apply followed
by explicit Save were exercised. Independent fresh CLI readback asserted
the complete synthetic campaign and exact marked raw note, including
unchanged explicit `bold:false`, opaque metadata, both columns and their
widths, and the untouched NPC. Fresh GUI reopened the exact saved note.
The private payload never appeared in the player accessibility tree;
held-before, held-after-Keep, held-after-Apply and held-after-Save PNGs all
had SHA-256
`9f98b74279343381c7bc236fac782ee56e1db7d2980de45c0b13252494f5b2d1`.
Fresh public projection was the original public-only card; Presenter was
stopped and Live null. The full 11 screenshot hashes, launch/sibling
identities and exact result are in the retained report.

## Preserved failures and correction

- First combined candidate report `/tmp/native-parity-rich/first/report.json`
  SHA-256 `11cd1207160d0291aebaca388637f54911409686f103e3dc8e5d66b631064449`:
  real rich copy and visible Cut passed, but the original verifier attempted
  to read an AT-SPI Text interface after the field became empty. The exact
  focused/editable object no longer exposed Text. Admission was corrected to
  require the complete exact editable/enabled/focused identity when that
  interface is absent, with subsequent exact Undo text and final raw checks.
- A separate original-pair rerun
  `/tmp/native-parity-rich/rechecked/report.json` SHA-256
  `bdde95e8adaed975a645ab500f8b973817104bd0df8da6bddc94b3fe020ecc0c`
  failed before editing at the single Pause transition, leaving Live unchanged.
  The new verifier checks acknowledged Live startup plus exact enabled
  action interface before dispatching Pause once; it never retries a
  dispatched input.
- Original focused Rune test log
  `/tmp/native-parity-rich/unit-focused.log` SHA-256
  `760955c0771c022987f7509bc5e52cb025561a79e5beac5a7e782a3c58c388c9`
  exposed the real rich-paste budget fallback: bold was lost. The product
  fix and independent mark-free soft-break finding are described above.
  The later 6/6 and actual X11 PASS are new verified results, not retroactive
  reclassification of the previous failures.

## Remaining fidelity boundaries

The new editor is still a bounded root-paragraph run, not full continuous
nested Plate WYSIWYG. Native paragraph editing within columns, arbitrary
list/heading/quote formatting in one native field, cross-column ranges,
inline link/mention editing and image sizing/movement remain separate
parity work. Standard native Cut is local and undoable; the existing
explicit reviewed native fragment Cut continues its separate acknowledged
clipboard guarantee. RTF interoperability and physical IME/screen-reader
acceptance remain unverified. Actual owner campaigns and physical
projector hardware were not accessed. Preserve the legacy behavior
reference until complete parity and compatibility gates pass.
