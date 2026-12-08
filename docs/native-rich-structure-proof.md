# Native private rich-note structure

The native NPC, session Edit and thread dossiers mount the same constrained
lossless Plate JSON editor. The accepted raw document and the local working
structure are distinct; text fields apply precise guarded leaf patches rather
than serializing a simplified note. The whole owner record remains the unit
of Apply/Save and host history.

## Current controls

- **Structure & format** reveals explicit per-block and per-field controls.
  A selected root or column sibling can insert a canonical paragraph, H2,
  quote, unordered or ordered list; root blocks also accept a two-column
  group. Classic list items accept an additional direct item. Moves are
  within one sibling list and preserve every raw property.
- Simple recognized text blocks support paragraph/H2/quote conversion.
  Removing accepted safe text blocks requires a separate confirmation;
  a newly created unchanged safe block may be removed directly. Last
  siblings, opaque nodes, media, columns and unsupported metadata-bearing
  blocks cannot be removed through this slice.
- Known bold, italic, underline, strike and code marks can be explicitly
  applied/cleared on a supported whole text leaf, or on its exact selected
  UTF-8 range. The field's literal text and supported existing marks are
  preserved; partial formatting never duplicates unknown leaf metadata.
- Local structure Undo/Redo is bounded (32 entries, 24 MiB retained history).
  The exact current materialized document must match the history entry;
  later or divergent text changes are never silently erased. Ordinary
  field caret, selection, clipboard and IME remain Rune text-field behavior.
  This is not a continuous cross-block editor or a unified rich-text undo
  history. Finish composing before structural commands and submission.
- A local structural action remounts fields at a new epoch. Exact selected raw
  path, full document fingerprint and UI scope guard stale actions; late text
  callbacks cannot write to a different note. Detached text or uncommitted
  composition is retained privately for explicit copy/discard. Working drafts
  block incompatible navigation and are never applied by a note toolbar
  action alone.

Existing opaque nodes, Plate image payloads and captions, column metadata,
links and owner record fields remain intact; images are retained as
placeholders rather than fetched or projected. Dedicated image insertion,
replacement, real in-note image rendering, cross-block selection, drag
structure editing and full rich text parity remain out of scope. Session Read
mode and Quick Capture are unchanged. No Presenter publication or player
text is inferred from the private document.

## Reproduce

```sh
cargo build --locked -p campaign-cli
cargo build --locked --manifest-path apps/campaign-native/Cargo.toml
python3 apps/campaign-native/scripts/verify-rich-structure.py
```

The verifier creates only disposable synthetic packages and uses real Rune
GM input with the actual host. The NPC scenario inserts a heading, exercises
local Undo/Redo, moves an opaque block, formats a field and verifies dirty
navigation refusal. The session scenario explicitly confirms removal of a
safe accepted block, inserts a two-column group and authors a column.
The thread scenario inserts a list and formats an existing field. Separate
CLI reopen compares the **entire** NPC/session/thread records against the
expected original-with-exact-edits values, including every untouched
opaque node, image/metadata, caption and unrelated record. Wire logs prove
one owner mutation each for saved edits and none for the unsubmitted
draft. No stage, Play or publication request is made, and reopened
`presentation.live` is null.

Actual Rune Runtime regressions cover partial selection, formatting,
clipboard paste, IME composition and explicit removal/stale callback
guards. The same owner-acknowledgement and campaign dirty/save protection
continues to apply.

The exact locked native default and all-feature test suites passed 212
tests each, using the stable compatible v24 host for actual-host
regressions. Strict all-target all-feature Clippy, formatting, locked
default build and legacy lint passed.

Actual GM evidence: [dirty NPC with heading, formatted field and retained
opaque/media content](../apps/campaign-native/evidence/native-rich-npc-draft.png),
[saved session with two-column structure](../apps/campaign-native/evidence/native-rich-session-columns.png),
and [saved thread list and formatting](../apps/campaign-native/evidence/native-rich-thread-list.png).

The full four-case verifier completed successfully against the exact final
default native binary (SHA-256
`e754076d3f1bb615cc6fd967a1fdd42c470d55679c4b5bc37444ef14ceb31d42`)
and compatible stable v24 CLI
(`4eb60e19ffd9b35b6e2314285ade497b9d121f872e31b39d7b3c3a26d3771cc5`).
This is development verification on software graphics, not a release
performance measurement.
