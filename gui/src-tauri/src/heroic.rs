//! What Heroic keeps about the games it knows: each library entry (found by
//! the folder the game is installed in), the art it cached for it, and its icon.
//! Every failure is `None`.
//!
//! Heroic stores a sideloaded game's art as a URL (`art_cover` in
//! `sideload_apps/library.json`) and caches the image as
//! `images-cache/<SHA-256 of that URL>`.

use crate::artwork::usable;
use eax_restore::library::heroic_roots;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Any picture Heroic saved for the game in this folder, banner included.
pub fn heroic_picture(home: &Path, game_folder: &Path) -> Option<PathBuf> {
    heroic_cover(home, game_folder, true)
}

/// The small square icon Heroic keeps for a game, named by its app name.
pub fn heroic_icon(home: &Path, game_folder: &Path) -> Option<PathBuf> {
    heroic_entry(home, game_folder)
        .into_iter()
        .find_map(|(root, entry)| {
            let name = entry["app_name"].as_str().filter(|n| !n.contains('/'))?;
            ["png", "jpg"]
                .iter()
                .map(|ext| root.join("icons").join(format!("{name}.{ext}")))
                .find(|p| usable(p))
        })
}

/// The cached image for one of Heroic's library entries.
fn cached_art(root: &Path, entry: &Value, banner: bool) -> Option<PathBuf> {
    // `art_square` is the tall poster Heroic's library shows; `art_cover` is
    // the wide banner, which is only a fallback.
    let keys: &[&str] = if banner {
        &["art_square", "art_cover"]
    } else {
        &["art_square"]
    };
    keys.iter().find_map(|key| {
        let url = entry[*key].as_str()?;
        let name: String = Sha256::digest(url.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let cached = root.join("images-cache").join(name);
        usable(&cached).then_some(cached)
    })
}

/// The game's folder is the install folder itself or one inside it: a store
/// records where it installed the game, and the game's own files (and so the
/// folder the app finds) are often a level or two below that.
fn inside(game_folder: &Path, install: &Path) -> bool {
    !install.as_os_str().is_empty() && game_folder.starts_with(install)
}

type Parsed = (std::time::SystemTime, Option<Arc<Value>>);

/// Heroic's library files are megabytes and a scan asks about every game, so each is
/// parsed once and kept until its modified time changes.
fn read_json(path: &Path) -> Option<Arc<Value>> {
    static KEPT: OnceLock<Mutex<HashMap<PathBuf, Parsed>>> = OnceLock::new();
    let modified = fs::metadata(path).and_then(|m| m.modified()).ok()?;
    let mut kept = KEPT
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, json)) = kept.get(path).filter(|(at, _)| *at == modified) {
        return json.clone();
    }
    let json = fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .map(Arc::new);
    kept.insert(path.to_path_buf(), (modified, json.clone()));
    json
}

/// A store game's library entry, found by the folder it's installed in:
/// `installed` says which game is in the folder, and the store's cached
/// library has its art.
fn store_entry(root: &Path, folder: &Path, store: &StoreFiles) -> Option<Value> {
    let installed = read_json(&root.join(store.installed))?;
    let app_name = store
        .installs(&installed)
        .find(|(_, path)| inside(folder, Path::new(path)))?
        .0;
    let library = read_json(&root.join("store_cache").join(store.library))?;
    library[store.list]
        .as_array()?
        .iter()
        .find(|g| g["app_name"].as_str() == Some(app_name.as_str()))
        .cloned()
}

/// Where one Heroic store keeps its installed games and its library.
struct StoreFiles {
    installed: &'static str,
    library: &'static str,
    /// The library file's key that holds the games.
    list: &'static str,
    /// Epic's installed file is an object keyed by game; GOG's is a list.
    keyed: bool,
}

impl StoreFiles {
    fn installs<'a>(&self, v: &'a Value) -> Box<dyn Iterator<Item = (String, &'a str)> + 'a> {
        let (name, path) = if self.keyed {
            ("app_name", "install_path")
        } else {
            ("appName", "install_path")
        };
        let items: Vec<&Value> = if self.keyed {
            v.as_object().into_iter().flat_map(|o| o.values()).collect()
        } else {
            v["installed"].as_array().into_iter().flatten().collect()
        };
        Box::new(
            items
                .into_iter()
                .filter_map(move |g| Some((g[name].as_str()?.to_string(), g[path].as_str()?))),
        )
    }
}

const STORES: [StoreFiles; 2] = [
    StoreFiles {
        installed: "gog_store/installed.json",
        library: "gog_library.json",
        list: "games",
        keyed: false,
    },
    StoreFiles {
        installed: "legendaryConfig/legendary/installed.json",
        library: "legendary_library.json",
        list: "library",
        keyed: true,
    },
];

/// Heroic's library entry for the game in a folder, and the Heroic folder it
/// came from.
fn heroic_entry(home: &Path, game_folder: &Path) -> Vec<(PathBuf, Value)> {
    heroic_roots(home)
        .into_iter()
        .flat_map(|root| {
            let sideloaded = read_json(&root.join("sideload_apps/library.json")).and_then(|json| {
                json["games"]
                    .as_array()?
                    .iter()
                    .find(|g| {
                        g["folder_name"]
                            .as_str()
                            .is_some_and(|f| inside(game_folder, Path::new(f)))
                    })
                    .cloned()
            });
            let stores: Vec<Value> = STORES
                .iter()
                .filter_map(|s| store_entry(&root, game_folder, s))
                .collect();
            sideloaded
                .into_iter()
                .chain(stores)
                .map(|e| (root.clone(), e))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The saved art for a game in Heroic, the banner too when `banner` is set.
pub fn heroic_cover(home: &Path, game_folder: &Path, banner: bool) -> Option<PathBuf> {
    heroic_entry(home, game_folder)
        .into_iter()
        .find_map(|(root, entry)| cached_art(&root, &entry, banner))
}

#[cfg(test)]
fn heroic_poster(home: &Path, game_folder: &Path) -> Option<PathBuf> {
    heroic_cover(home, game_folder, false)
}

/// The address of the poster Heroic shows for the game, for when its image
/// isn't saved on this PC.
pub fn heroic_poster_url(home: &Path, game_folder: &Path) -> Option<String> {
    heroic_entry(home, game_folder)
        .into_iter()
        .find_map(|(_, e)| {
            ["art_square", "art_cover"]
                .iter()
                .find_map(|k| e[*k].as_str().filter(|u| u.starts_with("http")))
                .map(str::to_string)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn hex(s: &str) -> String {
        Sha256::digest(s.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    #[test]
    fn a_library_file_is_parsed_once_and_again_when_it_changes() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("library.json");
        fs::write(&file, r#"{"n":1}"#).unwrap();
        let (a, b) = (read_json(&file).unwrap(), read_json(&file).unwrap());
        assert!(Arc::ptr_eq(&a, &b));
        fs::write(&file, r#"{"n":2}"#).unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(later)
            .unwrap();
        assert_eq!(read_json(&file).unwrap()["n"], 2);
    }

    #[test]
    fn heroic_art_is_found_by_hashing_the_url() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join(".config/heroic");
        let url = "https://cdn2.steamgriddb.com/grid/abc.jpg";
        put(
            &root.join("sideload_apps/library.json"),
            format!(r#"{{"games":[{{"folder_name":"/games/halo","art_cover":"{url}"}}]}}"#)
                .as_bytes(),
        );
        let cached = root.join("images-cache").join(hex(url));
        put(&cached, b"jpg");
        assert_eq!(
            heroic_cover(home.path(), Path::new("/games/halo"), true),
            Some(cached)
        );
        assert_eq!(
            heroic_cover(home.path(), Path::new("/games/other"), true),
            None
        );
    }

    #[test]
    fn heroics_own_game_icon_is_found_by_the_games_app_name() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join(".config/heroic");
        put(
            &root.join("sideload_apps/library.json"),
            br#"{"games":[{"folder_name":"/games/halo","app_name":"abc123"}]}"#,
        );
        assert_eq!(heroic_icon(home.path(), Path::new("/games/halo")), None);
        // GOG's are png, a sideloaded game's can be jpg.
        let icon = root.join("icons/abc123.jpg");
        put(&icon, b"jpg");
        assert_eq!(
            heroic_icon(home.path(), Path::new("/games/halo")),
            Some(icon)
        );
        assert_eq!(heroic_icon(home.path(), Path::new("/games/other")), None);
    }

    #[test]
    fn an_unparseable_library_file_gives_none() {
        let home = tempfile::tempdir().unwrap();
        put(
            &home
                .path()
                .join(".config/heroic/sideload_apps/library.json"),
            b"{ not json",
        );
        assert_eq!(heroic_cover(home.path(), Path::new("/g"), true), None);
    }

    fn root(home: &Path) -> std::path::PathBuf {
        home.join(".config/heroic")
    }

    fn cache(home: &Path, url: &str) -> std::path::PathBuf {
        let p = root(home).join("images-cache").join(hex(url));
        put(&p, b"img");
        p
    }

    #[test]
    fn a_gog_games_art_is_found_through_its_install_folder() {
        let home = tempfile::tempdir().unwrap();
        let r = root(home.path());
        put(
            &r.join("gog_store/installed.json"),
            br#"{"installed":[{"appName":"42","install_path":"/games/magic"}]}"#,
        );
        put(
            &r.join("store_cache/gog_library.json"),
            br#"{"games":[{"app_name":"42","art_cover":"https://x/cover","art_square":"https://x/square"}]}"#,
        );
        let art = cache(home.path(), "https://x/cover");
        assert_eq!(
            heroic_cover(home.path(), Path::new("/games/magic"), true),
            Some(art)
        );
    }

    #[test]
    fn the_square_art_is_used_when_only_it_was_cached() {
        let home = tempfile::tempdir().unwrap();
        let r = root(home.path());
        put(
            &r.join("gog_store/installed.json"),
            br#"{"installed":[{"appName":"42","install_path":"/games/magic"}]}"#,
        );
        put(
            &r.join("store_cache/gog_library.json"),
            br#"{"games":[{"app_name":"42","art_cover":"https://x/cover","art_square":"https://x/square"}]}"#,
        );
        let art = cache(home.path(), "https://x/square");
        assert_eq!(
            heroic_cover(home.path(), Path::new("/games/magic"), true),
            Some(art)
        );
    }

    #[test]
    fn an_epic_games_art_is_found_through_its_install_folder() {
        let home = tempfile::tempdir().unwrap();
        let r = root(home.path());
        put(
            &r.join("legendaryConfig/legendary/installed.json"),
            br#"{"abc":{"app_name":"abc","install_path":"/games/unreal"}}"#,
        );
        put(
            &r.join("store_cache/legendary_library.json"),
            br#"{"library":[{"app_name":"abc","art_cover":"https://e/cover","art_square":"https://e/square"}]}"#,
        );
        let art = cache(home.path(), "https://e/cover");
        assert_eq!(
            heroic_cover(home.path(), Path::new("/games/unreal"), true),
            Some(art)
        );
    }

    #[test]
    fn a_store_game_with_nothing_cached_has_no_art() {
        let home = tempfile::tempdir().unwrap();
        let r = root(home.path());
        put(
            &r.join("gog_store/installed.json"),
            br#"{"installed":[{"appName":"42","install_path":"/games/magic"}]}"#,
        );
        put(
            &r.join("store_cache/gog_library.json"),
            br#"{"games":[{"app_name":"42","art_cover":"https://x/cover"}]}"#,
        );
        assert_eq!(
            heroic_cover(home.path(), Path::new("/games/magic"), true),
            None
        );
    }

    #[test]
    fn the_tall_poster_is_preferred_to_the_wide_banner_when_both_are_cached() {
        // Heroic's `art_square` is the poster and `art_cover` the wide banner.
        let home = tempfile::tempdir().unwrap();
        let r = root(home.path());
        put(
            &r.join("gog_store/installed.json"),
            br#"{"installed":[{"appName":"42","install_path":"/games/magic"}]}"#,
        );
        put(
            &r.join("store_cache/gog_library.json"),
            br#"{"games":[{"app_name":"42","art_cover":"https://x/banner","art_square":"https://x/poster"}]}"#,
        );
        cache(home.path(), "https://x/banner");
        let poster = cache(home.path(), "https://x/poster");
        assert_eq!(
            heroic_cover(home.path(), Path::new("/games/magic"), true),
            Some(poster)
        );
    }

    #[test]
    fn a_cached_banner_is_only_a_last_resort_and_doesnt_count_as_a_poster() {
        let home = tempfile::tempdir().unwrap();
        let r = root(home.path());
        put(
            &r.join("gog_store/installed.json"),
            br#"{"installed":[{"appName":"42","install_path":"/games/magic"}]}"#,
        );
        put(
            &r.join("store_cache/gog_library.json"),
            br#"{"games":[{"app_name":"42","art_cover":"https://x/banner","art_square":"https://x/poster"}]}"#,
        );
        let banner = cache(home.path(), "https://x/banner");
        assert_eq!(heroic_poster(home.path(), Path::new("/games/magic")), None);
        assert_eq!(
            heroic_cover(home.path(), Path::new("/games/magic"), true),
            Some(banner)
        );
    }

    #[test]
    fn a_game_in_a_subfolder_of_the_launchers_install_folder_is_found() {
        // The game's own folder is often one level below what Heroic recorded.
        let home = tempfile::tempdir().unwrap();
        let r = root(home.path());
        put(
            &r.join("gog_store/installed.json"),
            br#"{"installed":[{"appName":"42","install_path":"/games/jedi"}]}"#,
        );
        put(
            &r.join("store_cache/gog_library.json"),
            br#"{"games":[{"app_name":"42","art_square":"https://x/poster"}]}"#,
        );
        let poster = cache(home.path(), "https://x/poster");
        assert_eq!(
            heroic_cover(home.path(), Path::new("/games/jedi/GameData"), false),
            Some(poster)
        );
        assert_eq!(
            heroic_poster_url(home.path(), Path::new("/games/jedi/GameData")).as_deref(),
            Some("https://x/poster")
        );
        // A different folder that only starts with the same letters is not it.
        assert_eq!(
            heroic_cover(home.path(), Path::new("/games/jedi2"), false),
            None
        );
    }

    #[test]
    fn an_empty_install_path_matches_nothing() {
        assert!(!inside(Path::new("/games/a"), Path::new("")));
        assert!(inside(Path::new("/games/a/b"), Path::new("/games/a")));
        assert!(!inside(Path::new("/games/ab"), Path::new("/games/a")));
    }
}
