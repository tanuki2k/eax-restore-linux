//! Cover art, from what Steam and Heroic already cached on this machine.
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
    e.path.as_deref().and_then(|p| heroic_cover(home, p))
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

fn heroic_cover(home: &Path, game_folder: &Path) -> Option<PathBuf> {
    for root in heroic_roots(home) {
        let Ok(text) = fs::read_to_string(root.join("sideload_apps/library.json")) else {
            continue;
        };
        let Ok(json) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let url = json["games"].as_array().and_then(|games| {
            games
                .iter()
                .find(|g| g["folder_name"].as_str().map(Path::new) == Some(game_folder))
                .and_then(|g| g["art_cover"].as_str())
        });
        let Some(url) = url else { continue };
        let name: String = Sha256::digest(url.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let cached = root.join("images-cache").join(name);
        if usable(&cached) {
            return Some(cached);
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
}
