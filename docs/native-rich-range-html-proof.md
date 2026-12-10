# Loss-aware rich range HTML clipboard export

This bounded B9/E4 native slice adds optional interoperable `text/html` to
explicit reviewed exact rich-range Copy and Cut. The private canonical JSON
MIME and literal plain text remain authoritative and unchanged. No campaign
schema, storage, public projection, or host command changes.

The exporter validates the native fragment, escapes literal text and markup,
and emits canonical paragraphs with supported true marks (bold, italic,
underline, strike, code) and unmarked soft breaks. It omits HTML, rather than
normalizing away information, for explicit false marks, unsupported or opaque
structure, marked soft breaks, control characters, normalization-sensitive
whitespace at leaf/line boundaries, and output beyond the existing fragment
byte cap. The private JSON remains exact. Cut still alters local document only
after clipboard acknowledgement; Copy does not mutate it. Native paste uses
the exact private representation as before.

## Verification

Exact isolated candidate host
`115cff5a0e224da6478324e3e3388ebd7b49f676d21a5cd4d4e4554dc733d770`,
native `2832c72168d9b7ceb1ceff9d6fa89d64c5d4f5b8db7c08c3bddd25e01b80a578`.
Root fmt, all-feature tests and strict Clippy passed; nested native fmt,
focused canonical/actual Rune state tests, all-feature tests
(631 passed, zero failed, two ignored), strict Clippy and debug build passed.
The focused round-trip test found marked soft-break loss in the first
implementation; HTML is now suppressed for that input, and exact private
format retained. An additional expansion test proves a valid, bounded native
fragment can exceed the HTML cap and be safely omitted.

Two fresh private Linux X11 synthetic actual journeys passed:

- Copy/paste: verifier
  `3219d704e811fabe5cfedb8b71e41de41cc32d3759e2db214109519d02a7aca8`,
  report `f42a8ede7d74f02d666235c26e0b6305ed145a39f1bb28193f27bf207addad0a`,
  wire `250ed27041e67ed8fc8b775c2d33925437374053540cdce62ce82472f3eefb6c`.
  Exact code-marked MIDDLE produces plain, private JSON, and
  `<p><code>MIDDLE</code></p>`; explicit-false XSTART produces private JSON
  and plain but no HTML. The latter clipboard remains available for exact
  target replacement, local Undo/Redo and one owner update plus one Save.
  Held Player pixels stay exact; fresh raw owner and unrelated record
  readback match.
- Cut: verifier
  `8258c1af2c99c887f8cc34090041f68f3e28812345e1a33673cd5dc4ad86a7eb`,
  report `2a2eb96258228b0082b0bd1c2a089094f54e15e1ef06261bf6bce0563ec3237b`,
  wire `31d0bcd65e6492e4104d11decdd1e0bc454466417091daad25e8f475d8e5d90a`.
  Review and Cancel leave sentinel clipboard and exact original note;
  confirmed supported MIDDLE yields the same three formats and an exact
  canonical empty local paragraph. A private automatic checkpoint independently
  contains that exact local document (witness
  `08415f762aa668663dfb1e4fc1658407a2adac024ad38ec4fdf0de17a257506f`);
  Undo restores it before the original false-mark Cut journey, which
  retains exact native JSON/plain with no HTML. Local Undo/Redo and one
  owner update/Save preserve held output and unrelated content.

The actual verifiers' earlier failures are retained separately: incorrect
canonical run start and End picker assumptions, a nonexecutable copied
self-proxy before campaign open, and known-empty Rune leaf Text interface
absence. Corrected verifiers admit exact actual paragraph/caret indices and
the exact empty role/interface combinations; they do not weaken the
clipboard, local document, privacy or saved readback assertions. Original
failed aggregates are not reclassified.

The existing proxies correlate successful request/ACK by order and method,
not JSON-RPC ID; no exact ID-level wire claim is made. Verifier hashes were
pinned separately before launch and candidate hashes checked again after.
Evidence directories:
`/tmp/native-parity-rich-range-html-v4-v3-actual/fragment-evidence` and
`/tmp/native-parity-rich-range-html-v4-cut-v4-actual/evidence`.

This is a deliberately limited additive clipboard export, not full arbitrary
HTML/RTF round-trip fidelity, generalized WYSIWYG cross-block editing, all
nested/column ranges, physical-device/IME qualification, or release
acceptance. Preserve original data and the React/Tauri reference app.
