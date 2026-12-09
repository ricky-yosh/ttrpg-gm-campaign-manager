# Verified explicit private note ranges within one column

This implementation adds explicit, reviewed copy, rich paste, cut, and deletion ranges inside one exact recognized column's bounded canonical paragraph runs. The endpoint picker still uses separately chosen collapsed carets with UTF-8 byte offsets. Both endpoints must name the same exact sibling container path. A range cannot cross a column boundary or an opaque, unsupported, or metadata-bearing paragraph barrier.

The projection admits root paragraphs and direct children of recognized `column_group` / `columnGroup` and `column` nodes. It does not descend into lists, media, links, unsupported containers, or nested groups. Existing raw metadata on groups, columns, and untouched siblings remains outside the replacement patch. The changed span remains limited to canonical `p` nodes and boolean text marks understood by the native editor.

The local patch uses the exact column parent path, index slice, baseline fingerprint, and owner/mount/epoch guards. Existing Apply and Save remain the only campaign writes. This does not enable arbitrary cross-column WYSIWYG selection or change the direct Rune editor clipboard behavior.

## Synthetic actual verifier journey

`apps/campaign-native/scripts/verify-note-column-range-x11.py` creates a disposable NPC whose note contains a root paragraph, a metadata-bearing two-column group, a left-column pair of marked paragraphs, an opaque barrier and later paragraph, and a right-column private sentinel. The actual X11/AT-SPI journey selects exact endpoints only in the left run, reviews and discards once, reviews and confirms deletion, performs local Undo/Redo, then Apply/Save and fresh CLI/native readback. It requires exact whole-campaign equality apart from the intended nested note patch, checks the group/column metadata and untouched siblings, preserves the real system clipboard sentinel, and verifies byte-identical held player output.

Pure test `exact_same_column_range_preserves_group_metadata_and_rejects_other_columns` covers exact nested mutation and inverse history, cross-column endpoint rejection, opaque barriers, and refusal to descend into unsupported containers. A separate projection test asserts independent run identity and unknown-node barriers.

## Exact Linux verification

The final locked native workspace passed 519 tests (two ignored) in both default and all-features configurations, focused structure (22) and projection (3) tests, formatting, strict Clippy in both configurations, and the native build. The pinned headless host is unchanged; SHA-256 `977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf`. Native SHA-256 `cf3174f516596a44db9be772d6f1419b52e9d6c8a0daf39186b88dc5d1bb8041`.

The actual fresh synthetic X11 proof passed, including native reopen and independent raw equality. Evidence `/tmp/native-parity-column-range-build/barrier-key-final/column-range-retest3`: report SHA-256 `1ce9c0f6fbc9470a6e8d3c61c3bae9664866954bc685ab5f1e46742756f48952`, wire SHA-256 `b62760fed6c8f0264a6a4e157738249ff366001e4cd534e9b0eb4fe5d14ba4e6`, verifier SHA-256 `5684237964d416fef68a02b01536dccb3ad663612d47eb35004335949e84c4bf`. All three held PNG files were byte-identical (`94d25e48f69001d823716fa5448165a05733984abb81542f84a592809208a90d`). Independent review found no product blocker. Earlier verifier attempts are retained; one expected an editable leaf in the opaque node and another expected an edit-only wrapper after read-mode reopen. The fresh proof asserts exact placeholder, leaf values, full campaign and closed RPC equality rather than replaying a mutation.

The exact final pair also passed all five existing actual root journeys: plain-copy, root deletion, root replacement, rich fragment and rich Cut. Their retained reports are in the sibling `plain-copy-evidence`, `root-delete-evidence`, `root-replace-evidence`, `rich-fragment-evidence` and `rich-cut-evidence` folders. These are focused proofs: the separately frozen older release and registry are not evidence for this new source slice. Arbitrary cross-column and cross-container selection remain outside this deliberately narrow capability.
