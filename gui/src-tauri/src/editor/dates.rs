//! When each profile was made and last changed, for the editor's list. The
//! game files don't record it, so a clone answers from git, and the app's own
//! copy (which has no history) only dates what the contributor made or changed.

use super::files::{sha, Home};
use super::store::Row;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Fills each row's `created` and `edited`, in seconds since 1970.
pub fn fill(home: &Home, rows: &mut [Row]) {
    match home {
        Home::Clone(root) => from_git(root, rows),
        Home::Own(root) => from_download(root, rows),
    }
}

fn secs(t: std::io::Result<SystemTime>) -> Option<u64> {
    t.ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

/// The file's own (created, changed) times. A save writes in place, so the first survives it.
fn stamps(path: &Path) -> (Option<u64>, Option<u64>) {
    let Ok(m) = std::fs::metadata(path) else {
        return (None, None);
    };
    let changed = secs(m.modified());
    (secs(m.created()).or(changed), changed)
}

fn file_of(root: &Path, r: &Row) -> std::path::PathBuf {
    root.join("data")
        .join(&r.folder)
        .join(format!("{}.json", r.id))
}

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = eax_restore::host_env::command("git")
        .args(args)
        .args(["--", "data/games", "data/drafts"])
        .current_dir(root)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// A file's name without `.json`: the same in `games` and `drafts`, so a move keeps its history.
fn id_of(path: &str) -> Option<&str> {
    Path::new(path).file_name()?.to_str()?.strip_suffix(".json")
}

fn from_git(root: &Path, rows: &mut [Row]) {
    let (Some(log), Some(status)) = (
        git(
            root,
            &["log", "--format=@%at", "--name-only", "--no-renames"],
        ),
        git(root, &["status", "--porcelain", "--no-renames", "-uall"]),
    ) else {
        return;
    };
    // (first, latest) commit per file. git lists newest first, so each later sighting moves `first` back.
    let mut history: HashMap<&str, (u64, u64)> = HashMap::new();
    let mut at = 0;
    for line in log.lines() {
        if let Some(t) = line.strip_prefix('@') {
            at = t.parse().unwrap_or(0);
        } else if let Some(id) = id_of(line) {
            history.entry(id).or_insert((at, at)).0 = at;
        }
    }
    // "XY path": anything listed has changes git doesn't have yet.
    let dirty: HashSet<&str> = status
        .lines()
        .filter_map(|l| l.get(3..))
        .filter_map(id_of)
        .collect();
    for r in rows {
        let (made, changed) = stamps(&file_of(root, r));
        let past = history.get(r.id.as_str());
        r.created = past.map(|p| p.0).or(made);
        r.edited = match past {
            Some(p) if !dirty.contains(r.id.as_str()) => Some(p.1),
            _ => changed,
        };
    }
}

fn from_download(root: &Path, rows: &mut [Row]) {
    let base: BTreeMap<String, String> = std::fs::read(root.join("baseline.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    // Without the record of what was downloaded, every file would look like yours.
    if base.is_empty() {
        return;
    }
    for r in rows {
        let path = file_of(root, r);
        // Either folder: moving a downloaded profile doesn't make it new.
        let known: Vec<&String> = ["games", "drafts"]
            .iter()
            .filter_map(|f| base.get(&format!("data/{f}/{}.json", r.id)))
            .collect();
        let (made, changed) = stamps(&path);
        if known.is_empty() {
            (r.created, r.edited) = (made, changed);
        } else if std::fs::read(&path).is_ok_and(|b| !known.contains(&&sha(&b))) {
            r.edited = changed;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::store;

    fn write(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn commit(root: &Path, at: u64) {
        for args in [vec!["add", "-A"], vec!["commit", "-qm", "x"]] {
            let ok = std::process::Command::new("git")
                .args([
                    "-c",
                    "user.name=t",
                    "-c",
                    "user.email=t@t",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .args(args)
                .env("GIT_AUTHOR_DATE", format!("@{at} +0000"))
                .env("GIT_COMMITTER_DATE", format!("@{at} +0000"))
                .current_dir(root)
                .status()
                .unwrap()
                .success();
            assert!(ok);
        }
    }

    fn dated(home: &Home, id: &str) -> (Option<u64>, Option<u64>) {
        let mut rows = store::list(home);
        fill(home, &mut rows);
        let r = rows.iter().find(|r| r.id == id).unwrap();
        (r.created, r.edited)
    }

    #[test]
    fn a_clone_takes_both_dates_from_git_across_a_move() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        assert!(std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(root)
            .status()
            .unwrap()
            .success());
        write(root, "data/drafts/a.json", "{}");
        commit(root, 1_000_000);
        std::fs::create_dir_all(root.join("data/games")).unwrap();
        std::fs::rename(
            root.join("data/drafts/a.json"),
            root.join("data/games/a.json"),
        )
        .unwrap();
        commit(root, 2_000_000);
        let home = Home::Clone(root.to_path_buf());
        assert_eq!(dated(&home, "a"), (Some(1_000_000), Some(2_000_000)));

        // An uncommitted edit counts from the file, and the creation date stays.
        write(root, "data/games/a.json", "{\"name\":\"A\"}");
        let (created, edited) = dated(&home, "a");
        assert_eq!(created, Some(1_000_000));
        assert!(edited.unwrap() > 2_000_000);
    }

    #[test]
    fn the_downloaded_copy_only_dates_what_you_made_or_changed() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write(root, "data/games/kept.json", "{}");
        write(root, "data/games/changed.json", "{}");
        write(root, "data/games/mine.json", "{}");
        let base = serde_json::json!({
            "data/games/kept.json": sha(b"{}"),
            "data/drafts/changed.json": sha(b"other"),
        });
        write(root, "baseline.json", &base.to_string());
        let home = Home::Own(root.to_path_buf());
        assert_eq!(dated(&home, "kept"), (None, None));
        let (created, edited) = dated(&home, "changed");
        assert!(created.is_none() && edited.is_some());
        let (created, edited) = dated(&home, "mine");
        assert!(created.is_some() && edited.is_some());
    }
}
