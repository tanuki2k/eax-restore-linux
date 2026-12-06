//! Cover art, from what Steam and Heroic already cached on this machine.
//! A game neither has art for falls back to one `covers` downloaded earlier.
//! Every failure is `None`: a game without art gets the gradient cover.
//!
//! Steam keeps `<steam>/appcache/librarycache/<appid>/library_600x900.jpg`,
//! sometimes one folder further down. Heroic stores a sideloaded game's art
//! as a URL (`art_cover` in `sideload_apps/library.json`) and caches the
//! image as `images-cache/<SHA-256 of that URL>`.

use eax_restore::games::Entry;
use eax_restore::library::{heroic_roots, StoreKind};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

const STEAM_ROOTS: [&str; 3] = [
    ".steam/steam",
    ".local/share/Steam",
    ".var/app/com.valvesoftware.Steam/.local/share/Steam",
];
const STEAM_ART: &str = "library_600x900.jpg";

/// A file that exists and has something in it.
fn usable(p: &Path) -> bool {
    fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() > 0)
}

pub fn cover_for(e: &Entry, home: &Path) -> Option<PathBuf> {
    let steam_id = e
        .game
        .as_ref()
        .and_then(|g| g.stores.steam.as_ref())
        .map(|s| s.id);
    if e.store != Some(StoreKind::Gog) {
        if let Some(art) = steam_id.and_then(|id| steam_cover(home, id)) {
            return Some(art);
        }
    }
    e.path
        .as_deref()
        .and_then(|p| heroic_cover(home, p))
        .or_else(|| crate::covers::cached(home, &crate::covers::Want::of(e)))
}

fn steam_cover(home: &Path, app_id: u64) -> Option<PathBuf> {
    for root in STEAM_ROOTS {
        let dir = home
            .join(root)
            .join("appcache/librarycache")
            .join(app_id.to_string());
        let direct = dir.join(STEAM_ART);
        if usable(&direct) {
            return Some(direct);
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for sub in entries.flatten() {
            let nested = sub.path().join(STEAM_ART);
            if usable(&nested) {
                return Some(nested);
            }
        }
    }
    None
}

/// The cached image for one of Heroic's library entries. Heroic downloads the
/// cover for some games and the square art for others, so both are tried.
fn cached_art(root: &Path, entry: &Value) -> Option<PathBuf> {
    ["art_cover", "art_square"].iter().find_map(|key| {
        let url = entry[*key].as_str()?;
        let name: String = Sha256::digest(url.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let cached = root.join("images-cache").join(name);
        usable(&cached).then_some(cached)
    })
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

/// A store game's library entry, found by the folder it's installed in:
/// `installed` says which game is in the folder, and the store's cached
/// library has its art.
fn store_entry(root: &Path, folder: &Path, store: &StoreFiles) -> Option<Value> {
    let installed = read_json(&root.join(store.installed))?;
    let app_name = store
        .installs(&installed)
        .find(|(_, path)| Path::new(path) == folder)?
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

fn heroic_cover(home: &Path, game_folder: &Path) -> Option<PathBuf> {
    for root in heroic_roots(home) {
        let sideloaded = read_json(&root.join("sideload_apps/library.json")).and_then(|json| {
            json["games"]
                .as_array()?
                .iter()
                .find(|g| g["folder_name"].as_str().map(Path::new) == Some(game_folder))
                .cloned()
        });
        let found = sideloaded
            .into_iter()
            .chain(
                STORES
                    .iter()
                    .filter_map(|s| store_entry(&root, game_folder, s)),
            )
            .find_map(|entry| cached_art(&root, &entry));
        if found.is_some() {
            return found;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::fs;
    use std::path::Path;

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
    fn steam_art_is_found_by_app_id() {
        let home = tempfile::tempdir().unwrap();
        let art = home
            .path()
            .join(".steam/steam/appcache/librarycache/123/library_600x900.jpg");
        put(&art, b"jpg");
        assert_eq!(steam_cover(home.path(), 123), Some(art));
    }

    #[test]
    fn steam_art_under_the_data_folder_is_found() {
        let home = tempfile::tempdir().unwrap();
        let art = home
            .path()
            .join(".local/share/Steam/appcache/librarycache/9/library_600x900.jpg");
        put(&art, b"jpg");
        assert_eq!(steam_cover(home.path(), 9), Some(art));
    }

    #[test]
    fn steam_art_one_folder_down_is_found() {
        let home = tempfile::tempdir().unwrap();
        let art = home
            .path()
            .join(".steam/steam/appcache/librarycache/123/abc123/library_600x900.jpg");
        put(&art, b"jpg");
        assert_eq!(steam_cover(home.path(), 123), Some(art));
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
            heroic_cover(home.path(), Path::new("/games/halo")),
            Some(cached)
        );
        assert_eq!(heroic_cover(home.path(), Path::new("/games/other")), None);
    }

    #[test]
    fn a_missing_file_gives_none() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(steam_cover(home.path(), 1), None);
        assert_eq!(heroic_cover(home.path(), Path::new("/g")), None);
    }

    #[test]
    fn an_empty_file_gives_none() {
        let home = tempfile::tempdir().unwrap();
        put(
            &home
                .path()
                .join(".steam/steam/appcache/librarycache/5/library_600x900.jpg"),
            b"",
        );
        assert_eq!(steam_cover(home.path(), 5), None);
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
        assert_eq!(heroic_cover(home.path(), Path::new("/g")), None);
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
            heroic_cover(home.path(), Path::new("/games/magic")),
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
            heroic_cover(home.path(), Path::new("/games/magic")),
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
            heroic_cover(home.path(), Path::new("/games/unreal")),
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
        assert_eq!(heroic_cover(home.path(), Path::new("/games/magic")), None);
    }

    #[test]
    fn a_downloaded_cover_is_used_when_no_launcher_has_one() {
        let home = tempfile::tempdir().unwrap();
        let db = eax_restore::db::Database::parse(
            r#"{"games":[{"id":"g","name":"G","exe":"g.exe","stores":{"steam":{"id":7}},"eax":{"api":"directsound3d"}}]}"#,
        )
        .unwrap();
        let entry = Entry::database_only(db.games[0].clone());
        assert_eq!(cover_for(&entry, home.path()), None);
        let kept = crate::covers::dir(home.path()).join("steam-7.jpg");
        put(&kept, b"jpg");
        assert_eq!(cover_for(&entry, home.path()), Some(kept));
    }
}
