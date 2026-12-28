//! What the app downloads and keeps in its data folder (`roots::data_base`),
//! so the Settings page can show it, open it and empty it. Everything listed
//! here is fetched again when it is needed. Never listed: `editor/`, which holds
//! the player's own profile edits, and the script's database copy.

use eax_restore::engine::builds::Cache;
use eax_restore::{build_choice, fetch};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct Item {
    pub label: &'static str,
    /// What it is, in a line; empty when the label says it.
    pub hint: &'static str,
    pub bytes: u64,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct Info {
    pub path: String,
    pub items: Vec<Item>,
}

/// Each kept thing, by name, with the files and folders that make it up.
fn parts(home: &Path) -> Vec<(&'static str, &'static str, Vec<PathBuf>)> {
    let cache = Cache::new(home);
    vec![
        ("Cover images", "", vec![crate::artwork::dir(home)]),
        (
            "Downloaded install files",
            "The audio libraries and Visual C++ runtime that installs download.",
            vec![
                cache.dsoal(),
                cache.openal(),
                cache.root.join("eax-unified"),
                cache.root.join("vcrun2022"),
            ],
        ),
        (
            "List of available builds",
            "",
            vec![build_choice::saved_path(home)],
        ),
        ("Game list copy", "", vec![fetch::database_cache(home)]),
    ]
}

/// The folder all of it sits in.
pub fn folder(home: &Path) -> PathBuf {
    Cache::new(home).root
}

fn size_of(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.is_dir() {
        std::fs::read_dir(path)
            .map(|rd| rd.flatten().map(|e| size_of(&e.path())).sum())
            .unwrap_or(0)
    } else {
        meta.len()
    }
}

pub fn info(home: &Path) -> Info {
    Info {
        path: eax_restore::library::tilde(&folder(home), home),
        items: parts(home)
            .into_iter()
            .map(|(label, hint, paths)| Item {
                label,
                hint,
                bytes: paths.iter().map(|p| size_of(p)).sum(),
            })
            .collect(),
    }
}

/// Deletes everything `info` lists and returns how many bytes that was.
pub fn clear(home: &Path) -> Result<u64, String> {
    let mut freed = 0;
    let mut failed = false;
    for path in parts(home).into_iter().flat_map(|(_, _, p)| p) {
        let bytes = size_of(&path);
        let gone = match std::fs::symlink_metadata(&path) {
            Err(_) => Ok(()),
            Ok(m) if m.is_dir() => std::fs::remove_dir_all(&path),
            Ok(_) => std::fs::remove_file(&path),
        };
        match gone {
            Ok(()) => freed += bytes,
            Err(_) => failed = true,
        }
    }
    if failed {
        return Err(
            "Some of the cache couldn't be deleted. Check that you have permission to change that folder, then try again."
                .into(),
        );
    }
    Ok(freed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write(home: &Path, rel: &str, text: &str) {
        let p = home.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    #[test]
    fn clearing_empties_the_cache_but_never_the_editors_files_or_the_scripts_copy() {
        let t = tempfile::tempdir().unwrap();
        let h = t.path();
        let base = ".local/share/eax-restore-linux";
        write(h, &format!("{base}/covers/cover-steam-1.jpg"), "12345");
        write(h, &format!("{base}/dsoal/official/dsound.dll"), "123");
        write(h, &format!("{base}/build-lists.json"), "{}");
        write(h, &format!("{base}/game-database.gui.v3.json"), "{}");
        write(h, &format!("{base}/editor/games/a.json"), "mine");
        write(h, &format!("{base}/game-database.v3.json"), "script");

        let before = info(h);
        assert_eq!(
            before.items[0],
            Item {
                label: "Cover images",
                hint: "",
                bytes: 5
            }
        );
        assert_eq!(before.items[1].bytes, 3);

        assert_eq!(clear(h).unwrap(), 5 + 3 + 2 + 2);
        assert!(info(h).items.iter().all(|i| i.bytes == 0));
        assert!(h.join(base).join("editor/games/a.json").exists());
        assert!(h.join(base).join("game-database.v3.json").exists());
        // Nothing left to delete is not a failure.
        assert_eq!(clear(h).unwrap(), 0);
    }
}
