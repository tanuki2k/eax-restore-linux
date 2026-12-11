//! The folder the editor's game files live in: the app's own copy, downloaded
//! once, or a clone the maintainer names.

use std::path::{Path, PathBuf};

pub enum Home {
    Own(PathBuf),
    Clone(PathBuf),
}

impl Home {
    /// The folder that holds `data/`.
    pub fn root(&self) -> &Path {
        match self {
            Home::Own(p) | Home::Clone(p) => p,
        }
    }
}

#[derive(serde::Serialize, Debug, Default, PartialEq, Eq)]
pub struct FetchReport {
    pub added: usize,
    pub updated: usize,
    /// Files upstream no longer has, taken out because you hadn't changed them.
    pub removed: usize,
    /// Files the contributor has edited, left as they are.
    pub kept: Vec<String>,
}

pub const OFFLINE: &str =
    "The game files need to be downloaded once, and there's no internet connection right now.";

/// Where the app keeps its own copy of the game files.
pub fn own_dir(home: &Path) -> PathBuf {
    home.join(".local/share/eax-restore-linux/editor")
}

pub fn is_ready(own: &Path) -> bool {
    own.join("data/schema.json").is_file()
}

/// A folder the editor may treat as a local copy of the repository: the files it
/// edits and the script that rebuilds the database from them.
pub fn check_clone(path: &Path) -> Result<(), String> {
    let missing = |what: &str| {
        format!("That folder doesn't look like the eax-restore-linux repository: there's no {what} in it.")
    };
    if !path.join("data/schema.json").is_file() {
        return Err(missing("data/schema.json"));
    }
    if !path.join("data/games").is_dir() {
        return Err(missing("data/games folder"));
    }
    if !path.join("tools/build-game-database.sh").is_file() {
        return Err(missing("tools/build-game-database.sh"));
    }
    Ok(())
}

const TARBALL: &str =
    "https://codeload.github.com/tanuki2k/eax-restore-linux/tar.gz/refs/heads/dev";
/// The download's address; `EAX_RESTORE_EDITOR_TARBALL` aims it elsewhere.
fn tarball_url() -> String {
    std::env::var("EAX_RESTORE_EDITOR_TARBALL")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| TARBALL.to_string())
}

/// The project's own profiles by file path (`data/games/x.json`) and hash,
/// from the same download the editor's own copy comes from.
pub fn upstream_hashes(
    get: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    let files = unpack(&get(&tarball_url()).map_err(|_| OFFLINE.to_string())?)?;
    Ok(files
        .into_iter()
        .filter(|(rel, _)| rel.starts_with("data/games/"))
        .map(|(rel, data)| (rel, sha(&data)))
        .collect())
}

/// One game file is a few kilobytes; anything near this is not one.
const MAX_FILE: u64 = 8 * 1024 * 1024;
const MAX_FILES: usize = 5000;

/// The download, by `curl` like the engine's other downloads.
pub fn curl(url: &str) -> Result<Vec<u8>, String> {
    let out = eax_restore::host_env::command("curl")
        .args(["-fsSL", "--max-time", "120", url])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub(crate) fn sha(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The regular files under `data/` in a GitHub `.tar.gz`, by their path
/// from the repo's root. Everything else, and anything whose path could
/// land outside `data/`, is left out: the archive comes from the network.
fn unpack(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    use std::io::Read;
    use std::path::Component;
    let unreadable = || "The downloaded game files couldn't be read.".to_string();
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(bytes));
    let mut out = vec![];
    for entry in archive.entries().map_err(|_| unreadable())? {
        let mut entry = entry.map_err(|_| unreadable())?;
        if !entry.header().entry_type().is_file()
            || entry.size() > MAX_FILE
            || out.len() >= MAX_FILES
        {
            continue;
        }
        let Ok(path) = entry.path().map(|p| p.into_owned()) else {
            continue;
        };
        let parts: Vec<_> = path
            .components()
            .filter(|c| !matches!(c, Component::CurDir))
            .collect();
        let safe = parts.iter().all(|c| matches!(c, Component::Normal(_)));
        // The first part is the repo's own folder; the rest must start at data/.
        if !safe || parts.len() < 3 || parts[1].as_os_str() != "data" {
            continue;
        }
        let rel = parts[1..]
            .iter()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        let mut data = Vec::new();
        entry.read_to_end(&mut data).map_err(|_| unreadable())?;
        out.push((rel, data));
    }
    Ok(out)
}

fn write_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    let part = path.with_extension("part");
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&part, data).map_err(|e| e.to_string())?;
    std::fs::rename(&part, path).map_err(|e| e.to_string())
}

/// Fetches the game files into `own`. A file the contributor has edited (its
/// hash no longer matches the one recorded when it was downloaded) is left
/// as it is, and named in the report.
pub fn fetch(
    own: &Path,
    get: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<FetchReport, String> {
    let bytes = get(&tarball_url()).map_err(|_| OFFLINE.to_string())?;
    let files = unpack(&bytes)?;
    // A download with no game files in it is a broken one; going on would
    // look like upstream had deleted everything.
    if files.is_empty() {
        return Err("The downloaded game files couldn't be read.".to_string());
    }
    let base_path = own.join("baseline.json");
    let mut base: std::collections::BTreeMap<String, String> = std::fs::read(&base_path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let mut report = FetchReport::default();
    let upstream: std::collections::HashSet<String> =
        files.iter().map(|(rel, _)| rel.clone()).collect();
    for (rel, data) in files {
        let new = sha(&data);
        let target = own.join(&rel);
        match target.symlink_metadata() {
            Err(_) => {
                write_atomic(&target, &data)?;
                report.added += 1;
                base.insert(rel, new);
            }
            Ok(m) if !m.is_file() => report.kept.push(rel),
            Ok(_) => {
                let cur = sha(&std::fs::read(&target).map_err(|e| e.to_string())?);
                if cur == new {
                    base.insert(rel, new);
                } else if base.get(&rel) == Some(&cur) {
                    write_atomic(&target, &data)?;
                    report.updated += 1;
                    base.insert(rel, new);
                } else {
                    report.kept.push(rel);
                }
            }
        }
    }
    // A file upstream no longer has (a game moved between drafts and the
    // database, say) goes too, unless it's been edited here.
    for rel in base
        .keys()
        .filter(|r| !upstream.contains(*r))
        .cloned()
        .collect::<Vec<_>>()
    {
        let target = own.join(&rel);
        match std::fs::read(&target) {
            Err(_) => {
                base.remove(&rel);
            }
            Ok(bytes) if base.get(&rel) == Some(&sha(&bytes)) => {
                std::fs::remove_file(&target).map_err(|e| e.to_string())?;
                base.remove(&rel);
                report.removed += 1;
            }
            Ok(_) => report.kept.push(rel),
        }
    }
    report.kept.sort();
    std::fs::create_dir_all(own).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&base).map_err(|e| e.to_string())?;
    write_atomic(&base_path, text.as_bytes())?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    /// A `.tar.gz` like GitHub's: every path under `repo-dev/`.
    fn tarball(entries: &[(&str, &[u8])]) -> Vec<u8> {
        raw_tarball(
            &entries
                .iter()
                .map(|(p, d)| (*p, *d, tar::EntryType::Regular))
                .collect::<Vec<_>>(),
        )
    }

    /// Entries written with their names as given, `..` and links included,
    /// which `tar::Builder::set_path` would refuse.
    fn raw_tarball(entries: &[(&str, &[u8], tar::EntryType)]) -> Vec<u8> {
        let mut b = tar::Builder::new(Vec::new());
        for (path, data, kind) in entries {
            let mut h = tar::Header::new_gnu();
            h.as_old_mut().name[..path.len()].copy_from_slice(path.as_bytes());
            h.set_entry_type(*kind);
            if *kind == tar::EntryType::Symlink {
                h.set_link_name("/etc/passwd").unwrap();
                h.set_size(0);
            } else {
                h.set_size(data.len() as u64);
            }
            h.set_mode(0o644);
            h.set_cksum();
            b.append(
                &h,
                if *kind == tar::EntryType::Symlink {
                    &b""[..]
                } else {
                    *data
                },
            )
            .unwrap();
        }
        let tar = b.into_inner().unwrap();
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        std::io::Write::write_all(&mut gz, &tar).unwrap();
        gz.finish().unwrap()
    }

    fn serve(bytes: Vec<u8>) -> impl Fn(&str) -> Result<Vec<u8>, String> {
        move |_| Ok(bytes.clone())
    }

    fn sha(data: &[u8]) -> String {
        Sha256::digest(data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    fn v1() -> Vec<u8> {
        tarball(&[
            ("repo-dev/data/schema.json", b"{}"),
            ("repo-dev/data/games/a.json", b"one"),
            ("repo-dev/data/games/b.json", b"bee"),
            ("repo-dev/tools/build.sh", b"#!/bin/sh"),
            ("repo-dev/README.md", b"hi"),
        ])
    }

    #[test]
    fn upstream_hashes_lists_each_game_file_by_hash() {
        let m = upstream_hashes(&serve(v1())).unwrap();
        assert_eq!(m.len(), 2);
        assert_eq!(m["data/games/a.json"], sha(b"one"));
        assert_eq!(m["data/games/b.json"], sha(b"bee"));
    }

    #[test]
    fn upstream_hashes_fails_when_there_is_no_connection() {
        assert!(upstream_hashes(&|_| Err("offline".into())).is_err());
    }

    #[test]
    fn a_first_fetch_extracts_only_data() {
        let tmp = tempfile::tempdir().unwrap();
        let own = tmp.path().join("editor");
        let r = fetch(&own, &serve(v1())).unwrap();
        assert_eq!(
            r,
            FetchReport {
                added: 3,
                updated: 0,
                removed: 0,
                kept: vec![]
            }
        );
        assert_eq!(
            std::fs::read(own.join("data/games/a.json")).unwrap(),
            b"one"
        );
        assert!(!own.join("tools").exists());
        assert!(!own.join("README.md").exists());
        assert!(is_ready(&own));
    }

    #[test]
    fn is_ready_is_false_before_the_first_fetch() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(!is_ready(&tmp.path().join("editor")));
    }

    #[test]
    fn a_fetch_skips_dotdot_absolute_and_link_entries() {
        use tar::EntryType::{Regular, Symlink};
        let tmp = tempfile::tempdir().unwrap();
        let own = tmp.path().join("editor");
        let bytes = raw_tarball(&[
            ("repo-dev/data/schema.json", b"{}", Regular),
            ("repo-dev/data/../evil.txt", b"x", Regular),
            ("repo-dev/data/games/../../evil2.txt", b"x", Regular),
            ("/data/abs.json", b"x", Regular),
            ("repo-dev/data/link", b"", Symlink),
        ]);
        let r = fetch(&own, &serve(bytes)).unwrap();
        assert_eq!(r.added, 1);
        assert!(!tmp.path().join("evil.txt").exists());
        assert!(!own.join("evil.txt").exists());
        assert!(!tmp.path().join("evil2.txt").exists());
        assert!(!own.join("data/abs.json").exists());
        assert!(own.join("data/link").symlink_metadata().is_err());
    }

    #[test]
    fn the_baseline_records_each_file_hash() {
        let tmp = tempfile::tempdir().unwrap();
        let own = tmp.path().join("editor");
        fetch(&own, &serve(v1())).unwrap();
        let b: serde_json::Value =
            serde_json::from_slice(&std::fs::read(own.join("baseline.json")).unwrap()).unwrap();
        assert_eq!(b["data/games/a.json"], sha(b"one"));
        assert_eq!(b["data/schema.json"], sha(b"{}"));
    }

    #[test]
    fn a_second_fetch_updates_unedited_files_and_keeps_edited_ones() {
        let tmp = tempfile::tempdir().unwrap();
        let own = tmp.path().join("editor");
        fetch(&own, &serve(v1())).unwrap();
        std::fs::write(own.join("data/games/a.json"), "my edit").unwrap();
        let v2 = tarball(&[
            ("repo-dev/data/schema.json", b"{}"),
            ("repo-dev/data/games/a.json", b"one again"),
            ("repo-dev/data/games/b.json", b"bee again"),
            ("repo-dev/data/games/c.json", b"sea"),
        ]);
        let r = fetch(&own, &serve(v2)).unwrap();
        assert_eq!(
            r,
            FetchReport {
                added: 1,
                updated: 1,
                removed: 0,
                kept: vec!["data/games/a.json".into()]
            }
        );
        assert_eq!(
            std::fs::read(own.join("data/games/a.json")).unwrap(),
            b"my edit"
        );
        assert_eq!(
            std::fs::read(own.join("data/games/b.json")).unwrap(),
            b"bee again"
        );
    }

    #[test]
    fn a_kept_file_stays_kept_on_the_next_fetch() {
        let tmp = tempfile::tempdir().unwrap();
        let own = tmp.path().join("editor");
        fetch(&own, &serve(v1())).unwrap();
        std::fs::write(own.join("data/games/a.json"), "my edit").unwrap();
        let v2 = tarball(&[("repo-dev/data/games/a.json", b"one again")]);
        fetch(&own, &serve(v2.clone())).unwrap();
        let r = fetch(&own, &serve(v2)).unwrap();
        assert_eq!(r.kept, vec!["data/games/a.json".to_string()]);
        assert_eq!(
            std::fs::read(own.join("data/games/a.json")).unwrap(),
            b"my edit"
        );
    }

    #[test]
    fn a_second_fetch_removes_unedited_files_upstream_dropped_and_keeps_edited_ones() {
        let tmp = tempfile::tempdir().unwrap();
        let own = tmp.path().join("editor");
        fetch(&own, &serve(v1())).unwrap();
        std::fs::write(own.join("data/games/a.json"), "my edit").unwrap();
        // Upstream no longer has a.json or b.json.
        let v2 = tarball(&[("repo-dev/data/schema.json", b"{}")]);
        let r = fetch(&own, &serve(v2)).unwrap();
        assert_eq!(r.removed, 1);
        assert_eq!(r.kept, vec!["data/games/a.json".to_string()]);
        assert!(!own.join("data/games/b.json").exists());
        assert_eq!(
            std::fs::read(own.join("data/games/a.json")).unwrap(),
            b"my edit"
        );
        let b: serde_json::Value =
            serde_json::from_slice(&std::fs::read(own.join("baseline.json")).unwrap()).unwrap();
        assert!(b.get("data/games/b.json").is_none());
    }

    #[test]
    fn a_download_with_no_game_files_deletes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let own = tmp.path().join("editor");
        fetch(&own, &serve(v1())).unwrap();
        let empty = tarball(&[("repo-dev/README.md", b"hi")]);
        assert_eq!(
            fetch(&own, &serve(empty)).unwrap_err(),
            "The downloaded game files couldn't be read."
        );
        assert!(own.join("data/games/a.json").is_file());
    }

    #[test]
    fn an_offline_fetch_gives_the_sentence_and_changes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let own = tmp.path().join("editor");
        let r = fetch(&own, &|_| {
            Err("curl: (6) Could not resolve host".to_string())
        });
        assert_eq!(r, Err(OFFLINE.to_string()));
        assert!(!own.join("data").exists());
        assert!(!is_ready(&own));
    }

    #[test]
    fn a_clone_needs_its_schema_games_folder_and_build_script() {
        let tmp = tempfile::tempdir().unwrap();
        let c = tmp.path();
        assert!(check_clone(c).unwrap_err().contains("data/schema.json"));
        std::fs::create_dir_all(c.join("data")).unwrap();
        std::fs::write(c.join("data/schema.json"), "{}").unwrap();
        assert!(check_clone(c).unwrap_err().contains("data/games"));
        std::fs::create_dir_all(c.join("data/games")).unwrap();
        assert!(check_clone(c)
            .unwrap_err()
            .contains("tools/build-game-database.sh"));
        std::fs::create_dir_all(c.join("tools")).unwrap();
        std::fs::write(c.join("tools/build-game-database.sh"), "").unwrap();
        assert_eq!(check_clone(c), Ok(()));
        assert!(check_clone(&c.join("nope")).is_err());
    }

    #[test]
    fn the_own_copy_lives_under_the_apps_data_folder() {
        assert_eq!(
            own_dir(Path::new("/home/p")),
            Path::new("/home/p/.local/share/eax-restore-linux/editor")
        );
    }
}
