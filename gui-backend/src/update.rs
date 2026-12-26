//! The update check and the self-update. A nightly build follows the nightly
//! release, which carries a small file with each binary's build number; a
//! higher number there than this build's means a newer one is up. A stable
//! build (`EAX_GUI_CHANNEL=stable`) follows the newest `gui-v<version>`
//! release instead. A build from source has neither, so it never checks, and
//! every failure of the check is silent: being offline mustn't cost the player
//! anything. Installing replaces the AppImage, or the plain program, that the
//! app is running from, after the download matches the checksum published
//! beside it.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const REPO: &str = "https://github.com/tanuki2k/eax-restore-linux";
const NIGHTLY: &str = "https://github.com/tanuki2k/eax-restore-linux/releases/download/nightly";
const RELEASES_API: &str =
    "https://api.github.com/repos/tanuki2k/eax-restore-linux/releases?per_page=30";
const RELEASES_PAGE: &str = "https://github.com/tanuki2k/eax-restore-linux/releases";
const APPIMAGE_FILE: &str = "eax-restore-linux-gui-x86_64.AppImage";
const PLAIN_FILE: &str = "eax-restore-linux-gui-x86_64";

/// Which release this build follows.
#[derive(Debug, PartialEq)]
pub enum Channel {
    /// A nightly, by its build number.
    Nightly(u32),
    /// A stable release, by its version.
    Stable(String),
}

/// A newer build the player can be offered.
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Offer {
    /// What a dismissal remembers: the build number or the version.
    pub id: String,
    pub label: String,
    /// Whether this copy can replace itself.
    pub can_install: bool,
    /// Where its files are. Never sent to the window, which can't choose one.
    #[serde(skip)]
    pub base: String,
}

pub fn channel(build: Option<u32>, stable: bool, version: &str) -> Option<Channel> {
    match build {
        Some(n) => Some(Channel::Nightly(n)),
        None if stable => Some(Channel::Stable(version.to_string())),
        None => None,
    }
}

/// Set when CI builds a stable release.
pub fn stable_build() -> bool {
    option_env!("EAX_GUI_CHANNEL") == Some("stable")
}

fn version_key(v: &str) -> Option<(u32, u32, u32)> {
    let mut parts = v.split('.').map(|p| p.parse().ok());
    let key = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(key)
}

/// The highest version among the `gui-v` releases that are neither drafts nor prereleases.
fn latest_stable(json: &str) -> Option<String> {
    let list: serde_json::Value = serde_json::from_str(json).ok()?;
    list.as_array()?
        .iter()
        .filter(|r| r["draft"] != true && r["prerelease"] != true)
        .filter_map(|r| r["tag_name"].as_str()?.strip_prefix("gui-v"))
        .filter(|v| version_key(v).is_some())
        .max_by_key(|v| version_key(v))
        .map(str::to_string)
}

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

/// The newer build, if there is one. `get` fetches a URL's text.
pub fn check(
    channel: Option<Channel>,
    skip: bool,
    get: &dyn Fn(&str) -> Option<String>,
) -> Option<Offer> {
    if skip {
        return None;
    }
    let (id, label, base) = match channel? {
        Channel::Nightly(local) => {
            let remote = get(&format!("{NIGHTLY}/{BUILD_FILE}")).and_then(|t| parse_build(&t));
            let n = newer(remote, Some(local))?;
            (n.to_string(), format!("Build {n}"), NIGHTLY.to_string())
        }
        Channel::Stable(local) => {
            let v = latest_stable(&get(RELEASES_API)?)?;
            if version_key(&v) <= version_key(&local) {
                return None;
            }
            let base = format!("{REPO}/releases/download/gui-v{v}");
            (v.clone(), format!("Version {v}"), base)
        }
    };
    Some(Offer {
        id,
        label,
        can_install: false,
        base,
    })
}

/// The file this app runs from and the release file that replaces it.
#[derive(Debug, PartialEq)]
pub struct Target {
    pub path: PathBuf,
    pub asset: &'static str,
}

/// What an update would replace, when this copy can: the AppImage, or the plain
/// program, in a folder the player can write to.
pub fn self_target() -> Option<Target> {
    let target = match std::env::var_os("APPIMAGE") {
        Some(p) => Target {
            path: PathBuf::from(p),
            asset: APPIMAGE_FILE,
        },
        None => Target {
            path: std::env::current_exe().ok()?,
            asset: PLAIN_FILE,
        },
    };
    (target.path.is_file() && writable(target.path.parent()?)).then_some(target)
}

/// Whether a file can be made in `dir`, which is what the swap needs. Permission
/// bits alone miss read-only mounts.
fn writable(dir: &Path) -> bool {
    let probe = dir.join(".eax-restore-gui-probe");
    let ok = std::fs::write(&probe, "").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// What a download that the player stopped reports, so the window can tell it from a failure.
pub const CANCELLED: &str = "cancelled";

/// Downloads the offer's file beside `target`, checks it against the checksum
/// published with it, and renames it over `target`. Anything short of that leaves
/// `target` as it was.
pub fn install(
    base: &str,
    target: &Target,
    get: &dyn Fn(&str) -> Option<String>,
    fetch: &dyn Fn(&str, &Path) -> Result<(), String>,
) -> Result<(), String> {
    let asset = target.asset;
    let want = get(&format!("{base}/{asset}.sha256"))
        .and_then(|t| t.split_whitespace().next().map(str::to_lowercase))
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("Couldn't verify the new version's download.")?;
    // Beside the target so the final rename stays on one filesystem and is atomic.
    let tmp = target.path.with_file_name(".eax-restore-gui-update");
    let done = (|| {
        fetch(&format!("{base}/{asset}"), &tmp)?;
        let bytes = std::fs::read(&tmp).map_err(|_| "Couldn't read the download.".to_string())?;
        if format!("{:x}", Sha256::digest(&bytes)) != want {
            return Err("The download was corrupted, so it wasn't installed.".to_string());
        }
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))
            .and_then(|()| std::fs::rename(&tmp, &target.path))
            .map_err(|_| {
                "Couldn't replace EAX Restore's file. Check that its folder isn't read-only, then try again."
                    .to_string()
            })
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

/// The size of what `url` serves, if the server says.
pub fn content_length(url: &str) -> Option<u64> {
    let out = eax_restore::host_env::command("curl")
        .args(["-sIL", "--max-time", "10", url])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    last_length(&String::from_utf8_lossy(&out.stdout))
}

/// The last `Content-Length` in a run of response headers: after redirects, the final file's.
fn last_length(headers: &str) -> Option<u64> {
    headers
        .lines()
        .filter_map(|l| {
            l.to_lowercase()
                .strip_prefix("content-length:")?
                .trim()
                .parse()
                .ok()
        })
        .next_back()
}

/// A file with curl, to `to`. `progress` hears the bytes so far a few times a second,
/// and setting `cancel` stops the download.
pub fn curl_file(
    url: &str,
    to: &Path,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64),
) -> Result<(), String> {
    let failed = || "The download failed.".to_string();
    let mut child = eax_restore::host_env::command("curl")
        .args(["-fsSL", "--max-time", "600", "-o"])
        .arg(to)
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|_| failed())?;
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(CANCELLED.to_string());
        }
        match child.try_wait().map_err(|_| failed())? {
            Some(status) if status.success() => return Ok(()),
            Some(_) => return Err(failed()),
            None => {
                progress(std::fs::metadata(to).map_or(0, |m| m.len()));
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        }
    }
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

    fn nightly(n: u32) -> Option<Channel> {
        Some(Channel::Nightly(n))
    }

    #[test]
    fn a_higher_number_on_the_release_is_an_update() {
        let offer = check(nightly(10), false, &serving("12\n")).unwrap();
        assert_eq!(
            (offer.id.as_str(), offer.label.as_str()),
            ("12", "Build 12")
        );
        assert!(offer.base.ends_with("/releases/download/nightly"));
    }

    #[test]
    fn the_same_or_a_lower_number_is_not() {
        assert_eq!(check(nightly(12), false, &serving("12")), None);
        assert_eq!(check(nightly(12), false, &serving("9")), None);
    }

    #[test]
    fn being_offline_or_a_garbled_file_is_silent() {
        assert_eq!(check(nightly(10), false, &|_| None), None);
        assert_eq!(check(nightly(10), false, &serving("not a number")), None);
    }

    #[test]
    fn a_build_with_no_number_never_looks() {
        let get = |_: &str| -> Option<String> { panic!("must not fetch") };
        assert_eq!(check(channel(None, false, "1.0.0"), false, &get), None);
    }

    #[test]
    fn the_skip_variable_turns_the_check_off() {
        let get = |_: &str| -> Option<String> { panic!("must not fetch") };
        assert_eq!(check(nightly(1), true, &get), None);
        assert!(skipped(Some("YES")) && skipped(Some("1")));
        assert!(!skipped(Some("0")) && !skipped(None));
    }

    const RELEASES: &str = r#"[
        {"tag_name":"nightly","prerelease":true,"draft":false},
        {"tag_name":"v0.31","prerelease":false,"draft":false},
        {"tag_name":"gui-v1.0.10","prerelease":false,"draft":true},
        {"tag_name":"gui-v1.0.2","prerelease":false,"draft":false},
        {"tag_name":"gui-v1.0.9","prerelease":false,"draft":false},
        {"tag_name":"gui-v2.0.0-rc1","prerelease":true,"draft":false}]"#;

    #[test]
    fn a_stable_build_follows_the_newest_published_gui_release() {
        let get = |url: &str| {
            assert!(url.contains("api.github.com"), "{url}");
            Some(RELEASES.to_string())
        };
        let offer = check(Some(Channel::Stable("1.0.2".into())), false, &get).unwrap();
        assert_eq!(
            (offer.id.as_str(), offer.label.as_str()),
            ("1.0.9", "Version 1.0.9")
        );
        assert!(offer.base.ends_with("/releases/download/gui-v1.0.9"));
        assert_eq!(
            check(Some(Channel::Stable("1.0.9".into())), false, &get),
            None
        );
        assert_eq!(
            check(Some(Channel::Stable("1.0.10".into())), false, &get),
            None
        );
        assert_eq!(
            check(Some(Channel::Stable("1.0.0".into())), false, &|_| Some(
                "[]".into()
            )),
            None
        );
        assert_eq!(
            check(Some(Channel::Stable("1.0.0".into())), false, &|_| Some(
                "<html>".into()
            )),
            None
        );
    }

    #[test]
    fn the_channel_comes_from_the_build() {
        assert_eq!(channel(Some(5), true, "1.0.0"), Some(Channel::Nightly(5)));
        assert_eq!(
            channel(None, true, "1.0.0"),
            Some(Channel::Stable("1.0.0".into()))
        );
        assert_eq!(channel(None, false, "1.0.0"), None);
    }

    fn sha(bytes: &[u8]) -> String {
        format!("{:x}  {APPIMAGE_FILE}\n", Sha256::digest(bytes))
    }

    fn installing(sum: String, body: &'static [u8], old: &Path) -> Result<(), String> {
        installing_as(APPIMAGE_FILE, sum, body, old)
    }

    fn installing_as(
        asset: &'static str,
        sum: String,
        body: &'static [u8],
        old: &Path,
    ) -> Result<(), String> {
        let target = Target {
            path: old.to_path_buf(),
            asset,
        };
        install(
            "https://example.test/x",
            &target,
            &|url| {
                assert!(url.ends_with(&format!("{asset}.sha256")), "{url}");
                Some(sum.clone())
            },
            &|url, to| {
                assert!(url.ends_with(asset), "{url}");
                std::fs::write(to, body).map_err(|_| "The download failed.".to_string())
            },
        )
    }

    #[test]
    fn the_plain_program_updates_from_its_own_file() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("eax-restore-gui");
        std::fs::write(&app, "old").unwrap();
        installing_as(PLAIN_FILE, sha(b"new"), b"new", &app).unwrap();
        assert_eq!(std::fs::read(&app).unwrap(), b"new");
    }

    #[test]
    fn a_stopped_download_leaves_the_app_and_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("app.AppImage");
        std::fs::write(&app, "old").unwrap();
        let target = Target {
            path: app.clone(),
            asset: APPIMAGE_FILE,
        };
        let err = install(
            "https://example.test/x",
            &target,
            &|_| Some(sha(b"new")),
            &|_, to| {
                std::fs::write(to, "half").unwrap();
                Err(CANCELLED.to_string())
            },
        )
        .unwrap_err();
        assert_eq!(err, CANCELLED);
        assert_eq!(std::fs::read(&app).unwrap(), b"old");
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            1,
            "no temp file left"
        );
    }

    #[test]
    fn the_size_is_the_last_one_after_redirects() {
        let headers =
            "HTTP/2 302\r\ncontent-length: 0\r\n\r\nHTTP/2 200\r\nContent-Length: 15800000\r\n\r\n";
        assert_eq!(last_length(headers), Some(15_800_000));
        assert_eq!(last_length("HTTP/2 200\r\n"), None);
    }

    #[test]
    fn a_folder_that_cant_be_written_is_noticed() {
        let dir = tempfile::tempdir().unwrap();
        assert!(writable(dir.path()));
        assert!(!writable(&dir.path().join("missing")));
    }

    #[test]
    fn a_download_that_matches_its_checksum_replaces_the_app() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("app.AppImage");
        std::fs::write(&app, "old").unwrap();
        installing(sha(b"new"), b"new", &app).unwrap();
        assert_eq!(std::fs::read(&app).unwrap(), b"new");
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&app).unwrap().permissions().mode() & 0o111,
            0o111
        );
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            1,
            "no temp file left"
        );
    }

    #[test]
    fn a_download_that_doesnt_match_leaves_the_app_alone() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("app.AppImage");
        std::fs::write(&app, "old").unwrap();
        let err = installing(sha(b"new"), b"tampered", &app).unwrap_err();
        assert!(err.contains("corrupted"), "{err}");
        assert_eq!(std::fs::read(&app).unwrap(), b"old");
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            1,
            "no temp file left"
        );
    }

    #[test]
    fn a_missing_or_garbled_checksum_installs_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("app.AppImage");
        std::fs::write(&app, "old").unwrap();
        assert!(installing("<html>".into(), b"new", &app).is_err());
        assert_eq!(std::fs::read(&app).unwrap(), b"old");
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
