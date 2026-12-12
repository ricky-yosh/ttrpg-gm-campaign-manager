# Recognized nested column insertion proof

The native Blocks editor can insert a canonical two-column group beside a
recognized column block (including a recognized nested column), as well as a
root block. It does not reconstruct existing Plate content. The operation
uses the existing validated block-container path and exact structural history;
column membership, list-item containers, opaque descendants and paths that
would exceed the editable leaf-depth budget are rejected. The inserted group
has two 50% columns with blank canonical paragraphs. Undo and Redo preserve the
exact raw operation rather than normalizing the whole note.

Actual Rune synthetic Session journey (`verify-rich-structure.py`, case
`nested-columns`): insert a root group, select its left paragraph, insert a
nested group, Undo/Redo the structural operation, enter literal text into its
exact inner left leaf, then explicitly Save. Fresh independent CLI readback
matches the entire expected Session including the original blocks, opaque
node, other notes, links and beat; unrelated NPC and Thread are unchanged.
The wire contained exactly one successful `session.update` followed by one
successful `campaign.save`, and no staged or played presentation mutation.
The strengthened verifier assertion was rechecked against the captured wire.

Evidence (synthetic, not owner data):

- Host SHA-256 `977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf`.
- Native SHA-256 `46e2a6f989c3b5a63055d6839a55a065190b3501b482b71b6bb4b5402d23a908`.
- `/tmp/native-parity-directory-native-build/rich-nested-evidence`.
- Wire SHA-256 `04d6c9b53b6c7a1ff17be37b544643d1b88cf4ea84c93dfc4069b689316c635c`.
- Final tree SHA-256 `d3cc5b0d2241f0b791cb00979ba93b9b1b1636639c2d64ed362db5e7f193aa44`.
- Screenshot SHA-256 `a33980c23717a8c3a14d6aa95683b21ba15eb5db69f07426e00e413fc996c3db`.

The exact integrated native source passed 507 tests (two ignored) in both
default and all-feature configurations and strict Clippy in both. This is a
bounded editor route, not arbitrary cross-column selection, generalized
nested editing, physical IME or full clipboard interoperation parity.
