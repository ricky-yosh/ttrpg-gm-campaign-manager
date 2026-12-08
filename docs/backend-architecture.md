# Backend architecture

The active application is standalone Rust/Rune. This document records architecture
and durable behavior boundaries, not a feature-completion checklist. Use
[owner decisions](product-readiness/decisions.md#current-migration-decisions-and-open-owner-questions),
the [migration checklist](rust-migration-checklist.md), and the
[independent requirements audit](native-requirements-audit.md) for scope and
observed acceptance. The [previous architecture and prototype notes](history/backend-architecture-legacy.md)
are historical evidence, not implementation instructions.

## Active native architecture

- [campaign-core](../crates/campaign-core) owns domain validation, semantic revisions,
  transactions, edit history, saved-only projections, migration and persistent state
  using embedded Turso and portable `.campaign` packages.
- [campaign-media](../crates/campaign-media) owns shared bounded image preparation
  and decoding; storage and public projection remain core concerns.
- [campaign-cli](../crates/campaign-cli) exposes the typed JSON-RPC host and general
  CLI. The host owns one independent campaign session. Its separate development
  diagnostics binary is default-off, synthetic-only and excluded from distribution.
- [campaign-native](../apps/campaign-native) is the pinned Rune GUI. It owns local
  drafts, input and rendering, communicates with the general host over stdio and
  keeps GPU/UI dependencies outside the root headless workspace.

The native GUI is not a second domain store. Mutating requests use checked
revisions and typed acknowledgements; uncertain outcomes preserve local inputs
and require explicit reconciliation, never automatic replay. Player-safe DTOs
are distinct from the complete private campaign inspection.

### Large native host responses

The public JSON-RPC/NDJSON contract and domain schemas remain unchanged. The
owned native transport explicitly opts into bounded continuation frames for
full campaign inspection/Open/Save/New/recovery restoration and image-bearing
record lists. Successful replies above 64 MiB are serialized once to an anonymous
private temporary file, then sent as a header carrying the request ID and exact
serialized byte count, followed by ordered 1 MiB decoded chunks (base64 on the
wire). Ordinary requests, errors and smaller replies retain single-line framing.
The native reader validates IDs, offsets, lengths and the result envelope,
incrementally deserializing the original response under the existing per-frame
limit and absolute deadline. This does not bound the complete hydrated campaign
to one image. See [the large aggregate regression](native-large-aggregate-transport-proof.md)
and remaining lazy materialization/performance gates.

## Campaign folder and image storage (v1 decision)

The editable format is one portable `.campaign` folder containing
`campaign.sqlite` and `assets/`, not a database file alone. Images use immutable
content-hash-based files; references retain their exact data model. Missing or
unreadable assets must be reported rather than silently discarded. Import installs
the file before committing its reference, so an unsuccessful transaction may
leave an unreferenced asset but cannot commit a dangling file reference. Do not
remove a referenced asset while another record, history entry, or saved display
checkpoint may use it. Thumbnail/lazy-loading and safe garbage-collection scope
remain qualified separately. A ZIP of a verified copy is a possible portable
archive, not the active editable format; provider song links are not embedded
audio.

First Save creates and verifies a private staged package, then publishes it
without replacing an existing destination and adopts it only after reopening
under the normal writer lock. Publication without adoption preserves both
the published path and unsaved draft. See [atomic first Save](headless-development.md#atomic-first-save-and-adoption).

Save Copy captures the last committed database with Turso's verified
`VACUUM INTO`, copies every referenced immutable asset including checkpoint-only
references and tolerated legacy fields, verifies hashes and reopen, and publishes
without overwrite. External SQL tables are not a supported asset-reference
mechanism. Unsaved authoring is excluded, the source session is unchanged, and
copying only SQLite or a live folder is not a verified backup. See
[Save Copy](headless-development.md#verified-save-copy) and
[storage and compatibility](headless-development.md#storage-and-compatibility).

## Save, drafts and recovery

Explicit Save persists accepted authoring. Automatic private recovery captures
accepted working state and bounded unapplied review fields separately; neither
recovery nor workspace/Presenter checkpointing is authoring Save. One unsaved
draft at a time is guarded with Save, Discard or Cancel. Detached recovery
review creates a fresh identity and never overwrites the source; full in-place
rehydration remains a separate parity gap. Verify old versions with disposable
fixtures, reject unsupported future versions, and never experiment on an
owner's original campaign.

## Undo and redo

Campaign edit history is semantic, bounded and session-only. A committed
gesture or owner edit should be one entry; typing, dragging and paint previews
must not create one entry per input event. Rejections and no-ops do not create
history, and a new edit replaces the redo branch. Keep workspace navigation and
Presenter state separate from campaign history. A saved display is not modified
by unsaved authoring or navigation; undo cannot retract content already seen by
players. Archive records by default, preserving historical links; permanent
deletion requires explicit confirmation. See [history behavior](headless-development.md#history-policy).

## Player-facing state

The independent player window receives only an explicitly authorized, saved-only
public projection, never the full private campaign or GM editor state. Pause
holds Live while Next may change; Resume/Play/Stop and Clear use explicit
Presenter transitions. A temporary note-image spotlight is a reviewed display
cue rather than a saved permanent Scene. Closing the player window ends the
live presentation; physical multi-display behavior remains a release gate.
[Player Presentation](player-presentation.md) is authoritative for the
detailed publishing rules.

## CLI and MCP relationship

The general CLI and GUI invoke the same core operations and validation; there
is no parallel business-logic implementation. The typed JSON-RPC interface
is GM-only, not a public service. Future external/MCP access is not implied
by local stdio and requires explicit scope and access decisions. See
[headless development](headless-development.md) and [the core plan](headless-core-plan.md).

## Legacy retirement and release boundaries

The React/Tauri application remains a behavior/compatibility reference, and
the optional legacy SQLite adapter and Dockview layout importer protect
older packages and native-only state. Retain them until native parity and
backed-up representative package compatibility are verified. Synthetic old
schema fixtures do not establish owner-package compatibility.

Linux is the first platform. The local staging workflow builds only the
default-off general host and native GUI. The [consolidation audit](native-consolidation-audit.md)
records focused optimized private-X11 qualification. Broader release qualification,
third-party notices/distribution, physical projector and monitor tests,
Wayland, Windows and macOS remain separate acceptance gates. See
[Linux distribution](linux-native-distribution.md) and
[physical host qualification](native-physical-qualification.md).
Puzzle runtime, encounter and other unapproved product ideas are not
authorized by architectural decomposition; follow the [scope audit](audit-requirement-scope.md).

## Historical persistence prototype

The prior React/Tauri autosave, Specta bindings, Blood proposal, command catalog,
implementation tooling and prototype details are retained only in the
[historical architecture reference](history/backend-architecture-legacy.md).
They do not supersede the active explicit-Save, Rust/Rune and archive-first decisions.
