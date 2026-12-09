//! The update check: the nightly release carries a
//! small file with each binary's build number, and a higher number there than
//! this build's means a newer one is up. Only the nightly AppImage has a number
//! baked in, so a build from source never checks, and every
//! failure is silent: being offline mustn't cost the player anything.

const BASE: &str = "https://github.com/tanuki2k/eax-restore-linux/releases/download/nightly";
const RELEASES_PAGE: &str = "https://github.com/tanuki2k/eax-restore-linux/releases";

fn parse_build(text: &str) -> Option<u32> {
    text.trim().parse().ok()
}

/// The nightly's number, when it's newer than this build's.
fn newer(remote: Option<u32>, local: Option<u32>) -> Option<u32> {
    remote.filter(|r| local.is_some_and(|l| *r > l))
}

/// The release file that carries the GUI's build number.
const BUILD_FILE: &str = "eax-restore-linux-gui-x86_64.build";

/// This build's number, set when CI builds a release (`EAX_GUI_BUILD`).
pub fn local_build() -> Option<u32> {
    option_env!("EAX_GUI_BUILD").and_then(|v| v.trim().parse().ok())
}

/// What the window shows: the release's number, or for any other build the
/// commit count, marked so the two aren't taken for each other.
pub fn shown_build(release: Option<u32>, commits: Option<&str>) -> Option<String> {
    match release {
        Some(n) => Some(n.to_string()),
        None => commits.map(|c| format!("{c} (local)")),
    }
}

/// What the welcome dialog remembers a build by: a nightly by its number, any
/// other build by its version. Only the version can name a notes file, so a
/// numbered build carries none.
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Identity {
    pub key: String,
    pub label: String,
    pub version: Option<String>,
}

pub fn identity(build: Option<u32>, version: &str) -> Identity {
    match build {
        Some(n) => Identity {
            key: format!("build:{n}"),
            label: format!("Build {n}"),
            version: None,
        },
        None => Identity {
            key: format!("v:{version}"),
            label: format!("v{version}"),
            version: Some(version.to_string()),
        },
    }
}

/// The player has turned the check off, as for the script.
pub fn skipped(var: Option<&str>) -> bool {
    var.is_some_and(|v| matches!(v.to_lowercase().as_str(), "1" | "true" | "yes" | "y"))
}

/// The newer build number, if there is one. `get` fetches a URL's text.
pub fn check(local: Option<u32>, skip: bool, get: &dyn Fn(&str) -> Option<String>) -> Option<u32> {
    if skip || local.is_none() {
        return None;
    }
    let remote = get(&format!("{BASE}/{BUILD_FILE}")).and_then(|t| parse_build(&t));
    newer(remote, local)
}

/// A small text file with curl, giving up quickly.
pub fn curl_text(url: &str) -> Option<String> {
    let out = eax_restore::host_env::command("curl")
        .args(["-fsSL", "--max-time", "5", url])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Where the banner sends the player.
pub fn releases_page() -> &'static str {
    RELEASES_PAGE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn serving(text: &'static str) -> impl Fn(&str) -> Option<String> {
        move |url| {
            assert!(url.ends_with("eax-restore-linux-gui-x86_64.build"), "{url}");
            Some(text.to_string())
        }
    }

    #[test]
    fn a_build_without_a_release_number_is_marked_local() {
        assert_eq!(shown_build(Some(1850), Some("1900")).unwrap(), "1850");
        assert_eq!(shown_build(None, Some("1900")).unwrap(), "1900 (local)");
        assert_eq!(shown_build(None, None), None);
    }

    #[test]
    fn only_a_higher_number_is_an_update() {
        assert_eq!(newer(Some(1850), Some(1842)), Some(1850));
        assert_eq!(newer(Some(1842), Some(1842)), None);
        assert_eq!(newer(Some(1800), Some(1842)), None);
        assert_eq!(newer(None, Some(1842)), None);
        assert_eq!(newer(Some(1850), None), None);
        assert_eq!(parse_build("1850\n"), Some(1850));
        assert_eq!(parse_build("<html>"), None);
    }

    #[test]
    fn a_higher_number_on_the_release_is_an_update() {
        assert_eq!(check(Some(10), false, &serving("12\n")), Some(12));
    }

    #[test]
    fn the_same_or_a_lower_number_is_not() {
        assert_eq!(check(Some(12), false, &serving("12")), None);
        assert_eq!(check(Some(12), false, &serving("9")), None);
    }

    #[test]
    fn being_offline_or_a_garbled_file_is_silent() {
        assert_eq!(check(Some(10), false, &|_| None), None);
        assert_eq!(check(Some(10), false, &serving("not a number")), None);
    }

    #[test]
    fn a_build_with_no_number_never_looks() {
        let get = |_: &str| -> Option<String> { panic!("must not fetch") };
        assert_eq!(check(None, false, &get), None);
    }

    #[test]
    fn the_skip_variable_turns_the_check_off() {
        let get = |_: &str| -> Option<String> { panic!("must not fetch") };
        assert_eq!(check(Some(1), true, &get), None);
        assert!(skipped(Some("YES")) && skipped(Some("1")));
        assert!(!skipped(Some("0")) && !skipped(None));
    }

    #[test]
    fn a_numbered_build_is_known_by_its_number() {
        let id = identity(Some(1850), "0.1.0");
        assert_eq!(
            id,
            Identity {
                key: "build:1850".into(),
                label: "Build 1850".into(),
                version: None
            }
        );
    }

    #[test]
    fn a_build_without_a_number_is_known_by_its_version() {
        let id = identity(None, "1.0.0");
        assert_eq!(
            id,
            Identity {
                key: "v:1.0.0".into(),
                label: "v1.0.0".into(),
                version: Some("1.0.0".into())
            }
        );
    }
}
