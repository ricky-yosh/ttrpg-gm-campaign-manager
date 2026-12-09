# Bounded continuous private paragraph and quote editing

The native Rune private note editor now supports one exact canonical contiguous
paragraph/blockquote body run in a recognized root or column container, including
a quote-only run. It projects literal text and the five existing supported marks
to Rune's real Paragraph and Quote block styles; no document HTML round-trip.
Separate H1–H3 modes stay single-line in the paragraph model to preserve literal
heading Bold marks. Noncanonical marks (including explicitly false values),
unsupported metadata/nodes, images, mentions, and unrelated columns remain
outside the editable run. Scope, exact parent path, before blocks, document
fingerprint and editor/structure epochs are rechecked before replacing only the
admitted run.

The native selection spans real hard block and soft line boundaries. Paragraph
and Quote controls change selected body blocks using a single native Undo group;
partial soft-block style transitions refuse atomically. A trailing empty soft
line is retained in its stored block, while an independent trailing hard empty
paragraph is not silently selected by the preceding LF. Rich HTML paste remains
bounded on a clone: a whole body replacement must preserve the parsed source's
exact text, supported marks, hard/soft structure and block types; a partial
fragment intentionally merges into the retained boundary style (interior blocks
retain their parsed kinds). Unsupported/ambiguous input refuses instead of
silently normalizing data. Paragraph-only choice keys and prior admitted access
remain available: if a mixed aggregate exceeds the bounded run limits, fall
back only at kind transitions, and if expansion hits the 64-choice cap, rerun
the complete original paragraph/heading collector rather than truncate it.
No new RPC, storage shape or player publication.

## Checks and actual synthetic GUI

Independent source and final evidence reviews approved this bounded scope,
including the cap fallback, trailing soft-line transition, eight exact
clipboard witnesses, no replay, all ordered successful wire pairs, and
complete raw/held/Player-tree identity checks.

- Native locked all-feature suite **595 passed, zero failed, two intentional
  opt-in ignores**; all eight mixed-specific tests, native formatting, strict
  all-target/all-feature Clippy and locked default-off build passed. Initial
  test compilation failed on an ambiguous empty-array assertion (serde_json
  cross-type PartialEq); explicit is_empty corrected it without changing
  product behavior. Original compile log and exit preserved at
  /tmp/native-parity-mixed-body/attempt1-compile-error. Final native receipts
  and generated artifact cleanup proof: /tmp/native-parity-mixed-body.
- Independent clean headless locked all-feature suite **327 passed** including
  70 actual public CLI journeys; root format and strict all-target/all-feature
  Clippy passed. Receipts: /tmp/native-parity-mixed-body-root-check.
- Exact default-off native SHA-256
  d65a9b1cc21b8dae70bdaa5171d03482908badb448c57484c17f5d4b313c4825
  and sibling host
  977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf.
  Both pinned actual files remained unchanged.

One synthetic NPC draft has a canonical marked paragraph and quote in its
left direct column, separate H1, false-mark barrier, opaque block, independent
right column with extra metadata/width/mark, opaque root, exact public Greeting
and other NPC. Actual X11 input selects across the two blocks; eight exact
native clipboard text/HTML witnesses cover initial mixed styles, applying
Italic, switching both to Quote then Paragraph, two native Undo steps, one
owner-local Keep/Undo and Redo. No owner mutation or Save occurs during the
local operations. The first actual attempt reached the seventh clipboard
witness but expected Redo immediately after discarding the probe; opening
continuous mode deliberately closes the separate Structure & format controls.
The exact failed tree shows ordinary editor and unchanged leaves, no Redo
control mounted. Fresh verifier explicitly checks ordinary editor and exact
leaves after each Discard, then opens Structure & format once to inspect
history. First failed journey at /tmp/native-parity-mixed-body/evidence remains
separate; no actions replayed in that journey.

The fresh full actual journey passed with **43 recorded dispatches** (24 AT-SPI actions, 19 native keys), eight
exact clipboard witnesses, **59 ordered matching request/ACK pairs**, one NPC
Update (id41, revision1→2), one separate explicit Save (id47, revision2→3), and final Stop
(id56). Exact fresh heartbeat/control admissions precede both owner writes.
Whole raw campaign is compared with the original except for the exact two
italic-marked original blocks and the expected updatedAt; heading, false/opaque barrier, right column,
other owner, public projection, and workspace retained. Six held Player PNGs
(before, local style Undo, Keep, owner Redo, Apply and Save) are byte-identical
SHA-256 9f98b74279343381c7bc236fac782ee56e1db7d2980de45c0b13252494f5b2d1;
All six retained Player trees contain only the ten public nodes and lack private values. Fresh independent raw stop/reopen readbacks
are byte-identical (clean, stopped, no Live), and the second native GUI launch
uses the exact direct sibling host without diagnostic proxy.

Final evidence /tmp/native-parity-mixed-body-gui-v2/evidence:

| Artifact | SHA-256 |
|---|---|
| Actual verifier | 731948daf551e1036f3535a2b01184d9b58834a5ea2060897ce393727372089b |
| Report | 2a728c0248e77b0e08e29988fbc1d07c8a0dc915448ac38a89bab4b35e89709e |
| Wire | 80845c9ffec66311f63d9fd2cec1b957e24c01492510b806c9d8db0384be6964 |
| Apply admission | c8fdd457c66dae3d9745d1cf5a7b0ddf25840bb19752804f2eb6c7d293720b00 |
| Save admission | 8f076595893f3ab4f83be14b4cb9d6c8acff57b78780e496a19813778e6dbf80 |
| Exact stop/reopen raw readbacks | 6971964dec56dddfcf1527377973a7f1a9b3064fdcc5216a77ef760ebbcfb033 |

Stopped readback retains the public selection and paused checkpoint;
presentation.live is null, not a claim that the saved checkpoint is cleared.

The initial launch is a synthetic tracing pass-through host proxy using the
exact real sibling; fresh reopen is direct. The Rune debug log still shows a
pre-existing read-to-ordinary-edit unkeyed root alias (two read root blocks vs
the ordinary editor toolbar), independently diagnosed separately from the
mixed controls. Stable distinct root keys were subsequently corrected and verified in the [Read/Edit root identity proof](native-note-mode-root-keys-proof.md); no claim of
universally warning-free accessibility, full arbitrary mixed headings/lists,
cross-column editing, arbitrary HTML/RTF/physical IME, structural local-draft
rehydration or release/physical projector acceptance. The registered
note-mixed-body-continuous case adds coverage without making the whole current
registry green. Preserve legacy and original data.
