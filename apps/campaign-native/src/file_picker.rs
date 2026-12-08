//! Native dialog selection boundary. Dialog answers are only candidate paths:
//! nothing creates, opens, saves, copies, imports, or overwrites a campaign here.
//! The GM must explicitly submit the corresponding typed host operation.
//! Filesystem checks and image reads are worker-side helpers, never dialog callbacks.

use rune::{FileDialogOptions, FileDialogResult, Tx};
use std::{
    ffi::OsStr,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    OpenCampaign,
    FirstSave,
    SaveCopy,
    Image,
    SceneImage,
    ArtworkImage,
    NoteImage,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Guard {
    pub host_generation: u64,
    pub campaign_id: Option<String>,
    pub campaign_revision: u64,
    pub active_path: Option<PathBuf>,
    /// Captures form identity, including the exact record/draft targeted for an image.
    pub editor_target: Option<String>,
    pub draft_generation: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ticket {
    id: u64,
    purpose: Purpose,
    guard: Guard,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    pub purpose: Purpose,
    path: PathBuf,
    guard: Guard,
}

impl Selection {
    #[allow(dead_code)] // Shared with the upcoming image preparation workflow.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Check again immediately before explicit host submission if retaining
    /// a typed candidate rather than just filling a manually editable path.
    /// A campaign/target/draft change never implicitly rebinds a selection.
    #[allow(dead_code)] // Shared with the upcoming image preparation workflow.
    pub fn is_current(&self, current: &Guard) -> bool {
        &self.guard == current
    }

    /// The original typed path field accepts UTF-8. Do not silently replace
    /// invalid filename bytes or alter manually entered paths.
    pub fn text(&self) -> &str {
        self.path.to_str().expect("validated UTF-8 selection")
    }

    /// Advisory local validation, suitable for execution on the host worker
    /// immediately before a separately confirmed operation. The core still
    /// owns locking, canonicalization, package and asset validation, and
    /// atomic no-replacement publication. No writes are performed here.
    #[allow(dead_code)] // Shared with the upcoming image preparation workflow.
    pub fn validate_for_worker(&self, active_source: Option<&Path>) -> Result<(), String> {
        validate_literal(self.purpose, &self.path, active_source)
    }
}

/// Explicit manual entry shares worker validation without normalizing the path.
pub fn validate_literal(
    purpose: Purpose,
    path: &Path,
    active_source: Option<&Path>,
) -> Result<(), String> {
    if !matches!(
        purpose,
        Purpose::Image | Purpose::SceneImage | Purpose::ArtworkImage | Purpose::NoteImage
    ) && path.extension() != Some(OsStr::new("campaign"))
    {
        return Err("Choose a folder ending in .campaign.".into());
    }
    match purpose {
        Purpose::OpenCampaign => {
            if !path.is_dir() || !path.join("campaign.sqlite").is_file() {
                return Err(
                    "Choose an existing .campaign folder containing campaign.sqlite.".into(),
                );
            }
        }
        Purpose::FirstSave | Purpose::SaveCopy => {
            if purpose == Purpose::SaveCopy && active_source.is_none() {
                return Err("Save Copy requires an already saved campaign.".into());
            }
            if purpose == Purpose::FirstSave && active_source.is_some() {
                return Err(
                    "First Save is only for an unsaved campaign; use Save or Save Copy.".into(),
                );
            }
            match fs::symlink_metadata(path) {
                    Ok(_) => return Err("Destination already exists. Choose an unused .campaign path; it will not be overwritten.".into()),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => return Err(format!("Could not check destination: {error}")),
                }
            let parent = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            let parent = parent
                .canonicalize()
                .map_err(|e| format!("Choose an existing destination folder: {e}"))?;
            if !parent.is_dir() {
                return Err("Choose an existing destination folder.".into());
            }
            if let Some(source) = active_source {
                let source = source
                    .canonicalize()
                    .map_err(|e| format!("Current package is unavailable: {e}"))?;
                if parent.starts_with(&source) {
                    return Err("Save Copy must be outside the source package.".into());
                }
            }
        }
        Purpose::Image | Purpose::SceneImage | Purpose::ArtworkImage | Purpose::NoteImage => {
            if !path.is_file() {
                return Err("Choose a regular PNG, JPEG, or WebP image file.".into());
            }
        }
    }
    Ok(())
}

impl Selection {
    /// Explicit worker-side preparation step *after* a path has been chosen
    /// and the GM confirms Prepare. The CLI's asset.prepareImage validates
    /// actual bytes and dimensions; asset.import/record edit are separate.
    #[allow(dead_code)] // Shared with the upcoming image preparation workflow.
    pub fn read_image_for_prepare(&self) -> Result<Vec<u8>, String> {
        if !matches!(
            self.purpose,
            Purpose::Image | Purpose::SceneImage | Purpose::ArtworkImage | Purpose::NoteImage
        ) {
            return Err("This selection is not an image.".into());
        }
        read_image_for_prepare_literal(&self.path)
    }
}

/// Exact manually entered or native picker path; worker-only bounded read.
pub fn read_image_for_prepare_literal(path: &Path) -> Result<Vec<u8>, String> {
    const MAX_RAW_IMAGE_BYTES: usize = 10 * 1024 * 1024;
    validate_literal(Purpose::Image, path, None)?;
    let file = File::open(path).map_err(|e| format!("Could not open image: {e}"))?;
    let metadata = file
        .metadata()
        .map_err(|e| format!("Could not inspect image: {e}"))?;
    if !metadata.is_file() || metadata.len() > MAX_RAW_IMAGE_BYTES as u64 {
        return Err("Choose a still image no larger than 10 MiB.".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_RAW_IMAGE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Could not read image: {e}"))?;
    if bytes.is_empty() || bytes.len() > MAX_RAW_IMAGE_BYTES {
        return Err("Choose a nonempty image no larger than 10 MiB.".into());
    }
    Ok(bytes)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Selected(Selection),
    Canceled,
    /// A dialog returned after its campaign/target/form identity changed.
    Stale,
    Failed(String),
}

#[derive(Default)]
pub struct FilePicker {
    next_id: u64,
    pending: Option<Ticket>,
}

impl FilePicker {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    /// A pending dialog blocks opening a second one. The owning app should
    /// also block concurrent conflicting commands, except fail-safe Stop.
    pub fn begin(&mut self, purpose: Purpose, guard: Guard) -> Result<Ticket, String> {
        if self.busy() {
            return Err("A file dialog is already pending.".into());
        }
        match purpose {
            Purpose::OpenCampaign => {}
            Purpose::FirstSave if guard.campaign_id.is_some() && guard.active_path.is_none() => {}
            Purpose::SaveCopy if guard.campaign_id.is_some() && guard.active_path.is_some() => {}
            Purpose::Image | Purpose::SceneImage | Purpose::ArtworkImage | Purpose::NoteImage
                if guard.campaign_id.is_some() && guard.editor_target.is_some() => {}
            Purpose::FirstSave => return Err("First Save requires an unsaved campaign.".into()),
            Purpose::SaveCopy => return Err("Save Copy requires a saved campaign.".into()),
            Purpose::Image | Purpose::SceneImage | Purpose::ArtworkImage | Purpose::NoteImage => {
                return Err("Choose an image for an active editor draft.".into());
            }
        }
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or("File dialog identifier exhausted.")?;
        let ticket = Ticket {
            id: self.next_id,
            purpose,
            guard,
        };
        self.pending = Some(ticket.clone());
        Ok(ticket)
    }

    #[allow(dead_code)] // Shared with the upcoming image preparation workflow.
    pub fn invalidate(&mut self) {
        self.pending = None;
    }

    /// This runs in the native dialog's answer callback. No filesystem calls
    /// or host work occur here. Cancel or stale answers never replace a draft.
    pub fn complete(
        &mut self,
        ticket: Ticket,
        current: &Guard,
        result: FileDialogResult,
    ) -> Outcome {
        if self.pending.as_ref() != Some(&ticket) {
            return Outcome::Stale;
        }
        self.pending = None;
        if &ticket.guard != current {
            return Outcome::Stale;
        }
        match result {
            Ok(None) => Outcome::Canceled,
            Err(error) => Outcome::Failed(format!(
                "File dialog unavailable: {error}. Enter the folder or filename manually."
            )),
            Ok(Some(path)) => match normalize(ticket.purpose, path) {
                Ok(path) => Outcome::Selected(Selection {
                    purpose: ticket.purpose,
                    path,
                    guard: ticket.guard,
                }),
                Err(error) => Outcome::Failed(error),
            },
        }
    }
}

/// Native Save chooses a prospective file path; the actual host later
/// creates a directory package at that unused path. A dialog confirmation is
/// never a Save / Save Copy authorization, including native overwrite prompts.
fn normalize(purpose: Purpose, mut path: PathBuf) -> Result<PathBuf, String> {
    let name = path
        .file_name()
        .and_then(OsStr::to_str)
        .ok_or("Choose a UTF-8 filename or package folder.")?;
    if path
        .to_str()
        .is_none_or(|s| s.chars().any(char::is_control))
        || name.is_empty()
        || matches!(name, "." | "..")
    {
        return Err("Choose a UTF-8 filename or package folder.".into());
    }
    match purpose {
        Purpose::OpenCampaign if path.extension() != Some(OsStr::new("campaign")) => {
            return Err("Choose the .campaign package folder, not a file inside it.".into());
        }
        Purpose::FirstSave | Purpose::SaveCopy => {
            if name.eq_ignore_ascii_case(".campaign") {
                return Err("Enter a package name before .campaign.".into());
            }
            if path.extension() == Some(OsStr::new("campaign")) {
                return Ok(path);
            }
            if path
                .extension()
                .and_then(OsStr::to_str)
                .is_some_and(|ext| ext.eq_ignore_ascii_case("campaign"))
            {
                path.set_extension("campaign");
            } else {
                path.set_file_name(format!("{name}.campaign"));
            }
        }
        Purpose::Image | Purpose::SceneImage | Purpose::ArtworkImage | Purpose::NoteImage
            if !path.extension().and_then(OsStr::to_str).is_some_and(|ext| {
                ["png", "jpg", "jpeg", "webp"]
                    .iter()
                    .any(|allowed| ext.eq_ignore_ascii_case(allowed))
            }) =>
        {
            return Err("Choose a PNG, JPEG, or WebP image file.".into());
        }
        _ => {}
    }
    Ok(path)
}

#[derive(Default)]
pub struct Hints<'a> {
    /// Prefer the current package's parent when known, otherwise last chosen
    /// directory. This is a suggestion only and does not create directories.
    pub directory: Option<PathBuf>,
    pub campaign_name: Option<&'a str>,
}

pub fn options(purpose: Purpose, hints: Hints<'_>) -> FileDialogOptions {
    let mut options = FileDialogOptions {
        title: match purpose {
            Purpose::OpenCampaign => "Choose existing .campaign folder",
            Purpose::FirstSave => "Choose a new campaign package name",
            Purpose::SaveCopy => "Choose an unused backup package name",
            Purpose::Image => "Choose image for this draft",
            Purpose::SceneImage => "Choose explicit public Scene artwork",
            Purpose::ArtworkImage => "Choose artwork for this exact record slot",
            Purpose::NoteImage => "Choose image for this private note",
        }
        .into(),
        directory: hints.directory,
        ..FileDialogOptions::default()
    }
    .add_to_recent(false);
    match purpose {
        Purpose::OpenCampaign => options,
        Purpose::FirstSave | Purpose::SaveCopy => {
            options.file_name = Some(suggested_name(
                hints.campaign_name.unwrap_or("Untitled campaign"),
                purpose == Purpose::SaveCopy,
            ));
            options.filter("Campaign package", &["campaign"])
        }
        Purpose::Image | Purpose::SceneImage | Purpose::ArtworkImage | Purpose::NoteImage => {
            options.filter(
                "Still images (PNG, JPEG, WebP)",
                &["png", "jpg", "jpeg", "webp"],
            )
        }
    }
}

fn suggested_name(name: &str, copy: bool) -> String {
    let name = name.trim();
    let name = if name.to_ascii_lowercase().ends_with(".campaign") {
        &name[..name.len() - 9]
    } else {
        name
    };
    let mut name: String = name
        .chars()
        .take(100)
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    name = name.trim_matches([' ', '.']).to_owned();
    if name.is_empty() {
        name = "Untitled campaign".into();
    }
    let device = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    if [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ]
    .contains(&device.as_str())
    {
        name.insert(0, '_');
    }
    if copy {
        name.push_str(" copy");
    }
    name.push_str(".campaign");
    name
}

/// The real Rune native API (also consumed by Rune's headless file-dialog
/// scripts). The callback must call FilePicker::complete with the *current*
/// guard, then only stage the returned candidate path.
pub fn show<S: 'static>(
    tx: &mut Tx,
    ticket: Ticket,
    options: FileDialogOptions,
    on_answer: impl FnOnce(&mut S, Ticket, FileDialogResult, &mut Tx) + 'static,
) {
    let purpose = ticket.purpose;
    let answer = move |state: &mut S, result, tx: &mut Tx| on_answer(state, ticket, result, tx);
    match purpose {
        Purpose::OpenCampaign => tx.open_folder(options, answer),
        Purpose::FirstSave | Purpose::SaveCopy => tx.save_file(options, answer),
        Purpose::Image | Purpose::SceneImage | Purpose::ArtworkImage | Purpose::NoteImage => {
            tx.open_file(options, answer)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn guard(saved: bool) -> Guard {
        Guard {
            host_generation: 1,
            campaign_id: Some("synthetic".into()),
            campaign_revision: 3,
            active_path: saved.then(|| PathBuf::from("/synthetic/source.campaign")),
            editor_target: Some("map:synthetic".into()),
            draft_generation: 4,
        }
    }
    fn select(purpose: Purpose, path: impl Into<PathBuf>, guard: &Guard) -> Outcome {
        let mut picker = FilePicker::default();
        let ticket = picker.begin(purpose, guard.clone()).unwrap();
        picker.complete(ticket, guard, Ok(Some(path.into())))
    }
    #[test]
    fn suffix_and_open_semantics_preserve_dotted_names() {
        let g = guard(false);
        let Outcome::Selected(s) = select(Purpose::FirstSave, "/tmp/My story.v2", &g) else {
            panic!()
        };
        assert_eq!(s.text(), "/tmp/My story.v2.campaign");
        let Outcome::Selected(s) = select(Purpose::FirstSave, "/tmp/Story.CAMPAIGN", &g) else {
            panic!()
        };
        assert_eq!(s.text(), "/tmp/Story.campaign");
        assert!(matches!(
            select(
                Purpose::OpenCampaign,
                "/tmp/story.campaign/campaign.sqlite",
                &g
            ),
            Outcome::Failed(_)
        ));
        assert!(matches!(
            select(Purpose::FirstSave, "/tmp/.campaign", &g),
            Outcome::Failed(_)
        ));
        assert_eq!(
            options(
                Purpose::SaveCopy,
                Hints {
                    campaign_name: Some("A/B.campaign"),
                    directory: None
                }
            )
            .file_name
            .as_deref(),
            Some("A_B copy.campaign")
        );
    }
    #[test]
    fn cancellation_stale_and_duplicate_dialog_do_not_replace_candidate() {
        let mut picker = FilePicker::default();
        let g = guard(false);
        let ticket = picker.begin(Purpose::OpenCampaign, g.clone()).unwrap();
        assert!(picker.begin(Purpose::Image, g.clone()).is_err());
        assert_eq!(
            picker.complete(ticket.clone(), &g, Ok(None)),
            Outcome::Canceled
        );
        let next = picker.begin(Purpose::Image, g.clone()).unwrap();
        assert_eq!(
            picker.complete(ticket, &g, Ok(Some("/tmp/old.campaign".into()))),
            Outcome::Stale
        );
        assert!(picker.busy());
        let mut changed = g.clone();
        changed.draft_generation += 1;
        assert_eq!(
            picker.complete(next, &changed, Ok(Some("/tmp/asset.png".into()))),
            Outcome::Stale
        );
        assert!(!picker.busy());
        let ticket = picker.begin(Purpose::OpenCampaign, g.clone()).unwrap();
        picker.invalidate();
        assert_eq!(picker.complete(ticket, &g, Ok(None)), Outcome::Stale);
        assert!(picker.begin(Purpose::SaveCopy, g).is_err());
    }
    #[test]
    fn selections_do_not_create_or_overwrite_and_worker_checks_existing_paths() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("Source.campaign");
        fs::create_dir(&source).unwrap();
        fs::write(source.join("campaign.sqlite"), b"synthetic").unwrap();
        let g = guard(false);
        let Outcome::Selected(open) = select(Purpose::OpenCampaign, &source, &g) else {
            panic!()
        };
        open.validate_for_worker(None).unwrap();
        let Outcome::Selected(existing) = select(Purpose::FirstSave, &source, &g) else {
            panic!()
        };
        assert!(existing.validate_for_worker(None).is_err());
        let Outcome::Selected(save) = select(Purpose::FirstSave, folder.path().join("New"), &g)
        else {
            panic!()
        };
        assert!(!save.path().exists());
        save.validate_for_worker(None).unwrap();
        assert!(!save.path().exists());
        let g = Guard {
            active_path: Some(source.clone()),
            ..guard(true)
        };
        let Outcome::Selected(copy) = select(Purpose::SaveCopy, source.join("Inside"), &g) else {
            panic!()
        };
        assert!(copy.validate_for_worker(Some(&source)).is_err());
        let Outcome::Selected(copy) = select(Purpose::SaveCopy, folder.path().join("Backup"), &g)
        else {
            panic!()
        };
        copy.validate_for_worker(Some(&source)).unwrap();
        assert!(!copy.path().exists());
        assert_eq!(
            fs::read(source.join("campaign.sqlite")).unwrap(),
            b"synthetic"
        );
    }
    #[cfg(unix)]
    #[test]
    fn symlink_and_non_utf8_destinations_are_never_silently_rebound() {
        use std::os::unix::{ffi::OsStringExt, fs::symlink};
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("Source.campaign");
        fs::create_dir(&source).unwrap();
        let dangling = folder.path().join("Dangling.campaign");
        symlink(folder.path().join("absent"), &dangling).unwrap();
        let g = guard(false);
        let Outcome::Selected(s) = select(Purpose::FirstSave, &dangling, &g) else {
            panic!()
        };
        assert!(s.validate_for_worker(None).is_err());
        let invalid = folder
            .path()
            .join(std::ffi::OsString::from_vec(b"bad-\xff.png".to_vec()));
        assert!(matches!(
            select(Purpose::Image, invalid, &g),
            Outcome::Failed(_)
        ));
        let Outcome::Selected(s) = select(Purpose::FirstSave, "relative name", &g) else {
            panic!()
        };
        assert_eq!(s.text(), "relative name.campaign");
        assert!(s.is_current(&g));
        let mut changed = g;
        changed.campaign_id = Some("different-synthetic".into());
        assert!(!s.is_current(&changed));
    }
    #[test]
    fn image_selection_does_not_read_until_explicit_bounded_prepare() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("Artwork.PNG");
        let bytes = b"synthetic raw bytes, actual codec validation belongs to core";
        let Outcome::Selected(image) = select(Purpose::Image, &path, &guard(true)) else {
            panic!()
        };
        assert!(image.read_image_for_prepare().is_err());
        fs::write(&path, bytes).unwrap();
        assert_eq!(image.read_image_for_prepare().unwrap(), bytes);
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(10 * 1024 * 1024 + 1)
            .unwrap();
        assert!(image.read_image_for_prepare().is_err());
        let invalid = select(Purpose::Image, folder.path().join("bad.exe"), &guard(true));
        assert!(matches!(invalid, Outcome::Failed(_)));
    }
}
