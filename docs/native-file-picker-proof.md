# Native file-picker helper proof

This isolated Rust/Rune milestone is a UI selection primitive, not a new storage
or import implementation. `apps/campaign-native/src/file_picker.rs` uses the
pinned Rune `Tx::open_folder`, `Tx::save_file`, and `Tx::open_file` APIs.
The isolated proof preceded and remains independently reproducible after the
[actual lifecycle integration](native-file-picker-integration.md). Image
picker preparation is still a separate upcoming map-authoring milestone.

## Integration contract

- `Purpose::OpenCampaign` chooses an existing **folder** ending in the exact
  core-supported `.campaign` extension. Do not choose `campaign.sqlite`.
- `FirstSave` requires an unsaved campaign. A native Save dialog proposes a
  filename, with the sanitized campaign name and `.campaign` filter; the
  helper attaches the suffix if absent and retains dotted names. The host
  later creates a directory at that unused path. Even an OS replacement
  prompt is never an authorization to overwrite an existing package.
- `SaveCopy` is separate from First Save/ordinary Save and requires a saved
  source. It suggests `<campaign name> copy.campaign`. The destination must
  be unused and outside the source package. The separately confirmed
  `campaign.saveCopy` operation copies **committed** records/assets and
  checkpoints, not the current unsaved draft; it does not switch the source
  campaign, revision, or history.
- `Image` chooses a PNG/JPEG/WebP filename for an identified editor draft.
  It stages a path only. Explicit preparation runs on the host worker:
  bounded read via `read_image_for_prepare`, base64 encode and call the real
  `asset.prepareImage`. The host validates actual image bytes. Import and
  accepted record edits remain separate explicit actions.
- `FilePicker::begin` snapshots host generation, campaign/active package,
  record/draft target, revisions and draft generation. One outstanding
  dialog is allowed. Invoke `show` with the ticket and the next callback;
  `complete` must receive the current guard. Cancellation, dialog failure,
  invalid suffix and stale answers never change previous candidates. If
  retaining a typed selection, check `Selection::is_current` again before
  explicit host submission. Clear or invalidate stale selections when
  identity changes. The UI may alternatively copy its exact UTF-8
  `Selection::text()` into a manually editable path field; this is not an
  implicit Open, Save, Save Copy, or Import.
- `validate_for_worker` is an advisory off-UI-thread path/type check, never
  writes anything. It rejects existing destinations including dangling
  symlinks, missing destination parents, and copies into the source package.
  The core still owns authoritative locking, validation, no-replacement
  publication and race handling; manual path entry remains available.

The UI should keep dialog selection separate from busy host work, retain
existing dirty-switch confirmation before Open, preserve path drafts on
cancel, and use the worker's existing typed mutation/result guards. A native
dialog need not block the separate player window's local safety Stop.

## Build and platform verification

Rune's default features **do not** enable actual native dialogs. When
integrating, change the existing `rune` dependency to include
`features = ["native-file-dialog"]` and regenerate the nested native lock.
A feature-enabled temporary harness built successfully offline at the pinned
Rune revision. The lock adds `rfd 0.17.2` (plus dependency edges for existing
`objc2-app-kit` and Rune); no root workspace change is needed. On Linux Rune
uses the XDG FileChooser portal over D-Bus; macOS/Windows use their native
dialogs. A desktop with no FileChooser portal returns a clear unavailable
error, and manual path entry remains available.

The base cloud desktop lacked a FileChooser portal. For actual verification
only, Debian `xdg-desktop-portal_1.20.3+ds-1` and
`xdg-desktop-portal-gtk_1.15.3-1` were extracted under `/tmp`, and the GTK
backend and portal were started in an isolated D-Bus session on an isolated
Xvfb display. No system packages or shared desktop state were changed.
D-Bus introspection confirmed the FileChooser interface. Real X11 pointer and
keyboard input opened the folder chooser, selected the synthetic package,
accepted a first-save filename without suffix, chose a separate backup name,
selected a PNG, and canceled a second image dialog. All accepted candidates
appeared in the harness, the cancel retained the first image, and neither
prospective package existed on disk afterwards.

- [Actual GTK Save dialog](../apps/campaign-native/evidence/file-picker-native-save-dialog.png)
- [Actual native selected candidates and cancellation](../apps/campaign-native/evidence/file-picker-native-candidates.png)

The harness source is intentionally outside the app entrypoint. To reproduce
the isolated unit, Clippy, build and headless scripted tests:

```sh
apps/campaign-native/scripts/build-file-picker-harness.sh
CAMPAIGN_FILE_PICKER_BIN="$PWD/apps/campaign-native/target/debug/campaign-file-picker-harness" \
  python3 apps/campaign-native/scripts/verify-file-picker.py
```

Five unit tests cover suffix/path compatibility, cancellation, stale replies,
duplicate dialog rejection, existing package and dangling symlink refusal,
nested backup refusal, non-UTF-8 refusal and explicitly bounded image reads.
The headless verifier observes actual Rune `fileDialog` request types,
suggested names/filters and answers, asserts chosen paths and cancellation,
and proves no package/asset writes occurred. Actual native OS picker behavior
was exercised on Linux only; macOS/Windows remain build/packaging milestones.
