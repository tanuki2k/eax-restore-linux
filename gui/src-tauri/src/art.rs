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

/// The tall cover for a game, from Steam's or Heroic's own art or one kept by
/// `covers`. A wide banner Heroic happens to have saved comes last, and only
/// when there's nothing better.
pub fn cover_for(e: &Entry, home: &Path) -> Option<PathBuf> {
    poster_for(e, home).or_else(|| e.path.as_deref().and_then(|p| heroic_cover(home, p, true)))
}

/// [`cover_for`] without the banner fallback: what a game has when it needs
/// no download. Steam's own generated stand-in is the last thing it falls back
/// to, so a cover kept by `covers` is shown in its place.
pub fn poster_for(e: &Entry, home: &Path) -> Option<PathBuf> {
    best(
        steam_art_for(e, home),
        e.path.as_deref().and_then(|p| heroic_cover(home, p, false)),
        crate::covers::cached(home, &crate::covers::Want::of(e, home)),
    )
}

/// The order every cover follows: Steam's real art, then Heroic's poster, then
/// a cover kept by `covers`, and last Steam's generated stand-in.
fn best(steam: Option<PathBuf>, heroic: Option<PathBuf>, kept: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(art) = steam.as_ref().filter(|p| !is_stand_in(p)) {
        return Some(art.clone());
    }
    heroic.or(kept).or(steam)
}

/// The cover for a game known only by its store ids and name, such as an editor profile.
/// It follows the Library's order, without Heroic, which needs an install folder.
pub fn cover_for_ids(
    home: &Path,
    steam: Option<u64>,
    gog: Option<u64>,
    name: Option<&str>,
) -> Option<PathBuf> {
    let want = crate::covers::Want {
        steam,
        gog,
        url: None,
        name: name.map(str::to_string),
    };
    best(
        steam.and_then(|id| steam_cover(home, id)),
        None,
        crate::covers::cached(home, &want),
    )
}

/// [`has_only_stand_in`] for a game known only by its store ids.
pub fn only_stand_in_for_ids(home: &Path, steam: Option<u64>, gog: Option<u64>) -> bool {
    cover_for_ids(home, steam, gog, None).is_some_and(|p| is_stand_in(&p))
}

fn steam_art_for(e: &Entry, home: &Path) -> Option<PathBuf> {
    let steam_id = e
        .game
        .as_ref()
        .and_then(|g| g.stores.steam.as_ref())
        .map(|s| s.id);
    if e.store == Some(StoreKind::Gog) {
        return None;
    }
    steam_id.and_then(|id| steam_cover(home, id))
}

/// Steam makes a 600x900 image out of the banner for a game with no tall art,
/// and saves it as a PNG under the real art's `.jpg` name.
fn is_stand_in(p: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 4];
    fs::File::open(p)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok()
        && head == [0x89, b'P', b'N', b'G']
}

/// Steam's art for this game is only its generated stand-in, and nothing
/// better is kept yet, so a better cover is worth looking for.
pub fn has_only_stand_in(e: &Entry, home: &Path) -> bool {
    poster_for(e, home).is_some_and(|p| is_stand_in(&p))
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

/// Steam's small square icon for a game: the one file in its art folder named
/// by a 40-character hash, which Steam shows beside the game in its own list.
fn steam_icon(home: &Path, app_id: u64) -> Option<PathBuf> {
    for root in STEAM_ROOTS {
        let dir = home
            .join(root)
            .join("appcache/librarycache")
            .join(app_id.to_string());
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for f in entries.flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            let is_icon = name
                .strip_suffix(".jpg")
                .is_some_and(|h| h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit()));
            if is_icon && usable(&f.path()) {
                return Some(f.path());
            }
        }
    }
    None
}

/// The small icon the list view shows beside a game's name, when Steam has one.
pub fn icon_for(e: &Entry, home: &Path) -> Option<PathBuf> {
    e.game
        .as_ref()
        .and_then(|g| g.stores.steam.as_ref())
        .and_then(|s| steam_icon(home, s.id))
        .or_else(|| e.path.as_deref().and_then(|p| heroic_icon(home, p)))
}

/// The icon built into a Windows program, saved as an .ico the window can
/// show. For a game no launcher or store keeps art for.
pub fn exe_icon(home: &Path, exe: &Path) -> Option<PathBuf> {
    let meta = fs::metadata(exe).ok()?;
    // A program this big isn't worth reading for a 24px picture.
    if meta.len() > 200_000_000 {
        return None;
    }
    let key = format!(
        "{}\n{}\n{:?}",
        exe.display(),
        meta.len(),
        meta.modified().ok()
    );
    let hash: String = Sha256::digest(key.as_bytes())
        .iter()
        .take(12)
        .map(|b| format!("{b:02x}"))
        .collect();
    let file = crate::covers::dir(home).join(format!("exe-{hash}.ico"));
    if usable(&file) {
        return Some(file);
    }
    let ico = ico_from_pe(&fs::read(exe).ok()?)?;
    fs::create_dir_all(file.parent()?).ok()?;
    fs::write(&file, ico).ok()?;
    Some(file)
}

/// The first icon group in a program's resources, as the bytes of an .ico.
fn ico_from_pe(pe: &[u8]) -> Option<Vec<u8>> {
    let u16_at = |at: usize| {
        pe.get(at..at.checked_add(2)?)
            .map(|b| u16::from_le_bytes([b[0], b[1]]) as usize)
    };
    let u32_at = |at: usize| {
        pe.get(at..at.checked_add(4)?)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    };
    if pe.get(..2)? != b"MZ" {
        return None;
    }
    let coff = u32_at(0x3c)?;
    if pe.get(coff..coff + 4)? != b"PE\0\0" {
        return None;
    }
    let optional = coff + 24;
    // The data directories sit further in for a 64-bit program.
    let directories = optional + if u16_at(optional)? == 0x20b { 112 } else { 96 };
    let resources = u32_at(directories + 2 * 8)?;
    let sections = optional + u16_at(coff + 20)?;
    let count = u16_at(coff + 6)?;
    // Where an address in the loaded program is in the file.
    let offset = |rva: usize| {
        (0..count).find_map(|i| {
            let s = sections + i * 40;
            let start = u32_at(s + 12)?;
            let size = u32_at(s + 8)?.max(u32_at(s + 16)?);
            (rva >= start && rva - start < size).then(|| u32_at(s + 20).map(|p| p + rva - start))?
        })
    };
    let base = offset(resources)?;
    // A resource directory's (id, offset) entries.
    let entries = |dir: usize| -> Option<Vec<(usize, usize)>> {
        let n = u16_at(dir + 12)? + u16_at(dir + 14)?;
        (0..n)
            .map(|i| Some((u32_at(dir + 16 + i * 8)?, u32_at(dir + 20 + i * 8)?)))
            .collect()
    };
    let child = |at: usize| (at & 0x8000_0000 != 0).then(|| base + (at & 0x7fff_ffff));
    // Type, then name, then language; the data entry is at the bottom.
    let data = |mut at: usize| -> Option<&[u8]> {
        while let Some(dir) = child(at) {
            at = entries(dir)?.first()?.1;
            if at & 0x8000_0000 == 0 {
                break;
            }
        }
        let start = offset(u32_at(base + at)?)?;
        pe.get(start..start.checked_add(u32_at(base + at + 4)?)?)
    };
    let types = entries(base)?;
    let of_type = |id: usize| child(types.iter().find(|t| t.0 == id)?.1);
    const ICON: usize = 3;
    const GROUP_ICON: usize = 14;
    let group = data(entries(of_type(GROUP_ICON)?)?.first()?.1)?;
    let icons = entries(of_type(ICON)?)?;
    let images: Vec<(&[u8], &[u8])> = group
        .get(6..)?
        .as_chunks::<14>()
        .0
        .iter()
        .filter_map(|e| {
            let id = usize::from(u16::from_le_bytes([e[12], e[13]]));
            let image = data(icons.iter().find(|i| i.0 == id)?.1)?;
            Some((&e[..8], image))
        })
        .take(32)
        .collect();
    if images.is_empty() {
        return None;
    }
    let mut ico = vec![0, 0, 1, 0, images.len() as u8, 0];
    let mut at = 6 + 16 * images.len();
    for (head, image) in &images {
        ico.extend_from_slice(head);
        ico.extend_from_slice(&u32::try_from(image.len()).ok()?.to_le_bytes());
        ico.extend_from_slice(&u32::try_from(at).ok()?.to_le_bytes());
        at += image.len();
    }
    for (_, image) in &images {
        ico.extend_from_slice(image);
    }
    Some(ico)
}

/// [`icon_for`] for a game known only by its store id. A GOG game's app name
/// in Heroic is that id.
pub fn icon_for_ids(home: &Path, steam: Option<u64>, gog: Option<u64>) -> Option<PathBuf> {
    steam.and_then(|id| steam_icon(home, id)).or_else(|| {
        let id = gog?;
        heroic_roots(home)
            .into_iter()
            .flat_map(|root| ["png", "jpg"].map(|x| root.join(format!("icons/{id}.{x}"))))
            .find(|p| usable(p))
    })
}

/// Any picture Heroic saved for the game in this folder, banner included.
pub fn heroic_picture(home: &Path, game_folder: &Path) -> Option<PathBuf> {
    heroic_cover(home, game_folder, true)
}

/// The small square icon Heroic keeps for a game, named by its app name.
fn heroic_icon(home: &Path, game_folder: &Path) -> Option<PathBuf> {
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
fn heroic_cover(home: &Path, game_folder: &Path, banner: bool) -> Option<PathBuf> {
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
    fn a_profile_known_only_by_store_id_gets_the_librarys_cover_order() {
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        assert_eq!(cover_for_ids(h, Some(9), None, None), None);
        // Steam's generated stand-in is the last resort.
        let steam = h.join(".steam/steam/appcache/librarycache/9/library_600x900.jpg");
        put(&steam, b"\x89PNG....");
        assert_eq!(cover_for_ids(h, Some(9), None, None), Some(steam.clone()));
        assert!(only_stand_in_for_ids(h, Some(9), None));
        // A kept cover replaces it, and real Steam art beats a kept one.
        let kept = h.join(".local/share/eax-restore-linux/covers/steam-9.jpg");
        put(&kept, b"jpg");
        assert_eq!(cover_for_ids(h, Some(9), None, None), Some(kept.clone()));
        put(&steam, b"jpg");
        assert_eq!(cover_for_ids(h, Some(9), None, None), Some(steam));
        assert!(!only_stand_in_for_ids(h, Some(9), None));
        let gog = h.join(".local/share/eax-restore-linux/covers/gog-3.jpg");
        put(&gog, b"jpg");
        assert_eq!(cover_for_ids(h, None, Some(3), None), Some(gog));
    }

    #[test]
    fn steams_own_game_icon_is_found_and_other_art_is_not_mistaken_for_it() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join(".steam/steam/appcache/librarycache/55");
        put(&dir.join("library_600x900.jpg"), b"jpg");
        put(&dir.join("header.jpg"), b"jpg");
        assert_eq!(steam_icon(home.path(), 55), None);
        let icon = dir.join("35a4620f79e3ec4750d06978133455b2fa47763b.jpg");
        put(&icon, b"jpg");
        assert_eq!(steam_icon(home.path(), 55), Some(icon));
        assert_eq!(steam_icon(home.path(), 56), None);
    }

    /// A 32-bit program holding one icon group with one image.
    fn program_with_icon() -> Vec<u8> {
        let mut pe = vec![0u8; 0x400];
        let mut put =
            |at: usize, v: u32, n: usize| pe[at..at + n].copy_from_slice(&v.to_le_bytes()[..n]);
        put(0, 0x5a4d, 2);
        put(0x3c, 0x40, 4);
        put(0x40, 0x4550, 4);
        put(0x46, 1, 2); // sections
        put(0x54, 0xe0, 2); // optional header size
        put(0x58, 0x10b, 2);
        put(0x58 + 96 + 16, 0x1000, 4); // resource directory
        let section = 0x58 + 0xe0;
        put(section + 8, 0x200, 4);
        put(section + 12, 0x1000, 4);
        put(section + 16, 0x200, 4);
        put(section + 20, 0x200, 4);
        // Directories: root (two types), then a name and a language level each.
        let r = 0x200;
        put(r + 14, 2, 2);
        put(r + 16, 3, 4);
        put(r + 20, 0x8000_0040, 4);
        put(r + 24, 14, 4);
        put(r + 28, 0x8000_0080, 4);
        for (dir, id, next) in [
            (0x40, 7, 0x8000_0060),
            (0x60, 1033, 0xc0),
            (0x80, 1, 0x8000_00a0),
            (0xa0, 1033, 0xd0),
        ] {
            put(r + dir + 14, 1, 2);
            put(r + dir + 16, id, 4);
            put(r + dir + 20, next, 4);
        }
        put(r + 0xc0, 0x1100, 4); // the image
        put(r + 0xc4, 4, 4);
        put(r + 0xd0, 0x1120, 4); // the group
        put(r + 0xd4, 20, 4);
        put(0x300, 0xdead_beef, 4);
        put(0x322, 1, 2);
        put(0x324, 1, 2);
        put(0x326, 0x1010, 2); // 16 x 16
        put(0x332, 7, 2);
        pe
    }

    #[test]
    fn a_programs_own_icon_is_read_out_as_an_ico() {
        let ico = ico_from_pe(&program_with_icon()).unwrap();
        assert_eq!(&ico[..8], &[0, 0, 1, 0, 1, 0, 16, 16]);
        assert_eq!(&ico[14..22], &[4, 0, 0, 0, 22, 0, 0, 0]);
        assert_eq!(&ico[22..], &0xdead_beefu32.to_le_bytes());
        assert_eq!(ico_from_pe(b"MZ"), None);
        assert_eq!(ico_from_pe(b"not a program"), None);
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
            heroic_cover(home.path(), Path::new("/games/halo"), true),
            Some(cached)
        );
        assert_eq!(
            heroic_cover(home.path(), Path::new("/games/other"), true),
            None
        );
    }

    #[test]
    fn a_gog_games_icon_is_found_by_its_id_alone() {
        let home = tempfile::tempdir().unwrap();
        let icon = home.path().join(".config/heroic/icons/555.png");
        put(&icon, b"png");
        assert_eq!(icon_for_ids(home.path(), None, Some(555)), Some(icon));
        assert_eq!(icon_for_ids(home.path(), Some(555), None), None);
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
    fn a_missing_file_gives_none() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(steam_cover(home.path(), 1), None);
        assert_eq!(heroic_cover(home.path(), Path::new("/g"), true), None);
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

    #[test]
    fn a_cover_is_kept_for_an_install_of_another_store_than_the_database_lists() {
        // BioShock's shape: the database lists it under Steam only, while the
        // install is a GOG one. Steam's own art is skipped for a GOG install,
        // but the cover kept under the database's Steam id is the same game's.
        let home = tempfile::tempdir().unwrap();
        let db = eax_restore::db::Database::parse(
            r#"{"games":[{"id":"bioshock","name":"BioShock","exe":"Bioshock.exe",
                "stores":{"steam":{"id":7670}}}]}"#,
        )
        .unwrap();
        let mut entry = Entry::database_only(db.games[0].clone());
        entry.store = Some(StoreKind::Gog);
        entry.path = Some(PathBuf::from("/games/BioShock"));
        assert_eq!(cover_for(&entry, home.path()), None);
        let kept = crate::covers::dir(home.path()).join("steam-7670.jpg");
        put(&kept, b"jpg");
        assert_eq!(cover_for(&entry, home.path()), Some(kept));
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
