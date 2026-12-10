//! Literal launch-argument or native document-open candidate only. This is
//! not an Open command, MIME association, URI resolver, file read or campaign switch.
//! The native adapter may prefill its existing Open path before startup;
//! the user's later explicit Open runs all normal worker/package/draft guards.
use std::{
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
};
const MAX_PATH_BYTES: usize = 32768;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Candidate {
    path: PathBuf,
}
impl Candidate {
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
    pub(crate) fn text(&self) -> &str {
        self.path()
            .to_str()
            .expect("validated literal UTF-8 candidate")
    }
}

/// Separate the application's literal path grammar from explicitly enabled
/// developer tooling. The adapter supplies the pinned Rune flag matcher;
/// ordinary release builds expose no enabled flags.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Invocation {
    Application(Option<Candidate>),
    Tooling(Vec<String>),
}

pub(crate) fn route(
    args: &[OsString],
    cwd: Option<&Path>,
    recognizes_tooling: impl Fn(&str) -> bool,
) -> Result<Invocation, String> {
    if args
        .first()
        .and_then(|arg| arg.to_str())
        .is_some_and(recognizes_tooling)
    {
        let tooling = args
            .iter()
            .cloned()
            .map(|arg| {
                arg.into_string()
                    .map_err(|_| "Developer tooling arguments must be valid UTF-8.".to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(Invocation::Tooling(tooling));
    }
    parse(args, cwd, false).map(Invocation::Application)
}

fn valid_literal(path: &Path) -> Result<&str, String> {
    let text = path
        .to_str()
        .ok_or("The campaign launch path must be valid UTF-8.")?;
    if text.trim().is_empty() || text.len() > MAX_PATH_BYTES || text.chars().any(char::is_control) {
        return Err(
            "The campaign launch path is empty, too long, or contains control characters.".into(),
        );
    }
    Ok(text)
}
fn leading_uri_scheme(text: &str) -> bool {
    // File associations supply a local filename (%f), not a URL or URI.
    // Ambiguous leading scheme: values can be made explicit local paths via
    // ./ or an absolute folder; never percent-decode or fetch anything.
    text.split_once(':').is_some_and(|(scheme, _)| {
        let mut bytes = scheme.bytes();
        bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
            && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    })
}
/// Rune has already delivered local native file paths, not URI strings.
/// Never choose a first/last file from a multi-document request. No filesystem
/// access or canonicalization occurs here; the normal explicit Open validates
/// actual package identity and ownership.
pub(crate) fn parse_document_batch(paths: &[PathBuf]) -> Result<Candidate, String> {
    let [path] = paths else {
        return Err("Choose exactly one .campaign folder using Open.".into());
    };
    valid_literal(path)?;
    if !path.is_absolute() {
        return Err("System document Open must supply an absolute local folder path.".into());
    }
    parse(&[path.as_os_str().to_owned()], None, false)?
        .ok_or_else(|| "System document Open supplied no folder.".into())
}

/// Parse argv[1..] with exact optional single-path grammar.
///
/// The development_tooling argument is set ONLY by the adapter for a recognized Rune
/// developer invocation (including real-window tooling). Do not feed
/// positional tools' script or output filenames into campaign launch.
/// In ordinary release runs this is false. Relative paths are joined to
/// the invoking process's known absolute cwd without canonicalization.
/// No filesystem checks are performed here.
pub(crate) fn parse(
    args: &[OsString],
    cwd: Option<&Path>,
    development_tooling: bool,
) -> Result<Option<Candidate>, String> {
    if development_tooling {
        return Ok(None);
    }
    let raw=match args{
        []=>return Ok(None),
        [arg] if !arg.to_str().is_some_and(|v|v.starts_with('-'))=>arg,
        [flag,path] if flag==OsStr::new("--open")=>path,
        _=>return Err("Launch accepts one campaign folder: campaign-native [PACKAGE.campaign] or --open PACKAGE.campaign.".into())
    };
    let input = Path::new(raw);
    let literal = valid_literal(input)?;
    if leading_uri_scheme(literal) {
        return Err(
            "Choose a local .campaign folder; URLs and file URIs are not launch paths.".into(),
        );
    }
    if input.extension() != Some(OsStr::new("campaign")) || input.file_name().is_none() {
        return Err("Choose the .campaign folder itself, not a file inside it.".into());
    }
    let path = if input.is_absolute() {
        input.to_path_buf()
    } else {
        let cwd=cwd.filter(|p|p.is_absolute()).ok_or("Cannot resolve a relative campaign launch path without the caller's working directory.")?;
        valid_literal(cwd)?;
        cwd.join(input)
    };
    valid_literal(&path)?;
    Ok(Some(Candidate { path }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }
    #[test]
    fn native_document_batches_require_one_exact_absolute_literal() {
        let literal = PathBuf::from("/tmp/exact 旅 % ' .campaign");
        assert_eq!(
            parse_document_batch(std::slice::from_ref(&literal))
                .unwrap()
                .path(),
            literal
        );
        assert!(parse_document_batch(&[]).is_err());
        // Even duplicate paths represent multiple selections; don't choose one.
        assert!(parse_document_batch(&[literal.clone(), literal.clone()]).is_err());
        for invalid in [
            "relative.campaign",
            "file:///tmp/a.campaign",
            "https://example.com/a.campaign",
            "/tmp/a.campaign/campaign.sqlite",
            "/tmp/a.CAMPAIGN",
            "/tmp/a\n.campaign",
        ] {
            assert!(
                parse_document_batch(&[invalid.into()]).is_err(),
                "{invalid:?}"
            );
        }
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            let non_utf8 = PathBuf::from(OsString::from_vec(b"/tmp/\xff.campaign".to_vec()));
            assert!(parse_document_batch(&[non_utf8]).is_err());
        }
    }

    #[test]
    fn optional_exact_literal_and_relative_cwd_no_normalization() {
        assert_eq!(parse(&[], None, false).unwrap(), None);
        let literal = "/tmp/ 旅行 ; $ % ' \".campaign";
        let selected = parse(&args(&[literal]), None, false).unwrap().unwrap();
        assert_eq!(selected.text(), literal);
        assert_eq!(selected.path(), Path::new(literal));
        let relative = " ../exact  whitespace.campaign";
        let selected = parse(
            &args(&["--open", relative]),
            Some(Path::new("/caller/root")),
            false,
        )
        .unwrap()
        .unwrap();
        assert_eq!(selected.text(), format!("/caller/root/{relative}"));
        let selected = parse(
            &args(&["--open", "-leading.campaign"]),
            Some(Path::new("/caller")),
            false,
        )
        .unwrap()
        .unwrap();
        assert_eq!(selected.text(), "/caller/-leading.campaign");
    }
    #[test]
    fn rejects_multi_flags_wrong_suffix_database_uri_and_controls() {
        for values in [
            vec!["a.campaign", "b.campaign"],
            vec!["--open"],
            vec!["--open", "x.campaign", "extra"],
            vec!["--unknown"],
            vec!["--open=x.campaign"],
            vec!["-leading.campaign"],
            vec!["file:///tmp/x.campaign"],
            vec!["https://host/x.campaign"],
            vec!["ftp:x.campaign"],
            vec!["/tmp/x.campaign/campaign.sqlite"],
            vec!["/tmp/plain-folder"],
            vec!["/tmp/test.CAMPAIGN"],
            vec!["/tmp/.campaign"],
            vec!["/tmp/control\nname.campaign"],
            vec![" "],
        ] {
            assert!(
                parse(&args(&values), Some(Path::new("/caller")), false).is_err(),
                "{values:?}"
            );
        }
        assert!(parse(&args(&["relative.campaign"]), None, false).is_err());
        assert!(
            parse(
                &args(&["relative.campaign"]),
                Some(Path::new("relative-cwd")),
                false
            )
            .is_err()
        );
        let oversized = format!("/{}", "x".repeat(MAX_PATH_BYTES));
        assert!(parse(&args(&[&format!("{oversized}.campaign")]), None, false).is_err());
    }
    #[test]
    fn exact_first_enabled_tool_flag_routes_without_candidate_or_release_leakage() {
        let enabled = |arg: &str| matches!(arg, "--script" | "--window-script" | "--realtime");
        assert_eq!(
            route(
                &args(&["--script", "fixture.campaign", "--snap", "out.campaign"]),
                None,
                enabled
            )
            .unwrap(),
            Invocation::Tooling(vec![
                "--script".into(),
                "fixture.campaign".into(),
                "--snap".into(),
                "out.campaign".into()
            ])
        );
        assert!(matches!(
            route(
                &args(&["--window-script", "fixture.campaign"]),
                None,
                enabled
            )
            .unwrap(),
            Invocation::Tooling(_)
        ));
        let literal = route(
            &args(&["--open", "--script.campaign"]),
            Some(Path::new("/caller")),
            enabled,
        )
        .unwrap();
        assert!(
            matches!(literal,Invocation::Application(Some(candidate)) if candidate.text()=="/caller/--script.campaign")
        );
        assert!(
            route(
                &args(&["one.campaign", "--realtime"]),
                Some(Path::new("/caller")),
                enabled
            )
            .is_err()
        );
        assert!(route(&args(&["--script", "fixture.campaign"]), None, |_| false).is_err());
        assert!(matches!(
            route(&args(&["/tmp/exact.campaign"]), None, |_| false).unwrap(),
            Invocation::Application(Some(_))
        ));
    }

    #[test]
    fn tooling_arguments_are_never_campaign_candidates() {
        assert_eq!(
            parse(
                &args(&["--script", "a.campaign", "--snap", "b.campaign"]),
                None,
                true
            )
            .unwrap(),
            None
        );
        assert_eq!(
            parse(&args(&["--open", "/fixture.campaign"]), None, true).unwrap(),
            None
        );
        assert!(
            parse(
                &args(&["--script", "a.campaign", "--snap", "b.campaign"]),
                None,
                false
            )
            .is_err()
        );
    }
    #[cfg(unix)]
    #[test]
    fn non_utf8_is_rejected_without_lossy_path() {
        use std::os::unix::ffi::OsStringExt;
        let raw = OsString::from_vec(b"/tmp/bad-\xff.campaign".to_vec());
        assert!(parse(&[raw], None, false).is_err());
    }
}
