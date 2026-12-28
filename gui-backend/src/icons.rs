//! The small pictures shown beside a game's name: Steam's or Heroic's icon for
//! the game, or the one built into its program. Every failure is `None`.

use crate::artwork::{usable, STEAM_ROOTS};
use crate::heroic::heroic_icon;
use eax_restore::engine::detect::{exe_folder, exe_is_junk};
use eax_restore::games::Entry;
use eax_restore::library::heroic_roots;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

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

/// The small icon the list view shows beside a game's name: a launcher's or
/// SteamGridDB's, else the one built into the game's program.
pub fn icon_for(e: &Entry, home: &Path) -> Option<PathBuf> {
    store_icon(e, home).or_else(|| {
        let hint = e.game.as_ref().map_or("", |g| g.exe.as_str());
        let (folder, exe) = exe_folder(e.path.as_deref()?, hint);
        let own = folder.join(exe?);
        let stem = crate::artwork::Want::of(e, home).stem()?;
        exe_icon(home, &stem, &own)
    })
}

/// The other programs beside the game's, for a game whose own has no icon.
/// Baldur's Gate's launcher has the picture its game program lacks.
/// shortcut: first by name, so a bundled tool's icon can win; rank them if one does.
fn neighbours(folder: &Path) -> Vec<PathBuf> {
    let mut exes: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|f| f.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) && !exe_is_junk(p))
        .collect();
    exes.sort_by_key(|p| p.as_os_str().to_ascii_lowercase());
    exes
}

/// [`icon_for`] without the program's own, which is what decides whether
/// SteamGridDB is still asked.
pub fn store_icon(e: &Entry, home: &Path) -> Option<PathBuf> {
    e.game
        .as_ref()
        .and_then(|g| g.stores.steam.as_ref())
        .and_then(|s| steam_icon(home, s.id))
        .or_else(|| e.path.as_deref().and_then(|p| heroic_icon(home, p)))
        .or_else(|| gog_icon(e))
        // Last, the one SteamGridDB gave for it, kept by `artwork::fetch_icons`.
        .or_else(|| {
            let want = crate::artwork::Want::of(e, home);
            crate::artwork::cached_icon(home, &want)
        })
}

/// The icon GOG's installer leaves in a game's folder, which Heroic uses where
/// it is and keeps no copy of. The folder found for a game can be a level or two
/// below where it was installed.
fn gog_icon(e: &Entry) -> Option<PathBuf> {
    let id = e.game.as_ref()?.stores.gog.as_ref()?.id;
    let name = format!("goggame-{id}.ico");
    e.path
        .as_deref()?
        .ancestors()
        .take(3)
        .map(|folder| folder.join(&name))
        .find(|p| usable(p))
}

/// The icon built into a game's program, or into the first program next to it
/// that has one, saved as `icon-exe-<storeid>.ico`. For a game no
/// launcher or store keeps art for.
pub fn exe_icon(home: &Path, stem: &str, exe: &Path) -> Option<PathBuf> {
    let folder = exe.parent();
    // The folder too, so a program added beside it gets a look.
    let changed = [Some(exe), folder]
        .into_iter()
        .flatten()
        .filter_map(|p| fs::metadata(p).ok()?.modified().ok())
        .max()?;
    let file = crate::artwork::dir(home).join(format!(
        "{}.ico",
        crate::artwork::art_name("icon", "exe", stem)
    ));
    let fresh = fs::metadata(&file)
        .and_then(|m| m.modified())
        .is_ok_and(|saved| saved > changed);
    // An empty file is a game with no icon in its programs, so they aren't read again.
    if !fresh {
        let others = std::iter::once_with(|| folder.map(neighbours)).flatten();
        let ico = std::iter::once(exe.to_path_buf())
            .chain(others.flatten())
            // A program this big isn't worth reading for a 24px picture.
            .filter(|p| fs::metadata(p).is_ok_and(|m| m.len() <= 200_000_000))
            .find_map(|p| ico_from_pe(&fs::read(p).ok()?))
            .unwrap_or_default();
        fs::create_dir_all(file.parent()?).ok()?;
        fs::write(&file, ico).ok()?;
    }
    usable(&file).then_some(file)
}

/// Whether an icon image is the stock Windows "program" picture, which says less
/// than the game's cover does.
fn is_stock(image: &[u8]) -> bool {
    // The SHA-256 of its 32x32 16-colour image.
    const STOCK: [u8; 8] = [0xe2, 0xb3, 0x46, 0x3e, 0x25, 0x69, 0xfd, 0xc8];
    Sha256::digest(image)[..8] == STOCK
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
    if images.is_empty() || images.iter().any(|(_, image)| is_stock(image)) {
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
    icon_for_profile(home, steam, gog, None)
}

/// [`icon_for_ids`] that also knows the game's name, which is what a SteamGridDB icon is kept under for a game
/// no store sells.
pub fn icon_for_profile(
    home: &Path,
    steam: Option<u64>,
    gog: Option<u64>,
    name: Option<&str>,
) -> Option<PathBuf> {
    steam
        .and_then(|id| steam_icon(home, id))
        .or_else(|| {
            let id = gog?;
            heroic_roots(home)
                .into_iter()
                .flat_map(|root| ["png", "jpg"].map(|x| root.join(format!("icons/{id}.{x}"))))
                .find(|p| usable(p))
        })
        .or_else(|| crate::artwork::cached_icon_ids(home, steam, gog, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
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
    fn a_game_with_no_store_icon_gets_its_programs_own() {
        let home = tempfile::tempdir().unwrap();
        let game = home.path().join("game");
        put(&game.join("Game.exe"), &program_with_icon());
        let e = Entry {
            name: "Game".into(),
            status: eax_restore::games::Status::OnThisPc,
            game: None,
            store: None,
            via: None,
            path: Some(game),
            engine: None,
        };
        assert!(icon_for(&e, home.path()).is_some());
        // SteamGridDB is still asked for one.
        assert_eq!(store_icon(&e, home.path()), None);
    }

    #[test]
    fn a_program_beside_one_with_no_icon_lends_it_its_own() {
        let home = tempfile::tempdir().unwrap();
        let game = home.path().join("game");
        put(&game.join("BGMain.exe"), b"MZ");
        put(&game.join("unins000.exe"), &program_with_icon());
        let icon = || exe_icon(home.path(), "steam-1", &game.join("BGMain.exe"));
        assert_eq!(icon(), None);
        put(&game.join("Baldur.exe"), &program_with_icon());
        assert!(icon().is_some());
    }

    #[test]
    fn gogs_own_icon_file_is_found_from_a_folder_inside_the_install() {
        let home = tempfile::tempdir().unwrap();
        let game = home.path().join("game");
        put(&game.join("goggame-555.ico"), b"ico");
        let profile = serde_json::from_value(serde_json::json!({
            "name": "Game", "stores": { "gog": { "id": 555 } }
        }))
        .unwrap();
        let mut e = Entry::database_only(profile);
        e.path = Some(game.join("system"));
        assert_eq!(
            store_icon(&e, home.path()),
            Some(game.join("goggame-555.ico"))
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
}
