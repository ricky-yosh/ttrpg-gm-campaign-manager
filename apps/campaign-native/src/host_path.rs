//! Resolve the installed app's exact sibling host without ambient overrides.
use std::{
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
};

/// Recognize the executable layout produced by the macOS engineering stager.
/// Keep this a pure path test so the installed-bundle rule is testable on Linux.
pub(crate) fn in_macos_bundle(executable: &Path) -> bool {
    executable.parent().is_some_and(|macos| {
        macos
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case(OsStr::new("MacOS")))
            && macos.parent().is_some_and(|contents| {
                contents
                    .file_name()
                    .is_some_and(|name| name.eq_ignore_ascii_case(OsStr::new("Contents")))
                    && contents.parent().is_some_and(|bundle| {
                        bundle
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case(OsStr::new("app")))
                    })
            })
    })
}

pub(crate) fn resolve_host_path(
    current_exe: Option<&Path>,
    override_path: Option<OsString>,
    fallback: PathBuf,
    executable: &str,
    is_file: impl Fn(&Path) -> bool,
) -> Result<PathBuf, String> {
    if let Some(gui) = current_exe.filter(|path| in_macos_bundle(path)) {
        let sibling = gui.with_file_name(executable);
        return if is_file(&sibling) {
            Ok(sibling)
        } else {
            Err("The app bundle is missing its campaign host. Restore the original app bundle or rebuild it.".to_owned())
        };
    }
    // Unbundled development and existing Linux test journeys retain their
    // explicit override and historical checkout behavior.
    Ok(override_path
        .map(PathBuf::from)
        .or_else(|| {
            let sibling = current_exe?.with_file_name(executable);
            is_file(&sibling).then_some(sibling)
        })
        .unwrap_or(fallback))
}

pub(crate) fn is_host_file(path: &Path, installed_bundle: bool) -> bool {
    if installed_bundle {
        path.symlink_metadata()
            .is_ok_and(|metadata| metadata.file_type().is_file())
    } else {
        path.is_file()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn installed_bundle_uses_only_its_own_sibling_host() {
        let gui = Path::new("/Applications/Campaign GM.app/Contents/MacOS/campaign-native");
        assert!(in_macos_bundle(Path::new(
            "/Applications/Campaign GM.APP/contents/macos/campaign-native"
        )));
        let host = gui.with_file_name("campaign");
        let fallback = PathBuf::from("/checkout/target/debug/campaign");
        let override_path = OsString::from("/some/other/campaign");
        assert_eq!(
            resolve_host_path(
                Some(gui),
                Some(override_path.clone()),
                fallback.clone(),
                "campaign",
                |path| path == host
            )
            .unwrap(),
            host
        );
        assert!(
            resolve_host_path(
                Some(gui),
                Some(override_path),
                fallback.clone(),
                "campaign",
                |path| path == fallback
            )
            .is_err()
        );
    }

    #[test]
    fn unbundled_host_resolution_preserves_development_precedence() {
        let gui = Path::new("/checkout/target/release/campaign-native");
        let sibling = gui.with_file_name("campaign");
        let fallback = PathBuf::from("/checkout/target/debug/campaign");
        let override_path = PathBuf::from("/test/explicit/campaign");
        assert_eq!(
            resolve_host_path(
                Some(gui),
                Some(override_path.clone().into_os_string()),
                fallback.clone(),
                "campaign",
                |_| true
            )
            .unwrap(),
            override_path
        );
        assert_eq!(
            resolve_host_path(Some(gui), None, fallback.clone(), "campaign", |path| path
                == sibling)
            .unwrap(),
            sibling
        );
        assert_eq!(
            resolve_host_path(Some(gui), None, fallback.clone(), "campaign", |_| false).unwrap(),
            fallback
        );
        assert_eq!(
            resolve_host_path(None, None, fallback.clone(), "campaign", |_| false).unwrap(),
            fallback
        );
    }

    #[cfg(unix)]
    #[test]
    fn installed_host_rejects_symlink_but_unbundled_retains_old_behavior() {
        use std::{fs, os::unix::fs::symlink};
        let directory = std::env::temp_dir().join(format!(
            "campaign-sibling-path-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let regular = directory.join("regular");
        let link = directory.join("link");
        fs::write(&regular, b"test fixture").unwrap();
        symlink(&regular, &link).unwrap();
        assert!(is_host_file(&regular, true));
        assert!(!is_host_file(&link, true));
        assert!(is_host_file(&link, false));
        assert!(!is_host_file(&directory, true));
        fs::remove_dir_all(directory).unwrap();
    }
}
