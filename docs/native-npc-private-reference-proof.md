# Native private NPC narrative and descriptive reference

## Implemented slice

The focused active NPC's existing GM editor has an inline, optional private
reference panel, initially collapsed. Open it to read the accepted private
narrative or tagged values, then explicitly choose **Edit private reference**.
The section selector is local to the same NPC page, not a second workspace
tab or record. In view mode the bounded literal text is selectable. In edit
mode the fourteen existing GM narrative text fields are editable, along with
the descriptive string fields on the supported `dnd-5.5e` field set v1:
reference name, size/type, alignment, free-text skill description, senses and
languages. This is **manual descriptive metadata only**, not a complete
field-set editor. All other stored fields, including historical numeric and
structured data, remain exact and read-only; the app does not calculate,
interpret, retag or convert them. Unknown field sets and non-object data are
retained read-only while narrative remains editable. Unsupported or
over-budget accepted content is retained unchanged. No mechanical action,
weapon, targeting, combat, rules or adjudication tools are introduced.

The private reference shares the existing **one NPC owner draft** with the
public description, private rich notes and local note-image history. It does
not create a separate record, history, host command, artwork/link edit or
player-facing reveal. Ordinary **Apply to campaign** sends exactly one
`npc.update` with the entire presentation candidate and complete note
document. The subsequent explicit Save persists the accepted owner.
Discard uses the existing owner draft discard; dirty navigation and leaving
the reference edit surface are guarded. All original accepted art slots,
relationships, faction metadata, unedited narrative fields, field-set tag
and arbitrary `statblock.data` remain byte-equivalent JSON values on the
roundtrip. Existing non-text/opaque descriptive values are never replaced by
a mismatched editor representation. A private note image is not a portrait,
token, banner or player image.

The helper patches only recognized fixed leaves into the original complete
candidate. It bounds raw private sections (16 MiB, 128K values, depth 64),
changed literal text (256 KiB combined), individual field storage and display
summaries; it refuses unsupported text parents, oversized drafts and
uncommitted input composition. The exact accepted owner scope includes
host generation, package path, campaign/revision, NPC ID/epoch and focused
layout/pane/tab. The local helper generation also changes with section or edit
visibility. Late text or IME goes to detached scratch, never a different live
owner. Retained changed literal text and preedit remain selectable for copy
or explicit discard in the existing recovery panel.

The worker validates the exact active raw NPC plus package/dirty/revision
before one mutation. The normal typed acknowledgement must match the full
expected owner and exactly one revision increment if the normalized candidate
changed, or a no-op revision if it did not. Independent full NPC and raw
campaign readbacks must match the complete expected owner replacement
and permitted updated timestamp. An acknowledged unexpected result requires
explicit reconciliation; no retry, Save or player publication follows.
Local acknowledgement adoption independently reconstructs the current
combined candidate against the original submitted owner, package path and
mount; it cannot erase a late private edit or detached input.

The stateless NPC player projection remains strictly allowlisted (name,
public description, portrait). Private narrative, descriptive data,
relationship labels, private note images and banner/token bytes are not
projected. This proof uses stopped Presenter state and does not establish
additional active player-window or physical projector behavior.

## Reproduce

From the repository root, build the compatible locked general host and the
native debug executable; then run:

```sh
CAMPAIGN_HOST=/absolute/path/to/campaign \
CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native \
python apps/campaign-native/scripts/verify-npc-private-reference.py /tmp/new-reference-proof
```

The verifier creates only fresh synthetic packages and distinct synthetic
artwork colors. It exercises real Rune pointer/text input and rendering,
with a passive owned host proxy forwarding exactly each UI request once.
The combined journey opens the reference in read mode, explicitly enters
edit mode, changes public description, a marked private note, a locally
prepared and inserted private image plus caption, private narrative and a
tagged descriptive field. It checks dirty navigation rejection, one
combined update, independent full readback, and a separate Save. A second
journey reads an unsupported field set, changes its private narrative only,
saves it exactly, then edits and explicitly discards without a new host
mutation. The third changes a synthetic accepted mutation acknowledgement
after the real host commit; it verifies retained local draft, no automatic
retry or Save, and independent saved-package equality. All cases assert the
exact full NPC mutation payload, no extra mutation or asset RPC, and no
private canary on the independently reopened public NPC projection; actual
Live is null. The combined case verifies the new managed note-image SHA-256
file and rendered raster pixels, and exact other NPC/art/link/data fields.

This is not parity for the entire NPC page design: the broader default
read-only dossier/name/editor layout, complete versioned settings UI and
long rich feature groups remain separate work. The proof does not imply
editing unknown field sets, full mechanical fields, arbitrary external image
resolution, active physical player output, cross-platform acceptance, or
release qualification. No original user campaign or legacy source changed.

## Verified Linux milestone

The final exact native executable SHA-256 was
`b8c5c3c63c78217d7f58ff390b43ab7389d76496557dc96721d9ba1d35c60e44`;
the compatible general host SHA-256 was
`bc504398a4a64ac68e2d3dfbe7c71c7f9806327472e00b448982ccb19cbd5713`.
All three synthetic Rune/CLI journeys above completed successfully against
this pair. Root formatting, locked all-feature tests (295 tests including
63 public journeys), and strict all-target Clippy passed. Nested formatting,
locked default and all-feature tests (326 each), strict Clippy in both
configurations, and the exact native build passed. Independent review
checked the scope, full-owner acknowledgement validation, retained private
metadata, and actual synthetic artifacts.

Actual captures:

- [Combined saved private notes and reference](../apps/campaign-native/evidence/npc-reference-combined-saved.png)
- [Tagged descriptive entry](../apps/campaign-native/evidence/npc-reference-tagged-edit.png)
- [Unsupported tagged reference, read-only](../apps/campaign-native/evidence/npc-reference-unknown-tag.png)
- [Unsupported tagged reference after discard](../apps/campaign-native/evidence/npc-reference-unknown-discard.png)
- [Uncertain acknowledgement retains the private draft](../apps/campaign-native/evidence/npc-reference-recovery.png)

The native reference editor is manual descriptive metadata only; it does
not implement a complete mechanical field-set editor or gameplay
calculation. Existing opaque values are retained unchanged.
