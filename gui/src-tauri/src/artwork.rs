//! Covers: what a game's tall cover is, and where to get one it doesn't have.
//!
//! One cover per game, found in this order: Steam's own art on this PC (unless
//! it's the PNG stand-in Steam makes for a game with none), Heroic's poster, then
//! one kept in `covers/`. A game with none is downloaded once and kept, by its
//! store ids: Steam's image server, GOG's catalogue, then SteamGridDB (with a key,
//! by Steam id or exact name), and last Steam's wide header. A game that comes up
//! empty is left alone for a week. Every failure is `None`: a game without art
//! gets the gradient cover.
//!
//! The Library and the Profile Editor share all of it, so both decide the same
//! way what needs a download.

use crate::heroic::{heroic_cover, heroic_poster_url};
use eax_restore::games::Entry;
use eax_restore::library::StoreKind;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

pub const STEAM_ROOTS: [&str; 3] = [
    ".steam/steam",
    ".local/share/Steam",
    ".var/app/com.valvesoftware.Steam/.local/share/Steam",
];
const STEAM_ART: &str = "library_600x900.jpg";

/// A file that exists and has something in it.
pub fn usable(p: &Path) -> bool {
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
        cached(home, &Want::of(e, home)),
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
    let want = Want {
        steam,
        gog,
        url: None,
        name: name.map(str::to_string),
    };
    best(
        steam.and_then(|id| steam_cover(home, id)),
        None,
        cached(home, &want),
    )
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

/// How long a game that found nothing is left alone. A game with a Steam id is
/// asked again daily, since Steam's art turns up late for new releases; one with
/// only a name or a GOG id waits a week.
const RETRY_STEAM: Duration = Duration::from_secs(24 * 3600);
const RETRY_OTHER: Duration = Duration::from_secs(7 * 24 * 3600);

/// The store ids a game's cover can be found by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Want {
    pub steam: Option<u64>,
    pub gog: Option<u64>,
    /// The poster address Heroic itself has for the game, which is the one
    /// its own library shows.
    pub url: Option<String>,
    /// The game's name, for a SteamGridDB search when there is no Steam id.
    pub name: Option<String>,
}

impl Want {
    pub fn of(e: &Entry, home: &Path) -> Want {
        let stores = e.game.as_ref().map(|g| &g.stores);
        Want {
            steam: stores.and_then(|s| s.steam.as_ref()).map(|s| s.id),
            gog: stores.and_then(|s| s.gog.as_ref()).map(|s| s.id),
            url: e.path.as_deref().and_then(|p| heroic_poster_url(home, p)),
            name: Some(e.name.clone()),
        }
    }

    fn retry_after(&self) -> Duration {
        if self.steam.is_some() {
            RETRY_STEAM
        } else {
            RETRY_OTHER
        }
    }

    /// The file name the cover is kept under.
    fn stem(&self) -> Option<String> {
        // Heroic's own poster is the one its library shows, so it's kept apart
        // from, and ahead of, anything fetched by store id.
        let hashed = |kind: &str, s: &str| {
            let hash: String = Sha256::digest(s.as_bytes())
                .iter()
                .take(8)
                .map(|b| format!("{b:02x}"))
                .collect();
            format!("{kind}-{hash}")
        };
        if let Some(url) = &self.url {
            return Some(hashed("heroic", url));
        }
        match (self.steam, self.gog) {
            (Some(id), _) => Some(format!("steam-{id}")),
            (None, Some(id)) => Some(format!("gog-{id}")),
            // A game no store sells has only its name to be kept under.
            _ => self.name.as_deref().map(|n| hashed("name", n)),
        }
    }
}

pub fn dir(home: &Path) -> PathBuf {
    home.join(".local/share/eax-restore-linux/covers")
}

pub fn cached(home: &Path, w: &Want) -> Option<PathBuf> {
    let path = dir(home).join(format!("{}.jpg", w.stem()?));
    fs::metadata(&path)
        .is_ok_and(|m| m.is_file() && m.len() > 0)
        .then_some(path)
}

/// Whether a game's cover is worth fetching: it has none, or, with a SteamGridDB
/// key, only the wide header or Steam's generated stand-in. The Library and the
/// Profile Editor both ask this, with the cover each is showing.
pub fn needs_cover(home: &Path, shown: Option<&Path>, w: &Want, has_key: bool) -> bool {
    shown.is_none_or(|p| has_key && (is_stand_in(p) || is_wide(home, w)))
}

/// Has an id to ask by and no recent empty answer, and either no cover yet or,
/// with a SteamGridDB key, only the wide header kept as a stand-in.
pub fn needs_download(home: &Path, w: &Want, has_key: bool) -> bool {
    let Some(stem) = w.stem() else { return false };
    let folder = dir(home);
    if cached(home, w).is_some() && !(has_key && is_wide(home, w)) {
        return false;
    }
    let tried = fs::metadata(folder.join(format!("{stem}.none")))
        .and_then(|m| m.modified())
        .ok();
    tried.is_none_or(|t| SystemTime::now().duration_since(t).unwrap_or_default() > w.retry_after())
}

/// Width and height from a JPEG or PNG header.
fn image_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        let n = |i: usize| Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?));
        return Some((n(16)?, n(20)?));
    }
    let mut i = 2;
    while i + 9 < b.len() {
        if b[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = b[i + 1];
        // Start-of-frame markers carry the size; C4, C8 and CC don't.
        if (0xC0..=0xCF).contains(&marker) && ![0xC4, 0xC8, 0xCC].contains(&marker) {
            let n = |j: usize| u32::from(u16::from_be_bytes([b[j], b[j + 1]]));
            return Some((n(i + 7), n(i + 5)));
        }
        let len = usize::from(u16::from_be_bytes([b[i + 2], b[i + 3]]));
        i += 2 + len.max(2);
    }
    None
}

/// The kept cover is a wide banner (Steam's header) standing in until a tall
/// one is found. Covers saved before the marker existed are told by their shape.
pub fn is_wide(home: &Path, w: &Want) -> bool {
    let Some(stem) = w.stem() else { return false };
    let folder = dir(home);
    if folder.join(format!("{stem}.wide")).exists() {
        return true;
    }
    fs::read(folder.join(format!("{stem}.jpg")))
        .ok()
        .and_then(|b| image_size(&b))
        .is_some_and(|(w, h)| w > h)
}

fn is_image(b: &[u8]) -> bool {
    b.starts_with(&[0xFF, 0xD8, 0xFF]) || b.starts_with(&[0x89, b'P', b'N', b'G'])
}

fn steam_url(id: u64, file: &str) -> String {
    format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/{file}")
}

/// Why a download gave nothing. `Gone` is the server saying there is none (a
/// 404); `Failed` is no answer at all (no network, a timeout, a bad key, a rate
/// limit), which says nothing about the game, so it's worth trying again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
    Gone,
    Failed,
}

/// What a download came to.
pub type Got = Result<Vec<u8>, Lost>;

/// An authorised download: the address, then the SteamGridDB key.
pub type GetAuth<'a> = &'a (dyn Fn(&str, &str) -> Got + Sync);

/// A plain download. `Sync` because [`fetch`] runs several at once.
pub type Get<'a> = &'a (dyn Fn(&str) -> Got + Sync);

/// How many covers are downloaded at the same time.
const AT_ONCE: usize = 6;

/// The least time between one request starting and the next, so a first load
/// doesn't hit the image servers all at once. Short in tests, which have no server.
const SPACING: Duration = if cfg!(test) {
    Duration::from_millis(5)
} else {
    Duration::from_millis(150)
};

const SGDB: &str = "https://www.steamgriddb.com/api/v2";
const SGDB_QUERY: &str = "?dimensions=600x900&types=static&limit=10";

/// Percent-encodes a name for a URL path.
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The address of the best tall grid in a SteamGridDB list: a jpg over a png.
fn best_grid(body: &[u8]) -> Option<String> {
    let json: Value = serde_json::from_slice(body).ok()?;
    let urls: Vec<&str> = json["data"]
        .as_array()?
        .iter()
        .filter_map(|g| g["url"].as_str())
        .collect();
    let ends = |u: &str, exts: &[&str]| {
        let u = u.to_ascii_lowercase();
        exts.iter().any(|e| u.ends_with(e))
    };
    // Only jpg and png are kept as covers; the app can't show anything else.
    urls.iter()
        .find(|u| ends(u, &[".jpg", ".jpeg"]))
        .or_else(|| urls.iter().find(|u| ends(u, &[".png"])))
        .map(|u| u.to_string())
}

/// A tall cover from SteamGridDB: by Steam id when there is one, else by the
/// game's name, taking only a result whose name is exactly ours and is the
/// only one with that name. No answer at all sets `failed`, so the game isn't
/// written off for a week over a bad key or a dropped connection.
fn sgdb_cover(
    w: &Want,
    key: &str,
    auth: GetAuth,
    image: &dyn Fn(&str) -> Option<Vec<u8>>,
    failed: &Cell<bool>,
) -> Option<Vec<u8>> {
    let ask = |url: &str| match auth(url, key) {
        Ok(body) => Some(body),
        Err(Lost::Gone) => None,
        Err(Lost::Failed) => {
            failed.set(true);
            None
        }
    };
    let list_url = match (w.steam, w.name.as_deref()) {
        (Some(id), _) => format!("{SGDB}/grids/steam/{id}{SGDB_QUERY}"),
        (None, Some(name)) => {
            let found = ask(&format!("{SGDB}/search/autocomplete/{}", encode(name)))?;
            let json: Value = serde_json::from_slice(&found).ok()?;
            let ids: Vec<u64> = json["data"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|g| {
                    g["name"]
                        .as_str()
                        .is_some_and(|n| n.eq_ignore_ascii_case(name))
                })
                .filter_map(|g| g["id"].as_u64())
                .collect();
            let [id] = ids[..] else { return None };
            format!("{SGDB}/grids/game/{id}{SGDB_QUERY}")
        }
        _ => return None,
    };
    let url = best_grid(&ask(&list_url)?)?;
    image(&url).filter(|b| is_image(b))
}

/// The config curl reads on stdin, so the key never shows in the process
/// list. Refuses anything that could end the line and add options.
fn curl_config(url: &str, key: &str) -> Option<String> {
    let bad = |s: &str| s.chars().any(|c| matches!(c, '\n' | '\r' | '"' | '\\'));
    (!bad(url) && !bad(key))
        .then(|| format!("header = \"Authorization: Bearer {key}\"\nurl = \"{url}\"\n"))
}

/// GOG's catalogue says where a game's tall cover is.
fn gog_url(id: u64, get: &dyn Fn(&str) -> Option<Vec<u8>>) -> Option<String> {
    let body = get(&format!(
        "https://gamesdb.gog.com/platforms/gog/external_releases/{id}"
    ))?;
    let json: Value = serde_json::from_slice(&body).ok()?;
    let format = json["game"]["vertical_cover"]["url_format"].as_str()?;
    // An empty formatter is the image at its full size.
    Some(format.replace("{formatter}", "").replace("{ext}", "jpg"))
}

/// What a game's cover is, in order: Heroic's poster, Steam's tall cover,
/// GOG's, SteamGridDB's (with a key), and last Steam's wide header. The bool
/// says it was the header, which a key can later replace. The second part says
/// some request got no answer, so the miss shouldn't be remembered.
fn download(
    w: &Want,
    get: Get,
    sgdb: Option<(&str, GetAuth)>,
    allow_header: bool,
) -> (Option<(Vec<u8>, bool)>, bool) {
    let failed = Cell::new(false);
    let body = |u: &str| match get(u) {
        Ok(b) => Some(b),
        Err(Lost::Gone) => None,
        Err(Lost::Failed) => {
            failed.set(true);
            None
        }
    };
    let image = |u: &str| body(u).filter(|b| is_image(b));
    let tall = w
        .url
        .as_deref()
        .and_then(image)
        .or_else(|| {
            w.steam
                .and_then(|id| image(&steam_url(id, "library_600x900.jpg")))
        })
        .or_else(|| {
            let url = gog_url(w.gog?, &body)?;
            image(&url)
        })
        .or_else(|| {
            let (key, auth) = sgdb?;
            sgdb_cover(w, key, auth, &body, &failed)
        });
    if let Some(bytes) = tall {
        return (Some((bytes, false)), false);
    }
    let header = if allow_header {
        w.steam
            .and_then(|id| image(&steam_url(id, "header.jpg")))
            .map(|b| (b, true))
    } else {
        None
    };
    (header, failed.get())
}

/// Forgets every "found nothing" marker, so a newly saved key gets a fresh go
/// at games that were given up on before it existed. Covers are kept.
pub fn forget_misses(home: &Path) {
    let Ok(entries) = fs::read_dir(dir(home)) else {
        return;
    };
    for e in entries.flatten() {
        if e.path().extension().is_some_and(|x| x == "none") {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// Saves a cover whole or not at all, so a window reading it never sees half.
fn write_whole(path: &Path, bytes: &[u8]) -> bool {
    let part = path.with_extension("part");
    fs::write(&part, bytes).is_ok() && fs::rename(&part, path).is_ok()
}

/// Downloads one game's cover and keeps it. True when a cover was saved.
fn save_one(home: &Path, w: &Want, get: Get, sgdb: Option<(&str, GetAuth)>) -> bool {
    let Some(stem) = w.stem() else { return false };
    let folder = dir(home);
    let upgrading = cached(home, w).is_some();
    let (found, failed) = download(w, get, sgdb, !upgrading);
    match found {
        Some((bytes, wide)) if write_whole(&folder.join(format!("{stem}.jpg")), &bytes) => {
            let _ = fs::remove_file(folder.join(format!("{stem}.none")));
            let marker = folder.join(format!("{stem}.wide"));
            if wide {
                let _ = fs::write(marker, b"");
            } else {
                let _ = fs::remove_file(marker);
            }
            true
        }
        // A failed SteamGridDB request says nothing about the game, so it's tried again.
        _ if failed => false,
        _ => {
            let _ = fs::write(folder.join(format!("{stem}.none")), b"");
            false
        }
    }
}

/// Downloads what's wanted, [`AT_ONCE`] at a time, and returns how many covers
/// were saved.
pub fn fetch(home: &Path, wants: &[Want], get: Get, sgdb: Option<(&str, GetAuth)>) -> usize {
    if fs::create_dir_all(dir(home)).is_err() {
        return 0;
    }
    // Two games can share a file, and two workers must not write it at once.
    let mut seen = std::collections::HashSet::new();
    let todo: Vec<&Want> = wants
        .iter()
        .filter(|w| needs_download(home, w, sgdb.is_some()))
        .filter(|w| w.stem().is_some_and(|s| seen.insert(s)))
        .collect();
    let (next, saved) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE.min(todo.len()) {
            scope.spawn(|| {
                while let Some(w) = todo.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if save_one(home, w, get, sgdb) {
                        saved.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    saved.into_inner()
}

/// Waits until [`SPACING`] has passed since the last request started, whichever
/// worker made it. The wait is held, so requests queue up in turn.
fn pace() {
    static NEXT: Mutex<Option<Instant>> = Mutex::new(None);
    let mut at = NEXT.lock().unwrap_or_else(|e| e.into_inner());
    let start = at.unwrap_or_else(Instant::now).max(Instant::now());
    std::thread::sleep(start.saturating_duration_since(Instant::now()));
    *at = Some(start + SPACING);
}

/// What curl printed: the body, a newline, then the HTTP status it was asked to
/// write out. Only a 404 or 410 says the thing isn't there; anything else
/// without a body (a 5xx, a 429, `000` for no answer) is worth asking again.
fn reply(mut stdout: Vec<u8>) -> Got {
    let cut = stdout
        .iter()
        .rposition(|&b| b == b'\n')
        .ok_or(Lost::Failed)?;
    let code: u16 = std::str::from_utf8(&stdout[cut + 1..])
        .ok()
        .and_then(|c| c.trim().parse().ok())
        .ok_or(Lost::Failed)?;
    match code {
        200..=299 => {
            stdout.truncate(cut);
            Ok(stdout)
        }
        404 | 410 => Err(Lost::Gone),
        _ => Err(Lost::Failed),
    }
}

/// One download with curl, the way the rest of the app fetches things.
pub fn curl(url: &str) -> Got {
    pace();
    let out = eax_restore::host_env::command("curl")
        .args([
            "-sSL",
            "--proto",
            "=http,https",
            "--connect-timeout",
            "5",
            "--max-time",
            "20",
            "-w",
            "\n%{http_code}",
            "--url",
            url,
        ])
        .output()
        .map_err(|_| Lost::Failed)?;
    reply(out.stdout)
}

/// One download with curl that sends a SteamGridDB key, given to curl on stdin.
pub fn curl_auth(url: &str, key: &str) -> Got {
    use std::io::Write;
    use std::process::Stdio;
    let config = curl_config(url, key).ok_or(Lost::Failed)?;
    pace();
    let mut child = eax_restore::host_env::command("curl")
        .args([
            "-sS",
            "--connect-timeout",
            "5",
            "--max-time",
            "20",
            "-w",
            "\n%{http_code}",
            "-K",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Lost::Failed)?;
    child
        .stdin
        .take()
        .ok_or(Lost::Failed)?
        .write_all(config.as_bytes())
        .map_err(|_| Lost::Failed)?;
    let out = child.wait_with_output().map_err(|_| Lost::Failed)?;
    reply(out.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard};

    /// `RefCell` for a downloader that has to be `Sync`.
    struct RefCell<T>(Mutex<T>);
    impl<T> RefCell<T> {
        fn new(v: T) -> Self {
            Self(Mutex::new(v))
        }
        fn borrow(&self) -> MutexGuard<'_, T> {
            self.0.lock().unwrap()
        }
        fn borrow_mut(&self) -> MutexGuard<'_, T> {
            self.0.lock().unwrap()
        }
    }
    use std::fs;

    fn put(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3];

    /// Most tests fetch with no SteamGridDB key.
    fn fetch(home: &Path, wants: &[Want], get: Get) -> usize {
        super::fetch(home, wants, get, None)
    }

    const GRIDS_7: &str =
        "https://www.steamgriddb.com/api/v2/grids/steam/7?dimensions=600x900&types=static&limit=10";
    const GRID_JPG: &str = "https://cdn.steamgriddb.com/grid/a.jpg";
    const GRID_PNG: &str = "https://cdn.steamgriddb.com/grid/b.png";

    /// An authorised downloader that records `url key` for every request.
    fn api<'a>(
        known: &'a [(&'a str, &'a [u8])],
        asked: &'a RefCell<Vec<String>>,
    ) -> impl Fn(&str, &str) -> Got + 'a {
        move |url, key| {
            asked.borrow_mut().push(format!("{url} {key}"));
            known
                .iter()
                .find(|(u, _)| *u == url)
                .map(|(_, b)| b.to_vec())
                .ok_or(Lost::Gone)
        }
    }

    fn with_key<'a>(home: &Path, wants: &[Want], get: Get, auth: GetAuth<'a>) -> usize {
        super::fetch(home, wants, get, Some(("K", auth)))
    }

    #[test]
    fn steamgriddb_replaces_the_wide_header_when_a_key_is_set() {
        let home = tempfile::tempdir().unwrap();
        let (a, b) = (RefCell::new(vec![]), RefCell::new(vec![]));
        let grids: &[u8] =
            br#"{"success":true,"data":[{"url":"https://cdn.steamgriddb.com/grid/b.png"},{"url":"https://cdn.steamgriddb.com/grid/a.jpg"}]}"#;
        let got = with_key(
            home.path(),
            &[want(Some(7), None)],
            &net(
                &[(GRID_JPG, JPEG), (GRID_PNG, JPEG), (STEAM_HEADER, JPEG)],
                &a,
            ),
            &api(&[(GRIDS_7, grids)], &b),
        );
        assert_eq!(got, 1);
        assert_eq!(*b.borrow(), [format!("{GRIDS_7} K")]);
        // The jpg is chosen over the earlier png, and the header is never downloaded.
        assert_eq!(*a.borrow(), [STEAM_COVER, GRID_JPG]);
        let w = want(Some(7), None);
        assert!(!dir(home.path()).join("steam-7.wide").exists());
        assert!(cached(home.path(), &w).is_some());
    }

    #[test]
    fn without_a_key_the_header_is_kept_and_marked_wide() {
        let home = tempfile::tempdir().unwrap();
        let asked = RefCell::new(vec![]);
        fetch(
            home.path(),
            &[want(Some(7), None)],
            &net(&[(STEAM_HEADER, JPEG)], &asked),
        );
        assert!(dir(home.path()).join("steam-7.wide").exists());
    }

    #[test]
    fn a_wide_cover_is_asked_again_with_a_key_and_upgraded() {
        let home = tempfile::tempdir().unwrap();
        let w = want(Some(7), None);
        fetch(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[(STEAM_HEADER, JPEG)], &RefCell::new(vec![])),
        );
        assert!(!needs_download(home.path(), &w, false));
        assert!(needs_download(home.path(), &w, true));
        let grids: &[u8] = br#"{"data":[{"url":"https://cdn.steamgriddb.com/grid/a.jpg"}]}"#;
        let new: &[u8] = &[0xFF, 0xD8, 0xFF, 9, 9];
        let got = with_key(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[(GRID_JPG, new)], &RefCell::new(vec![])),
            &api(&[(GRIDS_7, grids)], &RefCell::new(vec![])),
        );
        assert_eq!(got, 1);
        assert_eq!(fs::read(cached(home.path(), &w).unwrap()).unwrap(), new);
        assert!(!dir(home.path()).join("steam-7.wide").exists());
    }

    #[test]
    fn an_upgrade_that_finds_nothing_keeps_the_header_and_waits_a_week() {
        let home = tempfile::tempdir().unwrap();
        let w = want(Some(7), None);
        fetch(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[(STEAM_HEADER, JPEG)], &RefCell::new(vec![])),
        );
        let empty: &[u8] = br#"{"data":[]}"#;
        let got = with_key(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[], &RefCell::new(vec![])),
            &api(&[(GRIDS_7, empty)], &RefCell::new(vec![])),
        );
        assert_eq!(got, 0);
        assert_eq!(fs::read(cached(home.path(), &w).unwrap()).unwrap(), JPEG);
        assert!(dir(home.path()).join("steam-7.wide").exists());
        assert!(!needs_download(home.path(), &w, true));
    }

    #[test]
    fn a_game_no_store_sells_gets_a_cover_kept_by_name() {
        let home = tempfile::tempdir().unwrap();
        let w = Want {
            steam: None,
            gog: None,
            url: None,
            name: Some("DS9".into()),
        };
        let search = "https://www.steamgriddb.com/api/v2/search/autocomplete/DS9";
        let grids = "https://www.steamgriddb.com/api/v2/grids/game/2?dimensions=600x900&types=static&limit=10";
        let hits: &[u8] = br#"{"data":[{"id":2,"name":"DS9"}]}"#;
        let list: &[u8] = br#"{"data":[{"url":"https://cdn.steamgriddb.com/grid/a.jpg"}]}"#;
        let got = with_key(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[(GRID_JPG, JPEG)], &RefCell::new(vec![])),
            &api(&[(search, hits), (grids, list)], &RefCell::new(vec![])),
        );
        assert_eq!(got, 1);
        assert!(cached(home.path(), &w).is_some());
    }

    #[test]
    fn a_game_with_no_steam_id_is_searched_by_name_and_only_an_exact_name_counts() {
        let home = tempfile::tempdir().unwrap();
        let w = Want {
            steam: None,
            gog: Some(5),
            url: None,
            name: Some("Deus Ex".into()),
        };
        let search = "https://www.steamgriddb.com/api/v2/search/autocomplete/Deus%20Ex";
        let hits: &[u8] =
            br#"{"data":[{"id":1,"name":"Deus Ex: Human Revolution"},{"id":2,"name":"deus ex"}]}"#;
        let grids2 = "https://www.steamgriddb.com/api/v2/grids/game/2?dimensions=600x900&types=static&limit=10";
        let list: &[u8] = br#"{"data":[{"url":"https://cdn.steamgriddb.com/grid/a.jpg"}]}"#;
        let asked = RefCell::new(vec![]);
        let got = with_key(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[(GRID_JPG, JPEG)], &RefCell::new(vec![])),
            &api(&[(search, hits), (grids2, list)], &asked),
        );
        assert_eq!(got, 1);
        assert_eq!(
            *asked.borrow(),
            [format!("{search} K"), format!("{grids2} K")]
        );

        // No result with the same name: nothing is taken.
        let other = tempfile::tempdir().unwrap();
        let miss: &[u8] = br#"{"data":[{"id":1,"name":"Deus Ex: Human Revolution"}]}"#;
        let got = with_key(
            other.path(),
            std::slice::from_ref(&w),
            &net(&[(GRID_JPG, JPEG)], &RefCell::new(vec![])),
            &api(&[(search, miss)], &RefCell::new(vec![])),
        );
        assert_eq!(got, 0);
    }

    #[test]
    fn bad_answers_from_steamgriddb_fall_through_to_the_header() {
        for body in [&b"{nope"[..], br#"{"data":[]}"#, br#"{"success":false}"#] {
            let home = tempfile::tempdir().unwrap();
            let got = with_key(
                home.path(),
                &[want(Some(7), None)],
                &net(&[(STEAM_HEADER, JPEG)], &RefCell::new(vec![])),
                &api(&[(GRIDS_7, body)], &RefCell::new(vec![])),
            );
            assert_eq!(got, 1);
            assert!(dir(home.path()).join("steam-7.wide").exists());
        }
        // A grid that downloads as something other than an image is passed over too.
        let home = tempfile::tempdir().unwrap();
        let list: &[u8] = br#"{"data":[{"url":"https://cdn.steamgriddb.com/grid/a.jpg"}]}"#;
        let got = with_key(
            home.path(),
            &[want(Some(7), None)],
            &net(
                &[(GRID_JPG, b"<html>"), (STEAM_HEADER, JPEG)],
                &RefCell::new(vec![]),
            ),
            &api(&[(GRIDS_7, list)], &RefCell::new(vec![])),
        );
        assert_eq!(got, 1);
        assert!(dir(home.path()).join("steam-7.wide").exists());
    }

    /// A JPEG header of the given size: SOI, then a baseline frame marker.
    fn jpeg_sized(w: u16, h: u16) -> Vec<u8> {
        let mut b = vec![0xFF, 0xD8, 0xFF, 0xC0, 0, 17, 8];
        b.extend(h.to_be_bytes());
        b.extend(w.to_be_bytes());
        b.extend([3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
        b
    }

    #[test]
    fn a_banner_saved_before_markers_existed_is_still_upgraded_with_a_key() {
        let home = tempfile::tempdir().unwrap();
        let w = want(Some(7), None);
        fs::create_dir_all(dir(home.path())).unwrap();
        fs::write(dir(home.path()).join("steam-7.jpg"), jpeg_sized(460, 215)).unwrap();
        assert!(is_wide(home.path(), &w));
        assert!(needs_download(home.path(), &w, true));
        assert!(!needs_download(home.path(), &w, false));
        // A tall cover with no marker is left alone.
        fs::write(dir(home.path()).join("steam-7.jpg"), jpeg_sized(300, 450)).unwrap();
        assert!(!is_wide(home.path(), &w));
        assert!(!needs_download(home.path(), &w, true));
    }

    #[test]
    fn image_sizes_are_read_from_jpeg_and_png_headers() {
        assert_eq!(image_size(&jpeg_sized(460, 215)), Some((460, 215)));
        let mut png = vec![
            0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 13, b'I', b'H', b'D', b'R',
        ];
        png.extend(600u32.to_be_bytes());
        png.extend(900u32.to_be_bytes());
        assert_eq!(image_size(&png), Some((600, 900)));
        assert_eq!(image_size(&[1, 2, 3]), None);
    }

    #[test]
    fn two_games_with_the_same_name_are_ambiguous_so_nothing_is_taken() {
        let home = tempfile::tempdir().unwrap();
        let w = Want {
            steam: None,
            gog: Some(5),
            url: None,
            name: Some("Prey".into()),
        };
        let search = "https://www.steamgriddb.com/api/v2/search/autocomplete/Prey";
        let hits: &[u8] = br#"{"data":[{"id":1,"name":"Prey"},{"id":2,"name":"Prey"}]}"#;
        let got = with_key(
            home.path(),
            &[w],
            &net(&[(GRID_JPG, JPEG)], &RefCell::new(vec![])),
            &api(&[(search, hits)], &RefCell::new(vec![])),
        );
        assert_eq!(got, 0);
    }

    #[test]
    fn a_png_is_used_when_a_webp_comes_first() {
        let list: &[u8] = br#"{"data":[{"url":"https://x/a.webp"},{"url":"https://x/b.png"}]}"#;
        assert_eq!(best_grid(list).as_deref(), Some("https://x/b.png"));
        let only_webp: &[u8] = br#"{"data":[{"url":"https://x/a.webp"}]}"#;
        assert_eq!(best_grid(only_webp), None);
    }

    #[test]
    fn a_failed_steamgriddb_request_is_not_remembered_but_an_empty_answer_is() {
        // A 401, a 429 or no network all look like "no answer": try again next time.
        let home = tempfile::tempdir().unwrap();
        let w = want(Some(7), None);
        let failing = |_: &str, _: &str| Err(Lost::Failed);
        let got = with_key(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[], &RefCell::new(vec![])),
            &failing,
        );
        assert_eq!(got, 0);
        assert!(!dir(home.path()).join("steam-7.none").exists());
        assert!(needs_download(home.path(), &w, true));

        // SteamGridDB answering with no grids is a real "nothing": wait.
        let empty: &[u8] = br#"{"data":[]}"#;
        with_key(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[], &RefCell::new(vec![])),
            &api(&[(GRIDS_7, empty)], &RefCell::new(vec![])),
        );
        assert!(dir(home.path()).join("steam-7.none").exists());
    }

    #[test]
    fn a_new_key_clears_the_waiting_markers_but_keeps_the_covers() {
        let home = tempfile::tempdir().unwrap();
        let d = dir(home.path());
        fs::create_dir_all(&d).unwrap();
        for f in [
            "steam-1.none",
            "steam-2.none",
            "steam-3.jpg",
            "steam-3.wide",
        ] {
            fs::write(d.join(f), b"x").unwrap();
        }
        forget_misses(home.path());
        assert!(!d.join("steam-1.none").exists() && !d.join("steam-2.none").exists());
        assert!(d.join("steam-3.jpg").exists() && d.join("steam-3.wide").exists());
    }

    #[test]
    fn the_curl_config_refuses_a_key_or_address_that_could_add_options() {
        assert_eq!(
            curl_config("https://x/y", "abc123").as_deref(),
            Some("header = \"Authorization: Bearer abc123\"\nurl = \"https://x/y\"\n")
        );
        for bad in ["a\nb", "a\"b", "a\\b", "a\rb"] {
            assert_eq!(curl_config("https://x/y", bad), None);
            assert_eq!(curl_config(bad, "key"), None);
        }
    }

    fn want(steam: Option<u64>, gog: Option<u64>) -> Want {
        Want {
            steam,
            gog,
            url: None,
            name: None,
        }
    }

    /// A downloader that knows some addresses and records every request.
    fn net<'a>(
        known: &'a [(&'a str, &'a [u8])],
        asked: &'a RefCell<Vec<String>>,
    ) -> impl Fn(&str) -> Got + 'a {
        move |url| {
            asked.borrow_mut().push(url.to_string());
            known
                .iter()
                .find(|(u, _)| *u == url)
                .map(|(_, b)| b.to_vec())
                .ok_or(Lost::Gone)
        }
    }

    const STEAM_COVER: &str =
        "https://cdn.cloudflare.steamstatic.com/steam/apps/7/library_600x900.jpg";
    const STEAM_HEADER: &str = "https://cdn.cloudflare.steamstatic.com/steam/apps/7/header.jpg";

    #[test]
    fn a_steam_cover_is_downloaded_and_kept() {
        let home = tempfile::tempdir().unwrap();
        let asked = RefCell::new(vec![]);
        let got = fetch(
            home.path(),
            &[want(Some(7), None)],
            &net(&[(STEAM_COVER, JPEG)], &asked),
        );
        assert_eq!(got, 1);
        assert_eq!(
            fs::read(cached(home.path(), &want(Some(7), None)).unwrap()).unwrap(),
            JPEG
        );
    }

    #[test]
    fn the_header_is_used_when_there_is_no_tall_cover() {
        let home = tempfile::tempdir().unwrap();
        let asked = RefCell::new(vec![]);
        fetch(
            home.path(),
            &[want(Some(7), None)],
            &net(&[(STEAM_HEADER, JPEG)], &asked),
        );
        assert_eq!(*asked.borrow(), [STEAM_COVER, STEAM_HEADER]);
        assert!(cached(home.path(), &want(Some(7), None)).is_some());
    }

    #[test]
    fn a_gog_cover_comes_from_the_address_gog_gives() {
        let home = tempfile::tempdir().unwrap();
        let asked = RefCell::new(vec![]);
        let api = "https://gamesdb.gog.com/platforms/gog/external_releases/99";
        let json: &[u8] =
            br#"{"game":{"vertical_cover":{"url_format":"https://images.gog.com/abc{formatter}.{ext}"}}}"#;
        let got = fetch(
            home.path(),
            &[want(None, Some(99))],
            &net(
                &[(api, json), ("https://images.gog.com/abc.jpg", JPEG)],
                &asked,
            ),
        );
        assert_eq!(got, 1);
        assert!(cached(home.path(), &want(None, Some(99))).is_some());
    }

    #[test]
    fn steam_is_tried_before_gog_and_gog_is_skipped_once_steam_has_it() {
        let home = tempfile::tempdir().unwrap();
        let asked = RefCell::new(vec![]);
        fetch(
            home.path(),
            &[want(Some(7), Some(99))],
            &net(&[(STEAM_COVER, JPEG)], &asked),
        );
        assert_eq!(*asked.borrow(), [STEAM_COVER]);
    }

    #[test]
    fn something_that_isnt_an_image_is_not_kept() {
        let home = tempfile::tempdir().unwrap();
        let asked = RefCell::new(vec![]);
        let got = fetch(
            home.path(),
            &[want(Some(7), None)],
            &net(
                &[(STEAM_COVER, b"<html>nope</html>"), (STEAM_HEADER, b"")],
                &asked,
            ),
        );
        assert_eq!(got, 0);
        assert!(cached(home.path(), &want(Some(7), None)).is_none());
    }

    #[test]
    fn a_game_that_found_nothing_is_not_asked_again_for_a_week() {
        let home = tempfile::tempdir().unwrap();
        let asked = RefCell::new(vec![]);
        let w = want(Some(7), None);
        fetch(home.path(), std::slice::from_ref(&w), &net(&[], &asked));
        assert!(!asked.borrow().is_empty());
        asked.borrow_mut().clear();
        assert!(
            !needs_download(home.path(), &w, false),
            "marker should hold it back"
        );
        fetch(home.path(), std::slice::from_ref(&w), &net(&[], &asked));
        assert!(asked.borrow().is_empty());
    }

    #[test]
    fn an_old_marker_lets_it_try_again() {
        let home = tempfile::tempdir().unwrap();
        let w = want(Some(7), None);
        fetch(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[], &RefCell::new(vec![])),
        );
        let marker = dir(home.path()).join("steam-7.none");
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(8 * 24 * 3600);
        fs::File::options()
            .write(true)
            .open(&marker)
            .unwrap()
            .set_modified(old)
            .unwrap();
        assert!(needs_download(home.path(), &w, false));
    }

    #[test]
    fn a_game_with_no_store_id_has_nothing_to_ask_for() {
        let home = tempfile::tempdir().unwrap();
        let asked = RefCell::new(vec![]);
        assert_eq!(
            fetch(home.path(), &[want(None, None)], &net(&[], &asked)),
            0
        );
        assert!(asked.borrow().is_empty());
        assert!(!needs_download(home.path(), &want(None, None), false));
    }

    #[test]
    fn a_kept_cover_is_not_downloaded_again() {
        let home = tempfile::tempdir().unwrap();
        let w = want(Some(7), None);
        fetch(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[(STEAM_COVER, JPEG)], &RefCell::new(vec![])),
        );
        assert!(!needs_download(home.path(), &w, false));
    }

    #[test]
    fn heroics_own_poster_address_is_tried_first_and_keeps_a_game_with_no_ids() {
        let home = tempfile::tempdir().unwrap();
        let asked = RefCell::new(vec![]);
        let w = Want {
            steam: None,
            gog: None,
            url: Some("https://images.gog.com/p.jpg?namespace=gamesdb".into()),
            name: None,
        };
        let got = fetch(
            home.path(),
            std::slice::from_ref(&w),
            &net(
                &[("https://images.gog.com/p.jpg?namespace=gamesdb", JPEG)],
                &asked,
            ),
        );
        assert_eq!(got, 1);
        assert!(cached(home.path(), &w).is_some());
        let w2 = Want {
            steam: Some(7),
            url: Some("https://images.gog.com/other.jpg".into()),
            ..w
        };
        let asked2 = RefCell::new(vec![]);
        fetch(home.path(), &[w2], &net(&[(STEAM_COVER, JPEG)], &asked2));
        assert_eq!(asked2.borrow()[0], "https://images.gog.com/other.jpg");
    }

    #[test]
    fn heroics_poster_is_not_hidden_by_an_older_steam_download() {
        let home = tempfile::tempdir().unwrap();
        // An earlier run kept Steam's wide header for this game.
        fs::create_dir_all(dir(home.path())).unwrap();
        fs::write(dir(home.path()).join("steam-7.jpg"), JPEG).unwrap();
        let w = Want {
            steam: Some(7),
            gog: None,
            url: Some("https://images.gog.com/p.jpg".into()),
            name: None,
        };
        assert!(cached(home.path(), &w).is_none());
        assert!(needs_download(home.path(), &w, false));
        let asked = RefCell::new(vec![]);
        fetch(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[("https://images.gog.com/p.jpg", JPEG)], &asked),
        );
        assert!(cached(home.path(), &w).is_some());
    }

    /// With a key, is the cover shown for Steam game `id` one worth replacing?
    fn wants_a_better_one(h: &Path, id: u64) -> bool {
        let shown = cover_for_ids(h, Some(id), None, None);
        needs_cover(h, shown.as_deref(), &want(Some(id), None), true)
    }

    #[test]
    fn covers_download_up_to_six_at_a_time_and_every_one_is_kept() {
        use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
        let home = tempfile::tempdir().unwrap();
        let (active, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let get = |_: &str| {
            let now = active.fetch_add(1, SeqCst) + 1;
            most.fetch_max(now, SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(50));
            active.fetch_sub(1, SeqCst);
            Ok(JPEG.to_vec())
        };
        // Two games with one Steam id share a file, so it's downloaded once.
        let mut wants: Vec<Want> = (1..=10).map(|id| want(Some(id), None)).collect();
        wants.push(want(Some(1), None));
        assert_eq!(fetch(home.path(), &wants, &get), 10);
        let most = most.load(SeqCst);
        assert!((2..=AT_ONCE).contains(&most), "{most} at once");
        for id in 1..=10 {
            assert!(cached(home.path(), &want(Some(id), None)).is_some());
        }
    }

    #[test]
    fn requests_are_paced_the_spacing_apart_whichever_worker_makes_them() {
        let began = Instant::now();
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| (0..3).for_each(|_| pace()));
            }
        });
        // Twelve requests leave eleven gaps, however the workers share them.
        assert!(began.elapsed() >= SPACING * 11 - Duration::from_millis(2));
    }

    /// Curl's output for a status: the body, a newline, then the code.
    fn out(body: &[u8], code: &str) -> Vec<u8> {
        [body, b"\n", code.as_bytes()].concat()
    }

    #[test]
    fn only_a_404_or_410_says_there_is_no_cover() {
        assert_eq!(
            reply(out(b"\xFF\xD8\nbody", "200")),
            Ok(b"\xFF\xD8\nbody".to_vec())
        );
        assert_eq!(reply(out(b"", "404")), Err(Lost::Gone));
        assert_eq!(reply(out(b"", "410")), Err(Lost::Gone));
        // No answer, a rate limit, a server error and garbled output are all "try again".
        for code in ["000", "429", "500", "503", "401", "x"] {
            assert_eq!(reply(out(b"", code)), Err(Lost::Failed), "{code}");
        }
        assert_eq!(reply(b"no code at all".to_vec()), Err(Lost::Failed));
        assert_eq!(reply(vec![]), Err(Lost::Failed));
    }

    #[test]
    fn no_answer_is_not_remembered_but_a_404_is() {
        // A dropped connection says nothing about the game: ask again next time.
        let home = tempfile::tempdir().unwrap();
        let w = want(Some(7), Some(9));
        let down = |_: &str| Err(Lost::Failed);
        assert_eq!(fetch(home.path(), std::slice::from_ref(&w), &down), 0);
        assert!(!dir(home.path()).join("steam-7.none").exists());
        assert!(needs_download(home.path(), &w, false));
        // One request failing among 404s is enough to keep the game unmarked.
        let one_down = |u: &str| {
            if u.contains("library_600x900") {
                Err(Lost::Failed)
            } else {
                Err(Lost::Gone)
            }
        };
        fetch(home.path(), std::slice::from_ref(&w), &one_down);
        assert!(!dir(home.path()).join("steam-7.none").exists());
        // The server saying there is none is remembered.
        let gone = |_: &str| Err(Lost::Gone);
        fetch(home.path(), std::slice::from_ref(&w), &gone);
        assert!(dir(home.path()).join("steam-7.none").exists());
        assert!(!needs_download(home.path(), &w, false));
    }

    #[test]
    fn a_game_steamgriddb_has_never_heard_of_is_remembered() {
        // A 404 for an unknown Steam id is a real "nothing", not a failure.
        let home = tempfile::tempdir().unwrap();
        let w = want(Some(7), None);
        with_key(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[], &RefCell::new(vec![])),
            &api(&[], &RefCell::new(vec![])),
        );
        assert!(dir(home.path()).join("steam-7.none").exists());
    }

    #[test]
    fn a_steam_game_is_asked_again_after_a_day_and_any_other_after_a_week() {
        let home = tempfile::tempdir().unwrap();
        let age = |w: &Want, days: u64| {
            let marker = dir(home.path()).join(format!("{}.none", w.stem().unwrap()));
            put(&marker, b"");
            let then = SystemTime::now() - Duration::from_secs(days * 24 * 3600);
            fs::File::options()
                .write(true)
                .open(&marker)
                .unwrap()
                .set_modified(then)
                .unwrap();
        };
        let steam = want(Some(7), None);
        let gog = want(None, Some(9));
        age(&steam, 2);
        age(&gog, 2);
        assert!(needs_download(home.path(), &steam, false));
        assert!(!needs_download(home.path(), &gog, false));
        age(&steam, 0);
        assert!(!needs_download(home.path(), &steam, false));
        age(&gog, 8);
        assert!(needs_download(home.path(), &gog, false));
    }

    #[test]
    fn the_library_and_the_editor_agree_on_what_needs_a_cover() {
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        let w = want(Some(7), None);
        // Nothing shown: fetch, key or not.
        assert!(needs_cover(h, None, &w, false));
        // A tall cover is left alone either way.
        put(&dir(h).join("steam-7.jpg"), &jpeg_sized(300, 450));
        let tall = cached(h, &w);
        assert!(!needs_cover(h, tall.as_deref(), &w, true));
        // A wide header stays without a key, and is replaced with one: a
        // profile in the Editor gets the same upgrade a Library game does.
        put(&dir(h).join("steam-7.jpg"), &jpeg_sized(460, 215));
        let wide = cached(h, &w);
        assert!(!needs_cover(h, wide.as_deref(), &w, false));
        assert!(needs_cover(h, wide.as_deref(), &w, true));
        // So is Steam's generated PNG stand-in.
        let stand_in = h.join("stand-in.jpg");
        put(&stand_in, b"\x89PNG....");
        assert!(needs_cover(h, Some(&stand_in), &want(Some(8), None), true));
        assert!(!needs_cover(
            h,
            Some(&stand_in),
            &want(Some(8), None),
            false
        ));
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
        assert!(wants_a_better_one(h, 9));
        // A kept cover replaces it, and real Steam art beats a kept one.
        let kept = h.join(".local/share/eax-restore-linux/covers/steam-9.jpg");
        put(&kept, b"jpg");
        assert_eq!(cover_for_ids(h, Some(9), None, None), Some(kept.clone()));
        put(&steam, b"jpg");
        assert_eq!(cover_for_ids(h, Some(9), None, None), Some(steam));
        assert!(!wants_a_better_one(h, 9));
        let gog = h.join(".local/share/eax-restore-linux/covers/gog-3.jpg");
        put(&gog, b"jpg");
        assert_eq!(cover_for_ids(h, None, Some(3), None), Some(gog));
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
    fn a_downloaded_cover_is_used_when_no_launcher_has_one() {
        let home = tempfile::tempdir().unwrap();
        let db = eax_restore::db::Database::parse(
            r#"{"games":[{"id":"g","name":"G","exe":"g.exe","stores":{"steam":{"id":7}},"eax":{"api":"directsound3d"}}]}"#,
        )
        .unwrap();
        let entry = Entry::database_only(db.games[0].clone());
        assert_eq!(cover_for(&entry, home.path()), None);
        let kept = dir(home.path()).join("steam-7.jpg");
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
        let kept = dir(home.path()).join("steam-7670.jpg");
        put(&kept, b"jpg");
        assert_eq!(cover_for(&entry, home.path()), Some(kept));
    }
}
