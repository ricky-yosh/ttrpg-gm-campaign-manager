//! Private same-filesystem staging for first saves and campaign copies.
//! A copy's caller keeps the source package's writer lock through publication.

use super::assets;
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::{Builder, NamedTempFile, TempDir};

type Result<T> = std::result::Result<T, String>;

/// A temporary package on the destination filesystem. The destination is
/// untouched until the caller has verified the staged database and all assets.
pub(super) struct CopyDestination {
    // The parent guard removes incomplete copies on all error paths.
    _temporary: TempDir,
    staging: PathBuf,
    destination: PathBuf,
}

impl CopyDestination {
    pub(super) fn prepare(source: &Path, requested: &Path) -> Result<Self> {
        Self::prepare_destination(requested, Some(source))
    }

    /// First-save staging is initially absent so the storage creator can
    /// initialize it without accepting any preexisting package.
    pub(super) fn prepare_initial(requested: &Path) -> Result<Self> {
        Self::prepare_destination(requested, None)
    }

    fn prepare_destination(requested: &Path, source: Option<&Path>) -> Result<Self> {
        if requested.extension().and_then(|value| value.to_str()) != Some("campaign") {
            return Err("Choose a new folder ending in .campaign.".into());
        }
        let name = requested
            .file_name()
            .ok_or("Choose a campaign folder name.")?;
        let parent = requested
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .canonicalize()
            .map_err(|error| error.to_string())?;
        if !parent.is_dir() {
            return Err("The destination parent must be an existing folder.".into());
        }
        if let Some(source) = source {
            let source = source.canonicalize().map_err(|error| error.to_string())?;
            if parent.starts_with(&source) {
                return Err("A campaign copy cannot be placed inside the source package.".into());
            }
        }
        let destination = parent.join(name);
        if destination.to_str().is_none() {
            return Err("Campaign destination path must be UTF-8.".into());
        }
        // Unlike Path::exists, this also detects a dangling destination symlink.
        match fs::symlink_metadata(&destination) {
            Ok(_) => return Err("The campaign destination already exists.".into()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }

        let temporary = Builder::new()
            .prefix(if source.is_some() {
                ".campaign-copy-"
            } else {
                ".campaign-initial-"
            })
            .tempdir_in(parent)
            .map_err(|error| error.to_string())?;
        let staging = temporary.path().join("staging.campaign");
        if source.is_some() {
            // VACUUM INTO requires an existing parent for its output file.
            fs::create_dir(&staging).map_err(|error| error.to_string())?;
        }
        Ok(Self {
            _temporary: temporary,
            staging,
            destination,
        })
    }

    pub(super) fn staging_package(&self) -> &Path {
        &self.staging
    }

    pub(super) fn destination(&self) -> &Path {
        &self.destination
    }

    /// Turso 0.8's VACUUM INTO accepts quoted identifiers in addition to
    /// string literals. Use a double-quoted identifier: that parser branch
    /// decodes doubled quotes, while its string-literal path branch does not.
    /// This handles spaces, apostrophes and double quotes in parent folders.
    pub(super) fn database_copy_statement(&self) -> Result<String> {
        let path = self.staging.join("campaign.sqlite");
        let path = path.to_str().ok_or("Campaign copy path must be UTF-8.")?;
        if path.contains('\0') {
            return Err("Campaign copy path contains a null character.".into());
        }
        Ok(format!("VACUUM INTO \"{}\"", path.replace('"', "\"\"")))
    }

    /// Publish the verified package with a no-replace rename. The caller must
    /// release all database/lock handles for the staged package first.
    pub(super) fn publish(self) -> Result<PathBuf> {
        rename_no_replace(&self.staging, &self.destination).map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                "The campaign destination already exists.".to_owned()
            } else {
                error.to_string()
            }
        })?;
        Ok(self.destination)
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn rename_no_replace(source: &Path, destination: &Path) -> io::Result<()> {
    use rustix::fs::{renameat_with, RenameFlags, CWD};
    renameat_with(CWD, source, CWD, destination, RenameFlags::NOREPLACE).map_err(io::Error::from)
}

#[cfg(windows)]
fn rename_no_replace(source: &Path, destination: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;

    fn wide_path(path: &Path) -> io::Result<Vec<u16>> {
        let mut wide: Vec<_> = path.as_os_str().encode_wide().collect();
        if wide.contains(&0) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Path contains a null character.",
            ));
        }
        wide.push(0);
        Ok(wide)
    }

    let source = wide_path(source)?;
    let destination = wide_path(destination)?;
    // SAFETY: both vectors are valid, null-terminated wide strings and live
    // throughout the call. No replacement or cross-volume copy flags are set.
    if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0) } != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn rename_no_replace(_source: &Path, _destination: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Atomic no-replace directory rename is unavailable on this platform.",
    ))
}

/// Assets referenced by raw database JSON documents, including images in
/// fields tolerated but discarded by typed legacy record deserialization.
/// Retain only the deduplicated URLs rather than all parsed documents.
#[derive(Default)]
pub(super) struct AssetReferences {
    urls: BTreeSet<String>,
}

impl AssetReferences {
    pub(super) fn collect(&mut self, node: &Value) -> Result<()> {
        // Match the canonical image traversal used during save/open, but
        // examine every raw field, not a reserialized typed record.
        match node {
            Value::Object(object) => {
                if object.get("type").and_then(Value::as_str) == Some("img") {
                    let url = object
                        .get("url")
                        .and_then(Value::as_str)
                        .ok_or("Image has no URL.")?;
                    if !self.urls.contains(url) {
                        self.urls.insert(url.to_owned());
                    }
                }
                for child in object.values() {
                    self.collect(child)?;
                }
            }
            Value::Array(array) => {
                for child in array {
                    self.collect(child)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Copy and verify each referenced asset. Unreferenced files stay in the
    /// original package. Check the destination hash explicitly since a
    /// normal typed campaign reopen may omit tolerated legacy fields.
    pub(super) fn copy_into(&self, source: &Path, staging: &Path) -> Result<usize> {
        let destination_assets = assets::prepare_asset_directory(staging)?;
        for url in &self.urls {
            // This helper validates the relative path, supported extension,
            // package containment and content hash before providing any bytes.
            let data = assets::read_image_data_url(url, source)?;
            let (bytes, _) = assets::decode_image_data_url(&data)?;
            let filename = url
                .strip_prefix("assets/")
                .ok_or("Invalid campaign asset URL.")?;
            let mut temporary =
                NamedTempFile::new_in(&destination_assets).map_err(|error| error.to_string())?;
            temporary
                .write_all(&bytes)
                .map_err(|error| error.to_string())?;
            temporary
                .as_file()
                .sync_all()
                .map_err(|error| error.to_string())?;
            temporary
                .persist_noclobber(destination_assets.join(filename))
                .map_err(|error| error.to_string())?;
            assets::read_image_data_url(url, staging)?;
        }
        Ok(self.urls.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sha2::{Digest, Sha256};

    fn test_source(root: &Path) -> PathBuf {
        let source = root.join("source.campaign");
        fs::create_dir(&source).unwrap();
        fs::create_dir(source.join("assets")).unwrap();
        source
    }

    fn fixture_asset(source: &Path, content: &[u8]) -> String {
        let url = format!("assets/{:x}.png", Sha256::digest(content));
        fs::write(source.join(&url), content).unwrap();
        url
    }

    fn copy_referenced_assets(
        source: &Path,
        staging: &Path,
        documents: &[&Value],
    ) -> Result<usize> {
        let mut references = AssetReferences::default();
        for document in documents {
            references.collect(document)?;
        }
        references.copy_into(source, staging)
    }

    #[test]
    fn partial_staging_is_cleaned_and_destination_never_replaced() {
        let root = tempfile::tempdir().unwrap();
        let source = test_source(root.path());
        let destination = root.path().join("copy.campaign");
        let staging_parent = {
            let copy = CopyDestination::prepare(&source, &destination).unwrap();
            let staging = copy.staging_package();
            fs::write(staging.join("partial"), "partial copy").unwrap();
            assert!(!destination.exists());
            staging.parent().unwrap().to_owned()
        };
        assert!(!staging_parent.exists());
        assert!(!destination.exists());

        let copy = CopyDestination::prepare(&source, &destination).unwrap();
        fs::write(
            copy.staging_package().join("campaign.sqlite"),
            "verified fixture",
        )
        .unwrap();
        // Even an empty destination may not be replaced if created after the
        // initial validation but before publication.
        fs::create_dir(&destination).unwrap();
        assert!(copy.publish().is_err());
        assert!(destination.is_dir());
        assert_eq!(fs::read_dir(&destination).unwrap().count(), 0);
        assert!(CopyDestination::prepare(&source, &destination).is_err());
        assert!(CopyDestination::prepare(&source, &source).is_err());
        assert!(CopyDestination::prepare(&source, &source.join("nested.campaign")).is_err());
        assert!(
            CopyDestination::prepare(&source, &root.path().join("missing/copy.campaign")).is_err()
        );
        assert!(CopyDestination::prepare(&source, &root.path().join("not-a-package")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_dangling_destination_symlink() {
        let root = tempfile::tempdir().unwrap();
        let source = test_source(root.path());
        let destination = root.path().join("copy.campaign");
        std::os::unix::fs::symlink(root.path().join("missing"), &destination).unwrap();
        assert!(CopyDestination::prepare(&source, &destination).is_err());
        assert!(destination.is_symlink());
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn publishes_only_verified_referenced_assets_and_deduplicates() {
        let root = tempfile::tempdir().unwrap();
        let source = test_source(root.path());
        let first = fixture_asset(&source, b"first image fixture");
        let checkpoint_only = fixture_asset(&source, b"checkpoint-only image");
        let orphan = fixture_asset(&source, b"orphan no longer referenced");
        fs::write(source.join(&orphan), b"corrupt orphan").unwrap();
        let record = json!({"notes":[{"children":[{"type":"img","url":first}]}]});
        let checkpoint = json!({
            "live":{"image":{"type":"img","url":checkpoint_only}},
            "next":{"image":{"type":"img","url":first}}
        });
        let destination = root.path().join("copy.campaign");
        let copy = CopyDestination::prepare(&source, &destination).unwrap();
        assert_eq!(
            copy_referenced_assets(&source, copy.staging_package(), &[&record, &checkpoint])
                .unwrap(),
            2
        );
        assert!(!destination.exists());
        let path = copy.publish().unwrap();
        assert_eq!(path, destination.canonicalize().unwrap());
        assert_eq!(fs::read(path.join(&first)).unwrap(), b"first image fixture");
        assert_eq!(
            fs::read(path.join(&checkpoint_only)).unwrap(),
            b"checkpoint-only image"
        );
        assert!(!path.join(&orphan).exists());
        assert_eq!(fs::read(source.join(&orphan)).unwrap(), b"corrupt orphan");
    }

    #[test]
    fn fails_on_missing_corrupt_or_external_referenced_asset() {
        let root = tempfile::tempdir().unwrap();
        let source = test_source(root.path());
        let url = fixture_asset(&source, b"expected contents");
        let destination = root.path().join("copy.campaign");
        let record = json!({"type":"img","url":url});
        fs::write(source.join(&url), b"unexpected contents").unwrap();
        for reference in [
            record.clone(),
            json!({"type":"img","url":"https://example.invalid/hidden.png"}),
            json!({"type":"img"}),
            json!({"type":"img","url":format!("assets/{}.png", "0".repeat(64))}),
        ] {
            let copy = CopyDestination::prepare(&source, &destination).unwrap();
            assert!(
                copy_referenced_assets(&source, copy.staging_package(), &[&reference]).is_err()
            );
            assert!(!destination.exists());
        }
    }

    #[tokio::test]
    async fn vacuum_quoted_path_preserves_committed_rows_and_version() {
        let root = tempfile::tempdir().unwrap();
        let source = test_source(root.path());
        #[cfg(unix)]
        let parent = root.path().join("GM's \"quoted\" backups");
        #[cfg(not(unix))]
        let parent = root.path().join("GM's backups");
        fs::create_dir(&parent).unwrap();
        let destination = parent.join("copy.campaign");
        let source_path = source.join("campaign.sqlite");
        let database = turso::Builder::new_local(source_path.to_str().unwrap())
            .build()
            .await
            .unwrap();
        let connection = database.connect().unwrap();
        connection
            .execute("CREATE TABLE fixture (value TEXT NOT NULL)", ())
            .await
            .unwrap();
        connection
            .execute("INSERT INTO fixture VALUES ('committed')", ())
            .await
            .unwrap();
        connection
            .execute("PRAGMA user_version = 10", ())
            .await
            .unwrap();

        let copy = CopyDestination::prepare(&source, &destination).unwrap();
        connection
            .execute(copy.database_copy_statement().unwrap(), ())
            .await
            .unwrap();
        let copied_path = copy.staging_package().join("campaign.sqlite");
        assert!(copied_path.is_file());
        let copied_db = turso::Builder::new_local(copied_path.to_str().unwrap())
            .build()
            .await
            .unwrap();
        let copied = copied_db.connect().unwrap();
        assert_eq!(
            copied
                .query("SELECT value FROM fixture", ())
                .await
                .unwrap()
                .next()
                .await
                .unwrap()
                .unwrap()
                .get::<String>(0)
                .unwrap(),
            "committed"
        );
        assert_eq!(
            copied
                .query("PRAGMA user_version", ())
                .await
                .unwrap()
                .next()
                .await
                .unwrap()
                .unwrap()
                .get::<i64>(0)
                .unwrap(),
            10
        );
    }
}
