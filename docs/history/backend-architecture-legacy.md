# Historical backend architecture (superseded reference)

Working outline for the technical design. See [Brainstorm](../brainstorm-doc.md) for feature ideas, [UI/UX](../ui-ux.md) for interface decisions, [Campaign Data Model](../data-model.md) for candidate objects and attributes, and [Maps and Exploration](../maps.md) for the linked-map workflow.

## Active native architecture

The active implementation is standalone Rust, not a Tauri shell or Blood runtime:

- `crates/campaign-core` owns campaign state, validation, transactions, revision checks, semantic history, workspace checkpoints and saved-only player projections, using embedded Turso and portable `.campaign` packages.
- `crates/campaign-media` owns shared image preparation and bounded decoding.
- `crates/campaign-cli` exposes the typed JSON-RPC host and general application CLI. The separate development diagnostics binary is default-off and must not ship.
- `apps/campaign-native` is the pinned Rune GUI, which owns local editor buffers, input and rendering and uses the shared host contract. GPU and UI dependencies stay outside the headless workspace.

Explicit Save persists accepted campaign changes. Automatic private recovery snapshots preserve accepted working state and bounded unapplied review fields separately from Save; session-local history is not restored across process restart. The single-draft navigation guard offers Save, Discard or Cancel, not implicit publication. Workspace checkpoints and Presenter state remain distinct from campaign authoring.

### Large native host responses

The normal public JSON-RPC/NDJSON contract and domain response schemas are unchanged. The owned native host transport explicitly opts into bounded continuation frames for full campaign inspection/Open/Save/New/recovery restoration and image-bearing record lists. Successful replies above 64 MiB are serialized once to an anonymous private temporary file, then sent as a header with the original request ID and exact serialized byte count followed by ordered 1 MiB decoded chunks (base64 encoded on the wire). Ordinary requests, errors, and smaller responses retain the original single-line shape. The native transport checks the exact ID, byte offsets, lengths and result envelope and incrementally deserializes the original reply; every frame retains the existing limit and every continuation shares the original absolute request deadline. Malformed, incomplete or timed-out replies remain uncertain and must never be retried automatically.

This is a compatibility-preserving transport fix for valid aggregate image-bearing packages, not a new campaign schema or a claim that complete hydrated campaign memory is bounded by one image. The core and native exact-record consistency checks still need the full accepted snapshot; lazy image/record materialization and large-package memory/performance budgets remain separate architectural work.

The preserved React/Tauri desktop is a behavioral and compatibility reference, not the target. The [Blood handoff](../blood-rewrite-swarm.md) is superseded. Consult the [migration checklist](../rust-migration-checklist.md) and [current independent verification audit](../native-requirements-audit.md) for current evidence, limitations and release gates.

## Historical React/Tauri design and persistence reference

The sections below retain the historical prototype, proposals and technology-specific details for compatibility and behavioral comparison. They do not prescribe the current Rust/Rune architecture. Statements about missing features or autosave describe the historical reference unless explicitly linked to current native evidence.

### Historical persistence prototype

The first implementation uses a **`.campaign` package folder containing `campaign.sqlite` and an `assets/` folder**, following the SQLite storage decision below. The package extension makes one campaign easy to identify while keeping its files browsable. It saves the features that exist now: NPC identities and Plate note documents, imported note images, workspace tabs/splits, active tabs, sidebar state, note scroll positions, and bounded navigation history.

Rust validates and saves campaign metadata, NPC records, Plate note JSON, and workspace state in a SQLite transaction. Images stay as content-hashed files under `assets/`, with relative references in note documents. Saves use SQLite's atomic transaction behavior and install referenced images before committing. Unknown database versions and malformed records are rejected. First Save uses the native Save dialog with the campaign name and `.campaign` file-type filter; after the user accepts the name, the app ensures the `.campaign` suffix before creating the package folder. In a built and registered macOS app, Finder presents it as one item with **Show Package Contents** available; opening a package launches the app and loads it.

The frontend offers New campaign, Open campaign, Save, and New NPC. Once a destination has been chosen, edits autosave after 750 ms of inactivity. A serialized save loop includes edits made while a write is in progress. Switching campaigns and normal desktop window closure offer Save, Don’t save, and Cancel for unsaved work. Autosave pauses while this choice and any subsequent file dialog are open. Don’t save discards unsaved work without deleting a previously saved package; canceling the choice or the save dialog, or encountering a failure, retains the current campaign. New campaigns stay in memory until their first Save. The initial sample characters remain available in an unsaved campaign; new campaigns start empty. Restarting the app requires using Open campaign to select the saved package.

### Implemented Rust module boundaries

The standalone Rust core in `crates/campaign-core/src/campaign/` separates validation, asset transformation, SQLite schema setup and persistence into `validation.rs`, `assets.rs`, `migrations.rs` and `repository.rs`. The legacy Tauri commands remain in `ttrpg-gm-cm-app/src-tauri/src/campaign/commands.rs`. Campaign and workspace data types remain together in `campaign/mod.rs`, alongside their persistence tests. `CampaignRepository` owns the existing whole-campaign SQLite load/save flow; its transactions and campaign file format are unchanged. The Tauri commands remain thin wrappers around that repository. WebP conversion remains in `images.rs`.

NPC editor Save now calls `update_npc`, a thin Tauri adapter over `campaign/service.rs`. The service accepts the current campaign snapshot and a complete NPC update (name, notes, and presentation), trims the name, checks the NPC exists, validates the proposed campaign, and returns the accepted NPC. Operation errors distinguish missing records, validation, and worker failures. The service performs no filesystem writes and can be called without Tauri.

React owns unsaved NPC drafts and the working campaign snapshot. It merges only the accepted NPC, marks the campaign revision dirty, and persists through the existing serialized whole-campaign autosave and `CampaignRepository`. Responses from an earlier campaign are ignored; changes to the same NPC during a request cause a conflict instead of overwriting newer data. The editor prevents duplicate submissions, retains drafts on failure, and displays operation errors. New campaigns can update NPCs before choosing a save location. Browser-only development uses a local fallback with basic name validation; it does not provide Rust validation and is not the authoritative desktop path.

Other mutations still happen in the frontend store. NPC Save now creates an in-memory undo entry in Rust. The shared history is one chronological stream per campaign, bounded to 100 entries and 16 MiB; entries store changed fields so unchanged image data is not copied for each edit. Undo and Redo update the frontend snapshot and use the existing autosave. History clears when a campaign is opened and is not restored after an app restart. The headless contract exposes the whole stream through `history.undo`/`history.redo`; `npc.undo`/`npc.redo` apply only when the latest entry targets that NPC. The desktop UI still stores status per NPC and has not yet been migrated to the shared stream status, so a cross-NPC undo may first require undoing the latest edit. Generated command bindings and backend-owned working state remain future work. That history change did not alter the database version; the later game-session persistence slice raises it to 8 and adds `session_record`.

Each saved edit also stores a readable label in Rust. Changes within one section use names such as **Rename NPC** or **Update Statblock**; changes across sections use **Edit [NPC name]**. Undo and redo responses return the labels at the history cursor, so both directions retain the original action name. No-op saves add no entry, and a new edit after undo discards the redo entries and their labels. The headless host uses the same stream for every included record type; see [Headless development](../headless-development.md#history-policy).

`src/lib/native-menu.ts` owns the native app menu through Tauri's JavaScript menu API, including File actions and the Edit Undo/Redo items. It is initialized once from `src/main.tsx`; `CampaignControls` only renders browser fallback controls and dialogs. Those Undo/Redo menu actions call the same frontend dispatcher as keyboard shortcuts. Keeping one menu installer matters: installing a second app menu replaces the first one on macOS. `src/lib/history-menu.ts` updates the Undo/Redo labels and enabled state. `src/lib/history-dispatcher.ts` resolves the active target in order: a registered Plate editor, an editable text input, then the active NPC's saved-edit history. Desktop Cmd+Z/Cmd+Shift+Z (Ctrl equivalents on Windows/Linux) use menu accelerators; shortcuts that reach the DOM are captured and routed to the same dispatcher. Browser development uses the DOM route.

Plate explicitly supplies its undo/redo stacks and transforms. Plain text inputs use browser text-history commands to preserve their existing editing history. Unregistered editable regions block saved-edit fallback. Empty stacks, unsaved NPC edit mode, pending operations, dialogs, Settings, and the presenter view disable saved-edit actions. Create/delete history and detailed names for individual typing actions remain outside this saved-edit history.

For a backup, click Save, wait for **Saved**, then ZIP or copy the **entire `.campaign` folder**, including `campaign.sqlite` and `assets/`. The app does not yet create ZIP files, prune unused images, provide Save Copy, recover unsaved drafts after a crash, support concurrent editing from multiple app instances, or persist campaign-wide edit undo history. Text-editor undo remains local to the active editor. Browser-only Vite development can create/edit NPCs, but filesystem saving requires the Tauri desktop app.

## Known requirements

- The desktop app has separate GM and player windows. The player window exists only during an active presentation; closing it ends that presentation.
- Campaign data needs local saves, multiple campaigns or save versions, and backups. V1 keeps each campaign's SQLite database and imported images together in a portable campaign folder.
- Changes should support undo and redo.
- V1 has one statblock input field set, D&D 5.5e, for NPCs and enemies. It stores entered values without automated mechanics. Other field sets and custom fields are later features; changing the setting later must preserve existing values.
- A future MCP interface or CLI should let an AI assistant inspect and change campaign data.

## Application modules (proposal for discussion)

These are logical responsibility boundaries within one application; they do not each require a separate package or sidebar entry. The feature inventory includes puzzles, rewards, crafting, and animation as well as campaign authoring and presentation.

| Module | Responsibility |
| --- | --- |
| Campaign and reference records | Campaign settings; NPCs, enemies, factions, locations, story threads, relationships, public knowledge, and statblock values |
| Bestiary and import | Protected imported creature definitions, source/version tracking, validation, and creating editable NPC copies; see the [data model](../data-model.md#bestiary-creature-instances-and-npcs) |
| Sessions and notes | Plans, recaps, story beats, record links, and recorded location visits |
| Maps and exploration | Linked maps, pins, tokens, party position, fog, grids, and distance measurement |
| Encounters | Encounter participants, initiative, and encounter progress; exact scope still to discuss |
| Items and inventory | Item definitions, quantities, and party inventory |
| Loot and unboxing | Chests containing multiple items, reveal progress, and any explicit award to inventory |
| Crafting | Material contributions, recycling, projects, progress, and completion |
| Puzzles | Reusable puzzle definitions, GM-only solutions, current puzzle progress, and player-safe display data; puzzle types still to discuss |
| Media and story cues | Images, chest-opening video playback, and song links; provider playback integration still to discuss |
| Presentation | Live/Next, player-safe composition, NPC presence, overlays, selected view, pause/resume, and elapsed timer |
| Workspace and navigation | GM/Presenter modes, tabs, splits, inspectors, scroll positions, search, and command palette |
| Commands and history | Shared mutation execution, validation, transaction coordination, undo, and redo |
| Storage and assets | SQLite, migrations, imported files, thumbnails, backups, and asset lifecycle |

Proposed state ownership: Rust owns saved domain state and authoritative presentation state; React owns editor drafts, workspace interaction, and visual rendering. Persist workspace restoration details through Rust. Ownership and draft recovery remain discussion points.

Chest opening plays a video. Loot owns the chest's contents and reveal progress, media handles the video, and presentation controls when it appears. Inventory changes are domain operations; replaying the video must not award items again. Imported videos use the campaign asset lifecycle alongside images. Video playback position and its behavior on Pause/Resume and recovery remain to be specified.

Simple UI motion, including token movement tweening and fades, belongs in the React components with shared motion helpers where useful. It does not need a separate application module or a custom SVG animation system. Save the resulting token position or other meaningful state; intermediate tween frames are rendering details. Motion on the player screen must respect presentation Pause.

## Implementation tooling

This section records React/Tauri tooling and the proposals for that desktop stack. For the Blood pilot’s tooling and acceptance, use the [rewrite handoff](../blood-rewrite-swarm.md#first-milestone).

See [Image import and WebP conversion](../image-import.md) for the planned Rust conversion flow and frontend/storage responsibilities.

Keep the existing **React + TypeScript + Vite / Tauri 2 + Rust** foundation. Use shadcn/ui, Tailwind CSS v4, and incremental `@shadcn/lint` rules as described in [UI/UX](../ui-ux.md#ui-tooling-decision). Campaign storage remains SQLite plus an assets folder.

### Rust-to-TypeScript bindings

Select **Specta + `tauri-specta`** for generated frontend types, Tauri command wrappers, and typed events, subject to a small integration validation before expanding the command catalog. Define request, response, and structured error types in Rust, then generate the TypeScript bindings used by the frontend. Regenerate bindings after contract changes and add a CI check that detects stale generated output alongside frontend type-checking.

```mermaid
flowchart TD
    UI[React UI: shadcn and Tailwind] --> Bindings[Specta-generated TypeScript bindings]
    Bindings --> Adapter[Thin Tauri command adapters]
    Adapter --> Core[Rust application core: commands, validation, undo]
    CLI[Future CLI or MCP adapter] --> Core
    Core --> Storage[SQLite and assets folder]
```

Keep business rules and persistence in the application core so the future CLI/MCP interface can reuse them without a window or Tauri IPC. Specta handles type generation at the frontend boundary; runtime validation, domain command execution, undo, and database migrations remain application responsibilities. Define dedicated player-safe output types and events, separate from full GM records, and enforce their contents before publishing to the player window.

**Version caveat, researched September 25, 2026:** the upstream compatibility table pairs Tauri 2 with Specta 2 and Tauri Specta 2. Its v2 documentation link currently resolves to `2.0.0-rc.25`, while default stable documentation still describes v1. Pin a tested compatible version combination and use its version-specific examples; do not assume an unqualified stable install targets Tauri 2. See the [Tauri Specta repository and compatibility table](https://github.com/specta-rs/tauri-specta) and [v2 release documentation](https://docs.rs/crate/tauri-specta/2.0.0-rc.25).

### Initial implementation sequence

1. Establish light/dark tokens and a small set of shadcn components.
2. Build an NPC form that calls a Rust domain command through generated bindings.
3. Save the NPC in SQLite and return a typed result or structured error.
4. Display its explicitly player-safe version in the separate player window.
5. Add initial design-system lint rules and a generated-binding freshness check.

Use this small end-to-end feature to validate the chosen dependency versions and the UI, command, storage, and presentation boundaries before expanding into the full workspace and map system. These decisions document the intended stack; the dependencies and checks still need to be implemented.

## Command model (proposal for discussion)

A domain command is a named request to change campaign or live presentation state. The same command handler should validate and execute requests from the GM interface, a future CLI, and a future MCP interface. Reads such as search, list, and get are **queries**; they do not enter undo history.

This is separate from Tauri's `#[tauri::command]` mechanism, which carries calls from the React interface to Rust. A thin Tauri endpoint can pass a typed request to the domain command handler. A CLI can call that handler directly, without depending on a window or Tauri IPC. Do not make a separate Tauri endpoint or CLI implementation of each business rule.

Workspace navigation has its own state and actions. For example, closing a tab in either mode or a GM workspace window and reopening it with `Cmd+Shift+T` should restore the view and layout without entering campaign-edit undo history. The player window is excluded: closing it stops active output, and Play restores its saved presentation checkpoint.

Keep **GM mode** and **Presenter mode** as separate workspace state under one app shell, sidebar, and tab bar. Each stores its open tabs, selected tab, sidebar width and visibility, per-tab scroll positions, and relevant local view state such as map pan/zoom, filters, and selected records. GM mode also stores split pane arrangement and sizes; Presenter has one preview. Switching modes swaps the sidebar and tab bar contents and restores the corresponding workspace without replaying presentation commands or changing Live output. Persist this workspace state per campaign across app restarts, independently of campaign records and the active presentation session. Restore scroll or map position after the target view is ready, using stable record/view IDs; missing records should fall back gracefully.

Each command should identify its campaign, command type, and validated payload. Execution either returns a result or a structured error. A successful campaign edit saves its state change and its undo information as one operation; a failed command changes neither. Multi-step changes, such as promoting an enemy to an NPC, should be one undoable operation.

### Workspace navigation history (proposal)

Implement Back and Forward within the existing Workspace and navigation module. A frontend Zustand store manages a bounded list of destination entries and a current index for each campaign/window/mode; persist it through Rust with the workspace restoration state. A destination identifies a view, optional record, and preferred tab/pane using stable IDs. View positions remain in the existing per-tab/view state rather than copies of campaign data in each history entry.

Use workspace actions such as `NavigateTo`, `NavigateBack`, and `NavigateForward`. All entry points (sidebar, tabs, record links, and search results) use the same navigation path. History traversal moves the index without adding another entry. Fresh navigation after Back truncates the forward branch. Resolve missing tabs by reopening the destination and skip unavailable records. Commit the selected destination and history cursor together after successful navigation; restoration on startup must not execute live presentation actions.

These actions are separate from campaign-edit undo/redo and the recently closed tabs list. Explicit Presenter history navigation uses the existing `ActivatePresenterTab` path and Live/Next rules, including current player-safety validation; it must not replay historic mutation or media commands. The history contains destinations, not snapshots of past presentation output.

No technology replacement is required for this feature. The planned React/Tauri/SQLite stack and existing shadcn buttons are sufficient. The Zustand store owns the frontend navigation transitions; generated bindings carry saved workspace state when persistence is implemented. Do not rely on the webview's `window.history.back()` to represent tab/pane history. A routing library is optional if future URL/deep-link requirements justify one.

### Initial command catalog

Candidate identifiers are shown below to make the boundary concrete. These are a design proposal, not a final API or CLI syntax.

| Area | Candidate commands |
| --- | --- |
| Campaign | `CreateCampaign`, `RenameCampaign` |
| Sessions | `CreateSession`, `UpdateSessionPlan`, `UpdateSessionRecap`, `CreateStoryBeat`, `UpdateStoryBeat`, `ReorderStoryBeats`, `RemoveStoryBeat`, `LinkStoryBeatToPin`, `RecordLocationVisit`, `UpdateLocationVisit`, `RemoveLocationVisit` |
| Campaign records | `CreateNpc`, `UpdateNpc`, `RemoveNpc`; the same create/update/remove pattern for `Item`, `Location`, `Map`, `Faction`, `Thread`, and `Puzzle` |
| Bestiary | `ImportBestiary`, `CreateNpcFromBestiary`, `PromoteEncounterParticipantToNpc`; imported source entries are protected from ordinary record editing |
| Relationships | `LinkRecords`, `UnlinkRecords` (with validated relationship types, such as NPC–faction, location–map, or story beat–NPC) |
| Player knowledge | `RevealRecordToPlayers`, `HideRecordFromPlayers`, `UpdatePlayerFacingDetails` |
| Media | `ImportImage`, `AttachImage`, `DetachImage`, `AttachSongLink`, `UpdateSongLink`, `RemoveSongLink` |
| Maps and encounters | `AddMapPin`, `MoveMapPin`, `UpdateMapPin`, `RemoveMapPin`, `LinkPinToMap`, `SetPinVisibility`, `MovePartyMarker`, `PaintFog`, `PlaceToken`, `MoveToken`, `RemoveToken`, `SetInitiative` |
| Specialized changes | `RecycleItem`, `StartCraftingProject`, `ContributeCraftingMaterial`, `UpdateCraftingProgress`, `CompleteCraftingProject` |
| Statblocks | `CreateStatblock`, `UpdateStatblock`, `RemoveStatblock` using the bundled D&D 5.5e field set |
| Presentation | `PlayPresentation`, `StopPresentation`, `PausePresentation`, `ResumePresentation`, `StartNewPresentation`, `ActivatePresenterTab`, `StagePlayerView`, `StageBaseVisual`, `StageOverlay`, `StageNpcPresence`, `DiscardStagedChanges`, `ShowPlayerViewHint`, `HidePlayerViewHint`, `DismissLiveOverlay`, `ClearPlayerScreen` |

The catalog should grow with implemented features. Avoid a separate command for every button: several controls may invoke the same domain command with different inputs. Prefer a specific command when it carries a rule or changes several related records (for example, `PromoteEncounterParticipantToNpc` or `CompleteCraftingProject`). Read operations such as `GetSession`, `ListNpcs`, and `SearchCampaign` are queries, not commands in the undoable mutation catalog.

Later statblock commands may include `SetCampaignStatblockFieldSet`, `ConvertStatblock`, and custom field-set editing. They are not v1 commands; neither initiative nor crafting behavior is tied to the D&D 5.5e statblock setting.

### Campaign folder and image storage (v1 decision)

Use **one folder per campaign**, containing `campaign.sqlite` and `assets/`. SQLite stores campaign records, workspace state, the presentation checkpoint, and image metadata. Imported image files live in `assets/`; the database stores their asset IDs, relative paths, MIME types, dimensions, original filenames, content hashes, and attribution if needed. Notes, NPCs, maps, and story beats refer to asset IDs, so they can share an image. Import copies the original into this folder, so moving or deleting the source image does not break the campaign. Song cues remain provider links rather than embedded audio.

| Option | Role |
| --- | --- |
| SQLite plus an `assets/` folder | **V1 working format.** The database and assets folder move together as one campaign. |
| ZIP containing the database and assets | Optional one-file export or archive; extract before editing. |

Give imported assets content-hash-based names to avoid duplicates and keep the stored files immutable. Generate smaller thumbnails for browsing and load full-resolution maps only when needed. Validate file type and size on import; show missing or unreadable assets to the GM rather than silently dropping them. Write a new asset to a temporary file, move it into `assets/`, then commit its database reference. If a database operation fails, an unreferenced asset may remain for later cleanup; a committed record must never point to a file that was not installed. Deleting or replacing an image reference should not remove a file while other records or saved presentation frames still use it.

**Native first Save** creates and verifies a private staged package, including
its database, referenced assets and native workspace, before publishing it
with a same-filesystem no-replace directory rename. Failure before publication
does not leave the requested package partially initialized. The core adopts
the published package only after reopening and verifying it under its normal
writer lock. A publication that succeeded but could not be adopted reports its
path and preserves both the published folder and the unsaved draft, rather
than deleting user data or overwriting it on retry. See the
[atomic first-save contract](../headless-development.md#atomic-first-save-and-adoption)
for recovery scope and the distinction from the temporary legacy adapter.

**Backup/Save Copy** must capture the database and every asset referenced by that database as one consistent campaign copy. The original SQLite design proposed its online backup API; the current Turso core instead uses its tested `VACUUM INTO` operation to capture the committed database, then copies referenced immutable assets (including checkpoint-only images and references in tolerated legacy fields) from its schema-defined raw JSON columns into a temporary destination folder. External SQL tables are not a supported asset-reference mechanism. Verify the copied files against their stored hashes and confirm the database and checkpoint reopen before atomically publishing without overwriting. The explicit [headless Save Copy contract](../headless-development.md#verified-save-copy) leaves the source session unchanged and excludes unsaved working changes. Copying `campaign.sqlite` alone is not a complete backup and may also miss recent writes in SQLite journal sidecars. A portable single-file export can ZIP a verified campaign copy; the editable format remains the folder.

Sources: [SQLite application file format](https://www.sqlite.org/appfileformat.html), [SQLite internal versus external BLOB measurements](https://www.sqlite.org/intern-v-extern-blob.html), and [SQLite online backup API](https://www.sqlite.org/backup.html).

### Player-facing state

An active presentation is a runtime session bound to the player window. The player-safe projection is enforced before publishing: private fields are excluded from the state sent to that window, not merely hidden by styling. The presentation checkpoint is persisted in SQLite with the campaign. Closing the player window, including through its system close control, runs the same idempotent `StopPresentation` path as the Stop button; `Cmd+Shift+T` does not reopen the player window.

Detailed Live/Next, Pause, checkpoint, and publishing behavior is authoritative in [Player Presentation](../player-presentation.md): [Live, Next, and Pause](../player-presentation.md#live-next-and-pause), [Presentation session](../player-presentation.md#presentation-session), and [Updates to displayed records](../player-presentation.md#updates-to-displayed-records).

### Undo and redo

- Store a description of each successful change plus enough information to reverse it, such as an inverse operation or a snapshot of the affected records. Keep a redo branch until a new edit replaces it.
- Group a gesture into one history entry: typing in a note, dragging a map token, or painting a fog stroke should not create an undo step for every keystroke or pointer movement.
- Keep campaign-edit history separate from live Presenter history. Undoing a note edit should not unexpectedly change the projector, and undoing a presentation change should not rewrite campaign notes.
- External effects need separate treatment. Undo can restore the app's current player-screen state, but it cannot make players forget an image they saw or retract audio they heard. Opening a window, launching a music service, saving a backup, and exporting files are actions, not ordinary undoable campaign edits.

### CLI and MCP relationship

The CLI should expose the same domain mutations and queries as the app. For example, a CLI request to add an NPC should invoke the same `CreateNpc` handler as the UI, including validation, persistence, and undo history. The CLI is an adapter over the application core, not a second implementation of campaign logic. The MCP interface can later call that same core or invoke the CLI.

The command catalog does not by itself define all CLI behavior: the CLI still needs argument parsing, output formatting, error codes, campaign selection, and authentication or access boundaries for any external interface.

### Decisions to settle

- Should campaign undo history survive closing and reopening the app, or only the current run?
- How much of the Presenter history should be undoable during a live session?
- What is the right boundary for note editing: one change per pause in typing, per field save, or another gesture?
- Should removing a record archive it first so linked notes and old sessions remain understandable?

## To discuss

- Campaign data model and relationships between sessions, characters, factions, items, locations, maps, and story threads.
- Save format, asset storage, backup and recovery, and migration between app versions.
- How the GM window controls and updates the player window.
- Future statblock field sets and custom fields.
- Boundaries for an MCP interface or CLI.

## References

- [Command pattern and undo history](https://refactoring.guru/design-patterns/command)
- [Tauri commands and IPC](https://v2.tauri.app/develop/calling-rust/)
- [Tauri window close requests](https://v2.tauri.app/reference/javascript/api/namespacewindow/#oncloserequested)
- [Undo history and history granularity](https://redux.js.org/usage/implementing-undo-history)
