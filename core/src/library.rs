//! Finds what is on this machine: Steam, Heroic, Irori, Lutris, Bottles and Faugus
//! game folders, and the folders holding a live install
//! (`.eax-restore-manifest.txt`). A port of the Bash
//! `steam_library_dirs`, `scan_game_libraries` and `find_installed_game_dirs`;
//! every function takes `home` so tests can use a fake one.

use serde_json::Value;
use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const MANIFEST_NAME: &str = crate::engine::manifest::FILE_NAME;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreKind {
    Steam,
    Gog,
    /// A copy that came from no store: a disc, or a community build.
    NonStore,
}

impl StoreKind {
    /// The key under a game's `stores` in the database.
    pub fn key(self) -> &'static str {
        match self {
            StoreKind::Steam => "steam",
            StoreKind::Gog => "gog",
            StoreKind::NonStore => "non_store",
        }
    }
}

/// A database game found installed by its store, or by a Wine launcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// None for a game with no store entry; `id` is then its database id.
    pub store: Option<StoreKind>,
    pub id: String,
    /// The store's install folder (the manifest may sit in a subfolder).
    pub path: PathBuf,
    /// The launcher that runs it: "Steam", "Heroic", "Irori", "Lutris", "Bottles" or "Faugus".
    pub via: &'static str,
}

fn canon(p: &Path) -> PathBuf {
    fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// `"key"   "value"` as Steam's VDF/ACF files write it. The value runs to the
/// line's last quote, like the Bash sed.
fn quoted_pair(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim_start().strip_prefix('"')?;
    let (key, rest) = rest.split_once('"')?;
    let rest = rest.trim_start().strip_prefix('"')?;
    Some((key, rest.trim_end().strip_suffix('"')?))
}

/// Every value of `key`, in file order.
fn vdf_values(text: &str, key: &str) -> Vec<String> {
    text.lines()
        .filter_map(quoted_pair)
        .filter(|(k, _)| *k == key)
        .map(|(_, v)| v.to_string())
        .collect()
}

/// Steam installs present: native, Flatpak, then Snap.
fn steam_roots(home: &Path) -> Vec<PathBuf> {
    crate::engine::roots::steam_roots(home)
}

/// A path for display, with the home folder as `~`. A home of `/` (the app's
/// before it learns the real one) would turn every path into `~/…`, so it's
/// left alone.
/// Where the library looks for games: the key saved in `Prefs::skipped_sources`
/// and the name shown. Lutris, Bottles and Faugus are the Wine launchers
/// `scan_wine_launchers` reads, named by `Found::via`.
pub const SOURCES: [(&str, &str); 6] = [
    ("steam", "Steam"),
    ("heroic", "Heroic"),
    ("irori", "Irori"),
    ("lutris", "Lutris"),
    ("bottles", "Bottles"),
    ("faugus", "Faugus"),
];

pub fn tilde(p: &Path, home: &Path) -> String {
    if home.parent().is_none() {
        return p.display().to_string();
    }
    match p.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => p.display().to_string(),
    }
}

/// Every Steam library's `steamapps` folder, once each: the roots' own plus the
/// `"path"` entries of their `libraryfolders.vdf`.
pub fn steam_library_dirs(home: &Path) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut add = |root: &Path| {
        let steamapps = root.join("steamapps");
        // Keyed by the real folder: a symlinked root would list its own
        // library a second time through libraryfolders.vdf.
        if steamapps.is_dir() && seen.insert(canon(&steamapps)) {
            out.push(steamapps);
        }
    };
    for root in steam_roots(home) {
        add(&root);
        if let Ok(text) = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
            for p in vdf_values(&text, "path") {
                add(Path::new(&p.replace("\\\\", "\\")));
            }
        }
    }
    out
}

/// Database games installed through Steam, by matching `appmanifest_<id>.acf`.
pub fn scan_steam(home: &Path, ids: &HashSet<u64>) -> Vec<Found> {
    let mut out = Vec::new();
    for lib in steam_library_dirs(home) {
        let Ok(dir) = fs::read_dir(&lib) else {
            continue;
        };
        for entry in dir.flatten() {
            let file = entry.file_name().to_string_lossy().into_owned();
            let Some(id) = file
                .strip_prefix("appmanifest_")
                .and_then(|r| r.strip_suffix(".acf"))
                .and_then(|r| r.parse::<u64>().ok())
            else {
                continue;
            };
            if !ids.contains(&id) {
                continue;
            }
            let Ok(text) = fs::read_to_string(entry.path()) else {
                continue;
            };
            let Some(installdir) = vdf_values(&text, "installdir").into_iter().next() else {
                continue;
            };
            // StateFlags bit 4 is "fully installed"; a game still
            // downloading lacks it, one with an update pending keeps it.
            let partial = vdf_values(&text, "StateFlags")
                .first()
                .and_then(|f| f.parse::<u64>().ok())
                .is_some_and(|f| f & 4 == 0);
            let path = lib.join("common").join(installdir);
            if path.is_dir() && !partial {
                out.push(Found {
                    store: Some(StoreKind::Steam),
                    id: id.to_string(),
                    path,
                    via: "Steam",
                });
            }
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

pub fn heroic_roots(home: &Path) -> Vec<PathBuf> {
    crate::engine::roots::heroic_dirs(home)
        .into_iter()
        .filter(|d| d.is_dir())
        .collect()
}

/// Files called `name` below `root`, at most `max_depth` levels down (the root's
/// own files are depth 1). Symlinks are not followed, like `find`.
fn find_files(root: &Path, name: &str, max_depth: usize) -> Vec<PathBuf> {
    fn walk(dir: &Path, name: &str, depth: usize, max: usize, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let Ok(t) = e.file_type() else { continue };
            if t.is_file() && e.file_name() == name {
                out.push(e.path());
            } else if t.is_dir() && depth < max {
                walk(&e.path(), name, depth + 1, max, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, name, 1, max_depth, &mut out);
    out
}

fn read_json(p: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(p).ok()?).ok()
}

/// Every object with an `install_path`/`installPath`, however deep: GOG's, Epic's
/// and older Heroic files nest and spell the keys differently.
fn install_records(v: &Value, out: &mut Vec<(PathBuf, String)>) {
    match v {
        Value::Object(m) => {
            let get = |a: &str, b: &str| m.get(a).or_else(|| m.get(b)).and_then(Value::as_str);
            if let Some(path) = get("install_path", "installPath") {
                let app = get("app_name", "appName").unwrap_or("");
                out.push((PathBuf::from(path), app.to_string()));
            }
            m.values().for_each(|c| install_records(c, out));
        }
        Value::Array(a) => a.iter().for_each(|c| install_records(c, out)),
        _ => {}
    }
}

/// Database games installed through Heroic (GOG ids), from every `installed.json`.
/// A record whose app name isn't a database GOG ID is still one of theirs when
/// the install's own goggame-<id>.info says so, the way the script's scan does.
pub fn scan_heroic(home: &Path, gog_ids: &HashSet<String>) -> Vec<Found> {
    let mut out = Vec::new();
    for root in heroic_roots(home) {
        for json in find_files(&root, "installed.json", 8) {
            let Some(v) = read_json(&json) else { continue };
            let mut records = Vec::new();
            install_records(&v, &mut records);
            for (path, app) in records {
                if !path.is_dir() {
                    continue;
                }
                if !gog_ids.contains(&app) {
                    continue;
                }
                out.push(Found {
                    store: Some(StoreKind::Gog),
                    id: app,
                    path,
                    via: "Heroic",
                });
            }
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id).then(a.path.cmp(&b.path)));
    out.dedup();
    out
}

/// Database games Irori has installed: the ones from its GOG library by GOG ID,
/// and a sideloaded or imported Epic game by the install's own goggame-<id>.info
/// when the database knows that ID, else by the exe the record launches
/// (`exe_ids`). When the record's exe is one the database
/// doesn't list, `titles` — a game's name to the exe, store and ID that name
/// identifies — can still name the install, but only when the exe that game
/// names is in the folder, so two games sharing an exe (the two Fallout
/// Tactics) are told apart by the record's title and never by the title alone.
/// `seen` holds the folders the earlier scans already listed, since Irori and
/// Heroic can record the same install and it is one entry. A port of the
/// script's `_scan_irori_games`.
pub fn scan_irori(
    home: &Path,
    gog_ids: &HashSet<String>,
    exe_ids: &std::collections::BTreeMap<String, (StoreKind, String)>,
    titles: &std::collections::BTreeMap<String, (String, StoreKind, String)>,
    seen: &BTreeSet<PathBuf>,
    matcher: &Matcher,
) -> Vec<Found> {
    use crate::engine::irori::{self, Library};
    let mut out = Vec::new();
    let mut claimed = seen.clone();
    for root in irori::roots(home) {
        for (lib, file) in irori::record_files(&root) {
            let records = irori::records(lib, &file);
            // Base-game records first, so a DLC sharing its folder can't be
            // added ahead of the game it belongs to; DLC-only folders after.
            for dlc in [false, true] {
                for r in records.iter().filter(|r| r.is_dlc == dlc) {
                    // The games markers, exe and title say this copy can be.
                    let mut picks: Vec<(Option<StoreKind>, String)> = Vec::new();
                    // GOG's record is matched by its ID alone; the other stores
                    // can fall back to the info file or the exe.
                    let (store, id, path) = if lib == Library::Gog {
                        if !gog_ids.contains(&r.app_name) {
                            continue;
                        }
                        (StoreKind::Gog, r.app_name.clone(), r.install_path.clone())
                    } else {
                        let gog = crate::engine::identify::identify_game_dir(&r.install_path, home)
                            .filter(|i| {
                                i.store == crate::engine::identify::Store::Gog
                                    && gog_ids.contains(&i.id)
                            });
                        match gog {
                            Some(i) => (StoreKind::Gog, i.id, i.root),
                            None => {
                                let exe = r
                                    .executable
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_lowercase())
                                    .unwrap_or_default();
                                if !r.executable.as_os_str().is_empty() {
                                    let dir = r.executable.parent().unwrap_or(&r.install_path);
                                    picks = matcher.matches(dir, &exe, &r.title);
                                }
                                if !picks.is_empty() {
                                    // Replaced by the picks below.
                                    (StoreKind::Gog, String::new(), r.install_path.clone())
                                } else if r.executable.as_os_str().is_empty()
                                    || lib == Library::Sideload
                                {
                                    // No exe to go by, or a sideload record
                                    // whose exe the database doesn't list: a
                                    // record that names no game the database
                                    // knows is not listed. Sideload's exe is
                                    // the one the player chose, so a launcher
                                    // or an unknown exe there isn't searched
                                    // for a substitute the way another store's
                                    // record is.
                                    continue;
                                } else {
                                    // The record's exe is one the database
                                    // doesn't list (a launcher, say). Its title
                                    // can still name the install: when it
                                    // exactly names a database game whose exe is
                                    // in the folder, that's the game — the title
                                    // and the exe together, never the title
                                    // alone. This tells apart installs sharing
                                    // an exe, like the two Fallout Tactics.
                                    let mut by_title: Option<(StoreKind, String)> = None;
                                    if let Some((game_exe, store, id)) = titles
                                        .get(&crate::engine::detect::normalize_game_name(&r.title))
                                    {
                                        if crate::engine::detect::exe_present(
                                            &r.install_path,
                                            game_exe,
                                        ) {
                                            by_title = Some((*store, id.clone()));
                                        }
                                    }
                                    if let Some((store, id)) = by_title {
                                        (store, id, r.install_path.clone())
                                    } else {
                                        // Otherwise any database exe in the
                                        // install folder matches. The database's
                                        // exe names go in sorted order, as the
                                        // script's scan does, so which game a
                                        // folder is listed as doesn't change
                                        // between runs. Only an exe that's
                                        // actually there matches: a folder that
                                        // holds some exes isn't enough, or an
                                        // Epic install's launcher folder would be
                                        // listed under whichever game's exe sorts
                                        // first, not the one it holds.
                                        let mut found: Option<(StoreKind, String)> = None;
                                        for (db_exe, (store, id)) in exe_ids {
                                            if crate::engine::detect::exe_present(
                                                &r.install_path,
                                                db_exe,
                                            ) {
                                                found = Some((*store, id.clone()));
                                                break;
                                            }
                                        }
                                        let Some((store, id)) = found else { continue };
                                        (store, id, r.install_path.clone())
                                    }
                                }
                            }
                        }
                    };
                    if !path.is_dir() || !claimed.insert(path.clone()) {
                        continue;
                    }
                    if picks.is_empty() {
                        picks.push((Some(store), id));
                    }
                    for (store, id) in picks {
                        out.push(Found {
                            store,
                            id,
                            path: path.clone(),
                            via: "Irori",
                        });
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id).then(a.path.cmp(&b.path)));
    out.dedup();
    out
}

/// An installed store game, whether or not the database lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Title {
    pub store: StoreKind,
    pub id: u64,
    pub name: String,
    /// The store's install folder.
    pub path: PathBuf,
}

/// Steam's own tools show up as installed apps; they aren't games.
const NOT_GAMES: [&str; 3] = ["Proton", "Steam Linux Runtime", "Steamworks"];

/// Every Steam game, and every GOG game Heroic, Lutris, Bottles or Faugus has
/// installed here, by name: what a new profile can be started from.
pub fn installed_titles(home: &Path) -> Vec<Title> {
    let mut out = Vec::new();
    let mut steam = HashSet::new();
    for lib in steam_library_dirs(home) {
        for entry in fs::read_dir(&lib).into_iter().flatten().flatten() {
            let file = entry.file_name().to_string_lossy().into_owned();
            let Some(id) = file
                .strip_prefix("appmanifest_")
                .and_then(|r| r.strip_suffix(".acf"))
                .and_then(|r| r.parse::<u64>().ok())
            else {
                continue;
            };
            steam.insert(id);
        }
    }
    // `scan_steam` already knows what counts as installed.
    for found in scan_steam(home, &steam) {
        let Ok(id) = found.id.parse::<u64>() else {
            continue;
        };
        let manifest = found
            .path
            .ancestors()
            .nth(2)
            .map(|lib| lib.join(format!("appmanifest_{id}.acf")));
        let name = manifest
            .and_then(|m| fs::read_to_string(m).ok())
            .and_then(|t| vdf_values(&t, "name").into_iter().next())
            .unwrap_or_default();
        if !name.is_empty() && !NOT_GAMES.iter().any(|n| name.contains(n)) {
            out.push(Title {
                store: StoreKind::Steam,
                id,
                name,
                path: found.path,
            });
        }
    }
    for root in heroic_roots(home) {
        let titles = read_json(&root.join("store_cache/gog_library.json"));
        let title_of = |app: &str| {
            titles
                .as_ref()?
                .get("games")?
                .as_array()?
                .iter()
                .find(|g| g.get("app_name").and_then(Value::as_str) == Some(app))?
                .get("title")?
                .as_str()
                .map(str::to_string)
        };
        for json in find_files(&root.join("gog_store"), "installed.json", 2) {
            let Some(v) = read_json(&json) else { continue };
            let mut records = Vec::new();
            install_records(&v, &mut records);
            for (path, app) in records {
                let Ok(id) = app.parse::<u64>() else { continue };
                if !path.is_dir() {
                    continue;
                }
                let folder = path.file_name().map(|n| n.to_string_lossy().into_owned());
                out.push(Title {
                    store: StoreKind::Gog,
                    id,
                    name: title_of(&app).or(folder).unwrap_or_else(|| app.clone()),
                    path,
                });
            }
        }
    }
    // A GOG installer run through Lutris, Bottles or Faugus leaves the same
    // goggame-<id>.info Heroic's installs have, which names the game.
    for g in crate::engine::wine_launchers::records(home) {
        let dir = g.exe.parent().unwrap_or(&g.exe);
        let Some(i) = crate::engine::identify::identify_game_dir(dir, home)
            .filter(|i| i.store == crate::engine::identify::Store::Gog)
        else {
            continue;
        };
        let Ok(id) = i.id.parse::<u64>() else {
            continue;
        };
        let name = if i.name.is_empty() {
            i.root.file_name().map(|n| n.to_string_lossy().into_owned())
        } else {
            Some(i.name)
        };
        out.push(Title {
            store: StoreKind::Gog,
            id,
            name: name.unwrap_or_else(|| id.to_string()),
            path: i.root,
        });
    }
    out.sort_by_key(|t| (t.name.to_lowercase(), t.id));
    // One entry per game: Heroic and a Wine launcher can both know a GOG ID.
    let mut seen = HashSet::new();
    out.retain(|t| seen.insert((t.store.key(), t.id)));
    out
}

/// A database game a launcher copy with no store ID can be.
#[derive(Debug, Clone)]
struct Candidate {
    store: Option<StoreKind>,
    id: String,
    name: String,
    /// The Steam copy of a game that also has a non-store block: the one a
    /// copy inside a Steam library is.
    steam: Option<String>,
}

/// What a launcher game with no store ID of its own is matched against. A port
/// of the script's `_scan_load_matches` and `_scan_match_game`.
#[derive(Debug, Default)]
pub struct Matcher {
    /// Games with `marker_files`.
    marked: Vec<(Candidate, Vec<String>)>,
    /// Lowercased exe to the games without markers. A game with only a non-store copy is
    /// never matched by its exe alone.
    by_exe: std::collections::BTreeMap<String, Vec<Candidate>>,
}

/// The marker files of a game that are in `dir`: what a retail copy was matched by.
pub fn markers_found(dir: &Path, markers: &[String]) -> Vec<String> {
    markers
        .iter()
        .filter(|m| file_in_folder(dir, m))
        .cloned()
        .collect()
}

/// True when the file is there, whatever the case of each part of the path.
fn file_in_folder(dir: &Path, relative: &str) -> bool {
    let mut at = dir.to_path_buf();
    for part in relative.split('/') {
        let found = fs::read_dir(&at)
            .into_iter()
            .flatten()
            .flatten()
            .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part));
        let Some(found) = found else { return false };
        at = found.path();
    }
    at.is_file()
}

impl Matcher {
    pub fn new(games: &[crate::db::Game]) -> Self {
        let mut m = Matcher::default();
        for g in games {
            // As the script's key: the non-store copy when the game has that
            // block, else GOG's, else Steam's.
            let (store, id) = match (&g.non_store, &g.stores.gog, &g.stores.steam) {
                (Some(_), _, _) => (Some(StoreKind::NonStore), g.id.clone()),
                (None, Some(s), _) => (Some(StoreKind::Gog), s.id.to_string()),
                (None, None, Some(s)) => (Some(StoreKind::Steam), s.id.to_string()),
                (None, None, None) => (None, g.id.clone()),
            };
            let c = Candidate {
                store,
                id,
                name: g.name.clone(),
                steam: g
                    .non_store
                    .as_ref()
                    .and(g.stores.steam.as_ref())
                    .map(|s| s.id.to_string()),
            };
            if !g.marker_files.is_empty() {
                m.marked.push((c, g.marker_files.clone()));
            } else if !g.exe.is_empty() && (g.stores.steam.is_some() || g.stores.gog.is_some()) {
                m.by_exe.entry(g.exe.to_lowercase()).or_default().push(c);
            }
        }
        m
    }

    /// The games whose markers are all in `dir`: those with the longest list,
    /// the most specific, as for an expansion.
    fn marked_in(&self, dir: &Path) -> Vec<&Candidate> {
        let found: Vec<_> = self
            .marked
            .iter()
            .filter(|(_, files)| files.iter().all(|f| file_in_folder(dir, f)))
            .collect();
        let most = found.iter().map(|(_, f)| f.len()).max().unwrap_or(0);
        found
            .into_iter()
            .filter(|(_, f)| f.len() == most)
            .map(|(c, _)| c)
            .collect()
    }

    /// Each game this copy can be: by marker files first, else by exe name
    /// (lowercased), with the title settling a tie. A tie the title can't
    /// settle gives every candidate, so the player picks.
    pub fn matches(&self, dir: &Path, exe: &str, title: &str) -> Vec<(Option<StoreKind>, String)> {
        let mut found = self.marked_in(dir);
        if found.is_empty() {
            found = self.by_exe.get(exe).into_iter().flatten().collect();
        }
        if found.len() > 1 && !title.is_empty() {
            let name = crate::engine::detect::normalize_game_name;
            let want = name(title);
            if found.iter().any(|c| name(&c.name) == want) {
                found.retain(|c| name(&c.name) == want);
            }
        }
        // A copy inside a Steam library is Steam's, even for a game that also has a
        // non-store block.
        let in_steam = under_steamapps(dir);
        found
            .into_iter()
            .map(|c| match (&c.steam, in_steam) {
                (Some(id), true) => (Some(StoreKind::Steam), id.clone()),
                _ => (c.store, c.id.clone()),
            })
            .collect()
    }

    /// The database ids of the games whose markers are in `dir`.
    pub fn marked_ids(&self, dir: &Path) -> Vec<String> {
        self.marked_in(dir)
            .into_iter()
            .map(|c| c.id.clone())
            .collect()
    }
}

/// The Windows games added to Heroic by hand ("Add Game"): no store ID, so
/// they are matched the way a Wine launcher's games are.
fn heroic_sideloads(home: &Path) -> Vec<(&'static str, String, PathBuf)> {
    let mut out = Vec::new();
    for root in heroic_roots(home) {
        let Some(v) = read_json(&root.join("sideload_apps/library.json")) else {
            continue;
        };
        for g in v["games"].as_array().into_iter().flatten() {
            let exe = PathBuf::from(g["install"]["executable"].as_str().unwrap_or(""));
            if exe.to_string_lossy().to_lowercase().ends_with(".exe") && exe.is_file() {
                let title = g["title"].as_str().unwrap_or("").to_string();
                out.push(("Heroic", title, exe));
            }
        }
    }
    out
}

/// Database games Lutris, Bottles or Faugus run: by the GOG install's own
/// goggame-<id>.info when the database knows that ID, else by the exe name
/// (`exe_ids`: lowercased exe to the store and ID, GOG's when the game has
/// both). A port of the script's `_scan_wine_launcher_games`.
/// The games of Lutris, Bottles and Faugus, and those added by hand to Heroic
/// and Steam, as (launcher, title, exe).
fn wine_like(home: &Path) -> Vec<(&'static str, String, PathBuf)> {
    let wine = crate::engine::wine_launchers::records(home)
        .into_iter()
        .map(|g| (g.launcher, g.title, g.exe));
    let shortcuts = crate::engine::detect::steam_shortcuts(home)
        .into_iter()
        .filter(|s| s.exe.is_file())
        .map(|s| ("Steam", s.name, s.exe));
    wine.chain(heroic_sideloads(home))
        .chain(shortcuts)
        .collect()
}

/// Every Windows game the player added to a launcher themselves, in the
/// database or not, as (launcher, title, exe).
pub fn hand_added(home: &Path) -> Vec<(&'static str, String, PathBuf)> {
    use crate::engine::irori::{self, Library};
    let mut out = wine_like(home);
    for root in irori::roots(home) {
        for (lib, file) in irori::record_files(&root) {
            if lib != Library::Sideload {
                continue;
            }
            for r in irori::records(lib, &file) {
                let exe = r.executable.to_string_lossy().to_lowercase();
                if exe.ends_with(".exe") && r.executable.is_file() {
                    out.push(("Irori", r.title, r.executable));
                }
            }
        }
    }
    out
}

pub fn scan_wine_launchers(
    home: &Path,
    gog_ids: &HashSet<String>,
    matcher: &Matcher,
) -> Vec<Found> {
    let mut out = Vec::new();
    for (launcher, title, game_exe) in wine_like(home) {
        let dir = game_exe.parent().unwrap_or(&game_exe).to_path_buf();
        let gog = crate::engine::identify::identify_game_dir(&dir, home)
            .filter(|i| i.store == crate::engine::identify::Store::Gog && gog_ids.contains(&i.id));
        let (picks, path) = match gog {
            Some(i) => (vec![(Some(StoreKind::Gog), i.id)], i.root),
            None => {
                let exe = game_exe
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                (matcher.matches(&dir, &exe, &title), dir)
            }
        };
        for (store, id) in picks {
            out.push(Found {
                store,
                id,
                path: path.clone(),
                via: launcher,
            });
        }
    }
    out
}

/// Whether `dir` is inside a Steam library's `steamapps/common`.
pub fn under_steamapps(dir: &Path) -> bool {
    let parts: Vec<_> = dir.components().map(|c| c.as_os_str()).collect();
    parts
        .windows(2)
        .any(|w| w[0] == "steamapps" && w[1] == "common")
}

/// The launcher that runs a copy in `dir`: the first of `launchers_of_dir`.
/// For a caller that can't ask which, when more than one runs it.
pub fn launcher_of_dir(home: &Path, dir: &Path) -> Option<&'static str> {
    launchers_of_dir(home, dir).first().copied()
}

/// Every launcher that runs a copy in `dir`, by what the launchers themselves
/// record: Steam for a folder under `steamapps/common`, Heroic when it has a
/// record for the folder (not merely when the folder sits among its games, so a
/// game Heroic has dropped names no launcher), and each of Lutris, Bottles and
/// Faugus with a game whose exe is there. A folder typed by hand with more than
/// one is asked about, as the script does.
pub fn launchers_of_dir(home: &Path, dir: &Path) -> Vec<&'static str> {
    launchers_of_dir_among(home, dir, || crate::engine::wine_launchers::records(home))
}

/// `launchers_of_dir` with the Wine launchers' games handed over, so a caller
/// asking about many folders reads them once. They're fetched only when
/// Steam doesn't claim the folder.
pub fn launchers_of_dir_among(
    home: &Path,
    dir: &Path,
    wine: impl FnOnce() -> Vec<crate::engine::wine_launchers::LauncherGame>,
) -> Vec<&'static str> {
    if under_steamapps(dir) {
        return vec!["Steam"];
    }
    let mut out = Vec::new();
    if crate::engine::detect::steam_shortcut_in(home, dir).is_some() {
        out.push("Steam");
    }
    if crate::engine::detect::heroic_game(dir, home).is_some() {
        out.push("Heroic");
    }
    if crate::engine::irori::game(dir, home).is_some() {
        out.push("Irori");
    }
    for g in crate::engine::wine_launchers::all_in_dir(&wine(), dir) {
        if !out.contains(&g.launcher) {
            out.push(g.launcher);
        }
    }
    out
}

/// `launcher_of_dir` over Wine launcher games already read.
pub fn launcher_of_dir_among(
    home: &Path,
    dir: &Path,
    wine: impl FnOnce() -> Vec<crate::engine::wine_launchers::LauncherGame>,
) -> Option<&'static str> {
    launchers_of_dir_among(home, dir, wine).first().copied()
}

/// Where Heroic keeps games: its default install folder plus the GOG, Epic and
/// sideloaded installs it records.
pub fn heroic_game_folders(home: &Path) -> BTreeSet<PathBuf> {
    let mut out = BTreeSet::new();
    let strings = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).map(PathBuf::from);
    for root in heroic_roots(home) {
        if let Some(v) = read_json(&root.join("config.json")) {
            if let Some(p) = v
                .pointer("/defaultSettings/defaultInstallPath")
                .and_then(Value::as_str)
            {
                out.insert(PathBuf::from(p));
            }
        }
        if let Some(v) = read_json(&root.join("gog_store/installed.json")) {
            for g in v
                .get("installed")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                out.extend(strings(g, "install_path"));
            }
        }
        if let Some(v) = read_json(&root.join("legendaryConfig/legendary/installed.json")) {
            let games: Vec<&Value> = match &v {
                Value::Object(m) => m.values().collect(),
                Value::Array(a) => a.iter().collect(),
                _ => Vec::new(),
            };
            out.extend(games.into_iter().filter_map(|g| strings(g, "install_path")));
        }
        if let Some(v) = read_json(&root.join("sideload_apps/library.json")) {
            for g in v
                .get("games")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                out.extend(strings(g, "folder_name"));
            }
        }
    }
    out
}

/// Where Irori keeps games: its default install folder plus the installs its
/// three libraries record. Irori's settings and records can spell a folder with
/// a leading `~`, so they are expanded here, as the script does.
pub fn irori_game_folders(home: &Path) -> BTreeSet<PathBuf> {
    use crate::engine::irori;
    let mut out = BTreeSet::new();
    for root in irori::roots(home) {
        if let Some(v) = read_json(&root.join("settings.json")) {
            if let Some(p) = v.get("defaultInstallPath").and_then(Value::as_str) {
                out.insert(expand_home(p, home));
            }
        }
        for (lib, file) in irori::record_files(&root) {
            for r in irori::records(lib, &file) {
                if r.install_path.as_os_str().is_empty() {
                    continue;
                }
                out.insert(expand_home(&r.install_path.to_string_lossy(), home));
            }
        }
    }
    out
}

/// A path Irori's settings and records spell with a leading `~`, as the script's
/// `${lib/#\~/$HOME}` does.
fn expand_home(p: &str, home: &Path) -> PathBuf {
    match p.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None if p == "~" => home.to_path_buf(),
        None => PathBuf::from(p),
    }
}

/// True when the folder holds this tool's install: a non-empty manifest that
/// isn't the "uninstalled" marker an uninstall leaves behind.
pub fn manifest_is_live(dir: &Path) -> bool {
    crate::engine::manifest::is_live(&dir.join(MANIFEST_NAME))
}

/// The folders holding a live install in `dir` and below: a game's exe folder
/// is often further down than the folder its store installed it to.
pub fn live_installs_under(dir: &Path) -> Vec<PathBuf> {
    find_files(dir, MANIFEST_NAME, 5)
        .into_iter()
        .filter_map(|m| m.parent().map(Path::to_path_buf))
        .filter(|d| manifest_is_live(d))
        .collect()
}

/// Every folder holding a live install, found on disk under the Steam libraries
/// and Heroic's game folders.
fn manifest_dirs_on_disk(home: &Path) -> BTreeSet<PathBuf> {
    let mut manifests = Vec::new();
    for lib in steam_library_dirs(home) {
        let common = lib.join("common");
        // Not directly in `common`: that is a game folder's parent.
        manifests.extend(
            find_files(&common, MANIFEST_NAME, 5)
                .into_iter()
                .filter(|m| m.parent() != Some(common.as_path())),
        );
    }
    for folder in heroic_game_folders(home) {
        if folder.is_dir() {
            manifests.extend(find_files(&folder, MANIFEST_NAME, 5));
        }
    }
    for folder in irori_game_folders(home) {
        if folder.is_dir() {
            manifests.extend(find_files(&folder, MANIFEST_NAME, 5));
        }
    }
    // Near each exe Lutris, Bottles and Faugus run.
    for g in crate::engine::wine_launchers::records(home) {
        if let Some(dir) = g.exe.parent() {
            manifests.extend(find_files(dir, MANIFEST_NAME, 3));
        }
    }
    manifests
        .into_iter()
        .filter_map(|m| m.parent().map(Path::to_path_buf))
        .filter(|d| manifest_is_live(d))
        .collect()
}

/// Where the script remembers the folders it was used on: `installed-games.txt`
/// in its state folder.
pub fn installed_games_file(home: &Path) -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/state"))
        .join("eax-restore-linux/installed-games.txt")
}

/// Every folder holding a live install: the ones found under the Steam
/// libraries and Heroic's game folders, plus the folders recorded in
/// `state_file` (a game typed or browsed to anywhere else on disk).
pub fn live_manifest_dirs(home: &Path, state_file: &Path) -> BTreeSet<PathBuf> {
    let mut dirs = manifest_dirs_on_disk(home);
    if let Ok(text) = fs::read_to_string(state_file) {
        dirs.extend(
            text.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(PathBuf::from)
                .filter(|d| d.is_dir() && manifest_is_live(d)),
        );
    }
    dirs
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::db::Database;

    /// A fake home: Steam with a second library, one Heroic GOG game.
    pub struct World {
        pub home: tempfile::TempDir,
    }

    impl World {
        pub fn new() -> Self {
            let home = tempfile::tempdir().unwrap();
            let w = World { home };
            w.write(
                ".local/share/Steam/steamapps/libraryfolders.vdf",
                &format!(
                    "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
                    w.p("games2").display()
                ),
            );
            w
        }

        pub fn state_file(&self) -> PathBuf {
            self.p(".local/state/eax-restore-linux/installed-games.txt")
        }

        pub fn p(&self, rel: &str) -> PathBuf {
            self.home.path().join(rel)
        }

        pub fn write(&self, rel: &str, text: &str) {
            let p = self.p(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        }

        pub fn steam_game(&self, lib: &str, id: u64, dir: &str) {
            self.write(
                &format!("{lib}/steamapps/appmanifest_{id}.acf"),
                &format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"installdir\"\t\t\"{dir}\"\n}}\n"),
            );
            fs::create_dir_all(self.p(&format!("{lib}/steamapps/common/{dir}"))).unwrap();
        }
    }

    #[test]
    fn finds_both_steam_libraries_once() {
        let w = World::new();
        fs::create_dir_all(w.p("games2/steamapps")).unwrap();
        let libs = steam_library_dirs(w.home.path());
        assert_eq!(libs.len(), 2);
        assert!(libs[0].ends_with("Steam/steamapps"));
        assert!(libs[1].ends_with("games2/steamapps"));
    }

    #[test]
    fn scans_steam_games_from_the_database_only() {
        let w = World::new();
        fs::create_dir_all(w.p("games2/steamapps")).unwrap();
        w.steam_game(".local/share/Steam", 10, "Alpha");
        w.steam_game("games2", 20, "Beta");
        w.steam_game("games2", 99, "NotInDatabase");
        let ids: HashSet<u64> = [10, 20].into();
        let found = scan_steam(w.home.path(), &ids);
        assert_eq!(
            found.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
            ["10", "20"]
        );
        assert!(found[1].path.ends_with("games2/steamapps/common/Beta"));
    }

    #[test]
    fn lists_every_installed_store_game_by_name_but_not_steams_tools() {
        let w = World::new();
        let named = |id: u64, name: &str| {
            w.steam_game(".local/share/Steam", id, name);
            w.write(
                &format!(".local/share/Steam/steamapps/appmanifest_{id}.acf"),
                &format!("\"AppState\"\n{{\n\t\"name\"\t\t\"{name}\"\n\t\"installdir\"\t\t\"{name}\"\n}}\n"),
            );
        };
        named(30, "Zeta");
        named(40, "Proton 9.0");
        let game = w.p("Games/Heroic/Gamma");
        fs::create_dir_all(&game).unwrap();
        w.write(
            ".config/heroic/gog_store/installed.json",
            &format!(
                r#"{{"installed":[{{"appName":"555","install_path":"{}"}}]}}"#,
                game.display()
            ),
        );
        w.write(
            ".config/heroic/store_cache/gog_library.json",
            r#"{"games":[{"app_name":"555","title":"Gamma Ray"}]}"#,
        );
        let titles = installed_titles(w.home.path());
        let seen: Vec<_> = titles
            .iter()
            .map(|t| (t.store.key(), t.id, t.name.as_str()))
            .collect();
        assert_eq!(seen, [("gog", 555, "Gamma Ray"), ("steam", 30, "Zeta")]);
    }

    #[test]
    fn a_gog_game_lutris_runs_is_listed_once_even_when_heroic_has_it_too() {
        let w = World::new();
        w.write("Games/Thief/THIEF.EXE", "");
        w.write(
            "Games/Thief/goggame-77.info",
            r#"{"gameId":"77","rootGameId":"77","name":"Thief Gold"}"#,
        );
        w.write("Games/Rune/Rune.exe", "");
        for (slug, exe) in [
            ("thief", "Games/Thief/THIEF.EXE"),
            ("rune", "Games/Rune/Rune.exe"),
        ] {
            w.write(
                &format!(".local/share/lutris/games/{slug}.yml"),
                &format!("game:\n  exe: {}\n", w.p(exe).display()),
            );
        }
        let game = w.p("Games/Thief");
        w.write(
            ".config/heroic/gog_store/installed.json",
            &format!(
                r#"{{"installed":[{{"appName":"77","install_path":"{}"}}]}}"#,
                game.display()
            ),
        );
        let seen: Vec<_> = installed_titles(w.home.path())
            .iter()
            .map(|t| (t.store.key(), t.id))
            .collect();
        // Rune has no GOG info file, so it has no store ID to start a profile from.
        assert_eq!(seen, [("gog", 77)]);
    }

    #[test]
    fn an_appmanifest_without_its_folder_is_not_installed() {
        let w = World::new();
        w.steam_game(".local/share/Steam", 10, "Alpha");
        fs::remove_dir_all(w.p(".local/share/Steam/steamapps/common/Alpha")).unwrap();
        assert!(scan_steam(w.home.path(), &[10].into()).is_empty());
    }

    #[test]
    fn scans_heroic_gog_installs_at_any_depth_and_spelling() {
        let w = World::new();
        let game = w.p("Games/Heroic/Gamma");
        fs::create_dir_all(&game).unwrap();
        w.write(
            ".config/heroic/gog_store/installed.json",
            &format!(
                r#"{{"installed":[{{"appName":"555","installPath":"{}"}}]}}"#,
                game.display()
            ),
        );
        let found = scan_heroic(w.home.path(), &["555".to_string()].into());
        assert_eq!(
            found,
            [Found {
                store: Some(StoreKind::Gog),
                id: "555".into(),
                path: game,
                via: "Heroic",
            }]
        );
        assert!(scan_heroic(w.home.path(), &["556".to_string()].into()).is_empty());
    }

    #[test]
    fn live_manifests_skip_the_uninstalled_marker() {
        let w = World::new();
        w.steam_game(".local/share/Steam", 10, "Alpha");
        w.steam_game(".local/share/Steam", 11, "Beta");
        w.write(
            ".local/share/Steam/steamapps/common/Alpha/bin/.eax-restore-manifest.txt",
            "# EAX Restore manifest, format 2\n/x/dsound.dll\n",
        );
        w.write(
            ".local/share/Steam/steamapps/common/Beta/.eax-restore-manifest.txt",
            "# EAX Restore: uninstalled 2026-01-01\n",
        );
        let live = live_manifest_dirs(w.home.path(), &w.state_file());
        assert_eq!(live.len(), 1);
        assert!(live.iter().next().unwrap().ends_with("common/Alpha/bin"));
    }

    #[test]
    fn live_manifests_are_found_in_heroic_folders() {
        let w = World::new();
        let game = w.p("Games/Heroic/Gamma");
        w.write(
            "Games/Heroic/Gamma/.eax-restore-manifest.txt",
            "/x/dsound.dll\n",
        );
        w.write(
            ".config/heroic/config.json",
            &format!(
                r#"{{"defaultSettings":{{"defaultInstallPath":"{}"}}}}"#,
                w.p("Games/Heroic").display()
            ),
        );
        assert_eq!(
            live_manifest_dirs(w.home.path(), &w.state_file()),
            BTreeSet::from([game])
        );
    }

    #[test]
    fn no_launchers_means_nothing_found() {
        let home = tempfile::tempdir().unwrap();
        assert!(steam_library_dirs(home.path()).is_empty());
        assert!(live_manifest_dirs(home.path(), &home.path().join("none.txt")).is_empty());
    }

    #[test]
    fn a_game_recorded_in_the_state_file_is_found_wherever_it_is() {
        let w = World::new();
        w.write("mnt/games/Foo/.eax-restore-manifest.txt", "/x/dsound.dll\n");
        w.write(
            "mnt/games/Gone/.eax-restore-manifest.txt",
            "# EAX Restore: uninstalled on 2026-01-01\n",
        );
        let foo = w.p("mnt/games/Foo");
        w.write(
            ".local/state/eax-restore-linux/installed-games.txt",
            &format!(
                "{}\n{}\n\n{}\n",
                foo.display(),
                w.p("mnt/games/Gone").display(),
                w.p("mnt/nowhere").display()
            ),
        );
        // Not in a Steam library or a Heroic folder: only the record leads to it.
        assert_eq!(
            live_manifest_dirs(w.home.path(), &w.state_file()),
            BTreeSet::from([foo])
        );
    }

    #[test]
    fn a_folder_is_listed_once_when_the_scan_and_the_record_both_find_it() {
        let w = World::new();
        w.steam_game(".local/share/Steam", 10, "Alpha");
        w.write(
            ".local/share/Steam/steamapps/common/Alpha/.eax-restore-manifest.txt",
            "/x\n",
        );
        let alpha = w.p(".local/share/Steam/steamapps/common/Alpha");
        w.write(
            ".local/state/eax-restore-linux/installed-games.txt",
            &format!("{}\n", alpha.display()),
        );
        assert_eq!(live_manifest_dirs(w.home.path(), &w.state_file()).len(), 1);
    }

    #[test]
    fn a_steam_game_still_downloading_is_not_found() {
        let w = World::new();
        w.steam_game(".local/share/Steam", 10, "Alpha");
        w.steam_game(".local/share/Steam", 20, "Beta");
        // 1026: downloading, not fully installed; 6: installed, update pending.
        for (id, flags) in [(10, 1026), (20, 6)] {
            let f = w.p(&format!(
                ".local/share/Steam/steamapps/appmanifest_{id}.acf"
            ));
            let t = fs::read_to_string(&f).unwrap();
            fs::write(
                &f,
                t.replace("\n}", &format!("\n\t\"StateFlags\"\t\t\"{flags}\"\n}}")),
            )
            .unwrap();
        }
        let ids: Vec<String> = scan_steam(w.home.path(), &[10, 20].into())
            .into_iter()
            .map(|f| f.id)
            .collect();
        assert_eq!(ids, ["20"]);
    }

    #[test]
    fn an_irori_gog_install_is_found_by_its_id() {
        let w = World::new();
        let game = w.p("Games/Irori/Alpha");
        fs::create_dir_all(&game).unwrap();
        w.write(
            ".config/irori/stores/gog/installed.json",
            &format!(
                r#"{{"installed":[
                    {{"install_path":"{}","appName":"555"}},
                    {{"install_path":"{}","appName":"999"}},
                    {{"install_path":"{}","appName":"111"}}]}}"#,
                game.display(),
                w.p("Games/Irori/Gone").display(),
                w.p("Games/Irori/Beta").display()
            ),
        );
        let found = scan_irori(
            w.home.path(),
            &["555".to_string()].into(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
        );
        assert_eq!(
            found,
            [Found {
                store: Some(StoreKind::Gog),
                id: "555".into(),
                path: game,
                via: "Irori",
            }]
        );
    }

    #[test]
    fn an_irori_gog_game_the_database_lacks_is_not_listed() {
        let w = World::new();
        let game = w.p("Games/Irori/BioShock");
        fs::create_dir_all(&game).unwrap();
        w.write(
            "Games/Irori/BioShock/goggame-2022341186.info",
            r#"{"gameId":2022341186,"rootGameId":2022341186,"name":"BioShock"}"#,
        );
        w.write(
            ".config/irori/stores/gog/installed.json",
            &format!(
                r#"{{"installed":[{{"install_path":"{}","appName":"2022341186"}}]}}"#,
                game.display()
            ),
        );
        assert!(scan_irori(
            w.home.path(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
        )
        .is_empty());
    }

    #[test]
    fn a_heroic_gog_game_the_database_lacks_is_not_listed() {
        let w = World::new();
        let game = w.p("Games/Heroic/BioShock");
        fs::create_dir_all(&game).unwrap();
        w.write(
            "Games/Heroic/BioShock/goggame-2022341186.info",
            r#"{"gameId":2022341186,"rootGameId":2022341186,"name":"BioShock"}"#,
        );
        w.write(
            ".config/heroic/gog_store/installed.json",
            &format!(
                r#"{{"installed":[{{"install_path":"{}","appName":"2022341186"}}]}}"#,
                game.display()
            ),
        );
        assert!(scan_heroic(w.home.path(), &Default::default()).is_empty());
    }

    #[test]
    fn a_gog_install_with_no_database_id_and_no_info_file_is_not_listed() {
        let w = World::new();
        fs::create_dir_all(w.p("Games/Irori/Unknown")).unwrap();
        w.write(
            ".config/irori/stores/gog/installed.json",
            &format!(
                r#"{{"installed":[{{"install_path":"{}","appName":"9999"}}]}}"#,
                w.p("Games/Irori/Unknown").display()
            ),
        );
        assert!(scan_irori(
            w.home.path(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
        )
        .is_empty());
        assert!(scan_heroic(w.home.path(), &Default::default()).is_empty());
    }

    #[test]
    fn an_irori_sideloaded_game_is_found_by_its_exe() {
        let w = World::new();
        w.write("Games/Irori/Hitman/HitmanContracts.exe", "");
        w.write("Games/Irori/Other/other.exe", "");
        w.write(
            ".config/irori/stores/sideload/library.json",
            &format!(
                r#"{{"apps":[
                    {{"app_name":"sid1","install_folder":"{}","executable":"{}/HitmanContracts.exe"}},
                    {{"app_name":"sid2","executable":"{}/Other/other.exe"}}]}}"#,
                w.p("Games/Irori/Hitman").display(),
                w.p("Games/Irori/Hitman").display(),
                w.p("Games/Irori/Other").display()
            ),
        );
        let exe_ids = [(
            "hitmancontracts.exe".to_string(),
            (StoreKind::Gog, "123".to_string()),
        )]
        .into();
        // The second game's exe is one the database doesn't list.
        let found = scan_irori(
            w.home.path(),
            &Default::default(),
            &exe_ids,
            &Default::default(),
            &Default::default(),
            &Matcher::new(
                &Database::parse(
                    r#"{"games":[{"id":"h","name":"Hitman","exe":"hitmancontracts.exe","stores":{"gog":{"id":123}}}]}"#,
                )
                .unwrap()
                .games,
            ),
        );
        assert_eq!(
            found,
            [Found {
                store: Some(StoreKind::Gog),
                id: "123".into(),
                path: w.p("Games/Irori/Hitman"),
                via: "Irori",
            }]
        );
    }

    #[test]
    fn an_irori_sideloaded_record_with_an_unknown_exe_is_not_matched_by_another_games_exe() {
        // Sideload's exe is the one the player chose. When the database doesn't
        // list it, the record isn't searched for a substitute the way another
        // store's record is — a folder holding more than one game's exe would
        // otherwise be listed under whichever the database sorts first.
        let w = World::new();
        w.write("Games/Irori/Shared/AlphaPrime.exe", "");
        w.write("Games/Irori/Shared/BOS.exe", "");
        w.write(
            ".config/irori/stores/sideload/library.json",
            &format!(
                r#"{{"apps":[{{"app_name":"sid","install_folder":"{}","executable":"{}/launcher.exe"}}]}}"#,
                w.p("Games/Irori/Shared").display(),
                w.p("Games/Irori/Shared").display()
            ),
        );
        let exe_ids = [
            (
                "alphaprime.exe".to_string(),
                (StoreKind::Steam, "2590".to_string()),
            ),
            ("bos.exe".to_string(), (StoreKind::Gog, "3".to_string())),
        ]
        .into();
        // The record's exe (launcher.exe) isn't in the database, and the folder
        // holds both games' exes; the record isn't listed under either.
        let found = scan_irori(
            w.home.path(),
            &Default::default(),
            &exe_ids,
            &Default::default(),
            &Default::default(),
            &Default::default(),
        );
        assert!(found.is_empty());
    }

    #[test]
    fn an_irori_epic_install_is_matched_by_the_exe_there_not_the_first_sorted() {
        // An Epic record's exe can be a launcher the database doesn't list, so
        // the install folder is searched for a database exe. Only an exe
        // actually there matches: a folder that holds some exes isn't enough,
        // or the install would be listed under whichever database exe sorts
        // first. This is the Fallout Tactics install whose record names
        // Launcher.exe while the game's BOS.exe sits in a language subfolder;
        // Alpha Prime's exe sorts before it but isn't in the folder.
        let w = World::new();
        let game = w.p("Games/Irori/FalloutTactics");
        w.write("Games/Irori/FalloutTactics/Launcher.exe", "");
        w.write("Games/Irori/FalloutTactics/English/BOS.exe", "");
        w.write(
            ".config/irori/stores/legendary/installs.json",
            &format!(
                r#"{{"epic1":{{"app_name":"epic1","title":"Fallout Tactics","install_path":"{}","executable":"Launcher.exe"}}}}"#,
                game.display()
            ),
        );
        let exe_ids = [
            (
                "alphaprime.exe".to_string(),
                (StoreKind::Steam, "2590".to_string()),
            ),
            ("bos.exe".to_string(), (StoreKind::Gog, "3".to_string())),
        ]
        .into();
        // alphaprime.exe sorts before bos.exe but isn't in the folder; BOS.exe
        // is, so the install is listed under bos.exe's game, not Alpha Prime's.
        let found = scan_irori(
            w.home.path(),
            &Default::default(),
            &exe_ids,
            &Default::default(),
            &Default::default(),
            &Default::default(),
        );
        assert_eq!(
            found,
            [Found {
                store: Some(StoreKind::Gog),
                id: "3".into(),
                path: game,
                via: "Irori",
            }]
        );
    }

    #[test]
    fn an_irori_install_sharing_an_exe_is_named_by_its_title() {
        // Two database games share bos.exe, and the exe map keeps only the
        // first, so the folder's exe alone would list the install under the
        // wrong one. The record's title, matching a database game's name
        // exactly while that game's exe is in the folder, names the right
        // one: this is the Fallout Tactics install the store lists as
        // Brotherhood of Steel while the exe map holds Classic.
        let w = World::new();
        let game = w.p("Games/Irori/FalloutTactics");
        w.write("Games/Irori/FalloutTactics/Launcher.exe", "");
        w.write("Games/Irori/FalloutTactics/English/BOS.exe", "");
        w.write(
            ".config/irori/stores/legendary/installs.json",
            &format!(
                r#"{{"epic1":{{"app_name":"epic1","title":"Fallout Tactics: Brotherhood of Steel","install_path":"{}","executable":"Launcher.exe"}}}}"#,
                game.display()
            ),
        );
        let exe_ids = [
            (
                "alphaprime.exe".to_string(),
                (StoreKind::Steam, "2590".to_string()),
            ),
            ("bos.exe".to_string(), (StoreKind::Gog, "3".to_string())),
        ]
        .into();
        let titles = [(
            crate::engine::detect::normalize_game_name("Fallout Tactics: Brotherhood of Steel"),
            (
                "BOS.exe".to_string(),
                StoreKind::Gog,
                "1440152063".to_string(),
            ),
        )]
        .into();
        // The exe map holds Classic (GOG 3); the title names Brotherhood of
        // Steel (GOG 1440152063), whose BOS.exe is in the folder, so the
        // install is listed under that game, not Classic's.
        let found = scan_irori(
            w.home.path(),
            &Default::default(),
            &exe_ids,
            &titles,
            &Default::default(),
            &Default::default(),
        );
        assert_eq!(
            found,
            [Found {
                store: Some(StoreKind::Gog),
                id: "1440152063".into(),
                path: game,
                via: "Irori",
            }]
        );
    }

    #[test]
    fn an_irori_record_is_not_claimed_by_a_title_whose_exe_is_not_there() {
        // A title naming a database game only claims the install when that
        // game's exe is in the folder; the title alone is not enough, the way
        // it never was before.
        let w = World::new();
        w.write("Games/Irori/Doom/Other.exe", "");
        w.write(
            ".config/irori/stores/emulation/library.json",
            &format!(
                r#"{{"apps":[{{"app_name":"doom","install_folder":"{}","executable":"{}/Other.exe","title":"Doom"}}]}}"#,
                w.p("Games/Irori/Doom").display(),
                w.p("Games/Irori/Doom").display()
            ),
        );
        let titles = [(
            crate::engine::detect::normalize_game_name("Doom"),
            ("doom.exe".to_string(), StoreKind::Gog, "900".to_string()),
        )]
        .into();
        // The folder holds Other.exe, not the Doom exe the title names, so the
        // record is not claimed by the title.
        assert!(scan_irori(
            w.home.path(),
            &Default::default(),
            &Default::default(),
            &titles,
            &Default::default(),
            &Default::default(),
        )
        .is_empty());
    }

    #[test]
    fn an_irori_sideloaded_gog_copy_is_found_by_its_info_file() {
        let w = World::new();
        w.write("Games/Irori/Thief/goggame-77.info", "{\"gameId\":\"77\"}");
        w.write("Games/Irori/Thief/thief.exe", "");
        w.write(
            ".config/irori/stores/sideload/library.json",
            &format!(
                r#"{{"apps":[{{"app_name":"thief","install_folder":"{}","executable":"{}/thief.exe"}}]}}"#,
                w.p("Games/Irori/Thief").display(),
                w.p("Games/Irori/Thief").display()
            ),
        );
        let found = scan_irori(
            w.home.path(),
            &["77".to_string()].into(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
        );
        assert_eq!(
            found,
            [Found {
                store: Some(StoreKind::Gog),
                id: "77".into(),
                path: w.p("Games/Irori/Thief"),
                via: "Irori",
            }]
        );
    }

    #[test]
    fn an_irori_install_heroic_already_recorded_is_listed_once() {
        let w = World::new();
        let game = w.p("Games/Irori/Alpha");
        fs::create_dir_all(&game).unwrap();
        let record = format!(
            r#"{{"installed":[{{"install_path":"{}","appName":"555"}}]}}"#,
            game.display()
        );
        w.write(".config/heroic/gog_store/installed.json", &record);
        w.write(".config/irori/stores/gog/installed.json", &record);
        let gog = ["555".to_string()].into();
        let seen: BTreeSet<PathBuf> = scan_heroic(w.home.path(), &gog)
            .into_iter()
            .map(|f| f.path)
            .collect();
        assert!(scan_irori(
            w.home.path(),
            &gog,
            &Default::default(),
            &Default::default(),
            &seen,
            &Default::default(),
        )
        .is_empty());
    }

    #[test]
    fn a_dlc_listed_first_does_not_take_its_base_games_folder() {
        let w = World::new();
        let game = w.p("Games/Irori/Alpha");
        fs::create_dir_all(&game).unwrap();
        w.write(
            ".config/irori/stores/gog/installed.json",
            &format!(
                r#"{{"installed":[
                    {{"install_path":"{}","appName":"555","is_dlc":true}},
                    {{"install_path":"{}","appName":"554"}}]}}"#,
                game.display(),
                game.display()
            ),
        );
        let gog = ["554".to_string(), "555".to_string()].into();
        let found = scan_irori(
            w.home.path(),
            &gog,
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
        );
        assert_eq!(
            found.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
            ["554"]
        );
    }

    #[test]
    fn an_irori_record_is_not_claimed_by_its_title_alone() {
        // The title fallback claimed any record whose title contained a
        // database game's name — "Doom" claiming "Doom 3". A record is
        // matched by its exe, and the database's exe names in the install
        // folder are checked in sorted order, like the script's scan.
        let w = World::new();
        w.write("Games/Irori/Doom/Doom.exe", "");
        w.write(
            ".config/irori/stores/emulation/library.json",
            &format!(
                r#"{{"apps":[{{"app_name":"doom","install_folder":"{}","executable":"{}/Doom.exe","title":"Doom"}}]}}"#,
                w.p("Games/Irori/Doom").display(),
                w.p("Games/Irori/Doom").display()
            ),
        );
        let exe_ids = [("doom3.exe".to_string(), (StoreKind::Gog, "900".to_string()))].into();
        assert!(scan_irori(
            w.home.path(),
            &Default::default(),
            &exe_ids,
            &Default::default(),
            &Default::default(),
            &Default::default(),
        )
        .is_empty());
    }

    #[test]
    fn an_irori_record_without_an_exe_is_not_claimed_by_its_title() {
        let w = World::new();
        fs::create_dir_all(w.p("Games/Irori/Doom")).unwrap();
        w.write(
            ".config/irori/stores/emulation/library.json",
            &format!(
                r#"{{"apps":[{{"app_name":"doom","install_folder":"{}","title":"Doom 3"}}]}}"#,
                w.p("Games/Irori/Doom").display()
            ),
        );
        let exe_ids = [("doom3.exe".to_string(), (StoreKind::Gog, "900".to_string()))].into();
        assert!(scan_irori(
            w.home.path(),
            &Default::default(),
            &exe_ids,
            &Default::default(),
            &Default::default(),
            &Default::default(),
        )
        .is_empty());
    }

    #[test]
    fn live_manifests_are_found_in_irori_folders() {
        let w = World::new();
        w.write(
            "Games/Irori/Gamma/.eax-restore-manifest.txt",
            "/x/dsound.dll\n",
        );
        w.write(
            "mnt/games/Irori/Delta/.eax-restore-manifest.txt",
            "/x/dsound.dll\n",
        );
        w.write(
            ".config/irori/settings.json",
            r#"{"defaultInstallPath":"~/Games/Irori"}"#,
        );
        w.write(
            ".config/irori/stores/sideload/library.json",
            &format!(
                r#"{{"apps":[{{"app_name":"sid1","install_folder":"{}"}}]}}"#,
                w.p("mnt/games/Irori/Delta").display()
            ),
        );
        assert_eq!(
            live_manifest_dirs(w.home.path(), &w.state_file()),
            BTreeSet::from([w.p("Games/Irori/Gamma"), w.p("mnt/games/Irori/Delta")])
        );
    }

    #[test]
    fn a_retail_game_is_found_by_its_markers_and_never_by_exe_alone() {
        let w = World::new();
        w.write("Games/DS9/system/Other.exe", "");
        w.write("Games/DS9/system/ds9.u", "");
        let db = Database::parse(
            r#"{"games":[
                {"id":"ds9","name":"The Fallen","exe":"other.exe","marker_files":["DS9.u","Maps/M01.unr"],"non_store":{}},
                {"id":"a","name":"Alpha","exe":"shared.exe","stores":{"gog":{"id":1}}},
                {"id":"b","name":"Beta","exe":"shared.exe","stores":{"gog":{"id":2}}}]}"#,
        )
        .unwrap();
        let m = Matcher::new(&db.games);
        let dir = w.p("Games/DS9/system");
        assert!(m.matches(&dir, "other.exe", "The Fallen").is_empty());
        w.write("Games/DS9/system/maps/m01.unr", "");
        assert_eq!(
            m.matches(&dir, "renamed.exe", ""),
            [(Some(StoreKind::NonStore), "ds9".to_string())]
        );
        let empty = w.p("Games");
        assert_eq!(m.matches(&empty, "shared.exe", "").len(), 2);
        assert_eq!(
            m.matches(&empty, "shared.exe", "BETA"),
            [(Some(StoreKind::Gog), "2".to_string())]
        );
    }

    #[test]
    fn a_non_steam_shortcut_is_a_steam_game_with_its_own_appid() {
        let w = World::new();
        w.write("Games/Rune/System/Rune.exe", "");
        fs::create_dir_all(w.p(".local/share/Steam/steamapps")).unwrap();
        fs::create_dir_all(w.p(".local/share/Steam/userdata/1/config")).unwrap();
        let mut vdf =
            b"\0shortcuts\0\x000\0\x02appid\0\x0d\x00\x80\xdc\x01AppName\0Rune\0\x01Exe\0\""
                .to_vec();
        vdf.extend(
            w.p("Games/Rune/System/Rune.exe")
                .display()
                .to_string()
                .bytes(),
        );
        vdf.extend(b"\"\0\0tags\0\x08\x08\x08\x08");
        fs::write(
            w.p(".local/share/Steam/userdata/1/config/shortcuts.vdf"),
            vdf,
        )
        .unwrap();
        let dir = w.p("Games/Rune/System");
        let found = crate::engine::detect::steam_shortcut_in(w.home.path(), &dir).unwrap();
        assert_eq!((found.app_id, found.name.as_str()), (3699376141, "Rune"));
        assert_eq!(launcher_of_dir(w.home.path(), &dir), Some("Steam"));

        use crate::engine::launcher::vdf::{get_file, set_file, LaunchOptions};
        let file = w.p(".local/share/Steam/userdata/1/config/shortcuts.vdf");
        let before = fs::read(&file).unwrap();
        assert_eq!(get_file(&file, "3699376141"), LaunchOptions::Absent);
        set_file(&file, "3699376141", Some("%command%")).unwrap();
        assert_eq!(
            get_file(&file, "3699376141"),
            LaunchOptions::Set("%command%".into())
        );
        set_file(&file, "3699376141", None).unwrap();
        assert_eq!(get_file(&file, "3699376141"), LaunchOptions::Absent);
        assert_eq!(fs::read(&file).unwrap().len(), before.len() + 16);
    }

    #[test]
    fn a_game_added_to_heroic_by_hand_is_found_by_its_exe() {
        let w = World::new();
        w.write("Games/Rune/System/Rune.exe", "");
        w.write(
            ".config/heroic/sideload_apps/library.json",
            &format!(
                r#"{{"games":[{{"title":"Rune","install":{{"executable":"{}"}}}},
                    {{"title":"Gone","install":{{"executable":"/no/Rune.exe"}}}}]}}"#,
                w.p("Games/Rune/System/Rune.exe").display()
            ),
        );
        let db = Database::parse(
            r#"{"games":[{"id":"rune","name":"Rune","exe":"rune.exe","stores":{"steam":{"id":5}}}]}"#,
        )
        .unwrap();
        let exe_ids = Matcher::new(&db.games);
        let found = scan_wine_launchers(w.home.path(), &Default::default(), &exe_ids);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].via, "Heroic");
        assert_eq!(found[0].path, w.p("Games/Rune/System"));
    }

    #[test]
    fn a_game_lutris_runs_is_found_by_its_exe_or_its_gog_id() {
        let w = World::new();
        w.write("Games/Rune/System/Rune.exe", "");
        w.write("Games/Thief/THIEF.EXE", "");
        w.write("Games/Thief/goggame-77.info", "{\"gameId\":\"77\"}");
        w.write("Games/Other/other.exe", "");
        for (slug, exe) in [
            ("rune", "Games/Rune/System/Rune.exe"),
            ("thief", "Games/Thief/THIEF.EXE"),
            ("other", "Games/Other/other.exe"),
        ] {
            w.write(
                &format!(".local/share/lutris/games/{slug}.yml"),
                &format!("game:\n  exe: {}\n", w.p(exe).display()),
            );
        }
        let db = Database::parse(
            r#"{"games":[{"id":"rune","name":"Rune","exe":"rune.exe","stores":{"steam":{"id":5}}}]}"#,
        )
        .unwrap();
        let exe_ids = Matcher::new(&db.games);
        let found = scan_wine_launchers(w.home.path(), &["77".to_string()].into(), &exe_ids);
        assert_eq!(
            found,
            [
                Found {
                    store: Some(StoreKind::Steam),
                    id: "5".into(),
                    path: w.p("Games/Rune/System"),
                    via: "Lutris",
                },
                Found {
                    store: Some(StoreKind::Gog),
                    id: "77".into(),
                    path: w.p("Games/Thief"),
                    via: "Lutris",
                },
            ]
        );
    }

    #[test]
    fn a_copy_names_the_launcher_that_records_it_and_none_that_does_not() {
        let w = World::new();
        let home = w.home.path();
        // Steam: by the folder.
        let steam = w.p(".local/share/Steam/steamapps/common/Alpha");
        fs::create_dir_all(&steam).unwrap();
        assert_eq!(launcher_of_dir(home, &steam), Some("Steam"));
        // Heroic: only with a record for the folder.
        let listed = w.p("Games/Heroic/Listed");
        let dropped = w.p("Games/Heroic/Dropped");
        for d in [&listed, &dropped] {
            fs::create_dir_all(d).unwrap();
        }
        w.write(
            ".config/heroic/config.json",
            &format!(
                r#"{{"defaultSettings":{{"defaultInstallPath":"{}"}}}}"#,
                w.p("Games/Heroic").display()
            ),
        );
        w.write(
            ".config/heroic/gog_store/installed.json",
            &format!(
                r#"{{"installed":[{{"appName":"1","install_path":"{}"}}]}}"#,
                listed.display()
            ),
        );
        assert_eq!(launcher_of_dir(home, &listed), Some("Heroic"));
        // In Heroic's default folder, but Heroic no longer lists it: nothing runs it.
        assert!(heroic_game_folders(home)
            .iter()
            .any(|f| dropped.starts_with(f)));
        assert_eq!(launcher_of_dir(home, &dropped), None);
        // A Wine launcher: by its exe.
        let exe = w.p("Games/Rune/System/Rune.exe");
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::write(&exe, "").unwrap();
        w.write(
            ".local/share/lutris/games/rune-1.yml",
            &format!("game:\n  exe: {}\n", exe.display()),
        );
        assert_eq!(launcher_of_dir(home, exe.parent().unwrap()), Some("Lutris"));
    }

    #[test]
    fn a_folder_two_launchers_record_names_both() {
        let w = World::new();
        let home = w.home.path();
        let dir = w.p("Games/Heroic/Both");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Both.exe"), "").unwrap();
        w.write(
            ".config/heroic/gog_store/installed.json",
            &format!(
                r#"{{"installed":[{{"appName":"1","install_path":"{}"}}]}}"#,
                dir.display()
            ),
        );
        w.write(
            ".local/share/lutris/games/both-1.yml",
            &format!("game:\n  exe: {}\n", dir.join("Both.exe").display()),
        );
        assert_eq!(launchers_of_dir(home, &dir), ["Heroic", "Lutris"]);
        // Callers that can't ask take the first.
        assert_eq!(launcher_of_dir(home, &dir), Some("Heroic"));
        assert!(launchers_of_dir(home, &w.p("Games/Nowhere")).is_empty());
    }

    #[test]
    fn markers_found_lists_only_the_files_that_are_there() {
        let w = World::new();
        w.write("g/Data/Core.PAK", "x");
        w.write("g/readme.txt", "x");
        let dir = w.p("g");
        let want = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            markers_found(&dir, &want(&["data/core.pak", "missing.dat", "README.TXT"])),
            want(&["data/core.pak", "README.TXT"]),
            "the case of a file doesn't matter, and the list keeps the database's spelling"
        );
        assert!(markers_found(&dir, &[]).is_empty());
    }
}
