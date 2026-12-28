//! Covers: what a game's tall cover is, and where to get one it doesn't have.
//!
//! One cover per game, downloaded once and kept in `covers/` by its store ids:
//! Steam's image server (asking Steam's `GetItems` for the address when the usual
//! one has nothing), GOG's catalogue, then SteamGridDB (with a key, by Steam id or
//! exact name), and last Steam's wide header. A GOG copy goes by its GOG id, not its
//! Steam one. The art launchers keep on this PC isn't read, so every PC shows the
//! same picture. A game that comes up empty is left alone for a week. Every failure
//! is `None`: a game without art gets the gradient cover.
//!
//! The Library and the Profile Editor share all of it, so both decide the same
//! way what needs a download.

use eax_restore::games::Entry;
use eax_restore::library::{StoreKind, Title};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

pub const STEAM_ROOTS: [&str; 3] = [
    ".steam/steam",
    ".local/share/Steam",
    ".var/app/com.valvesoftware.Steam/.local/share/Steam",
];
/// Where `GetItems` puts the pictures it names.
const STEAM_ASSETS: &str = "https://shared.cloudflare.steamstatic.com/store_item_assets/";

/// A file that exists and has something in it.
pub fn usable(p: &Path) -> bool {
    fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() > 0)
}

/// The cover kept for a game.
pub fn cover_for(e: &Entry, home: &Path) -> Option<PathBuf> {
    cached(home, &Want::of(e, home))
}

/// The cover for a game known only by its store ids and name, such as an editor profile.
pub fn cover_for_ids(
    home: &Path,
    steam: Option<u64>,
    gog: Option<u64>,
    name: Option<&str>,
) -> Option<PathBuf> {
    let want = Want {
        steam,
        gog,
        name: name.map(str::to_string),
        year: None,
    };
    cached(home, &want)
}

/// How long a game that found nothing is left alone. A game with a Steam id is
/// asked again daily, since Steam's art turns up late for new releases; one with
/// only a name or a GOG id waits a week.
const RETRY_STEAM: Duration = Duration::from_secs(24 * 3600);
/// What a "found nothing" marker holds. A marker from before the lookup learned a new trick (more sizes, name
/// matching) holds something else and is ignored, so those games get another go at once rather than after the wait.
const LOOKUP: &[u8] = b"4";
/// The marker for a miss with no SteamGridDB key, which stops counting once there is one.
const LOOKUP_NO_KEY: &[u8] = b"4 no key";
const RETRY_OTHER: Duration = Duration::from_secs(7 * 24 * 3600);

/// The store ids a game's cover can be found by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Want {
    pub steam: Option<u64>,
    pub gog: Option<u64>,
    /// The game's name, for a SteamGridDB search when there is no Steam id.
    pub name: Option<String>,
    /// The release year, to tell apart games that share a name.
    pub year: Option<u16>,
}

impl Want {
    pub fn of(e: &Entry, home: &Path) -> Want {
        let stores = e.game.as_ref().map(|g| &g.stores);
        let mut want = Want {
            steam: stores.and_then(|s| s.steam.as_ref()).map(|s| s.id),
            gog: stores.and_then(|s| s.gog.as_ref()).map(|s| s.id),
            name: Some(e.name.clone()),
            year: e
                .game
                .as_ref()
                .and_then(|g| g.released.get(..4))
                .and_then(|y| y.parse().ok()),
        };
        // A GOG copy takes GOG's art, unless a cover was chosen under its Steam id.
        if e.store == Some(StoreKind::Gog) && want.gog.is_some() && !pinned(home, &want) {
            want.steam = None;
        }
        want
    }

    fn retry_after(&self) -> Duration {
        if self.steam.is_some() {
            RETRY_STEAM
        } else {
            RETRY_OTHER
        }
    }

    /// A profile's lookup, made the Library's way when only its GOG copy is installed
    /// here. A cover already chosen by id is left as it is.
    pub fn installed(mut self, home: &Path, titles: &[Title]) -> Want {
        let has =
            |store, id: Option<u64>| titles.iter().any(|t| t.store == store && Some(t.id) == id);
        if has(StoreKind::Gog, self.gog)
            && !has(StoreKind::Steam, self.steam)
            && !pinned(home, &self)
        {
            self.steam = None;
        }
        self
    }

    /// The part of a file name that says which game it is: the store and its id,
    /// or a short hash of the name for a game no store sells.
    pub fn stem(&self) -> Option<String> {
        match (self.steam, self.gog) {
            (Some(id), _) => Some(format!("steam-{id}")),
            (None, Some(id)) => Some(format!("gog-{id}")),
            // A game no store sells has only its name to be kept under.
            _ => self.name.as_deref().map(name_stem),
        }
    }
}

pub fn dir(home: &Path) -> PathBuf {
    eax_restore::engine::roots::data_base(home).join("eax-restore-linux/covers")
}

/// The [`Want::stem`] of a game known only by its name.
pub fn name_stem(name: &str) -> String {
    Sha256::digest(name.as_bytes())
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Where a picture can come from, as its file name says it.
const COVERS: [&str; 3] = ["steamgriddb", "steam", "gog"];
const STORE_HEROES: [&str; 2] = ["steam", "gog"];

/// `type-location-storeid`, the store written once when it is the location too.
pub fn art_name(kind: &str, location: &str, stem: &str) -> String {
    if stem
        .split_once('-')
        .is_some_and(|(store, _)| store == location)
    {
        format!("{kind}-{stem}")
    } else {
        format!("{kind}-{location}-{stem}")
    }
}

/// The first picture of a kind kept for a game, from any of `locations`.
fn find(home: &Path, kind: &str, stem: &str, locations: &[&str], exts: &[&str]) -> Option<PathBuf> {
    let folder = dir(home);
    locations
        .iter()
        .flat_map(|l| {
            exts.iter()
                .map(|x| folder.join(format!("{}.{x}", art_name(kind, l, stem))))
        })
        .find(|p| usable(p))
}

/// How many covers and icons have been saved since the app started, so a window can show art as it arrives.
static SAVED: AtomicU64 = AtomicU64::new(0);

pub fn saved() -> u64 {
    SAVED.load(Ordering::Relaxed)
}

/// Covers downloaded for a game that had none, until the window has faded them in.
/// The time is when one was first shown. Kept in memory only: by the next start
/// they are cached covers, which appear at once.
static FADES: Mutex<BTreeMap<PathBuf, Option<Instant>>> = Mutex::new(BTreeMap::new());

pub const FADE: Duration = Duration::from_millis(400);

/// How far through its fade the cover at `path` is, from 0 to 1. The first call
/// starts the clock, so ask only when the cover is on screen. 1 for a cover
/// that doesn't fade.
pub fn fade_progress(path: &Path) -> f32 {
    let mut fades = FADES.lock().unwrap_or_else(|e| e.into_inner());
    let Some(shown) = fades.get_mut(path) else {
        return 1.0;
    };
    let gone = shown.get_or_insert_with(Instant::now).elapsed();
    if gone >= FADE {
        fades.remove(path);
        return 1.0;
    }
    gone.as_secs_f32() / FADE.as_secs_f32()
}

/// Whether a file was saved under the names used before `type-location-storeid`.
fn old_name(name: &str) -> bool {
    let starts = |all: &[&str]| all.iter().any(|p| name.starts_with(p));
    let picture = [".jpg", ".png", ".ico"].iter().any(|x| name.ends_with(x));
    starts(&[
        "steam-",
        "gog-",
        "name-",
        "exe-",
        "hero-sgdb-",
        "hero-name-",
        "icon-name-",
    ]) || starts(&["icon-steam-", "icon-gog-"]) && picture
}

/// Clears out files under the old names, to be downloaded again. A cover the player
/// chose is renamed instead. Only old names are touched, so it is safe on every start.
pub fn migrate(home: &Path) {
    let folder = dir(home);
    let files: Vec<String> = fs::read_dir(&folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| old_name(n))
        .collect();
    if files.is_empty() {
        return;
    }
    let (mut kept, mut moved) = (vec![], false);
    for name in &files {
        let Some(old) = name.strip_suffix(".pinned") else {
            continue;
        };
        let stem = old.strip_prefix("name-").unwrap_or(old);
        let picture = folder.join(format!("{}.jpg", art_name("cover", "steamgriddb", stem)));
        let was = format!("{old}.jpg");
        // A rename that fails leaves both files where they are.
        if fs::rename(folder.join(&was), picture).is_err()
            || fs::rename(
                folder.join(name),
                folder.join(format!("cover-{stem}.pinned")),
            )
            .is_err()
        {
            kept.push(name.clone());
        } else {
            moved = true;
        }
        kept.push(was);
    }
    for name in files.iter().filter(|n| !kept.contains(n)) {
        moved |= fs::remove_file(folder.join(name)).is_ok();
    }
    // A leftover nothing could be done with must not count on every start.
    if !moved {
        return;
    }
    // The stores' heroes have the same names in both, so they go only alongside old files.
    for e in fs::read_dir(&folder).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with("hero-steam-") || name.starts_with("hero-gog-") {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// A cover the player chose, which no later lookup replaces.
pub fn pinned(home: &Path, w: &Want) -> bool {
    w.stem()
        .is_some_and(|s| dir(home).join(format!("cover-{s}.pinned")).exists())
}

pub fn cached(home: &Path, w: &Want) -> Option<PathBuf> {
    find(home, "cover", &w.stem()?, &COVERS, &["jpg"])
}

/// Has an id to ask by and no recent empty answer, and either no cover yet or,
/// with a SteamGridDB key, only the wide header kept as a stand-in.
pub fn needs_download(home: &Path, w: &Want, has_key: bool) -> bool {
    let Some(stem) = w.stem() else { return false };
    let folder = dir(home);
    if pinned(home, w) {
        return false;
    }
    // A header kept by an older lookup, which couldn't ask `GetItems`, gets one more go.
    let stale = || !fs::read(folder.join(format!("cover-{stem}.wide"))).is_ok_and(|b| b == LOOKUP);
    if cached(home, w).is_some() && !(is_wide(home, w) && (has_key || stale())) {
        return false;
    }
    let marker = folder.join(format!("cover-{stem}.none"));
    let tried = fs::metadata(&marker)
        .and_then(|m| m.modified())
        .ok()
        .filter(|_| {
            fs::read(&marker).is_ok_and(|b| b == LOOKUP || (!has_key && b == LOOKUP_NO_KEY))
        });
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
    if folder.join(format!("cover-{stem}.wide")).exists() {
        return true;
    }
    cached(home, w)
        .and_then(|p| fs::read(p).ok())
        .and_then(|b| image_size(&b))
        .is_some_and(|(w, h)| w > h)
}

fn is_image(b: &[u8]) -> bool {
    b.starts_with(&[0xFF, 0xD8, 0xFF])
        || b.starts_with(&[0x89, b'P', b'N', b'G'])
        || b.starts_with(&[0, 0, 1, 0])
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
// Tall static jpg and png grids in the three portrait sizes SteamGridDB has, without the adult, joke or flashing ones.
// Asking for the formats here, not skipping the rest afterwards, keeps a page of webp art from hiding the png and jpg.
const SGDB_QUERY: &str = "?dimensions=600x900,660x930,342x482&mimes=image/png,image/jpeg&types=static&nsfw=false&humor=false&epilepsy=false";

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

/// One SteamGridDB grid: the full image, its small preview and its votes.
struct Grid {
    url: String,
    thumb: Option<String>,
    score: i64,
}

/// A SteamGridDB list's jpg and png grids, best first: by the community's
/// score (or upvotes less downvotes), and in the list's own order among equals.
/// SteamGridDB doesn't say which platform art is from, so the votes are the
/// only guide to a cover that suits the PC game.
fn ranked_grids(body: &[u8]) -> Vec<Grid> {
    let Ok(json) = serde_json::from_slice::<Value>(body) else {
        return vec![];
    };
    let mut grids: Vec<Grid> = json["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| {
            let url = g["url"].as_str()?;
            // Covers ask for jpg and png, icons for png and ico; the app can't show anything else.
            let lower = url.to_ascii_lowercase();
            [".jpg", ".jpeg", ".png", ".ico"]
                .iter()
                .any(|e| lower.ends_with(e))
                .then_some(())?;
            // Net votes when SteamGridDB gives them: its own "score" can read 0 on art people have voted for.
            let votes = g["upvotes"]
                .as_i64()
                .or_else(|| g["downvotes"].as_i64().map(|_| 0));
            let score = match votes {
                Some(up) => up - g["downvotes"].as_i64().unwrap_or(0),
                None => g["score"].as_i64().unwrap_or(0),
            };
            Some(Grid {
                url: url.to_string(),
                thumb: g["thumb"].as_str().map(str::to_string),
                score,
            })
        })
        .collect();
    grids.sort_by_key(|g| std::cmp::Reverse(g.score));
    grids
}

/// A title boiled down to what makes it the same game: letters and digits only, with
/// "&" read as "and", marks like ™ ignored and a leading "the" dropped. SteamGridDB writes
/// "Brothers in Arms: Road to Hill 30™" where a profile says "Brothers in Arms: Road to Hill 30".
fn plain_title(t: &str) -> String {
    let lower = t.to_lowercase().replace('&', " and ");
    let words: Vec<String> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    let words = match words.split_first() {
        Some((first, rest)) if first == "the" && !rest.is_empty() => rest,
        _ => &words[..],
    };
    words.concat()
}

/// The one game among those sharing a name, or None when it can't be told which.
/// A common title ("Alias") has several; the release year settles it when exactly
/// one of them came out that year.
fn pick_by_year(same_name: &[&Value], year: Option<u16>) -> Option<u64> {
    if let [only] = same_name {
        return only["id"].as_u64();
    }
    let year = i64::from(year?);
    // SteamGridDB gives a release as seconds since 1970; 365.2425 days a year is close enough to name the year.
    let released_in = |g: &&Value| {
        g["release_date"]
            .as_i64()
            .is_some_and(|t| 1970 + t.div_euclid(31_556_952) == year)
    };
    let mut same_year = same_name.iter().copied().filter(released_in);
    let (first, rest) = (same_year.next()?, same_year.next());
    if rest.is_some() {
        return None;
    }
    first["id"].as_u64()
}

/// A game's tall grids on SteamGridDB, best first: by Steam id when it has one and
/// SteamGridDB knows it, otherwise by name, taking the one result whose title matches
/// ours (the release year settles several). No answer at all sets `failed`, so the game
/// isn't written off for a week over a bad key or a dropped connection.
fn sgdb_grids(w: &Want, key: &str, auth: GetAuth, failed: &Cell<bool>) -> Option<Vec<Grid>> {
    sgdb_list(w, key, auth, failed, "grids", SGDB_QUERY)
}

/// The same lookup for any of SteamGridDB's picture lists (`grids` or `icons`): `kind` is the path
/// word and `query` what to ask for.
fn sgdb_list(
    w: &Want,
    key: &str,
    auth: GetAuth,
    failed: &Cell<bool>,
    kind: &str,
    query: &str,
) -> Option<Vec<Grid>> {
    let ask = |url: &str| match auth(url, key) {
        Ok(body) => Some(body),
        Err(Lost::Gone) => None,
        Err(Lost::Failed) => {
            failed.set(true);
            None
        }
    };
    let grids_at = |url: String| Some(ranked_grids(&ask(&url)?)).filter(|g| !g.is_empty());
    // A Steam id SteamGridDB hasn't linked (a delisted app, say) answers "not found", and the name may still find it.
    if let Some(grids) = w
        .steam
        .and_then(|id| grids_at(format!("{SGDB}/{kind}/steam/{id}{query}")))
    {
        return Some(grids);
    }
    let name = w.name.as_deref()?;
    let found = ask(&format!("{SGDB}/search/autocomplete/{}", encode(name)))?;
    let json: Value = serde_json::from_slice(&found).ok()?;
    let ours = plain_title(name);
    let same_name: Vec<&Value> = json["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|g| g["name"].as_str().is_some_and(|n| plain_title(n) == ours))
        .collect();
    let id = pick_by_year(&same_name, w.year)?;
    grids_at(format!("{SGDB}/{kind}/game/{id}{query}"))
}

/// The best-scored tall cover from SteamGridDB.
fn sgdb_cover(
    w: &Want,
    key: &str,
    auth: GetAuth,
    image: &dyn Fn(&str) -> Option<Vec<u8>>,
    failed: &Cell<bool>,
) -> Option<Vec<u8>> {
    let best = sgdb_grids(w, key, auth, failed)?.into_iter().next()?;
    image(&best.url).filter(|b| is_image(b))
}

/// The config curl reads on stdin, so the key never shows in the process
/// list. Refuses anything that could end the line and add options.
fn curl_config(url: &str, key: &str) -> Option<String> {
    let bad = |s: &str| s.chars().any(|c| matches!(c, '\n' | '\r' | '"' | '\\'));
    (!bad(url) && !bad(key))
        .then(|| format!("header = \"Authorization: Bearer {key}\"\nurl = \"{url}\"\n"))
}

/// GOG's catalogue says where a game's pictures are: `kind` is `vertical_cover`
/// (tall) or `background` (wide).
fn gog_url(id: u64, kind: &str, get: &dyn Fn(&str) -> Option<Vec<u8>>) -> Option<String> {
    let body = get(&format!(
        "https://gamesdb.gog.com/platforms/gog/external_releases/{id}"
    ))?;
    let json: Value = serde_json::from_slice(&body).ok()?;
    let format = json["game"][kind]["url_format"].as_str()?;
    // An empty formatter is the image at its full size.
    Some(format.replace("{formatter}", "").replace("{ext}", "jpg"))
}

/// The address `GetItems` gives for one of a game's pictures, for those Steam no
/// longer keeps at the usual one. English and the US, so every PC is told the same.
fn steam_asset(id: u64, kind: &str, get: &dyn Fn(&str) -> Option<Vec<u8>>) -> Option<String> {
    let ask = serde_json::json!({
        "ids": [{ "appid": id }],
        "context": { "language": "english", "country_code": "US" },
        "data_request": { "include_assets": true },
    });
    let body = get(&format!(
        "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json={}",
        encode(&ask.to_string())
    ))?;
    let json: Value = serde_json::from_slice(&body).ok()?;
    let assets = &json["response"]["store_items"][0]["assets"];
    let format = assets["asset_url_format"].as_str()?;
    let name = assets[kind].as_str()?;
    Some(format!(
        "{STEAM_ASSETS}{}",
        format.replace("${FILENAME}", name)
    ))
}

/// A Steam picture: the usual address, then the one `GetItems` gives.
fn steam_picture(
    id: u64,
    file: &str,
    kind: &str,
    get: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Option<Vec<u8>> {
    let image = |u: &str| get(u).filter(|b| is_image(b));
    image(&steam_url(id, file)).or_else(|| image(&steam_asset(id, kind, get)?))
}

/// A downloaded cover: its bytes, where it came from and whether it is the wide header.
type Cover = (Vec<u8>, &'static str, bool);

/// What a game's cover is, in order: Steam's tall cover,
/// GOG's, SteamGridDB's (with a key), and last Steam's wide header. It comes with
/// where it was from, and a bool that says it was the header, which a key can later replace. The second part says
/// some request got no answer, so the miss shouldn't be remembered.
fn download(
    w: &Want,
    get: Get,
    sgdb: Option<(&str, GetAuth)>,
    allow_header: bool,
) -> (Option<Cover>, bool) {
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
    // For a game with no tall art Steam serves one it made from the banner, a PNG under the
    // `.jpg` name. Anything real beats it.
    let (stand_in, steam) = match w
        .steam
        .and_then(|id| steam_picture(id, "library_600x900.jpg", "library_capsule", &body))
    {
        Some(b) if b.starts_with(&[0x89, b'P', b'N', b'G']) => (Some(b), None),
        other => (None, other),
    };
    let tall = steam
        .map(|b| (b, "steam"))
        .or_else(|| {
            let url = gog_url(w.gog?, "vertical_cover", &body)?;
            image(&url).map(|b| (b, "gog"))
        })
        .or_else(|| {
            let (key, auth) = sgdb?;
            sgdb_cover(w, key, auth, &body, &failed).map(|b| (b, "steamgriddb"))
        });
    if let Some((bytes, location)) = tall {
        return (Some((bytes, location, false)), false);
    }
    let header = if allow_header {
        stand_in
            .or_else(|| w.steam.and_then(|id| image(&steam_url(id, "header.jpg"))))
            .map(|b| (b, "steam", true))
    } else {
        None
    };
    (header, failed.get())
}

/// A grid the player can choose from: where its preview is kept, the full
/// image's address and its votes.
pub struct Candidate {
    pub thumb: PathBuf,
    pub url: String,
    pub score: i64,
}

/// How many grids the picker offers.
const OFFERED: usize = 12;

/// The best-scored tall grids SteamGridDB has for a game, best first, with
/// their previews saved under `covers/candidates` (the window can't load a
/// remote picture). `None` when SteamGridDB couldn't be asked or has no match.
pub fn candidates(
    home: &Path,
    w: &Want,
    get: Get,
    sgdb: (&str, GetAuth),
) -> Option<Vec<Candidate>> {
    let (key, auth) = sgdb;
    let failed = Cell::new(false);
    let grids = sgdb_grids(w, key, auth, &failed)?;
    let folder = dir(home).join("candidates");
    fs::create_dir_all(&folder).ok()?;
    let mut out = vec![];
    for g in grids.into_iter().take(OFFERED) {
        let preview = g.thumb.as_deref().unwrap_or(&g.url);
        let ext = Path::new(preview)
            .extension()
            .and_then(|e| e.to_str())
            .filter(|e| e.chars().all(|c| c.is_ascii_alphanumeric()) && e.len() <= 4)
            .unwrap_or("jpg");
        let hash: String = Sha256::digest(g.url.as_bytes())
            .iter()
            .take(8)
            .map(|b| format!("{b:02x}"))
            .collect();
        let thumb = folder.join(format!("{hash}.{ext}"));
        if !usable(&thumb) {
            let Some(bytes) = get(preview).ok().filter(|b| is_image(b)) else {
                continue;
            };
            if !write_whole(&thumb, &bytes) {
                continue;
            }
        }
        out.push(Candidate {
            thumb,
            url: g.url,
            score: g.score,
        });
    }
    Some(out)
}

/// Keeps the grid the player chose as the game's cover, marked so no later
/// lookup replaces it. Only an address SteamGridDB itself offered is taken.
pub fn pick(home: &Path, w: &Want, url: &str, get: Get) -> Result<(), String> {
    let stem = w
        .stem()
        .ok_or("This game has nothing to keep a cover under.")?;
    if !url.starts_with("https://cdn2.steamgriddb.com/")
        && !url.starts_with("https://cdn.steamgriddb.com/")
    {
        return Err(
            "That cover didn't come from SteamGridDB, so it wasn't used. Choose another one."
                .to_string(),
        );
    }
    let bytes = get(url)
        .ok()
        .filter(|b| is_image(b))
        .ok_or("Couldn't download that cover. Check your connection and try again.")?;
    let folder = dir(home);
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    if !keep_cover(home, &stem, "steamgriddb", &bytes) {
        return Err("Couldn't save that cover to the profile. Try again.".to_string());
    }
    let _ = fs::remove_file(folder.join(format!("cover-{stem}.none")));
    let _ = fs::remove_file(folder.join(format!("cover-{stem}.wide")));
    fs::write(folder.join(format!("cover-{stem}.pinned")), b"").map_err(|e| e.to_string())
}

/// Gives up a kept cover, chosen or not, so the next lookup picks again.
pub fn reset(home: &Path, w: &Want) {
    let Some(stem) = w.stem() else { return };
    let folder = dir(home);
    for location in COVERS {
        let _ = fs::remove_file(folder.join(format!("{}.jpg", art_name("cover", location, &stem))));
    }
    for ext in ["pinned", "wide", "none"] {
        let _ = fs::remove_file(folder.join(format!("cover-{stem}.{ext}")));
    }
}

/// Forgets every "found nothing" marker, so a newly saved key gets a fresh go
/// at games that were given up on before it existed. Covers are kept.
pub fn forget_misses(home: &Path) {
    let Ok(entries) = fs::read_dir(dir(home)) else {
        return;
    };
    for e in entries.flatten() {
        if e.path()
            .extension()
            .is_some_and(|x| x == "none" || x == "nosgdb")
        {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// Saves a cover whole or not at all, so a window reading it never sees half.
fn write_whole(path: &Path, bytes: &[u8]) -> bool {
    // The Library and the Profile editor can fetch one game's art at once, so each write has a file of its own.
    static WRITES: AtomicU64 = AtomicU64::new(0);
    let write = WRITES.fetch_add(1, Ordering::Relaxed);
    let part = path.with_extension(format!("part{write}"));
    fs::write(&part, bytes).is_ok() && fs::rename(&part, path).is_ok()
}

/// Keeps a game's cover under its location's name, in place of one from anywhere else.
fn keep_cover(home: &Path, stem: &str, location: &str, bytes: &[u8]) -> bool {
    let at = |l: &str| dir(home).join(format!("{}.jpg", art_name("cover", l, stem)));
    if !write_whole(&at(location), bytes) {
        return false;
    }
    for other in COVERS.into_iter().filter(|l| *l != location) {
        let _ = fs::remove_file(at(other));
    }
    SAVED.fetch_add(1, Ordering::Relaxed);
    true
}

/// [`keep_cover`] for a download. A game's `first` cover is noted to fade in,
/// before it is saved so the window can't draw it sooner.
fn keep_download(home: &Path, stem: &str, location: &str, bytes: &[u8], first: bool) -> bool {
    let path = dir(home).join(format!("{}.jpg", art_name("cover", location, stem)));
    let fades = || FADES.lock().unwrap_or_else(|e| e.into_inner());
    if first {
        fades().insert(path.clone(), None);
    }
    let kept = keep_cover(home, stem, location, bytes);
    if !kept {
        fades().remove(&path);
    }
    kept
}

/// Downloads one game's cover and keeps it. True when a cover was saved.
fn save_one(home: &Path, w: &Want, get: Get, sgdb: Option<(&str, GetAuth)>) -> bool {
    let Some(stem) = w.stem() else { return false };
    let folder = dir(home);
    let upgrading = cached(home, w).is_some();
    let (found, failed) = download(w, get, sgdb, !upgrading);
    match found {
        Some((bytes, location, wide))
            if keep_download(home, &stem, location, &bytes, !upgrading) =>
        {
            let _ = fs::remove_file(folder.join(format!("cover-{stem}.none")));
            let marker = folder.join(format!("cover-{stem}.wide"));
            if wide {
                let _ = fs::write(marker, LOOKUP);
            } else {
                let _ = fs::remove_file(marker);
            }
            true
        }
        // A failed SteamGridDB request says nothing about the game, so it's tried again.
        _ if failed => false,
        _ => {
            let marker = if sgdb.is_some() {
                LOOKUP
            } else {
                LOOKUP_NO_KEY
            };
            let _ = fs::write(folder.join(format!("cover-{stem}.none")), marker);
            false
        }
    }
}

const SGDB_HERO_QUERY: &str =
    "?mimes=image/png,image/jpeg&types=static&nsfw=false&humor=false&epilepsy=false";

/// The wide art for behind a game's page, downloading it the first time: one
/// kept from before, Steam's or GOG's by store id, and last
/// SteamGridDB's. `sgdb` is None without a key or while it is switched off, which
/// stops new downloads only: art already saved still shows.
pub fn hero(e: &Entry, home: &Path, get: Get, sgdb: Option<(&str, GetAuth)>) -> Option<PathBuf> {
    let mut w = Want::of(e, home);
    // A GOG copy takes GOG's art even with a Steam cover chosen.
    if e.store == Some(StoreKind::Gog) && w.gog.is_some() {
        w.steam = None;
    }
    let stem = w.stem()?;
    let folder = dir(home);
    let at = |location: &str| folder.join(format!("{}.jpg", art_name("hero", location, &stem)));
    // Kept apart from the stores' art, which is looked for first.
    let theirs = at("steamgriddb");
    // Apart too: a key added after the stores came up empty must still be asked.
    let none = folder.join(format!("hero-{stem}.none"));
    let no_sgdb = folder.join(format!("hero-{stem}.nosgdb"));
    if let Some(kept) = find(home, "hero", &stem, &STORE_HEROES, &["jpg"]) {
        return Some(kept);
    }
    let missed = |marker: &Path| {
        fs::metadata(marker)
            .and_then(|m| m.modified())
            .ok()
            .is_some_and(|t| {
                SystemTime::now().duration_since(t).unwrap_or_default() < w.retry_after()
            })
    };
    fs::create_dir_all(&folder).ok()?;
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
    if !missed(&none) {
        let found = w
            .steam
            .and_then(|id| steam_picture(id, "library_hero.jpg", "library_hero", &body))
            .map(|b| (b, "steam"))
            .or_else(|| image(&gog_url(w.gog?, "background", &body)?).map(|b| (b, "gog")));
        if let Some((bytes, location)) = found {
            let kept = at(location);
            return write_whole(&kept, &bytes).then_some(kept);
        }
        if !failed.get() {
            let _ = fs::write(&none, b"");
        }
    }
    if usable(&theirs) {
        return Some(theirs);
    }
    let (key, auth) = sgdb?;
    if missed(&no_sgdb) {
        return None;
    }
    // A store that didn't answer says nothing about SteamGridDB's art.
    failed.set(false);
    let found = sgdb_list(&w, key, auth, &failed, "heroes", SGDB_HERO_QUERY)
        .and_then(|heroes| heroes.into_iter().next())
        .and_then(|best| image(&best.url));
    match found {
        Some(bytes) => write_whole(&theirs, &bytes).then_some(theirs),
        None => {
            if !failed.get() {
                let _ = fs::write(&no_sgdb, b"");
            }
            None
        }
    }
}

// Icons are small and square, so no size is asked for; still pictures only, without the adult, joke or flashing ones.
const SGDB_ICON_QUERY: &str =
    "?mimes=image/png,image/vnd.microsoft.icon&types=static&nsfw=false&humor=false&epilepsy=false";

/// Where a game's SteamGridDB icon is kept, when it has been fetched.
pub fn cached_icon(home: &Path, w: &Want) -> Option<PathBuf> {
    find(
        home,
        "icon",
        &w.stem()?,
        &["steamgriddb"],
        &["png", "ico", "jpg"],
    )
}

/// [`cached_icon`] for a game known only by its store ids.
pub fn cached_icon_ids(
    home: &Path,
    steam: Option<u64>,
    gog: Option<u64>,
    name: Option<&str>,
) -> Option<PathBuf> {
    cached_icon(
        home,
        &Want {
            steam,
            gog,
            name: name.map(str::to_string),
            year: None,
        },
    )
}

/// Whether a SteamGridDB icon is worth asking for: it has none, and no recent empty answer.
pub fn needs_icon_download(home: &Path, w: &Want) -> bool {
    let Some(stem) = w.stem() else { return false };
    if cached_icon(home, w).is_some() {
        return false;
    }
    fs::metadata(dir(home).join(format!("icon-{stem}.none")))
        .and_then(|m| m.modified())
        .ok()
        .is_none_or(|t| SystemTime::now().duration_since(t).unwrap_or_default() > RETRY_OTHER)
}

/// Downloads SteamGridDB's best-scored icon for each game that has no icon of its own, for the
/// list views. It needs a key, so without one nothing is asked. Returns how many were saved.
pub fn fetch_icons(home: &Path, wants: &[Want], get: Get, sgdb: Option<(&str, GetAuth)>) -> usize {
    let Some((key, auth)) = sgdb else { return 0 };
    if fs::create_dir_all(dir(home)).is_err() {
        return 0;
    }
    let mut seen = std::collections::HashSet::new();
    let todo: Vec<&Want> = wants
        .iter()
        .filter(|w| needs_icon_download(home, w))
        .filter(|w| w.stem().is_some_and(|s| seen.insert(s)))
        .collect();
    let (next, saved) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE.min(todo.len()) {
            scope.spawn(|| {
                while let Some(w) = todo.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if save_icon(home, w, get, key, auth) {
                        saved.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    saved.into_inner()
}

fn save_icon(home: &Path, w: &Want, get: Get, key: &str, auth: GetAuth) -> bool {
    let Some(stem) = w.stem() else { return false };
    let folder = dir(home);
    let failed = Cell::new(false);
    let bytes = sgdb_list(w, key, auth, &failed, "icons", SGDB_ICON_QUERY)
        .and_then(|icons| icons.into_iter().next())
        .and_then(|best| get(&best.url).ok())
        .filter(|b| is_image(b));
    match bytes {
        Some(bytes) => {
            let ext = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
                "png"
            } else if bytes.starts_with(&[0, 0, 1, 0]) {
                "ico"
            } else {
                "jpg"
            };
            let ok = write_whole(
                &folder.join(format!("{}.{ext}", art_name("icon", "steamgriddb", &stem))),
                &bytes,
            );
            let _ = fs::remove_file(folder.join(format!("icon-{stem}.none")));
            SAVED.fetch_add(u64::from(ok), Ordering::Relaxed);
            ok
        }
        // A failed request says nothing about the game, so it's tried again; an empty answer waits a week.
        None => {
            if !failed.get() {
                let _ = fs::write(folder.join(format!("icon-{stem}.none")), b"");
            }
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

    #[test]
    fn a_file_is_named_type_location_storeid() {
        assert_eq!(art_name("cover", "steam", "steam-7"), "cover-steam-7");
        assert_eq!(art_name("cover", "gog", "steam-7"), "cover-gog-steam-7");
        assert_eq!(
            art_name("icon", "steamgriddb", "gog-9"),
            "icon-steamgriddb-gog-9"
        );
        let stem = want(None, None).stem();
        assert_eq!(stem, None);
        assert_eq!(
            art_name("hero", "steamgriddb", &name_stem("Heretic II")).len(),
            "hero-steamgriddb-".len() + 16
        );
    }

    #[test]
    fn old_names_are_dropped_and_a_chosen_cover_is_renamed() {
        let home = tempfile::tempdir().unwrap();
        let d = dir(home.path());
        for f in ["steam-7.jpg", "steam-7.pinned", "steam-8.jpg", "exe-ab.ico"] {
            put(&d.join(f), JPEG);
        }
        migrate(home.path());
        let w = want(Some(7), None);
        assert!(pinned(home.path(), &w));
        assert_eq!(
            cached(home.path(), &w),
            Some(d.join("cover-steamgriddb-steam-7.jpg"))
        );
        assert!(!d.join("steam-8.jpg").exists() && !d.join("exe-ab.ico").exists());
    }

    #[test]
    fn new_names_and_a_new_pin_survive_every_start() {
        let home = tempfile::tempdir().unwrap();
        let d = dir(home.path());
        let new = [
            "cover-steam-7.jpg",
            "cover-steam-7.pinned",
            "hero-steam-7.jpg",
            "icon-exe-steam-7.ico",
            "icon-steam-7.none",
            // A pin with no picture, which stays behind.
            "steam-9.pinned",
        ];
        for f in new {
            put(&d.join(f), JPEG);
        }
        migrate(home.path());
        assert!(new.iter().all(|f| d.join(f).exists()));
    }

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
        "https://www.steamgriddb.com/api/v2/grids/steam/7?dimensions=600x900,660x930,342x482&mimes=image/png,image/jpeg&types=static&nsfw=false&humor=false&epilepsy=false";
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
            br#"{"success":true,"data":[{"url":"https://cdn.steamgriddb.com/grid/b.png","score":1},{"url":"https://cdn.steamgriddb.com/grid/a.jpg","score":4}]}"#;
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
        // The higher-scored jpg is chosen over the earlier png, and the header is never downloaded.
        assert_eq!(*a.borrow(), [STEAM_COVER, &get_items(), GRID_JPG]);
        let w = want(Some(7), None);
        assert!(!dir(home.path()).join("cover-steam-7.wide").exists());
        assert!(cached(home.path(), &w).is_some());
    }

    #[test]
    fn a_small_icon_is_fetched_from_steamgriddb_only_with_a_key_and_kept_for_the_list_view() {
        let home = tempfile::tempdir().unwrap();
        let (a, b) = (RefCell::new(vec![]), RefCell::new(vec![]));
        const ICONS_7: &str = "https://www.steamgriddb.com/api/v2/icons/steam/7?mimes=image/png,image/vnd.microsoft.icon&types=static&nsfw=false&humor=false&epilepsy=false";
        const ICON_PNG: &str = "https://cdn.steamgriddb.com/icon/a.png";
        const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 1, 2, 3];
        let icons: &[u8] = br#"{"data":[{"url":"https://cdn.steamgriddb.com/icon/low.png","score":1},{"url":"https://cdn.steamgriddb.com/icon/a.png","score":5}]}"#;
        let w = want(Some(7), None);
        // No key, nothing asked.
        assert_eq!(
            super::fetch_icons(home.path(), std::slice::from_ref(&w), &net(&[], &a), None),
            0
        );
        assert!(a.borrow().is_empty());
        let got = super::fetch_icons(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[(ICON_PNG, PNG)], &a),
            Some(("K", &api(&[(ICONS_7, icons)], &b))),
        );
        assert_eq!(got, 1);
        assert_eq!(*b.borrow(), [format!("{ICONS_7} K")]);
        // The better-scored icon is the one taken.
        assert_eq!(*a.borrow(), [ICON_PNG]);
        let kept = cached_icon(home.path(), &w).unwrap();
        assert!(kept.ends_with("icon-steamgriddb-steam-7.png"));
        assert_eq!(
            cached_icon_ids(home.path(), Some(7), None, None),
            Some(kept)
        );
        assert!(!needs_icon_download(home.path(), &w));
    }

    #[test]
    fn a_game_no_store_sells_gets_an_icon_found_by_its_name() {
        let home = tempfile::tempdir().unwrap();
        let (a, b) = (RefCell::new(vec![]), RefCell::new(vec![]));
        const SEARCH: &str = "https://www.steamgriddb.com/api/v2/search/autocomplete/Halo";
        const ICONS: &str = "https://www.steamgriddb.com/api/v2/icons/game/5?mimes=image/png,image/vnd.microsoft.icon&types=static&nsfw=false&humor=false&epilepsy=false";
        const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 1, 2, 3];
        let w = Want {
            steam: None,
            gog: None,
            name: Some("Halo".into()),
            year: None,
        };
        let got = super::fetch_icons(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[("https://cdn.steamgriddb.com/icon/h.png", PNG)], &a),
            Some((
                "K",
                &api(
                    &[
                        (SEARCH, br#"{"data":[{"id":5,"name":"Halo"}]}"#),
                        (
                            ICONS,
                            br#"{"data":[{"url":"https://cdn.steamgriddb.com/icon/h.png","score":2}]}"#,
                        ),
                    ],
                    &b,
                ),
            )),
        );
        assert_eq!(got, 1);
        // The editor looks it up with the profile's name, as the Library does with the entry's.
        assert!(cached_icon_ids(home.path(), None, None, Some("Halo")).is_some());
        assert!(cached_icon_ids(home.path(), None, None, None).is_none());
    }

    #[test]
    fn a_game_steamgriddb_has_no_icon_for_is_not_asked_again_for_a_week() {
        let home = tempfile::tempdir().unwrap();
        let (a, b) = (RefCell::new(vec![]), RefCell::new(vec![]));
        let w = want(Some(7), None);
        let first = super::fetch_icons(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[], &a),
            Some(("K", &api(&[], &b))),
        );
        assert_eq!(first, 0);
        assert!(!needs_icon_download(home.path(), &w));
    }

    #[test]
    fn grids_are_ranked_by_score_whatever_their_format_or_order() {
        let list: &[u8] = br#"{"data":[
            {"url":"https://x/low.jpg","score":2},
            {"url":"https://x/votes.png","upvotes":9,"downvotes":2},
            {"url":"https://x/zero.png","score":0,"upvotes":3,"downvotes":0},
            {"url":"https://x/top.png","score":8},
            {"url":"https://x/anim.webp","score":99},
            {"url":"https://x/tie.jpg","score":8}]}"#;
        let urls: Vec<_> = ranked_grids(list).into_iter().map(|g| g.url).collect();
        // The webp is dropped, the png outranks jpgs on score, and a tie keeps list order.
        assert_eq!(
            urls,
            [
                "https://x/top.png",
                "https://x/tie.jpg",
                "https://x/votes.png",
                "https://x/zero.png",
                "https://x/low.jpg"
            ]
        );
        assert_eq!(
            ranked_grids(list).first().map(|g| g.url.as_str()),
            Some("https://x/top.png")
        );
        assert!(SGDB_QUERY.contains("nsfw=false&humor=false&epilepsy=false"));
    }

    #[test]
    fn a_chosen_cover_is_kept_and_never_replaced_by_a_lookup() {
        let home = tempfile::tempdir().unwrap();
        let w = want(Some(7), None);
        let asked = RefCell::new(vec![]);
        pick(home.path(), &w, GRID_PNG, &net(&[(GRID_PNG, JPEG)], &asked)).unwrap();
        assert!(pinned(home.path(), &w));
        assert!(cached(home.path(), &w).is_some());
        // Even with a key and a better-scored grid on offer, nothing is asked or saved.
        let (a, b) = (RefCell::new(vec![]), RefCell::new(vec![]));
        let grids: &[u8] =
            br#"{"data":[{"url":"https://cdn.steamgriddb.com/grid/a.jpg","score":99}]}"#;
        let got = with_key(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[(GRID_JPG, JPEG)], &a),
            &api(&[(GRIDS_7, grids)], &b),
        );
        assert_eq!(got, 0);
        assert!(a.borrow().is_empty() && b.borrow().is_empty());
        // Resetting hands it back to the lookup.
        reset(home.path(), &w);
        assert!(!pinned(home.path(), &w) && cached(home.path(), &w).is_none());
    }

    #[test]
    fn only_a_steamgriddb_picture_can_be_chosen() {
        let home = tempfile::tempdir().unwrap();
        let asked = RefCell::new(vec![]);
        let err = pick(
            home.path(),
            &want(Some(7), None),
            "https://example.com/a.jpg",
            &net(&[("https://example.com/a.jpg", JPEG)], &asked),
        );
        assert!(err.is_err() && asked.borrow().is_empty());
    }

    #[test]
    fn the_picker_lists_the_best_scored_grids_with_their_previews() {
        let home = tempfile::tempdir().unwrap();
        let (a, b) = (RefCell::new(vec![]), RefCell::new(vec![]));
        let grids: &[u8] = br#"{"data":[
            {"url":"https://cdn.steamgriddb.com/grid/low.jpg","thumb":"https://cdn.steamgriddb.com/thumb/low.jpg","score":1},
            {"url":"https://cdn.steamgriddb.com/grid/top.jpg","thumb":"https://cdn.steamgriddb.com/thumb/top.jpg","score":9}]}"#;
        let got = candidates(
            home.path(),
            &want(Some(7), None),
            &net(
                &[
                    ("https://cdn.steamgriddb.com/thumb/low.jpg", JPEG),
                    ("https://cdn.steamgriddb.com/thumb/top.jpg", JPEG),
                ],
                &a,
            ),
            ("K", &api(&[(GRIDS_7, grids)], &b)),
        )
        .unwrap();
        let urls: Vec<_> = got.iter().map(|c| c.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://cdn.steamgriddb.com/grid/top.jpg",
                "https://cdn.steamgriddb.com/grid/low.jpg"
            ]
        );
        assert!(got.iter().all(|c| usable(&c.thumb)));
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
        assert!(dir(home.path()).join("cover-steam-7.wide").exists());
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
        assert!(!dir(home.path()).join("cover-steam-7.wide").exists());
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
        assert!(dir(home.path()).join("cover-steam-7.wide").exists());
        assert!(!needs_download(home.path(), &w, true));
    }

    #[test]
    fn a_game_no_store_sells_gets_a_cover_kept_by_name() {
        let home = tempfile::tempdir().unwrap();
        let w = Want {
            steam: None,
            gog: None,
            name: Some("DS9".into()),
            year: None,
        };
        let search = "https://www.steamgriddb.com/api/v2/search/autocomplete/DS9";
        let grids = "https://www.steamgriddb.com/api/v2/grids/game/2?dimensions=600x900,660x930,342x482&mimes=image/png,image/jpeg&types=static&nsfw=false&humor=false&epilepsy=false";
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
            name: Some("Deus Ex".into()),
            year: None,
        };
        let search = "https://www.steamgriddb.com/api/v2/search/autocomplete/Deus%20Ex";
        let hits: &[u8] =
            br#"{"data":[{"id":1,"name":"Deus Ex: Human Revolution"},{"id":2,"name":"deus ex"}]}"#;
        let grids2 = "https://www.steamgriddb.com/api/v2/grids/game/2?dimensions=600x900,660x930,342x482&mimes=image/png,image/jpeg&types=static&nsfw=false&humor=false&epilepsy=false";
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
    fn titles_match_whatever_the_marks_and_punctuation() {
        let same = |a: &str, b: &str| plain_title(a) == plain_title(b);
        assert!(same(
            "Brothers in Arms: Road to Hill 30",
            "Brothers in Arms\u{2122}: Road to Hill 30"
        ));
        assert!(same("Hellgate: London", "HELLGATE: LONDON"));
        assert!(same("Tom & Jerry", "Tom and Jerry"));
        assert!(same(
            "The Lord of the Rings: The Battle for Middle-earth",
            "Lord of the Rings, The Battle for Middle\u{2011}earth"
        ));
        assert!(!same("Prey", "Prey 2"));
        assert!(!same("The", ""));
    }

    #[test]
    fn a_steam_id_steamgriddb_lacks_falls_back_to_the_name() {
        let home = tempfile::tempdir().unwrap();
        let (a, b) = (RefCell::new(vec![]), RefCell::new(vec![]));
        let w = Want {
            name: Some("Alias".into()),
            year: Some(2004),
            ..want(Some(7), None)
        };
        let search = "https://www.steamgriddb.com/api/v2/search/autocomplete/Alias";
        let hits: &[u8] = br#"{"data":[{"id":5,"name":"Alias\u2122","release_date":1087200000},{"id":6,"name":"Alias","release_date":1578000000}]}"#;
        let grids = format!("https://www.steamgriddb.com/api/v2/grids/game/5{SGDB_QUERY}");
        let list: &[u8] =
            br#"{"data":[{"url":"https://cdn.steamgriddb.com/grid/a.jpg","score":3}]}"#;
        // The steam endpoint isn't in the list, so it answers "not found".
        let got = with_key(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[(GRID_JPG, JPEG)], &a),
            &api(&[(search, hits), (grids.as_str(), list)], &b),
        );
        assert_eq!(got, 1);
        assert!(cached(home.path(), &w).is_some());
    }

    #[test]
    fn a_marker_from_an_older_lookup_is_ignored() {
        let home = tempfile::tempdir().unwrap();
        let w = want(Some(7), None);
        fs::create_dir_all(dir(home.path())).unwrap();
        let marker = dir(home.path()).join("cover-steam-7.none");
        put(&marker, LOOKUP);
        assert!(!needs_download(home.path(), &w, true));
        put(&marker, b"");
        assert!(needs_download(home.path(), &w, true));
    }

    #[test]
    fn a_common_name_is_settled_by_the_release_year() {
        let hits = |body: &'static str| serde_json::from_str::<Value>(body).unwrap();
        // 2004-06-14 and 2020-01-01 as seconds since 1970.
        let list = hits(
            r#"{"data":[{"id":1,"release_date":1578000000},{"id":2,"release_date":1087200000},{"id":3}]}"#,
        );
        let all: Vec<&Value> = list["data"].as_array().unwrap().iter().collect();
        assert_eq!(pick_by_year(&all, Some(2004)), Some(2));
        assert_eq!(pick_by_year(&all, Some(2020)), Some(1));
        // No year on our side, no match that year, or two that year: nothing is guessed.
        assert_eq!(pick_by_year(&all, None), None);
        assert_eq!(pick_by_year(&all, Some(1999)), None);
        let twins = hits(
            r#"{"data":[{"id":1,"release_date":1087200000},{"id":2,"release_date":1090000000}]}"#,
        );
        let twins: Vec<&Value> = twins["data"].as_array().unwrap().iter().collect();
        assert_eq!(pick_by_year(&twins, Some(2004)), None);
        // A lone result needs no year.
        assert_eq!(pick_by_year(&all[2..], None), Some(3));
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
            assert!(dir(home.path()).join("cover-steam-7.wide").exists());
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
        assert!(dir(home.path()).join("cover-steam-7.wide").exists());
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
        fs::write(
            dir(home.path()).join("cover-steam-7.jpg"),
            jpeg_sized(460, 215),
        )
        .unwrap();
        assert!(is_wide(home.path(), &w));
        assert!(needs_download(home.path(), &w, true));
        // Without a key too, once: the older lookup couldn't find what Steam moved.
        assert!(needs_download(home.path(), &w, false));
        put(&dir(home.path()).join("cover-steam-7.wide"), LOOKUP);
        assert!(!needs_download(home.path(), &w, false));
        fs::remove_file(dir(home.path()).join("cover-steam-7.wide")).unwrap();
        // A tall cover with no marker is left alone.
        fs::write(
            dir(home.path()).join("cover-steam-7.jpg"),
            jpeg_sized(300, 450),
        )
        .unwrap();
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
            name: Some("Prey".into()),
            year: None,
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
        assert_eq!(
            ranked_grids(list).first().map(|g| g.url.as_str()),
            Some("https://x/b.png")
        );
        let only_webp: &[u8] = br#"{"data":[{"url":"https://x/a.webp"}]}"#;
        assert_eq!(
            ranked_grids(only_webp).first().map(|g| g.url.as_str()),
            None
        );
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
        assert!(!dir(home.path()).join("cover-steam-7.none").exists());
        assert!(needs_download(home.path(), &w, true));

        // SteamGridDB answering with no grids is a real "nothing": wait.
        let empty: &[u8] = br#"{"data":[]}"#;
        with_key(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[], &RefCell::new(vec![])),
            &api(&[(GRIDS_7, empty)], &RefCell::new(vec![])),
        );
        assert!(dir(home.path()).join("cover-steam-7.none").exists());
    }

    #[test]
    fn a_new_key_clears_the_waiting_markers_but_keeps_the_covers() {
        let home = tempfile::tempdir().unwrap();
        let d = dir(home.path());
        fs::create_dir_all(&d).unwrap();
        for f in [
            "cover-steam-1.none",
            "cover-steam-2.none",
            "cover-steam-3.jpg",
            "cover-steam-3.wide",
        ] {
            fs::write(d.join(f), b"x").unwrap();
        }
        forget_misses(home.path());
        assert!(!d.join("cover-steam-1.none").exists() && !d.join("cover-steam-2.none").exists());
        assert!(d.join("cover-steam-3.jpg").exists() && d.join("cover-steam-3.wide").exists());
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
            name: None,
            year: None,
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

    /// The `GetItems` request for Steam game 7.
    fn get_items() -> String {
        let asked = RefCell::new(vec![]);
        steam_asset(7, "x", &|u: &str| {
            asked.borrow_mut().push(u.to_string());
            None
        });
        let url = asked.borrow()[0].clone();
        url
    }

    #[test]
    fn a_cover_steam_moved_is_found_through_get_items() {
        let home = tempfile::tempdir().unwrap();
        let asked = RefCell::new(vec![]);
        let api = get_items();
        let json: &[u8] = br#"{"response":{"store_items":[{"assets":{"asset_url_format":"steam/apps/7/${FILENAME}?t=1","library_capsule":"abc/library_600x900.jpg"}}]}}"#;
        let moved = "https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/7/abc/library_600x900.jpg?t=1";
        let got = fetch(
            home.path(),
            &[want(Some(7), None)],
            &net(&[(&api, json), (moved, JPEG)], &asked),
        );
        assert_eq!(got, 1);
        assert_eq!(*asked.borrow(), [STEAM_COVER, &api, moved]);
        assert!(!is_wide(home.path(), &want(Some(7), None)));
    }

    const STAND_IN: &[u8] = &[0x89, b'P', b'N', b'G', 1, 2, 3];

    #[test]
    fn steams_generated_stand_in_is_kept_only_until_steamgriddb_can_replace_it() {
        let home = tempfile::tempdir().unwrap();
        let w = want(Some(7), None);
        let asked = RefCell::new(vec![]);
        fetch(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[(STEAM_COVER, STAND_IN)], &asked),
        );
        assert!(is_wide(home.path(), &w));
        assert!(needs_download(home.path(), &w, true));
        let grids: &[u8] = br#"{"data":[{"url":"https://cdn.steamgriddb.com/grid/a.jpg"}]}"#;
        with_key(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[(STEAM_COVER, STAND_IN), (GRID_JPG, JPEG)], &asked),
            &api(&[(GRIDS_7, grids)], &RefCell::new(vec![])),
        );
        assert_eq!(fs::read(cached(home.path(), &w).unwrap()).unwrap(), JPEG);
        assert!(!is_wide(home.path(), &w));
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
        assert_eq!(*asked.borrow(), [STEAM_COVER, &get_items(), STEAM_HEADER]);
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
    fn a_miss_without_a_key_is_looked_up_again_once_there_is_one() {
        let home = tempfile::tempdir().unwrap();
        let wants = [want(Some(7), None)];
        assert_eq!(fetch(home.path(), &wants, &|_| Err(Lost::Gone)), 0);
        assert!(!needs_download(home.path(), &wants[0], false));
        assert!(needs_download(home.path(), &wants[0], true));
        with_key(home.path(), &wants, &|_| Err(Lost::Gone), &|_, _| {
            Err(Lost::Gone)
        });
        assert!(!needs_download(home.path(), &wants[0], true));
        assert!(!needs_download(home.path(), &wants[0], false));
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
        let marker = dir(home.path()).join("cover-steam-7.none");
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
    fn a_first_download_fades_in_once() {
        let home = tempfile::tempdir().unwrap();
        let w = want(Some(7), None);
        let asked = RefCell::new(vec![]);
        fetch(
            home.path(),
            std::slice::from_ref(&w),
            &net(&[(STEAM_COVER, JPEG)], &asked),
        );
        let path = cached(home.path(), &w).unwrap();
        assert!(fade_progress(&path) < 0.1);
        std::thread::sleep(FADE / 4);
        // A card rebuilt mid-fade carries on from where it was.
        let part = fade_progress(&path);
        assert!(part > 0.0 && part < 1.0, "{part}");
        std::thread::sleep(FADE);
        assert_eq!(fade_progress(&path), 1.0);
        assert_eq!(fade_progress(&path), 1.0);
    }

    #[test]
    fn only_a_games_first_download_fades() {
        let home = tempfile::tempdir().unwrap();
        // A cover already on disk, as after a restart.
        let cached_before = dir(home.path()).join("cover-steam-8.jpg");
        assert_eq!(fade_progress(&cached_before), 1.0);
        fs::create_dir_all(dir(home.path())).unwrap();
        // A download that replaces the one a game has.
        assert!(keep_download(home.path(), "steam-7", "steam", JPEG, false));
        let path = cached(home.path(), &want(Some(7), None)).unwrap();
        assert_eq!(fade_progress(&path), 1.0);
        // A cover the player picks goes through `keep_cover` alone.
        assert!(keep_cover(home.path(), "steam-9", "steamgriddb", JPEG));
        let picked = cached(home.path(), &want(Some(9), None)).unwrap();
        assert_eq!(fade_progress(&picked), 1.0);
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
        assert!(!dir(home.path()).join("cover-steam-7.none").exists());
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
        assert!(!dir(home.path()).join("cover-steam-7.none").exists());
        // The server saying there is none is remembered.
        let gone = |_: &str| Err(Lost::Gone);
        fetch(home.path(), std::slice::from_ref(&w), &gone);
        assert!(dir(home.path()).join("cover-steam-7.none").exists());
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
        assert!(dir(home.path()).join("cover-steam-7.none").exists());
    }

    #[test]
    fn a_steam_game_is_asked_again_after_a_day_and_any_other_after_a_week() {
        let home = tempfile::tempdir().unwrap();
        let age = |w: &Want, days: u64| {
            let marker = dir(home.path()).join(format!("cover-{}.none", w.stem().unwrap()));
            put(&marker, LOOKUP);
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
    fn steams_saved_art_is_not_read() {
        let home = tempfile::tempdir().unwrap();
        for file in ["library_600x900.jpg", "library_hero.jpg"] {
            put(
                &home
                    .path()
                    .join(".steam/steam/appcache/librarycache/7")
                    .join(file),
                JPEG,
            );
        }
        assert_eq!(cover_for_ids(home.path(), Some(7), None, None), None);
        assert!(needs_download(home.path(), &want(Some(7), None), false));
        assert_eq!(
            hero(&steam_game(7), home.path(), &|_| Err(Lost::Gone), None),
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
        let kept = dir(home.path()).join("cover-steam-7.jpg");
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
        let kept = dir(home.path()).join("cover-steam-7670.jpg");
        put(&kept, b"jpg");
        assert_eq!(cover_for(&entry, home.path()), Some(kept));
        // With a GOG id, a GOG copy is kept under it, so Steam's art is neither asked for nor shown.
        entry.game.as_mut().unwrap().stores.gog =
            serde_json::from_value(serde_json::json!({ "id": 7 })).unwrap();
        let w = Want::of(&entry, home.path());
        assert_eq!((w.steam, w.gog), (None, Some(7)));
        assert_eq!(cover_for(&entry, home.path()), None);
        // A cover chosen for the Steam id still counts.
        put(&dir(home.path()).join("cover-steam-7670.pinned"), b"");
        assert_eq!(Want::of(&entry, home.path()).steam, Some(7670));
    }

    #[test]
    fn hero_art_comes_by_store_id_and_steamgriddbs_only_while_it_is_used() {
        const HERO: &str = "https://cdn.cloudflare.steamstatic.com/steam/apps/7/library_hero.jpg";
        const HEROES: &str = "https://www.steamgriddb.com/api/v2/heroes/steam/8?mimes=image/png,image/jpeg&types=static&nsfw=false&humor=false&epilepsy=false";
        let home = tempfile::tempdir().unwrap();
        let (a, b) = (RefCell::new(vec![]), RefCell::new(vec![]));
        let game = |id: u64| {
            let mut e = Entry::database_only(
                serde_json::from_value(serde_json::json!({
                    "name": "Game", "stores": { "steam": { "id": id } }
                }))
                .unwrap(),
            );
            e.store = None;
            e
        };
        let known = [(HERO, JPEG)];
        let get = net(&known, &a);
        let kept = hero(&game(7), home.path(), &get, None).unwrap();
        assert!(kept.ends_with("hero-steam-7.jpg"));

        let heroes: &[u8] = br#"{"data":[{"url":"https://cdn.steamgriddb.com/grid/a.jpg"}]}"#;
        let (grids, pictures) = ([(HEROES, heroes)], [(GRID_JPG, JPEG)]);
        let (auth, get) = (api(&grids, &b), net(&pictures, &a));
        let sgdb: Option<(&str, GetAuth)> = Some(("K", &auth));
        // Off: not asked. The stores' miss doesn't stop it being asked once it is on.
        assert_eq!(hero(&game(8), home.path(), &get, None), None);
        assert!(b.borrow().is_empty());
        let theirs = hero(&game(8), home.path(), &get, sgdb).unwrap();
        assert!(theirs.ends_with("hero-steamgriddb-steam-8.jpg"));
        // Off again: what was saved still shows.
        assert_eq!(hero(&game(8), home.path(), &get, None), Some(theirs));
    }

    /// A Steam game the database knows, with no launcher of its own.
    fn steam_game(id: u64) -> Entry {
        let mut e = Entry::database_only(
            serde_json::from_value(serde_json::json!({
                "name": "Game", "stores": { "steam": { "id": id } }
            }))
            .unwrap(),
        );
        e.store = None;
        e
    }

    #[test]
    fn a_hero_miss_is_remembered_for_the_stores_and_steamgriddb_apart() {
        const HEROES: &str = "https://www.steamgriddb.com/api/v2/heroes/steam/8?mimes=image/png,image/jpeg&types=static&nsfw=false&humor=false&epilepsy=false";
        let home = tempfile::tempdir().unwrap();
        let (a, b) = (RefCell::new(vec![]), RefCell::new(vec![]));
        let get = net(&[], &a);
        assert_eq!(hero(&steam_game(8), home.path(), &get, None), None);
        let first = a.borrow().len();
        assert_eq!(hero(&steam_game(8), home.path(), &get, None), None);
        assert_eq!(a.borrow().len(), first, "no key");
        // A key added after that miss is still asked.
        let heroes: &[u8] = br#"{"data":[{"url":"https://cdn.steamgriddb.com/grid/a.jpg"}]}"#;
        let (grids, pictures) = ([(HEROES, heroes)], [(GRID_JPG, JPEG)]);
        let (auth, get) = (api(&grids, &b), net(&pictures, &a));
        let sgdb: Option<(&str, GetAuth)> = Some(("K", &auth));
        let theirs = hero(&steam_game(8), home.path(), &get, sgdb);
        assert!(theirs.is_some());
        let (stores, keyed) = (a.borrow().len(), b.borrow().len());
        assert_eq!(hero(&steam_game(8), home.path(), &get, sgdb), theirs);
        assert_eq!((a.borrow().len(), b.borrow().len()), (stores, keyed));
    }

    #[test]
    fn a_hero_request_with_no_answer_is_tried_again() {
        let home = tempfile::tempdir().unwrap();
        let asked = AtomicUsize::new(0);
        let get = |_: &str| -> Got {
            asked.fetch_add(1, Ordering::SeqCst);
            Err(Lost::Failed)
        };
        assert_eq!(hero(&steam_game(9), home.path(), &get, None), None);
        let first = asked.load(Ordering::SeqCst);
        assert_eq!(hero(&steam_game(9), home.path(), &get, None), None);
        assert_eq!(asked.load(Ordering::SeqCst), first * 2);
    }
}
