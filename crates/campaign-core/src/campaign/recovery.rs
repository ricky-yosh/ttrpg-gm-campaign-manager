//! Explicit, immutable GM recovery snapshots. A recovery file is not a saved
//! campaign package: it contains accepted unsaved authoring state plus GM
//! workspace, never a Presenter checkpoint, history, or a writable source
//! path. Restoring is a detached draft; the Session owns that transition.
//!
//! Explicit recovery is deliberately opt-in and no-clobber. Only a fully written,
//! independently read/verified file is published, and neither source packages
//! nor earlier explicit recovery files are modified or deleted. Automatic
//! recovery uses the same verified format but has a separate private bounded store.
use super::{assets, native_workspace, Campaign};
use base64::{engine::general_purpose::STANDARD, Engine};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const FORMAT: &str = "ttrpg-campaign-recovery";
const VERSION: u32 = 1;
const DRAFT_VERSION: u32 = 2;
const MAX_DRAFT_FIELDS: usize = 512;
const MAX_DRAFT_BYTES: usize = 4 * 1024 * 1024;
const SUFFIX: &str = ".campaign-recovery.json";
const MAX_RECOVERY_BYTES: usize = 112 * 1024 * 1024;
const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MAX_IMAGE_URL_BYTES: usize = 4 * MAX_IMAGE_BYTES.div_ceil(3) + 64;
const MAX_SUMMARY_BYTES: usize = 1024 * 1024;
const MAX_TITLE_BYTES: usize = 512;
const MAX_CAPTURED_AT_BYTES: usize = 128;
const BUDGET_ERROR: &str = "Recovery snapshot exceeds the 112 MiB serialized byte limit.";

type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RecoverySource {
    package_path: String,
    // Informational normalized digest of the saved authoring aggregate; it
    // is NOT a merge authorization or an instruction to open this path.
    saved_authoring_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RecoverySummary {
    path: PathBuf,
    campaign_id: String,
    campaign_name: String,
    campaign_name_truncated: bool,
    captured_at: String,
    captured_revision: u64,
    source: Option<RecoverySource>,
    integrity_sha256: String,
    bytes: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    draft_field_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    draft_fields_sha256: Option<String>,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

pub(super) fn validate_draft(fields: &[(String, String)]) -> Result<()> {
    if fields.len() > MAX_DRAFT_FIELDS
        || fields
            .iter()
            .any(|(label, _)| label.is_empty() || label.len() > 512)
    {
        return Err("Invalid recovery draft field labels/count.".into());
    }
    Budget::new(MAX_DRAFT_BYTES, "Recovery draft exceeds 4 MiB.").count(&fields)
}

impl RecoverySummary {
    pub(super) fn integrity_sha256(&self) -> &str {
        &self.integrity_sha256
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecoveryData {
    format: String,
    version: u32,
    captured_at: String,
    captured_revision: u64,
    source: Option<RecoverySource>,
    campaign: Campaign,
    workspace: native_workspace::State,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present_draft_fields"
    )]
    draft_fields: Option<Vec<(String, String)>>,
}

fn present_draft_fields<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Vec<(String, String)>>, D::Error> {
    Vec::<(String, String)>::deserialize(deserializer).map(Some)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecoveryFile {
    integrity_sha256: String,
    data: RecoveryData,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RecoveryFileRef<'a, T> {
    integrity_sha256: &'a str,
    data: &'a T,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RecoveryDataRef<'a> {
    format: &'static str,
    version: u32,
    captured_at: &'a str,
    captured_revision: u64,
    source: Option<&'a RecoverySource>,
    campaign: &'a Campaign,
    workspace: &'a native_workspace::State,
    #[serde(skip_serializing_if = "<[ (String,String) ]>::is_empty")]
    draft_fields: &'a [(String, String)],
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RecoveryDraftReadback {
    pub(super) fields: Vec<(String, String)>,
}

pub(super) struct RestoredRecovery {
    pub(super) summary: RecoverySummary,
    pub(super) campaign: Campaign,
    pub(super) workspace: native_workspace::State,
    pub(super) draft_fields: Vec<(String, String)>,
}

struct Budget {
    remaining: usize,
    message: &'static str,
}

impl Budget {
    fn new(remaining: usize, message: &'static str) -> Self {
        Self { remaining, message }
    }

    fn count(&mut self, value: &impl Serialize) -> Result<()> {
        serde_json::to_writer(self, value).map_err(|error| error.to_string())
    }
}

impl Write for Budget {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.remaining = self
            .remaining
            .checked_sub(bytes.len())
            .ok_or_else(|| io::Error::other(self.message))?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct BoundedWriter<'a> {
    file: &'a mut fs::File,
    remaining: usize,
}

impl Write for BoundedWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > self.remaining {
            return Err(io::Error::other(BUDGET_ERROR));
        }
        let written = self.file.write(bytes)?;
        self.remaining -= written;
        Ok(written)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

struct HashWriter(Sha256);
impl Write for HashWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Hash a canonical serde_json Value: object keys are ordered, array order
/// is authored order. The integrity field itself is outside the signed data.
fn canonical_sha256(value: &Value) -> Result<String> {
    let mut writer = HashWriter(Sha256::new());
    serde_json::to_writer(&mut writer, value).map_err(|error| error.to_string())?;
    Ok(format!("{:x}", writer.0.finalize()))
}

pub(super) fn valid_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn validate_capture(captured_at: &str) -> Result<()> {
    if captured_at.trim().is_empty() || captured_at.len() > MAX_CAPTURED_AT_BYTES {
        return Err("Invalid recovery capture timestamp.".into());
    }
    Ok(())
}

/// Recovery supports the same managed authoring asset types as campaign
/// storage, not merely player-safe raster images. Syntax validation is pure.
fn parse_asset_url(url: &str) -> Result<(&str, &'static str)> {
    let filename = url
        .strip_prefix("assets/")
        .ok_or("Recovery images must be inline or managed campaign assets.")?;
    let (hash, ext) = filename
        .split_once('.')
        .ok_or("Invalid recovery image path.")?;
    if !valid_sha256(hash) {
        return Err("Invalid recovery image hash path.".into());
    }
    let mime = match ext {
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        _ => return Err("Unsupported recovery image extension.".into()),
    };
    Ok((filename, mime))
}

fn validate_data_url(url: &str) -> Result<(Vec<u8>, &'static str)> {
    if url.len() > MAX_IMAGE_URL_BYTES {
        return Err("Recovery image exceeds the individual encoded byte limit.".into());
    }
    let (bytes, ext) = assets::decode_image_data_url(url)?;
    if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
        return Err("Recovery images must be between 1 byte and 10 MiB.".into());
    }
    Ok((bytes, ext))
}

/// Cumulative-budget, hash-verified read of a managed authoring asset. The
/// source folder is the already-open campaign's canonical path, not a path
/// taken from a recovery document. The capped read also handles file growth.
fn inline_managed_image(url: &str, source: &Path, max_url_bytes: usize) -> Result<String> {
    let (filename, mime) = parse_asset_url(url)?;
    let root = source.canonicalize().map_err(|e| e.to_string())?;
    let path = root
        .join("assets")
        .join(filename)
        .canonicalize()
        .map_err(|e| format!("Missing or unreadable recovery image {filename}: {e}"))?;
    if !path.starts_with(&root) {
        return Err("Recovery image resolves outside the campaign folder.".into());
    }
    let header = format!("data:{mime};base64,");
    let max_raw = max_url_bytes
        .checked_sub(header.len())
        .map(|available| (available / 4).saturating_mul(3))
        .unwrap_or(0)
        .min(MAX_IMAGE_BYTES);
    let check_size = |metadata: fs::Metadata| -> Result<fs::Metadata> {
        if !metadata.is_file() || metadata.len() == 0 || metadata.len() > max_raw as u64 {
            return Err(
                "Recovery image exceeds the individual or remaining snapshot byte limit.".into(),
            );
        }
        Ok(metadata)
    };
    check_size(fs::metadata(&path).map_err(|e| e.to_string())?)?;
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let metadata = check_size(file.metadata().map_err(|e| e.to_string())?)?;
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(max_raw as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.is_empty() || bytes.len() > max_raw {
        return Err(
            "Recovery image exceeds the individual or remaining snapshot byte limit.".into(),
        );
    }
    let hash = format!("{:x}", Sha256::digest(&bytes));
    if filename.split_once('.').map(|(expected, _)| expected) != Some(hash.as_str()) {
        return Err("Recovery image hash mismatch.".into());
    }
    Ok(format!("{header}{}", STANDARD.encode(bytes)))
}

/// Traverse the same image-node convention as campaign storage, including
/// images nested inside opaque rich-note nodes. No other text is interpreted
/// as a path or fetched.
fn visit_images(
    node: &mut Value,
    visit: &mut impl FnMut(&str) -> Result<Option<String>>,
) -> Result<()> {
    match node {
        Value::Object(object) => {
            if object.get("type").and_then(Value::as_str) == Some("img") {
                let url = object
                    .get("url")
                    .and_then(Value::as_str)
                    .ok_or("Recovery image has no URL.")?;
                if let Some(replacement) = visit(url)? {
                    object.insert("url".into(), Value::String(replacement));
                }
            }
            for child in object.values_mut() {
                visit_images(child, visit)?;
            }
        }
        Value::Array(array) => {
            for child in array {
                visit_images(child, visit)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Normalize asset identity in the informational saved-base digest. Inline
/// and managed forms of identical content hash identically. Managed URLs
/// already carry the immutable content hash; no saved-only asset is read.
fn saved_authoring_digest(campaign: &Campaign) -> Result<String> {
    let mut budget = Budget::new(MAX_RECOVERY_BYTES, BUDGET_ERROR);
    budget.count(campaign)?;
    let mut document = serde_json::to_value(campaign).map_err(|e| e.to_string())?;
    visit_images(&mut document, &mut |url| {
        if url.starts_with("data:") {
            let (bytes, ext) = validate_data_url(url)?;
            Ok(Some(format!("assets/{:x}.{ext}", Sha256::digest(&bytes))))
        } else {
            parse_asset_url(url)?;
            Ok(None)
        }
    })?;
    canonical_sha256(&document)
}

fn title_summary(title: &str) -> (String, bool) {
    let mut end = title.len().min(MAX_TITLE_BYTES);
    while !title.is_char_boundary(end) {
        end -= 1;
    }
    (title[..end].to_owned(), end != title.len())
}

fn make_summary(
    path: PathBuf,
    data: &RecoveryData,
    integrity_sha256: String,
    bytes: u64,
) -> Result<RecoverySummary> {
    let (campaign_name, campaign_name_truncated) = title_summary(&data.campaign.name);
    let summary = RecoverySummary {
        path,
        campaign_id: data.campaign.id.clone(),
        campaign_name,
        campaign_name_truncated,
        captured_at: data.captured_at.clone(),
        captured_revision: data.captured_revision,
        source: data.source.clone(),
        integrity_sha256,
        bytes,
        draft_field_count: data.draft_fields.as_ref().map_or(0, Vec::len),
        draft_fields_sha256: data
            .draft_fields
            .as_ref()
            .map(|fields| {
                canonical_sha256(&serde_json::to_value(fields).map_err(|e| e.to_string())?)
            })
            .transpose()?,
    };
    Budget::new(
        MAX_SUMMARY_BYTES - 512,
        "Recovery summary exceeds the response byte budget.",
    )
    .count(&summary)?;
    Ok(summary)
}

fn destination(path: &Path, source: Option<&Path>) -> Result<PathBuf> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Choose a UTF-8 recovery filename.")?;
    if !name.ends_with(SUFFIX) || name.len() == SUFFIX.len() {
        return Err(format!("Choose a new filename ending in {SUFFIX}."));
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !parent.is_dir() {
        return Err("Recovery destination parent must be an existing folder.".into());
    }
    if parent
        .ancestors()
        .any(|p| p.extension().and_then(|ext| ext.to_str()) == Some("campaign"))
        || source.is_some_and(|source| parent.starts_with(source))
    {
        return Err("Choose a recovery file outside campaign packages.".into());
    }
    let path = parent.join(name);
    if path.to_str().is_none() {
        return Err("Recovery destination path must be UTF-8.".into());
    }
    match fs::symlink_metadata(&path) {
        Ok(_) => Err("Recovery destination already exists.".into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(path),
        Err(error) => Err(error.to_string()),
    }
}

fn read_bounded_file(path: &Path) -> Result<Vec<u8>> {
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    let check_size = |metadata: fs::Metadata| -> Result<fs::Metadata> {
        if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_RECOVERY_BYTES as u64
        {
            return Err(
                "Recovery file must be a nonempty regular file within the 112 MiB limit.".into(),
            );
        }
        Ok(metadata)
    };
    check_size(metadata)?;
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let metadata = check_size(file.metadata().map_err(|e| e.to_string())?)?;
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(MAX_RECOVERY_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.is_empty() || bytes.len() > MAX_RECOVERY_BYTES {
        return Err(BUDGET_ERROR.into());
    }
    Ok(bytes)
}

fn read_verified(path: &Path) -> Result<RestoredRecovery> {
    let bytes = read_bounded_file(path)?;
    let raw_len = bytes.len() as u64;
    let file: RecoveryFile = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    drop(bytes);
    let data = file.data;
    if data.format != FORMAT
        || !matches!(
            (data.version, data.draft_fields.as_ref().map(Vec::len)),
            (VERSION, None) | (DRAFT_VERSION, Some(1..))
        )
    {
        return Err("Unsupported recovery file format or version.".into());
    }
    validate_capture(&data.captured_at)?;
    if let Some(source) = &data.source {
        if source.package_path.trim().is_empty() || !valid_sha256(&source.saved_authoring_sha256) {
            return Err("Invalid recovery source metadata.".into());
        }
    }
    if !valid_sha256(&file.integrity_sha256) {
        return Err("Invalid recovery integrity digest.".into());
    }
    validate_draft(data.draft_fields.as_deref().unwrap_or_default())?;
    data.campaign.validate()?;
    data.workspace.validate()?;
    if data.workspace.has_presenter_sidebar_preference() {
        return Err("Recovery v1 workspace cannot retain Presenter mode preferences.".into());
    }
    let mut canonical = serde_json::to_value(&data).map_err(|e| e.to_string())?;
    if canonical_sha256(&canonical)? != file.integrity_sha256 {
        return Err("Recovery integrity digest mismatch.".into());
    }
    // Restore must be portable and detached. The informational source path
    // is NEVER opened and no image resolves through it.
    visit_images(&mut canonical["campaign"], &mut |url| {
        validate_data_url(url)?;
        Ok(None)
    })?;
    drop(canonical);
    for scene in &data.campaign.scenes {
        super::scene::validate_loaded_raster(&scene.image.url, scene.width, scene.height)?;
    }
    let absolute = path.canonicalize().map_err(|e| e.to_string())?;
    let summary = make_summary(absolute, &data, file.integrity_sha256, raw_len)?;
    Ok(RestoredRecovery {
        summary,
        campaign: data.campaign,
        workspace: data.workspace,
        draft_fields: data.draft_fields.unwrap_or_default(),
    })
}

/// Read an explicit recovery file. The path is never followed from metadata.
pub(super) fn restore(path: &Path) -> Result<RestoredRecovery> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    if !name.ends_with(SUFFIX) || name.len() == SUFFIX.len() {
        return Err(format!("Choose a recovery file ending in {SUFFIX}."));
    }
    read_verified(path)
}

pub(super) fn inspect(path: &Path) -> Result<RecoverySummary> {
    Ok(restore(path)?.summary)
}

/// Capture the accepted working state. Optional saved data is used solely for
/// provenance and managed asset resolution. The caller keeps the source
/// package lock and owns any active session/revision checks.
pub(super) fn checkpoint(
    path: &Path,
    campaign: &Campaign,
    workspace: &native_workspace::State,
    source: Option<(&Path, &Campaign)>,
    captured_at: &str,
    captured_revision: u64,
) -> Result<RecoverySummary> {
    // An explicit filename can never become eligible for automatic pruning,
    // even if the caller deliberately chooses a name matching our UUID format.
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if let Some(auto_store) = auto_root().ok().and_then(|root| root.canonicalize().ok()) {
        if parent
            .canonicalize()
            .is_ok_and(|parent| parent.starts_with(auto_store))
        {
            return Err("Choose an explicit recovery filename outside the private automatic recovery store.".into());
        }
    }
    checkpoint_with_prefix(
        path,
        campaign,
        workspace,
        source,
        captured_at,
        captured_revision,
        (".campaign-recovery-", &[]),
    )
}

fn checkpoint_with_prefix(
    path: &Path,
    campaign: &Campaign,
    workspace: &native_workspace::State,
    source: Option<(&Path, &Campaign)>,
    captured_at: &str,
    captured_revision: u64,
    options: (&str, &[(String, String)]),
) -> Result<RecoverySummary> {
    let (temporary_prefix, draft_fields) = options;
    validate_draft(draft_fields)?;
    campaign.validate()?;
    workspace.validate()?;
    validate_capture(captured_at)?;
    let source_folder = source
        .map(|(folder, _)| folder.canonicalize().map_err(|e| e.to_string()))
        .transpose()?;
    let destination = destination(path, source_folder.as_deref())?;
    let provenance = if let Some((_, saved)) = source {
        if saved.id != campaign.id {
            return Err("Recovery source belongs to another campaign.".into());
        }
        let folder = source_folder
            .as_ref()
            .ok_or("Recovery source folder is missing.")?;
        if !folder.is_dir() {
            return Err("Recovery source folder is unavailable.".into());
        }
        Some(RecoverySource {
            package_path: folder
                .to_str()
                .ok_or("Recovery source path must be UTF-8.")?
                .into(),
            saved_authoring_sha256: saved_authoring_digest(saved)?,
        })
    } else {
        None
    };
    let gm_workspace = workspace.gm_recovery_snapshot();
    let snapshot = RecoveryDataRef {
        format: FORMAT,
        version: if draft_fields.is_empty() {
            VERSION
        } else {
            DRAFT_VERSION
        },
        captured_at,
        captured_revision,
        source: provenance.as_ref(),
        campaign,
        workspace: &gm_workspace,
        draft_fields,
    };
    let placeholder = "0".repeat(64);
    let mut budget = Budget::new(MAX_RECOVERY_BYTES, BUDGET_ERROR);
    budget.count(&RecoveryFileRef {
        integrity_sha256: &placeholder,
        data: &snapshot,
    })?;
    let mut data = serde_json::to_value(snapshot).map_err(|e| e.to_string())?;
    visit_images(&mut data["campaign"], &mut |url| {
        if url.starts_with("data:") {
            validate_data_url(url)?;
            return Ok(None);
        }
        let source = source_folder
            .as_deref()
            .ok_or("Unsaved recovery has an unavailable managed image.")?;
        // Managed paths and base64 URLs are ASCII, so their serialized
        // length delta is exactly the URL byte delta.
        let max_url_bytes = budget
            .remaining
            .checked_add(url.len())
            .ok_or(BUDGET_ERROR)?;
        let inline = inline_managed_image(url, source, max_url_bytes)?;
        budget.remaining = max_url_bytes
            .checked_sub(inline.len())
            .ok_or(BUDGET_ERROR)?;
        Ok(Some(inline))
    })?;
    let integrity_sha256 = canonical_sha256(&data)?;
    let parent = destination
        .parent()
        .ok_or("Recovery destination parent is unavailable.")?;
    let mut temporary = tempfile::Builder::new()
        .prefix(temporary_prefix)
        .tempfile_in(parent)
        .map_err(|e| e.to_string())?;
    {
        let mut writer = BoundedWriter {
            file: temporary.as_file_mut(),
            remaining: MAX_RECOVERY_BYTES,
        };
        serde_json::to_writer(
            &mut writer,
            &RecoveryFileRef {
                integrity_sha256: &integrity_sha256,
                data: &data,
            },
        )
        .map_err(|e| e.to_string())?;
        writer.flush().map_err(|e| e.to_string())?;
    }
    temporary.as_file().sync_all().map_err(|e| e.to_string())?;
    drop(data);
    // Verify the completed temporary file through the same portable restore
    // path before publication. Drop the duplicated working state afterward.
    let verified = read_verified(temporary.path())?;
    let mut summary = verified.summary;
    drop(verified.campaign);
    drop(verified.workspace);
    summary.path = destination.clone();
    Budget::new(
        MAX_SUMMARY_BYTES - 512,
        "Recovery summary exceeds the response byte budget.",
    )
    .count(&summary)?;
    // A hard link atomically publishes the already synced file without any
    // replacement. Unsupported filesystems fail safely. The temporary guard
    // removes its private name; a crash may leave that private name, never a
    // partial destination or an overwritten recovery.
    publish_verified(temporary.path(), &destination)?;
    Ok(summary)
}

fn publish_verified(temporary: &Path, destination: &Path) -> Result<()> {
    fs::hard_link(temporary, destination)
        .map_err(|e| format!("Could not publish recovery without replacement: {e}"))
}

// Private automatic recovery uses the same verified portable format as explicit
// checkpoints, but owns its filenames and retention. No RPC accepts a store path.
const AUTO_RETAIN: usize = 5;
const AUTO_PREFIX: &str = "auto-";
const AUTO_TEMP_PREFIX: &str = ".automatic-recovery-tmp-";

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct AutoRecoveryList {
    snapshots: Vec<RecoverySummary>,
    warnings: Vec<String>,
}

fn auto_root() -> Result<PathBuf> {
    #[cfg(target_os = "linux")]
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")));
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("Library/Application Support"));
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    let base: Option<PathBuf> = None;
    let base = base
        .filter(|path| path.is_absolute())
        .ok_or("Private recovery state directory is unavailable.")?;
    Ok(base.join("ttrpg-gm-campaign-manager-recovery-v1"))
}

struct AutoStore {
    root: PathBuf,
    // OS releases this advisory lock on abrupt host exit. Serialize cooperating
    // hosts so a snapshot cannot be pruned while being published or listed.
    _lock: fs::File,
}

impl AutoStore {
    fn open(root: &Path) -> Result<Self> {
        let parent = root
            .parent()
            .ok_or("Private recovery directory has no parent.")?;
        let inside_package = |path: &Path| {
            path.ancestors().any(|p| {
                p.extension().and_then(|s| s.to_str()) == Some("campaign")
                    || p.join("campaign.sqlite").is_file()
            })
        };
        if inside_package(root) {
            return Err("Private recovery directory cannot be inside a campaign package.".into());
        }
        let existing = parent
            .ancestors()
            .find(|path| path.exists())
            .ok_or("Private recovery parent unavailable.")?;
        if inside_package(&existing.canonicalize().map_err(|e| e.to_string())?) {
            return Err("Private recovery directory cannot be inside a campaign package.".into());
        }
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        match builder.create(root) {
            Ok(()) => (),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
            Err(error) => return Err(error.to_string()),
        }
        let metadata = fs::symlink_metadata(root).map_err(|e| e.to_string())?;
        if !metadata.is_dir() {
            return Err("Private recovery directory must not be a symlink or regular file.".into());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o077 != 0 {
                return Err(
                    "Private recovery directory must not grant group or other access.".into(),
                );
            }
        }
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        if inside_package(&root) {
            return Err("Private recovery directory cannot be inside a campaign package.".into());
        }
        let lock_path = root.join(".automatic-recovery.lock");
        let mut options = fs::OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match fs::symlink_metadata(&lock_path) {
            Ok(metadata) if !metadata.is_file() => {
                return Err("Invalid private recovery lock file.".into())
            }
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.to_string()),
            _ => (),
        }
        let lock = options.open(lock_path).map_err(|e| e.to_string())?;
        lock.try_lock()
            .map_err(|e| format!("Private recovery store is busy or unavailable: {e}"))?;
        Ok(Self { root, _lock: lock })
    }

    fn owns_name(name: &str) -> bool {
        name.strip_prefix(AUTO_PREFIX)
            .and_then(|name| name.strip_suffix(SUFFIX))
            .is_some_and(|id| uuid::Uuid::parse_str(id).is_ok_and(|uuid| uuid.to_string() == id))
    }

    fn entries(&self) -> Result<Vec<(std::time::SystemTime, PathBuf)>> {
        let mut entries = Vec::new();
        for entry in fs::read_dir(&self.root).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            if !entry.file_name().to_str().is_some_and(Self::owns_name) {
                continue;
            }
            // Do not read or delete symlinks/directories, even when a foreign
            // file is planted with a generated-looking name.
            let metadata = fs::symlink_metadata(entry.path()).map_err(|e| e.to_string())?;
            if metadata.is_file() {
                entries.push((
                    metadata.modified().map_err(|e| e.to_string())?,
                    entry.path(),
                ));
            }
        }
        entries.sort_unstable_by(|a, b| b.cmp(a));
        Ok(entries)
    }

    fn trim(&self, maximum: usize, preserve: Option<&Path>) -> Result<()> {
        let mut entries = self.entries()?;
        if let Some(path) = preserve {
            // Retain the just-published snapshot even if wall clock moved
            // backward or several files have identical modification times.
            if let Some(index) = entries.iter().position(|(_, candidate)| candidate == path) {
                let selected = entries.remove(index);
                entries.insert(0, selected);
            }
        }
        for (_, path) in entries.into_iter().skip(maximum) {
            fs::remove_file(path).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn cleanup_temporaries(&self) -> Result<()> {
        // Explicit recovery uses a different temporary-name prefix. Only
        // generated six-character automatic tempfile names
        // belong to interrupted writers in this store.
        for entry in fs::read_dir(&self.root).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            if entry
                .file_name()
                .to_str()
                .and_then(|name| name.strip_prefix(AUTO_TEMP_PREFIX))
                .is_some_and(|suffix| {
                    suffix.len() == 6 && suffix.bytes().all(|b| b.is_ascii_alphanumeric())
                })
                && entry.file_type().map_err(|e| e.to_string())?.is_file()
            {
                fs::remove_file(entry.path()).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    fn checkpoint(
        &self,
        campaign: &Campaign,
        workspace: &native_workspace::State,
        source: Option<(&Path, &Campaign)>,
        captured_at: &str,
        revision: u64,
        draft_fields: &[(String, String)],
    ) -> Result<RecoverySummary> {
        validate_draft(draft_fields)?;
        self.cleanup_temporaries()?;
        self.trim(AUTO_RETAIN, None)?;
        let path = self
            .root
            .join(format!("{AUTO_PREFIX}{}{SUFFIX}", uuid::Uuid::new_v4()));
        let summary = checkpoint_with_prefix(
            &path,
            campaign,
            workspace,
            source,
            captured_at,
            revision,
            (AUTO_TEMP_PREFIX, draft_fields),
        )?;
        if let Err(error) = self.trim(AUTO_RETAIN, Some(&path)) {
            return Err(format!(
                "Automatic recovery published but retention cleanup failed: {error}"
            ));
        }
        Ok(summary)
    }

    fn list(&self) -> Result<AutoRecoveryList> {
        let mut snapshots = Vec::new();
        let mut warnings = Vec::new();
        let entries = self.entries()?;
        if entries.len() > AUTO_RETAIN {
            warnings.push("Interrupted recovery retention cleanup; older snapshots will be removed on the next checkpoint.".into());
        }
        // A crash immediately after publication can leave one extra file.
        // Inspect that sixth candidate if necessary to avoid a corrupt recent
        // file hiding an older valid snapshot, without an unbounded scan.
        for (_, path) in entries.into_iter().take(AUTO_RETAIN + 1) {
            if snapshots.len() == AUTO_RETAIN {
                break;
            }
            match inspect(&path) {
                Ok(summary) => snapshots.push(summary),
                Err(_) => warnings.push(format!("Could not verify automatic recovery snapshot {}; it was not offered for restore.", path.file_name().unwrap_or_default().to_string_lossy())),
            }
        }
        Ok(AutoRecoveryList {
            snapshots,
            warnings,
        })
    }
}

pub(super) fn auto_checkpoint(
    campaign: &Campaign,
    workspace: &native_workspace::State,
    source: Option<(&Path, &Campaign)>,
    captured_at: &str,
    revision: u64,
    draft_fields: &[(String, String)],
) -> Result<RecoverySummary> {
    AutoStore::open(&auto_root()?)?.checkpoint(
        campaign,
        workspace,
        source,
        captured_at,
        revision,
        draft_fields,
    )
}

pub(super) fn auto_list() -> Result<AutoRecoveryList> {
    AutoStore::open(&auto_root()?)?.list()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn campaign() -> Campaign {
        serde_json::from_value(json!({
            "format":"ttrpg-campaign","schemaVersion":1,"id":"recovery-fixture","name":"Recovery",
            "createdAt":"2026-01-01","updatedAt":"2026-01-01","npcs":[{"id":"npc","name":"Draft","notes":[
              {"type":"p","children":[{"text":"Private recovery note"}]},
              {"type":"img","url":"data:image/png;base64,aW1hZ2U=","children":[{"text":""}]}
            ]}],
            "workspace":null,"section":null,"sidebar":{"width":256,"open":true}
        })).unwrap()
    }

    #[test]
    fn private_automatic_store_bounds_retention_and_isolates_corruption() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("private");
        let store = AutoStore::open(&root).unwrap();
        assert!(
            AutoStore::open(&root).is_err(),
            "concurrent writer must fail safely"
        );
        let unrelated = root.join("explicit.campaign-recovery.json");
        fs::write(&unrelated, "unrelated").unwrap();
        let stale = root.join(format!("{AUTO_TEMP_PREFIX}ABC123"));
        let explicit_temp = root.join(".campaign-recovery-ABC123");
        fs::write(&stale, "abandoned").unwrap();
        fs::write(&explicit_temp, "explicit writer").unwrap();
        let mut campaign = campaign();
        let workspace = native_workspace::State::default();
        for revision in 1..=7 {
            campaign.name = format!("Revision {revision}");
            store
                .checkpoint(&campaign, &workspace, None, "2026-01-01", revision, &[])
                .unwrap();
        }
        assert!(!stale.exists());
        assert!(explicit_temp.exists());
        assert_eq!(fs::read(&unrelated).unwrap(), b"unrelated");
        let listed = store.list().unwrap();
        assert_eq!(listed.snapshots.len(), AUTO_RETAIN);
        assert!(listed.warnings.is_empty());
        let last = listed
            .snapshots
            .iter()
            .find(|summary| summary.captured_revision == 7)
            .unwrap();
        assert_eq!(restore(&last.path).unwrap().campaign.name, "Revision 7");
        fs::write(&last.path, "corrupt").unwrap();
        let listed = store.list().unwrap();
        assert_eq!(listed.snapshots.len(), AUTO_RETAIN - 1);
        assert_eq!(listed.warnings.len(), 1);
        assert_eq!(store.entries().unwrap().len(), AUTO_RETAIN);
        // Simulate publication succeeding just before an abrupt exit prevented
        // retention cleanup. The older sixth file remains an eligible fallback.
        let older = root.join(format!("{AUTO_PREFIX}{}{SUFFIX}", uuid::Uuid::new_v4()));
        checkpoint_with_prefix(
            &older,
            &campaign,
            &workspace,
            None,
            "2026-01-01",
            0,
            (AUTO_TEMP_PREFIX, &[]),
        )
        .unwrap();
        fs::OpenOptions::new()
            .write(true)
            .open(&older)
            .unwrap()
            .set_times(
                fs::FileTimes::new()
                    .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1)),
            )
            .unwrap();
        let listed = store.list().unwrap();
        assert_eq!(listed.snapshots.len(), AUTO_RETAIN);
        // The verified summary always contains the canonical file path; a
        // temporary directory on macOS can be reached via /var and /private/var.
        let older = older.canonicalize().unwrap();
        assert!(listed
            .snapshots
            .iter()
            .any(|snapshot| snapshot.path == older));
        assert_eq!(listed.warnings.len(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn private_automatic_store_rejects_unsafe_directory_and_leaves_foreign_links() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let temp = tempfile::tempdir().unwrap();
        let public = temp.path().join("public");
        fs::create_dir(&public).unwrap();
        fs::set_permissions(&public, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(AutoStore::open(&public).is_err());
        let linked = temp.path().join("linked");
        symlink(&public, &linked).unwrap();
        assert!(AutoStore::open(&linked).is_err());
        let package = temp.path().join("outside.campaign");
        fs::create_dir(&package).unwrap();
        let bad = package.join("new-parent/private");
        assert!(AutoStore::open(&bad).is_err());
        assert!(!package.join("new-parent").exists());
        // Opening a .campaign symlink may canonicalize into a folder with
        // no identifying suffix. Its database still marks it as a package.
        let canonical_package = temp.path().join("canonical-package");
        fs::create_dir(&canonical_package).unwrap();
        fs::write(canonical_package.join("campaign.sqlite"), "fixture").unwrap();
        assert!(AutoStore::open(&canonical_package.join("new-parent/private")).is_err());
        assert!(!canonical_package.join("new-parent").exists());
        let root = temp.path().join("private");
        let store = AutoStore::open(&root).unwrap();
        assert_eq!(
            fs::metadata(&root).unwrap().permissions().mode() & 0o777,
            0o700
        );
        let target = temp.path().join("target");
        fs::write(&target, "keep me").unwrap();
        let link = root.join(format!("{AUTO_PREFIX}{}{SUFFIX}", uuid::Uuid::new_v4()));
        symlink(&target, &link).unwrap();
        assert!(store.list().unwrap().snapshots.is_empty());
        store
            .checkpoint(
                &campaign(),
                &native_workspace::State::default(),
                None,
                "2026-01-01",
                1,
                &[],
            )
            .unwrap();
        assert!(link.is_symlink());
        assert_eq!(fs::read(&target).unwrap(), b"keep me");
    }

    #[test]
    fn legacy_recovery_rejects_explicit_empty_or_null_draft_fields() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("legacy.campaign-recovery.json");
        checkpoint(
            &path,
            &campaign(),
            &native_workspace::State::default(),
            None,
            "2026-01-01",
            1,
        )
        .unwrap();
        let original = fs::read(&path).unwrap();
        for injected in [json!([]), Value::Null] {
            let mut raw: Value = serde_json::from_slice(&original).unwrap();
            raw["data"]["draftFields"] = injected;
            fs::write(&path, serde_json::to_vec(&raw).unwrap()).unwrap();
            assert!(restore(&path).is_err());
        }
        fs::write(&path, original).unwrap();
        assert!(restore(&path).is_ok());
    }

    #[test]
    fn immutable_unsaved_snapshot_roundtrips_without_source() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("draft.campaign-recovery.json");
        let working = campaign();
        let workspace = native_workspace::State::default();
        let summary = checkpoint(&path, &working, &workspace, None, "2026-01-01", 7).unwrap();
        assert_eq!(summary.campaign_id, "recovery-fixture");
        assert_eq!(summary.captured_revision, 7);
        assert!(summary.source.is_none());
        let raw = fs::read(&path).unwrap();
        assert!(checkpoint(&path, &working, &workspace, None, "2026-01-01", 8).is_err());
        assert_eq!(fs::read(&path).unwrap(), raw);
        let restored = restore(&path).unwrap();
        assert_eq!(restored.summary, summary);
        assert_eq!(
            serde_json::to_value(restored.campaign).unwrap(),
            serde_json::to_value(working).unwrap()
        );
        assert_eq!(restored.workspace, workspace);
        assert_eq!(inspect(&path).unwrap(), summary);
    }

    #[test]
    fn recovery_v1_digest_and_gm_workspace_omit_independent_presenter_sidebar() {
        let temp = tempfile::tempdir().unwrap();
        let old = temp.path().join("old.campaign-recovery.json");
        let new = temp.path().join("new.campaign-recovery.json");
        let mut workspace = native_workspace::State::default();
        workspace
            .apply(
                native_workspace::Action::SetSidebar {
                    open: false,
                    width: 305.5,
                },
                |_| true,
            )
            .unwrap();
        let gm = workspace.clone();
        let original = checkpoint(&old, &campaign(), &gm, None, "2026-01-01", 7).unwrap();
        workspace
            .apply(
                native_workspace::Action::SetPresenterSidebar {
                    open: false,
                    width: 333.25,
                },
                |_| true,
            )
            .unwrap();
        let changed = checkpoint(&new, &campaign(), &workspace, None, "2026-01-01", 7).unwrap();
        assert_eq!(original.integrity_sha256(), changed.integrity_sha256());
        assert_eq!(fs::read(&old).unwrap(), fs::read(&new).unwrap());
        let raw: Value = serde_json::from_slice(&fs::read(&new).unwrap()).unwrap();
        assert_eq!(raw["data"]["version"], 1);
        assert!(raw["data"]["workspace"].get("presenterSidebar").is_none());
        assert_eq!(restore(&new).unwrap().workspace, gm);
        assert!(workspace.has_presenter_sidebar_preference());
        // Even a default-valued field is an unsupported v1 raw field. Do not
        // canonicalize it away and accept the original digest.
        let mut injected = raw;
        injected["data"]["workspace"]["presenterSidebar"] = json!({"open":true,"width":256.0});
        let invalid = temp.path().join("invalid.campaign-recovery.json");
        fs::write(&invalid, serde_json::to_vec(&injected).unwrap()).unwrap();
        assert!(restore(&invalid).is_err());
    }
    #[test]
    fn managed_images_are_inlined_and_source_is_never_needed_for_restore() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source.campaign");
        fs::create_dir(&source).unwrap();
        let original = campaign();
        let mut document = serde_json::to_value(&original).unwrap();
        assets::transform_images(&mut document, &source, true).unwrap();
        let mut working: Campaign = serde_json::from_value(document).unwrap();
        working.npcs[0].name = "Accepted draft".into();
        let path = temp.path().join("draft.campaign-recovery.json");
        let workspace = native_workspace::State::default();
        let summary = checkpoint(
            &path,
            &working,
            &workspace,
            Some((&source, &original)),
            "2026-01-01",
            9,
        )
        .unwrap();
        assert_eq!(
            summary.source.as_ref().unwrap().saved_authoring_sha256,
            saved_authoring_digest(&original).unwrap()
        );
        let stored = serde_json::to_value(&working).unwrap()["npcs"][0]["notes"][1]["url"].clone();
        assert!(stored.as_str().unwrap().starts_with("assets/"));
        fs::remove_dir_all(&source).unwrap(); // disposable synthetic fixture only
        let restored = restore(&path).unwrap();
        assert_eq!(restored.campaign.npcs[0].name, "Accepted draft");
        assert_eq!(
            restored.campaign.npcs[0].notes[1]["url"],
            "data:image/png;base64,aW1hZ2U="
        );
    }

    #[test]
    fn malformed_integrity_and_external_references_fail_closed() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("draft.campaign-recovery.json");
        checkpoint(
            &path,
            &campaign(),
            &native_workspace::State::default(),
            None,
            "2026-01-01",
            1,
        )
        .unwrap();
        let mut raw: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        raw["data"]["campaign"]["name"] = json!("tampered");
        fs::write(&path, serde_json::to_vec(&raw).unwrap()).unwrap();
        assert!(restore(&path).err().unwrap().contains("digest mismatch"));
        raw["data"]["campaign"]["npcs"][0]["notes"][1]["url"] =
            json!("https://example.invalid/image.png");
        raw["integritySha256"] = json!(canonical_sha256(&raw["data"]).unwrap());
        fs::write(&path, serde_json::to_vec(&raw).unwrap()).unwrap();
        assert!(restore(&path).is_err());
    }

    #[test]
    fn missing_assets_and_package_destinations_never_publish() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source.campaign");
        fs::create_dir(&source).unwrap();
        let mut working = campaign();
        working.npcs[0].notes[1]["url"] = json!(format!("assets/{}.png", "0".repeat(64)));
        let workspace = native_workspace::State::default();
        let path = temp.path().join("missing.campaign-recovery.json");
        assert!(checkpoint(
            &path,
            &working,
            &workspace,
            Some((&source, &campaign())),
            "2026-01-01",
            1
        )
        .is_err());
        assert!(!path.exists());
        assert!(checkpoint(
            &source.join("inside.campaign-recovery.json"),
            &campaign(),
            &workspace,
            None,
            "2026-01-01",
            1
        )
        .is_err());
        assert!(!source.join("inside.campaign-recovery.json").exists());
        assert!(checkpoint(&path, &working, &workspace, None, "2026-01-01", 1).is_err());
        assert!(!path.exists());
    }

    #[test]
    fn a_competing_destination_is_never_replaced_and_large_input_rejects_before_read() {
        let temp = tempfile::tempdir().unwrap();
        let requested = temp.path().join("draft.campaign-recovery.json");
        let destination = destination(&requested, None).unwrap();
        let mut candidate = tempfile::NamedTempFile::new_in(temp.path()).unwrap();
        candidate.write_all(b"verified candidate fixture").unwrap();
        fs::write(&requested, b"competing file").unwrap();
        assert!(publish_verified(candidate.path(), &destination).is_err());
        assert_eq!(fs::read(&destination).unwrap(), b"competing file");
        assert_eq!(
            fs::read(candidate.path()).unwrap(),
            b"verified candidate fixture"
        );
        let large = temp.path().join("large.campaign-recovery.json");
        fs::File::create(&large)
            .unwrap()
            .set_len(MAX_RECOVERY_BYTES as u64 + 1)
            .unwrap();
        assert!(restore(&large).err().unwrap().contains("112 MiB"));
    }

    #[cfg(unix)]
    #[test]
    fn symlink_destination_and_source_escape_are_rejected() {
        use std::os::unix::fs::symlink;
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("missing-target");
        let requested = temp.path().join("draft.campaign-recovery.json");
        symlink(&target, &requested).unwrap();
        assert!(destination(&requested, None).is_err());
        assert!(!target.exists());

        let source = temp.path().join("source.campaign");
        fs::create_dir(&source).unwrap();
        fs::create_dir(source.join("assets")).unwrap();
        let bytes = b"image";
        let path = format!("assets/{:x}.png", Sha256::digest(bytes));
        fs::write(&target, bytes).unwrap();
        symlink(&target, source.join(&path)).unwrap();
        assert!(inline_managed_image(&path, &source, MAX_IMAGE_URL_BYTES).is_err());
    }
}
