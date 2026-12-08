# Native file-picker lifecycle integration and image-preparation design

The lifecycle integration in the asynchronous Rune app now uses the isolated
[file-picker helper](native-file-picker-proof.md). Open, First Save and
Save Copy can select paths through actual native dialogs or manually enter
literal paths. The image preparation section below describes the next map
authoring milestone; no image slot or asset import is part of this lifecycle
slice.

## Implemented and exercised

- The pinned Rune dependency enables `native-file-dialog`; its isolated
  lock adds rfd 0.17.2.
- Browse stages an exact UTF-8 path. Cancel retains the old field. The
  picker guard includes accepted campaign/platform path, revision, draft and
  path hash, presentation revision, and invalidation epoch. A modal keeps
  conflicting GM actions blocked until its answer. Independent player Stop
  clears output immediately and invalidates the modal guard, without
  creating a second dialog. GM close while a dialog is pending explicitly
  requires dismissing the dialog and closing again; no unsaved work is lost.
- The explicit first Save and pending Save-and-continue validate a new
  destination off the UI thread before accepting unrelated local record
  drafts. The core still authoritatively rejects replacement/races.
- Save Copy is a separate asynchronous typed operation using the last
  committed package; no draft application, source save, preference flush,
  or Presenter refresh is initiated by this action. It validates exact
  canonical destination/revision acknowledgement. Unknown or lost
  acknowledgements require explicit recovery and retain the exact
  submitted destination in the diagnostic; no automatic retry.
- Real X11 pointer/keyboard input on an isolated Linux FileChooser portal
  selected a first-save filename, created a real synthetic campaign only
  on explicit Save, selected a copy filename without writes, explicitly
  created its verified copy, then selected and opened the copy as a
  different package. The existing source was left untouched. A native
  same-active-package open is safely rejected by the existing writer lock;
  selecting another package is the supported switch.

Evidence:
[actual first-save chooser](../apps/campaign-native/evidence/campaign-picker-save-dialog.png),
[actual staged copy](../apps/campaign-native/evidence/campaign-picker-copy-candidate.png),
[actual reopened copy](../apps/campaign-native/evidence/campaign-picker-copy-reopened.png),
and [headless Rune dirty-source copy](../apps/campaign-native/evidence/campaign-picker-dirty-copy.png).

Reproduce the integrated headless GUI workflow using the feature-enabled
native and core host builds:

```sh
cargo build --locked -p campaign-cli
cargo build --locked --manifest-path apps/campaign-native/Cargo.toml --features development-fixture
python3 apps/campaign-native/scripts/verify-campaign-file-picker.py
```

The verifier uses disposable working directories and synthetic packages;
it exercises literal leading-whitespace/Unicode relative paths, actual
folder/save dialog request trees and cancellation, dirty source copy without
applying local drafts, occupied and nested destination rejection, reopen
and lost/unsupported copy acknowledgement via a synthetic forwarding proxy.
An available graphics adapter is required by Rune headless. The file
chooser portal proof is Linux-only; actual macOS and Windows package chooser
behavior remains unverified.

The following design details preserve the intended boundaries for current
and upcoming workflows.

## State and command ownership

The existing `State` owns Rune UI drafts, current dossier/inventory editor
identities, editor generation, tab drag state and native player handles.
`Model` owns accepted campaign/revision/path and typed host operations. The
worker receives a cloned model plus an immutable command. Preserve that
boundary:

- The implementation adds `State.file_picker: FilePicker` and a local Save Copy path draft
  (`TextEdit`, optionally an expandable Backup panel). The picker itself is
  UI-local, never copied to a worker model.
- Construct `file_picker::Guard` from the current host generation,
  campaign ID, accepted revision, exact `active_path`, a stable semantic
  editor target where applicable, and a draft generation. Reuse the existing
  worker guard's draft hash (includes `editor_generation`) and incorporate the
  relevant path field/pending-switch identity. For image targets use
  campaign ID + typed record kind, record ID, and field/slot (e.g. NPC portrait
  vs a particular rich-note block); do not use display names or shared tab
  indices.
- Begin only when the worker is idle and ordinary authoring is allowed.
  `FilePicker::begin` rejects a second outstanding dialog. Dispatch via
  `file_picker::show(tx, ticket, options, callback)` from a Rune
  `on_press_tx` button. On answer, obtain a new guard before borrowing the
  picker mutably; call `complete(ticket, &current, result)`. On
  `Selected`, update only the corresponding path draft. On cancel,
  stale or failure, retain its prior text and draft. Never call a host
  operation directly from a dialog answer callback.
- Make ordinary lifecycle/workspace/authoring controls unavailable while a
  dialog is pending; also gate `State::submit` for non-Stop tasks so a stale
  callback cannot bypass the inert UI. Keep `State::busy()` as the worker
  status (not dialog status): otherwise existing deferred-close logic
  could wait for a nonexistent worker completion. The native OS modal may
  intercept clicks in the GM window, but a player-window OS close still
  issues local fail-safe Stop and queues the existing control-only task.
  Stop admission must not depend on the dialog guard. Ordinary GM exit
  should cancel/invalidate a pending picker or ask the user to dismiss it,
  then use the existing dirty-close guard; do not silently drop drafts.
- Invalidate pending selections if the owning campaign/record/draft changes.
  Retain an explicitly chosen typed Selection until the user edits its text
  or identity changes, or treat the exact copied raw path as a manual field.
  Clear first-save and Save Copy candidates when accepted package identity
  changes; Open path may intentionally stay as a reusable manual field,
  just as today.

## Exact path compatibility

The current `Model::request_open` and first-save branch of `Model::save`
use `TextEdit.text.trim()`. That would silently change a legitimate
UTF-8 path with leading whitespace (notably a relative package pathname).
For explicit submission, either retain the picked `PathBuf` and use it
unchanged when its field has not been edited, or change path extraction
to:

```rust
let raw = self.open_path.text.as_str();
if raw.trim().is_empty() { return Err("Enter a package path.".into()); }
let candidate = PathBuf::from(raw); // not PathBuf::from(raw.trim())
```

Do the same for the first-save and Save Copy path fields. Only use trimming
to reject an empty/whitespace-only field; never try another trimmed
destination on failure. Existing absolute/relative `.campaign` paths,
spaces, and dotted names continue to work. Only the **native save-picker**
answer normalizes an absent/case-variant suffix; manual path fields remain
literal. A typed Selection's exact guard can be checked again before
dispatch if retained as an automatic candidate. Manually editing/explicitly
submitting an exact path is still allowed and uses the current worker
revision guard.

If a path contains characters that a single-line text widget cannot
faithfully display, keep the exact typed PathBuf private to UI state until
explicit submission or reject it visibly; do not perform a lossy
transformation. Non-UTF-8 picker answers are rejected by the helper.

## Existing lifecycle and dirty-editor guards

**Open:** add Browse beside the existing Open path input. Selecting a
folder only stages the path. The existing explicit Open button must call
the same `Model::request_switch(PendingAction::Open(path))`; preserve
`external_draft_dirty`, NPC draft checks, Presenter Stop requirement and
Save/Discard/Cancel. Advisory folder check can run on the worker immediately
before `perform_switch`; do not open or lock a package during selection.

**First Save:** add Browse beside the first-save path field (only when
`active_path.is_none()`). Choose a new filename with the campaign-name
suggestion and `.campaign` filter. The existing explicit
`State::save_with_draft` and pending-switch/exit Save confirmation still
capture the immutable dossier/inventory/NPC candidate and use the
existing acknowledgement path. For an obvious invalid/occupied first-save
destination, do a worker-side advisory check *before* `Model::apply_editor`
(or NPC apply) so a rejected destination need not accept unrelated draft
edits. The core still makes the final atomic no-replacement decision.
A dirty first-save pending confirmation without a path should retain its
pending action, ask for Browse/manual path, and require the user to press
Save again; accepting a native dialog never automatically saves.

**Ordinary Save:** if an active package exists, preserve the existing
behavior: ordinary Save writes that active package, never an unrelated
Open/Copy candidate. Do not show a first-save destination picker in that
case.

## Separate Save Copy command

Use a distinct Backup/Save Copy row, preferably expandable when a saved
package is open, with labeled path input, Browse and **Create saved copy**
button. Make its meaning explicit: “Copies last committed campaign,
workspace and Presenter checkpoint; unsaved drafts/working edits are not
included. Current campaign stays open.” The Save Copy action is available
even with dirty local/accepted working data, subject to normal busy/host
guards. It is not the first-save button, and never calls
`State::save_with_draft`.

Add a typed `Client::save_copy(path, expected_revision)` adapter for:

```json
{"method":"campaign.saveCopy","params":{"path":"backup.campaign","expectedRevision":12}}
```

Deserialize the acknowledgement as
`{revision: u64, copyPath: PathBuf, assetCount: usize, databaseVersion: i64}`.
Include `campaign.saveCopy` in the client's mutation/side-effect
classification even though source campaign state is unchanged: publication
to a destination path is a real effect and an unsupported/lost
acknowledgement must never be retried automatically.

A single worker operation should:

1. Check current campaign exists and its accepted active path is present.
2. Validate the literal destination is an unused `.campaign` path under an
   existing parent and outside the canonical source package. The isolated
   helper's `Selection::validate_for_worker` implements the advisory
   checks; expose the same checks for literal manual input without suffix
   rewriting as part of integration if necessary.
3. Submit only `campaign.saveCopy` with the current source revision.
   In particular, **do not** call `candidate_editor`, `apply_editor`,
   `apply`, `save`, pending resize/camera flush or Presenter refresh as a
   precondition to Copy. These could change the committed source state
   or publish output the user did not request. The existing independent
   debounce logic may have previously committed workspace changes; Copy
   snapshots whatever the core had already persisted at its call boundary.
4. Verify returned revision equals the submitted source revision. Keep
   source model, active path, campaign dirty state, local editor draft,
   workspace/Presenter selection and edit history untouched. Report
   successful copy path and asset count; don't open the copy. On rejection
   retain path and source work. On uncertain transport or unsupported
   acknowledgement, retain candidate path and tell the GM explicitly to
   inspect whether the destination was created before choosing a different
   unused name; use the existing fail-closed recovery, never replay.

## Image path selection and explicit preparation

The currently integrated dossier editor preserves opaque image values but
does not edit their slots. The isolated rich-note renderer also preserves
images without inserting new ones. Integrate the path picker alongside a
specific image-capable editor only when that slot has an explicit
prepared-image adoption action; never insert an image into the wrong
record merely because an image dialog returned.

- Stage the chosen `Purpose::Image` candidate and target guard in UI. A
  separate **Prepare image** action snapshots the exact target and selected
  PathBuf (or manually entered path); verify it still applies. Read the
  file on the worker: `Selection::read_image_for_prepare` checks regular
  file, metadata length and reads at most 10 MiB + 1 byte.
- The local file-type check is advisory. A concurrent filesystem change
  between metadata and open can invalidate it; this is not an untrusted
  filesystem sandbox. For hardened Unix builds consider
  `std::os::unix::fs::OpenOptionsExt::custom_flags(libc::O_NONBLOCK)` with
  a target-specific direct libc dependency and verify the opened handle
  is regular before reading (do not add a new dependency during an
  unrelated milestone). The core must still decode and validate actual
  bytes, and the worker must bound reads.
- Base64-encode the worker-read bytes and use typed read-only
  `asset.prepareImage {base64}`. Response is
  `{dataUrl,width,height}` (actual oriented dimensions; WebP); no campaign
  revision or filesystem write occurs. The 10 MiB input cap fits the
  transport's 16 MiB request limit after base64 encoding. Never send
  prepared image bytes to a player renderer from a GM draft.
- Use a typed worker result/effect, tagged with the exact editor identity
  and draft generation. On guarded UI adoption, show dimensions and
  optional prepared preview. An explicit Add/Use image action updates the
  local editor draft; normal Apply/Save and host asset storage pipeline
  commit it. `asset.import` is not an implicit consequence of selection
  or preparation and should only be used for a separately explicit import
  workflow. A stale result is discarded without changing the draft.

## Verification before integration commit

- Existing native feature/default build/tests/Clippy and all worker,
  lifecycle, workspace, map and dossier verifiers still pass.
- Actual Rune `file-dialog` and `file-dialog-cancel` script events hit
  the integrated Browse buttons. Check `folder`, `save`, image Open
  request/filter and suggested filename, no host request/created folder
  after selection alone, exact Unicode/leading-whitespace relative
  pathname (run a fresh process in a disposable working directory),
  canceled path retention and manual fallback.
- Synthetic real CLI package with saved contents, an accepted unsaved
  working change and a *separate local dossier draft*. Select a copy
  destination, observe no mutation; explicitly Copy, assert wire contains
  one saveCopy and no related update/save calls, source revision/path/
  dirty flags/draft unchanged, source package unchanged, independent copy
  reopen sees last committed contents and stopped Presenter checkpoint.
  Attempt occupied destination and nested source path: no overwrite or
  draft application. A lost copy ack is uncertain and not retried.
- Image choose/prepare actual PNG through real worker: verify no import/
  record write before explicit local draft adoption. Cancel/stale/oversize/
  malformed image cases do not replace prior image or mutate campaign.
- Run actual isolated Linux FileChooser portal proof where available.
  Base Linux without an XDG FileChooser portal returns native unavailable
  error; preserve current fields and explicit manual Open/Save/Copy/
  Prepare actions. Do not shell out to a different picker. macOS and
  Windows native package chooser behavior (including registered macOS
  package directories) still needs platform validation.
