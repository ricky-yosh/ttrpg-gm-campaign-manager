# Native private rich clipboard fragments

Exact collapsed UTF-8 carets may select a range inside one paragraph or across
adjacent canonical root paragraphs. The explicit **Copy rich range** action
offers a native application-specific JSON clipboard format and a plain-text
fallback. **Paste rich range** reads only that native format, validates bounded
canonical paragraph/boolean mark data (including rejecting duplicate or
noncanonical JSON), previews the literal text and exact marks, and requires
explicit local Review and Confirm. Existing raw boundary leaves and every
opaque/unknown sibling retain their exact data. Invalid or stale payloads
cannot apply; a failed read reports whether an earlier preview is retained.
The private unapplied fragment is included in bounded crash review fields.

The actual X11 verifier selected mixed bold/false-italic text with a Unicode
boundary in paragraph 2, copied it using the real system clipboard, and pasted
it into an independently selected same-paragraph range after an unknown-mark
barrier. It verified exact local Undo/Redo, one NPC owner update and one explicit
Save, full fresh CLI campaign/owner readback, and identical held player pixels
through Apply and Save. The original historical data and legacy app were not
used.

- Evidence: `/tmp/native-rich-fragment-final-proof2/report.json`
- Native: `ff99e527cb4e0bb97eb914626d34148960b67b82cea1b96cab048740099b066a`
- Host: `a14ca5654306eec0e6680e659ca8dcd4dd4e7d1c4be81f897d22d456104f428b`
- Verifier: `apps/campaign-native/scripts/verify-note-rich-fragment-x11.py`
- Screenshots: exact-source-endpoints.png, rich-review.png, confirmed-local.png,
  local-redo.png, fresh-reopened.png; held-before/after-apply/after-save.png.
- Initial actual journey reached persisted exact readback but the final
  wire assertion properly rejected automatic recovery errors from inherited
  read-only HOME; final proof uses a fresh private recovery state directory and
  checks exact snapshot revision/campaign receipts.

Native default and all-feature tests each 449 passed, one pre-existing ignored;
both strict Clippy checks and formatting passed. Root all-feature 310 passed
and strict Clippy/format passed (unchanged headless source). This is canonical
root rich-fragment functionality, not arbitrary nested WYSIWYG or HTML/RTF
interop, integrated cut, full IME recovery or physical projector certification.
