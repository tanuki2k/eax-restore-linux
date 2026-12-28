//! Downloads the app needs from GitHub: the game database, and which
//! channel this build came from (the update check and the run log's folder
//! follow it).

use crate::db::Database;
use anyhow::{bail, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// "dev" for the rolling prerelease build, set by CI; otherwise "stable".
pub const CHANNEL: &str = match option_env!("EAX_RESTORE_CHANNEL") {
    Some(c) => c,
    None => "stable",
};

/// What a dev build of the script fetches (`GAME_DATABASE_URL` in src/globals.sh).
const DATABASE_URL: &str =
    "https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/dev/game-database.json";

/// The app's own cache file, never the script's: [`DATABASE_URL`] is dev's
/// copy, which a stable script mustn't fall back to when it's offline.
pub fn database_cache(home: &Path) -> PathBuf {
    let dir = crate::engine::roots::data_base(home).join("eax-restore-linux");
    // Named for the terminal app in older versions.
    crate::engine::roots::move_old(
        &dir.join("game-database.tui.v3.json"),
        &dir.join("game-database.gui.v3.json"),
    );
    dir.join("game-database.gui.v3.json")
}

/// [`refresh_database`] into the app's cache under `home`. With no download
/// and no copy of its own yet, the script's saved copy is read (never
/// written), so the first offline run still has a database.
fn refresh_cached(
    download: &dyn Fn(&str) -> Result<Vec<u8>>,
    home: &Path,
) -> Result<(PathBuf, bool)> {
    let cache = database_cache(home);
    refresh_database(download, DATABASE_URL, &cache).or_else(|e| {
        // The script's own folder, which the AppImage's `cache` isn't in.
        let scripts = home.join(".local/share/eax-restore-linux/game-database.v3.json");
        match fs::read(&scripts) {
            Ok(b) if is_usable_database(&b) => Ok((scripts, false)),
            _ => Err(e),
        }
    })
}

pub fn curl_database(url: &str) -> Result<Vec<u8>> {
    let out = crate::host_env::command("curl")
        .args([
            "-fsSL",
            "--compressed",
            "--connect-timeout",
            "5",
            "--max-time",
            "15",
            url,
        ])
        .output()?;
    if !out.status.success() {
        bail!("The game database download failed.");
    }
    Ok(out.stdout)
}

fn is_usable_database(bytes: &[u8]) -> bool {
    Database::parse(&String::from_utf8_lossy(bytes)).is_ok_and(|d| !d.games.is_empty())
}

/// Fetches a fresh database into `cache`. A download that fails or isn't a
/// database leaves the saved copy as it was, which is used instead; with
/// neither there is nothing to show. The flag says whether the download was
/// a usable database, so F5 can tell the player which one they got.
pub fn refresh_database(
    download: &dyn Fn(&str) -> Result<Vec<u8>>,
    url: &str,
    cache: &Path,
) -> Result<(PathBuf, bool)> {
    let mut fresh = false;
    if let Some(bytes) = download(url).ok().filter(|b| is_usable_database(b)) {
        let saved = cache.parent().map(fs::create_dir_all).transpose().is_ok() && {
            // A file of this call's own: threads sharing one could truncate it
            // while another renames it into place.
            static CALLS: AtomicU64 = AtomicU64::new(0);
            let call = CALLS.fetch_add(1, Ordering::Relaxed);
            let tmp = cache.with_extension(format!("part{}-{call}", std::process::id()));
            let ok = fs::write(&tmp, &bytes).is_ok() && fs::rename(&tmp, cache).is_ok();
            if !ok {
                let _ = fs::remove_file(&tmp);
            }
            ok
        };
        if saved {
            fresh = true;
        }
    }
    if fs::read(cache).is_ok_and(|b| is_usable_database(&b)) {
        return Ok((cache.to_path_buf(), fresh));
    }
    bail!("Couldn't download the game database, and there's no saved copy to use instead, so check your internet connection and try again.")
}

/// Where the database F5 got came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbSource {
    Downloaded,
    SavedCopy,
    OwnFile,
}

/// F5's fresh copy of the database: the file named at startup read again, or
/// else a new download. An error means the one already loaded should stay.
pub fn reload_database(
    own_file: Option<&Path>,
    download: &dyn Fn(&str) -> Result<Vec<u8>>,
    home: &Path,
) -> Result<(Database, DbSource)> {
    let (path, source) = match own_file {
        Some(p) => (p.to_path_buf(), DbSource::OwnFile),
        // Not `ensure_database`: what it prints would draw over the screen.
        None => match refresh_cached(download, home)? {
            (path, true) => (path, DbSource::Downloaded),
            (path, false) => (path, DbSource::SavedCopy),
        },
    };
    let db = Database::load(&path)?;
    if db.games.is_empty() {
        bail!("The game database has no games.");
    }
    Ok((db, source))
}

/// [`reload_database`] with curl.
pub fn reload(own_file: Option<&Path>, home: &Path) -> Result<(Database, DbSource)> {
    reload_database(own_file, &curl_database, home)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leftovers(dir: &Path) -> Vec<String> {
        fs::read_dir(dir)
            .map(|d| {
                d.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default()
    }

    const DB_OLD: &str = r#"{"games":[{"id":"old","name":"Old"}]}"#;
    const DB_NEW: &str = r#"{"games":[{"id":"new","name":"New"}]}"#;

    fn db_in(dir: &Path, text: &str) -> PathBuf {
        let p = dir.join("game-database.v3.json");
        fs::write(&p, text).unwrap();
        p
    }

    fn serve_db(body: &'static str) -> impl Fn(&str) -> Result<Vec<u8>> {
        move |_: &str| Ok(body.as_bytes().to_vec())
    }

    /// The window asks for the database from several threads at once, and after
    /// Clear cache none of them has a saved copy to fall back on.
    #[test]
    fn downloads_at_the_same_time_dont_spoil_each_others_copy() {
        const THREADS: usize = 8;
        let d = tempfile::tempdir().unwrap();
        let cache = d.path().join("game-database.v3.json");
        // As large as the real one, so writing it takes long enough to overlap.
        let body = DB_NEW.to_string() + &" ".repeat(400_000);
        for round in 0..100 {
            let _ = fs::remove_file(&cache);
            let start = std::sync::Barrier::new(THREADS);
            std::thread::scope(|s| {
                for _ in 0..THREADS {
                    s.spawn(|| {
                        let get = |_: &str| Ok(body.clone().into_bytes());
                        start.wait();
                        let got = refresh_database(&get, "u", &cache);
                        assert!(got.is_ok(), "round {round}: {:?}", got.err());
                    });
                }
            });
        }
        assert_eq!(leftovers(d.path()), ["game-database.v3.json"]);
    }

    #[test]
    fn a_fresh_database_replaces_the_saved_one() {
        let d = tempfile::tempdir().unwrap();
        let cache = db_in(d.path(), DB_OLD);
        refresh_database(&serve_db(DB_NEW), "u", &cache).unwrap();
        assert_eq!(fs::read_to_string(&cache).unwrap(), DB_NEW);
        assert_eq!(leftovers(d.path()), ["game-database.v3.json"]);
    }

    #[test]
    fn a_first_run_with_no_saved_copy_creates_the_folder_and_the_file() {
        let d = tempfile::tempdir().unwrap();
        let cache = d.path().join("a/b/game-database.v3.json");
        refresh_database(&serve_db(DB_NEW), "u", &cache).unwrap();
        assert_eq!(fs::read_to_string(cache).unwrap(), DB_NEW);
    }

    #[test]
    fn a_page_that_is_not_a_database_is_ignored_and_the_saved_copy_is_used() {
        let d = tempfile::tempdir().unwrap();
        let cache = db_in(d.path(), DB_OLD);
        for junk in ["<html>rate limited</html>", r#"{"games":[]}"#] {
            let (got, fresh) = refresh_database(&serve_db(junk), "u", &cache).unwrap();
            assert!(!fresh);
            assert_eq!(
                (got.as_path(), fs::read_to_string(&cache).unwrap().as_str()),
                (cache.as_path(), DB_OLD)
            );
        }
    }

    #[test]
    fn offline_falls_back_to_the_saved_copy_or_says_there_is_none() {
        let d = tempfile::tempdir().unwrap();
        let down = |_: &str| -> Result<Vec<u8>> { bail!("offline") };
        let cache = d.path().join("game-database.v3.json");
        let e = refresh_database(&down, "u", &cache).unwrap_err();
        assert!(e.to_string().contains("no saved copy"));
        fs::write(&cache, DB_OLD).unwrap();
        assert_eq!(
            refresh_database(&down, "u", &cache).unwrap(),
            (cache.clone(), false)
        );
    }

    #[test]
    fn the_cache_is_not_the_scripts_file() {
        assert_eq!(
            database_cache(Path::new("/h")),
            Path::new("/h/.local/share/eax-restore-linux/game-database.gui.v3.json")
        );
    }

    #[test]
    fn offline_with_no_copy_of_its_own_the_scripts_is_read() {
        let home = tempfile::tempdir().unwrap();
        let share = home.path().join(".local/share/eax-restore-linux");
        fs::create_dir_all(&share).unwrap();
        let scripts = db_in(&share, DB_OLD);
        let down = |_: &str| -> Result<Vec<u8>> { bail!("offline") };
        let (db, from) = reload_database(None, &down, home.path()).unwrap();
        assert_eq!(
            (db.games[0].id.as_str(), from),
            ("old", DbSource::SavedCopy)
        );
        // A download goes to the app's own file.
        reload_database(None, &serve_db(DB_NEW), home.path()).unwrap();
        assert_eq!(fs::read_to_string(scripts).unwrap(), DB_OLD);
    }

    #[test]
    fn a_reload_says_whether_it_downloaded_or_used_the_saved_copy() {
        let home = tempfile::tempdir().unwrap();
        let (db, from) = reload_database(None, &serve_db(DB_NEW), home.path()).unwrap();
        assert_eq!(
            (db.games[0].id.as_str(), from),
            ("new", DbSource::Downloaded)
        );
        let down = |_: &str| -> Result<Vec<u8>> { bail!("offline") };
        let (db, from) = reload_database(None, &down, home.path()).unwrap();
        assert_eq!(
            (db.games[0].id.as_str(), from),
            ("new", DbSource::SavedCopy)
        );
    }

    #[test]
    fn a_reload_of_a_named_file_reads_it_again_without_downloading() {
        let d = tempfile::tempdir().unwrap();
        let file = db_in(d.path(), DB_OLD);
        let never = |_: &str| -> Result<Vec<u8>> { panic!("downloaded") };
        let (db, from) = reload_database(Some(&file), &never, d.path()).unwrap();
        assert_eq!((db.games[0].id.as_str(), from), ("old", DbSource::OwnFile));
        for junk in ["{", r#"{"games":[]}"#] {
            fs::write(&file, junk).unwrap();
            assert!(reload_database(Some(&file), &never, d.path()).is_err());
        }
    }
}
