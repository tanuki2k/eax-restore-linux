//! Irori's installed-game libraries: the record file each of its stores keeps,
//! the games they list, and the game and prefix Irori has for a folder. A port
//! of `irori_roots`, `irori_record_files`, `irori_records`,
//! `detect_irori_prefix_verbose` (with `_irori_find_installed` and
//! `_irori_resolve_prefix`) and `irori_prefixes_root` in `src/detection.sh`.
//! Irori's other stores (nile, zoom, itch, xbox, emulation) aren't looked up:
//! the game database has no profiles for them and their record shapes vary.

use super::roots::{irori_cache_dirs, irori_dirs};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// One of Irori's libraries, named for the folder it keeps a game's settings
/// under (`games/<folder>/<app>.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Library {
    Gog,
    Legendary,
    Sideload,
    Emulation,
    Recomp,
}

impl Library {
    /// Its record file under a config folder.
    fn file(self) -> &'static str {
        match self {
            Library::Gog => "stores/gog/installed.json",
            Library::Legendary => "stores/legendary/installs.json",
            Library::Sideload => "stores/sideload/library.json",
            Library::Emulation => "stores/emulation/library.json",
            Library::Recomp => "stores/recomp/installed.json",
        }
    }

    /// The folder Irori keeps a game's settings under (`games/<folder>/…`).
    pub fn key(self) -> &'static str {
        match self {
            Library::Gog => "gog",
            Library::Legendary => "legendary",
            Library::Sideload => "sideload",
            Library::Emulation => "emulation",
            Library::Recomp => "recomp",
        }
    }
}

/// One game Irori has installed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    /// Empty when the record names no folder and no exe to take one from.
    pub install_path: PathBuf,
    /// Irori's own name for the game: its store's ID for GOG's, and one Irori
    /// made up for a sideloaded game.
    pub app_name: String,
    /// The title Irori shows. GOG's record has none.
    pub title: String,
    /// The prefix a sideloaded game's settings name.
    pub prefix_name: String,
    /// The prefix an imported Epic install came from.
    pub store_prefix: String,
    /// A DLC install, which sits inside its base game's folder.
    pub is_dlc: bool,
    /// The file a sideloaded record launches; empty for the stores' own games.
    pub executable: PathBuf,
    /// GOG's "Stay on a specific version": Irori leaves the build alone
    /// instead of updating it.
    pub pinned: bool,
}

/// Irori's config folders present: a relocated `IRORI_HOME` first (Irori gives
/// it precedence), then native, then Flatpak. More than one can exist side by
/// side, each with its own libraries and per-game settings, so every lookup
/// walks them all. Irori's other portable layouts aren't covered.
pub fn roots(home: &Path) -> Vec<PathBuf> {
    irori_dirs(home)
        .into_iter()
        .filter(|d| d.is_dir())
        .collect()
}

/// Irori's cache folders present, in the same order as [`roots`]. The cache
/// holds the store API caches Irori shows a game's title from (its
/// `store_cache_dir`), the way the config folder holds its libraries.
fn cache_roots(home: &Path) -> Vec<PathBuf> {
    irori_cache_dirs(home)
        .into_iter()
        .filter(|d| d.is_dir())
        .collect()
}

/// The title Irori shows for a GOG game, read the way its own game page does:
/// the catalogue it caches under `stores/gog/library.json` (its `title_of()`),
/// keyed by app name. `installed.json` has no title for a GOG game, so without
/// this the prefix would be named after the install folder's name
/// ("Fallout Tactics") instead of the library title Irori uses
/// ("Fallout Tactics Classic"). `None` when no cache has the game or the entry
/// has no title.
fn gog_library_title(home: &Path, app_name: &str) -> Option<String> {
    if app_name.is_empty() {
        return None;
    }
    for root in cache_roots(home) {
        let Some(v) = read_json(&root.join("stores/gog/library.json")) else {
            continue;
        };
        // A JSON array of catalogue entries, each with app_name and title. A
        // cache that isn't an array is skipped, like one that isn't there.
        let Some(entries) = v.as_array() else {
            continue;
        };
        let title = entries.iter().find_map(|g| {
            (text(g, "app_name") == app_name)
                .then(|| text(g, "title"))
                .filter(|t| !t.is_empty())
        });
        if title.is_some() {
            return title;
        }
    }
    None
}

/// The record files Irori keeps under a config folder, its stores in order.
pub fn record_files(root: &Path) -> Vec<(Library, PathBuf)> {
    [
        Library::Gog,
        Library::Legendary,
        Library::Sideload,
        Library::Emulation,
        Library::Recomp,
    ]
    .into_iter()
    .map(|lib| (lib, root.join(lib.file())))
    .filter(|(_, p)| p.is_file())
    .collect()
}

fn read_json(p: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

fn flag(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// The folder a record's game is in: `install_folder`, else the folder of the
/// exe it launches, as Irori's `install_dir()` does.
fn folder_of(record: &Value) -> PathBuf {
    let given = text(record, "install_folder");
    if !given.is_empty() {
        return PathBuf::from(given);
    }
    let exe = text(record, "executable");
    // jq's `sub("/[^/]*$"; "")`: a name with no folder in it is kept as it is.
    match exe.rfind('/') {
        Some(i) => PathBuf::from(&exe[..i]),
        None => PathBuf::from(exe),
    }
}

/// The games one record file lists, in the file's order.
pub fn records(lib: Library, file: &Path) -> Vec<Record> {
    let Some(v) = read_json(file) else {
        return Vec::new();
    };
    let from_record = |g: &Value| Record {
        install_path: PathBuf::from(text(g, "install_path")),
        app_name: text(g, "appName"),
        is_dlc: flag(g, "is_dlc"),
        pinned: flag(g, "pinnedVersion"),
        ..Default::default()
    };
    match lib {
        Library::Gog => v
            .get("installed")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(from_record)
            .collect(),
        // A map keyed by app name, legendary-compatible and snake_case.
        Library::Legendary => {
            // jq's to_entries on an array keys the entries by their index.
            let entries: Vec<(String, &Value)> = match &v {
                Value::Object(m) => m.iter().map(|(k, g)| (k.clone(), g)).collect(),
                Value::Array(a) => a
                    .iter()
                    .enumerate()
                    .map(|(i, g)| (i.to_string(), g))
                    .collect(),
                _ => Vec::new(),
            };
            entries
                .into_iter()
                .map(|(key, g)| {
                    let app_name = text(g, "app_name");
                    Record {
                        // The key stands in when the record leaves the name out.
                        app_name: if app_name.is_empty() { key } else { app_name },
                        store_prefix: text(g, "wine_prefix"),
                        title: text(g, "title"),
                        is_dlc: flag(g, "is_dlc"),
                        executable: PathBuf::from(text(g, "executable")),
                        ..from_record(g)
                    }
                })
                .collect()
        }
        Library::Sideload => v
            .get("apps")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|g| {
                let executable = text(g, "executable");
                Record {
                    install_path: folder_of(g),
                    app_name: text(g, "app_name"),
                    title: text(g, "title"),
                    prefix_name: text(g, "prefix_name"),
                    store_prefix: String::new(),
                    // Irori never marks a game it was given as DLC.
                    is_dlc: false,
                    executable: PathBuf::from(executable),
                    pinned: false,
                }
            })
            .collect(),
        // Emulation's library.json has an "entries" array of ROM entries.
        Library::Emulation => v
            .get("entries")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|g| Record {
                install_path: PathBuf::from(text(g, "root")),
                app_name: text(g, "appName"),
                title: text(g, "title"),
                ..Default::default()
            })
            .collect(),
        // Recomp's installed.json is a map keyed by app name (empty by default).
        Library::Recomp => match &v {
            Value::Object(m) => m
                .iter()
                .map(|(key, g)| Record {
                    app_name: key.clone(),
                    install_path: PathBuf::from(text(g, "install_path")),
                    title: text(g, "title"),
                    ..Default::default()
                })
                .collect(),
            _ => Vec::new(),
        },
    }
}

// ---- Detection -------------------------------------------------------------

/// Where Irori's prefix for a game came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefixSource {
    /// The game's own settings winePrefix.
    Explicit,
    /// Irori's global settings.json winePrefix, since the game has none of its
    /// own. Irori has no Heroic-style shared prefix; its global one plays that
    /// role.
    Global,
    /// The game's own record: an imported Epic install keeps the prefix it came
    /// from, and GOG's launch records name the prefix Irori really used.
    Record,
    /// The default prefix folder, named after the game, since no prefix is set
    /// anywhere. Irori hasn't created it yet when the game was never launched.
    Default,
}

/// A game found in Irori's library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IroriGame {
    pub prefix: Option<PathBuf>,
    pub source: Option<PrefixSource>,
    /// The GOG app name (a store ID); empty for an Epic or sideloaded game,
    /// whose ID comes from a store the game database has no profiles for.
    pub gog_app: String,
    /// Irori's own ID, for its per-game settings file.
    pub id: String,
    pub title: String,
    /// The Irori config folder (native or Flatpak) it was found in.
    pub root: PathBuf,
    /// The store the game came from, which names the folder Irori keeps its
    /// settings under.
    pub library: Library,
    /// The install is held on its build (see [`Record::pinned`]).
    pub pinned: bool,
}

/// A string Irori's settings and records hold, read the way jq's `// ""` reads
/// it: a missing, null or false value is empty, and anything else jq would
/// print is taken as its text.
fn setting(v: &Value, key: &str) -> String {
    match v.get(key) {
        None | Some(Value::Null) | Some(Value::Bool(false)) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

/// A path Irori spells with a leading `~`, as the script's `${p/#\~/$HOME}`
/// does.
fn expand_home(p: &str, home: &Path) -> String {
    match p.strip_prefix('~') {
        Some(rest) => format!("{}{rest}", home.display()),
        None => p.to_string(),
    }
}

/// A prefix Irori spells: `~` expanded, trailing slashes cut, as
/// `${p/#\~/$HOME}` then `${p%/}` do.
fn prefix_of(p: &str, home: &Path) -> PathBuf {
    PathBuf::from(expand_home(p, home).trim_end_matches('/'))
}

/// The record of the game Irori has installed at or under `target`, in one
/// config folder. Matched by install path rather than a raw substring search,
/// like Heroic's: the folder a caller is given may point at a subfolder of the
/// install. A record matching it exactly beats one that merely contains it,
/// and a base game beats a DLC claiming the same folder (DLCs install inside
/// their base game's).
fn find_installed(root: &Path, target: &str) -> Option<(Library, Record)> {
    let mut best: Option<(bool, Library, Record)> = None;
    for (lib, file) in record_files(root) {
        for mut r in records(lib, &file) {
            let given = r.install_path.to_string_lossy().into_owned();
            if given.is_empty() {
                continue;
            }
            let install = given.trim_end_matches('/');
            if install == "/" {
                continue;
            }
            let exact = target == install;
            if !exact && !target.starts_with(&format!("{install}/")) {
                continue;
            }
            let take = match &best {
                None => true,
                Some((best_exact, _, b)) => {
                    (exact && !*best_exact) || (*best_exact == exact && b.is_dlc && !r.is_dlc)
                }
            };
            if take {
                r.install_path = PathBuf::from(install);
                best = Some((exact, lib, r));
            }
        }
    }
    best.map(|(_, lib, r)| (lib, r))
}

/// Where Irori creates a game's default prefix: `defaultWinePrefixDir` when
/// set, else `<defaultInstallPath>/Prefixes` (its `prefixes_root()`). Empty
/// when neither is configured or the file is missing.
pub fn prefixes_root(settings: &Path, home: &Path) -> String {
    let Some(v) = read_json(settings) else {
        return String::new();
    };
    let dir = setting(&v, "defaultWinePrefixDir");
    if !dir.is_empty() {
        return expand_home(&dir, home).trim_end_matches('/').to_string();
    }
    let install = setting(&v, "defaultInstallPath");
    if install.is_empty() {
        String::new()
    } else {
        format!(
            "{}/Prefixes",
            expand_home(&install, home).trim_end_matches('/')
        )
    }
}

/// The prefix Irori launches the game with, following the same order as
/// Irori's own runtime (`prefix_path()`): the per-game settings' winePrefix,
/// else the global settings.json one, else the game's own record (an Epic
/// import keeps its prefix; GOG's launch records — wine_contexts.json and
/// prefix_setup.json — name the prefix Irori really used), else the default
/// prefix folder, named after the game.
fn resolve_prefix(
    root: &Path,
    library: Library,
    record: &Record,
    title: &str,
    home: &Path,
) -> (Option<PathBuf>, Option<PrefixSource>) {
    let settings = root.join("settings.json");
    let own = super::launcher::irori::settings_path(root, library.key(), &record.app_name);
    let wp = read_json(&own).map_or_else(String::new, |v| setting(&v, "winePrefix"));
    if !wp.is_empty() {
        return (Some(prefix_of(&wp, home)), Some(PrefixSource::Explicit));
    }
    let wp = read_json(&settings).map_or_else(String::new, |v| setting(&v, "winePrefix"));
    if !wp.is_empty() {
        return (Some(prefix_of(&wp, home)), Some(PrefixSource::Global));
    }
    if !record.store_prefix.is_empty() {
        return (
            Some(prefix_of(&record.store_prefix, home)),
            Some(PrefixSource::Record),
        );
    }
    // GOG's own launch records: wine_contexts.json is rewritten on every launch
    // with the prefix and Wine binary Irori actually used, and
    // prefix_setup.json records which games were set up in each prefix. Both
    // beat the default guess below, which names the prefix after the game's
    // title — the store's title can differ from the install folder's name.
    if library == Library::Gog {
        let contexts = root.join("stores/gog/wine_contexts.json");
        let ctx = read_json(&contexts)
            .and_then(|v| v.get(&record.app_name).map(|g| setting(g, "prefix")));
        match ctx {
            Some(ctx) if !ctx.is_empty() => {
                return (Some(prefix_of(&ctx, home)), Some(PrefixSource::Record));
            }
            _ => {}
        }
        let setup = root.join("stores/gog/prefix_setup.json");
        let key = read_json(&setup).and_then(|v| {
            v.as_object()?.iter().find_map(|(key, g)| {
                g.get("games")
                    .and_then(|games| games.get(&record.app_name))
                    .filter(|v| **v != Value::Null)
                    .map(|_| key.clone())
            })
        });
        if let Some(key) = key {
            return (Some(prefix_of(&key, home)), Some(PrefixSource::Record));
        }
    }
    let proot = prefixes_root(&settings, home);
    let named = if record.prefix_name.is_empty() {
        title
    } else {
        &record.prefix_name
    };
    if !proot.is_empty() && !named.is_empty() {
        return (
            Some(PathBuf::from(format!(
                "{}/{}",
                proot,
                super::launcher::irori::sanitize(named)
            ))),
            Some(PrefixSource::Default),
        );
    }
    (None, None)
}

/// Finds the game at `game_dir` in Irori (native, then Flatpak) and the prefix
/// Irori launches it with. When both know it, the first with a prefix wins.
///
/// A record without an ID is still a match, as in the script: callers decide
/// that an ID-less game isn't theirs (`_env_find_irori_prefix` in
/// `src/detection.sh`), so this stays a straight port.
pub fn game(game_dir: &Path, home: &Path) -> Option<IroriGame> {
    let target = game_dir.to_string_lossy().into_owned();
    let mut found: Vec<IroriGame> = Vec::new();
    for root in roots(home) {
        let Some((library, record)) = find_installed(&root, &target) else {
            continue;
        };
        // The store's title when it has one. GOG's installed.json has none,
        // so Irori shows the one its catalogue cache holds and names the
        // prefix after that — not the install folder's name — and the folder
        // name is the last resort when the cache has no entry either.
        let title = if !record.title.is_empty() {
            record.title.clone()
        } else if library == Library::Gog {
            gog_library_title(home, &record.app_name).unwrap_or_else(|| {
                record
                    .install_path
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
            })
        } else {
            record
                .install_path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        };
        let (prefix, source) = resolve_prefix(&root, library, &record, &title, home);
        found.push(IroriGame {
            gog_app: if library == Library::Gog {
                record.app_name.clone()
            } else {
                String::new()
            },
            id: record.app_name.clone(),
            title,
            prefix,
            source,
            root,
            library,
            pinned: record.pinned,
        });
    }
    found
        .iter()
        .find(|g| g.prefix.is_some())
        .or_else(|| found.first())
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join(".config/irori")).unwrap();
        t
    }

    fn write(t: &tempfile::TempDir, rel: &str, text: &str) -> PathBuf {
        let p = t.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, text).unwrap();
        p
    }

    #[test]
    fn the_three_libraries_are_read_in_order() {
        let t = world();
        let root = t.path().join(".config/irori");
        assert!(record_files(&root).is_empty());
        write(&t, ".config/irori/stores/sideload/library.json", "{}");
        write(&t, ".config/irori/stores/gog/installed.json", "{}");
        assert_eq!(
            record_files(&root),
            [
                (Library::Gog, root.join("stores/gog/installed.json")),
                (Library::Sideload, root.join("stores/sideload/library.json")),
            ]
        );
    }

    #[test]
    fn both_config_folders_are_walked() {
        let t = world();
        write(
            &t,
            ".var/app/app.irori.Irori/config/irori/stores/gog/installed.json",
            "{}",
        );
        assert_eq!(
            roots(t.path()),
            [
                t.path().join(".config/irori"),
                t.path().join(".var/app/app.irori.Irori/config/irori"),
            ]
        );
    }

    #[test]
    fn a_gog_record_names_its_folder_and_id() {
        let t = world();
        let f = write(
            &t,
            ".config/irori/stores/gog/installed.json",
            r#"{"installed":[
                {"install_path":"/games/Alpha","appName":"123","is_dlc":true},
                {"install_path":"/games/Beta","appName":"456"}]}"#,
        );
        assert_eq!(
            records(Library::Gog, &f),
            [
                Record {
                    install_path: "/games/Alpha".into(),
                    app_name: "123".into(),
                    title: String::new(),
                    prefix_name: String::new(),
                    store_prefix: String::new(),
                    is_dlc: true,
                    pinned: false,
                    executable: PathBuf::new(),
                },
                Record {
                    install_path: "/games/Beta".into(),
                    app_name: "456".into(),
                    ..Default::default()
                },
            ]
        );
    }

    #[test]
    fn an_epic_record_takes_its_name_from_its_key_when_it_leaves_it_out() {
        let t = world();
        let f = write(
            &t,
            ".config/irori/stores/legendary/installs.json",
            r#"{"Alpha":{"install_path":"/games/Alpha","title":"Alpha"},
                "Beta":{"app_name":"beta","wine_prefix":"/prefixes/Beta"}}"#,
        );
        let recs = records(Library::Legendary, &f);
        assert_eq!(recs[0].app_name, "Alpha");
        assert_eq!(recs[0].title, "Alpha");
        assert_eq!(recs[1].app_name, "beta");
        assert_eq!(recs[1].store_prefix, "/prefixes/Beta");
    }

    #[test]
    fn a_sideload_record_takes_its_folder_from_its_exe_when_it_names_none() {
        let t = world();
        let f = write(
            &t,
            ".config/irori/stores/sideload/library.json",
            r#"{"apps":[
                {"app_name":"sid1","title":"Sid","install_folder":"/games/One",
                 "prefix_name":"SidPrefix","executable":"/games/One/sid.exe"},
                {"app_name":"sid2","title":"Sid 2","executable":"/games/Two/sid2.exe"}]}"#,
        );
        let recs = records(Library::Sideload, &f);
        assert_eq!(recs[0].install_path, Path::new("/games/One"));
        assert_eq!(recs[0].prefix_name, "SidPrefix");
        assert_eq!(recs[0].executable, Path::new("/games/One/sid.exe"));
        assert_eq!(recs[1].install_path, Path::new("/games/Two"));
        assert!(!recs[1].is_dlc);
    }

    #[test]
    fn a_record_with_neither_a_folder_nor_an_exe_names_no_folder() {
        let t = world();
        let f = write(
            &t,
            ".config/irori/stores/sideload/library.json",
            r#"{"apps":[{"app_name":"sid1"}]}"#,
        );
        assert_eq!(
            records(Library::Sideload, &f)[0].install_path,
            PathBuf::new()
        );
    }

    #[test]
    fn a_file_that_is_not_there_or_not_json_lists_nothing() {
        let t = world();
        assert!(records(Library::Gog, &t.path().join("none.json")).is_empty());
        let f = write(&t, "bad.json", "{");
        assert!(records(Library::Gog, &f).is_empty());
    }

    fn gog(t: &tempfile::TempDir, records: &str) {
        write(t, ".config/irori/stores/gog/installed.json", records);
    }

    #[test]
    fn a_gog_game_is_found_by_its_folder_and_gets_its_own_prefix() {
        let t = world();
        gog(
            &t,
            r#"{"installed":[{"install_path":"/games/Alpha","appName":"123"}]}"#,
        );
        write(
            &t,
            ".config/irori/games/gog/123.json",
            r#"{"winePrefix":"~/Prefixes/Alpha","wineVersion":{}}"#,
        );
        let g = game(Path::new("/games/Alpha"), t.path()).unwrap();
        assert_eq!(g.id, "123");
        assert_eq!(g.gog_app, "123");
        assert_eq!(g.library, Library::Gog);
        assert_eq!(g.title, "Alpha");
        assert_eq!(g.root, t.path().join(".config/irori"));
        assert_eq!(g.prefix, Some(t.path().join("Prefixes/Alpha")));
        assert_eq!(g.source, Some(PrefixSource::Explicit));
    }

    #[test]
    fn a_subfolder_of_the_install_finds_the_game() {
        let t = world();
        gog(
            &t,
            r#"{"installed":[{"install_path":"/games/Alpha/","appName":"123"}]}"#,
        );
        let g = game(Path::new("/games/Alpha/System"), t.path()).unwrap();
        assert_eq!(g.id, "123");
        assert_eq!(g.title, "Alpha");
    }

    #[test]
    fn a_base_game_beats_the_dlc_claiming_its_folder() {
        let t = world();
        gog(
            &t,
            r#"{"installed":[
                {"install_path":"/games/Alpha/DLC","appName":"2","is_dlc":true},
                {"install_path":"/games/Alpha","appName":"1"}]}"#,
        );
        let g = game(Path::new("/games/Alpha/DLC"), t.path()).unwrap();
        assert_eq!(g.id, "2");
        gog(
            &t,
            r#"{"installed":[
                {"install_path":"/games/Alpha","appName":"1","is_dlc":false},
                {"install_path":"/games/Alpha","appName":"2","is_dlc":true}]}"#,
        );
        assert_eq!(game(Path::new("/games/Alpha"), t.path()).unwrap().id, "1");
    }

    #[test]
    fn an_exact_folder_beats_one_that_only_contains_it() {
        let t = world();
        gog(
            &t,
            r#"{"installed":[
                {"install_path":"/games/Alpha","appName":"1"},
                {"install_path":"/games/Alpha/System","appName":"2"}]}"#,
        );
        assert_eq!(
            game(Path::new("/games/Alpha/System"), t.path()).unwrap().id,
            "2"
        );
        assert_eq!(game(Path::new("/games/Alpha"), t.path()).unwrap().id, "1");
    }

    #[test]
    fn the_global_prefix_is_used_when_the_game_has_no_settings() {
        let t = world();
        gog(
            &t,
            r#"{"installed":[{"install_path":"/games/Alpha","appName":"123"}]}"#,
        );
        write(
            &t,
            ".config/irori/settings.json",
            r#"{"winePrefix":"~/Prefixes/All/"}"#,
        );
        let g = game(Path::new("/games/Alpha"), t.path()).unwrap();
        assert_eq!(g.prefix, Some(t.path().join("Prefixes/All")));
        assert_eq!(g.source, Some(PrefixSource::Global));
    }

    #[test]
    fn an_imported_epic_install_keeps_its_prefix() {
        let t = world();
        write(
            &t,
            ".config/irori/stores/legendary/installs.json",
            r#"{"Alpha":{"app_name":"epic1","install_path":"/games/Beta","title":"Beta","wine_prefix":"/prefixes/Beta"}}"#,
        );
        let g = game(Path::new("/games/Beta"), t.path()).unwrap();
        assert_eq!(g.id, "epic1");
        assert_eq!(g.gog_app, String::new());
        assert_eq!(g.library, Library::Legendary);
        assert_eq!(g.title, "Beta");
        assert_eq!(g.prefix, Some(PathBuf::from("/prefixes/Beta")));
        assert_eq!(g.source, Some(PrefixSource::Record));
    }

    #[test]
    fn gogs_launch_records_name_the_prefix_irori_used() {
        let t = world();
        gog(
            &t,
            r#"{"installed":[{"install_path":"/games/Alpha","appName":"123"}]}"#,
        );
        write(
            &t,
            ".config/irori/stores/gog/wine_contexts.json",
            r#"{"123":{"prefix":"~/Prefixes/Used"}}"#,
        );
        let g = game(Path::new("/games/Alpha"), t.path()).unwrap();
        assert_eq!(g.prefix, Some(t.path().join("Prefixes/Used")));
        assert_eq!(g.source, Some(PrefixSource::Record));

        // Then the prefix a game was set up in, when no launch recorded one.
        write(&t, ".config/irori/stores/gog/wine_contexts.json", "{}");
        write(
            &t,
            ".config/irori/stores/gog/prefix_setup.json",
            r#"{"~/Prefixes/Setup":{"games":{"123":true}},"other":{"games":{"999":true}}}"#,
        );
        let g = game(Path::new("/games/Alpha"), t.path()).unwrap();
        assert_eq!(g.prefix, Some(t.path().join("Prefixes/Setup")));
        assert_eq!(g.source, Some(PrefixSource::Record));
    }

    #[test]
    fn the_default_prefix_folder_is_named_after_the_game() {
        let t = world();
        gog(
            &t,
            r#"{"installed":[{"install_path":"/games/Alpha","appName":"123"}]}"#,
        );
        write(
            &t,
            ".config/irori/settings.json",
            r#"{"defaultInstallPath":"~/Games/Irori"}"#,
        );
        let g = game(Path::new("/games/Alpha"), t.path()).unwrap();
        assert_eq!(g.prefix, Some(t.path().join("Games/Irori/Prefixes/Alpha")));
        assert_eq!(g.source, Some(PrefixSource::Default));
    }

    #[test]
    fn a_gog_games_prefix_is_named_after_its_library_title_not_its_folder() {
        let t = world();
        // installed.json has no title for a GOG game; Irori names the prefix
        // after the catalogue's title, which the cache holds.
        gog(
            &t,
            r#"{"installed":[{"install_path":"/games/Fallout Tactics","appName":"123"}]}"#,
        );
        write(
            &t,
            ".cache/irori/stores/gog/library.json",
            r#"[{"app_name":"123","title":"Fallout Tactics Classic"}]"#,
        );
        write(
            &t,
            ".config/irori/settings.json",
            r#"{"defaultInstallPath":"~/Games/Irori"}"#,
        );
        let g = game(Path::new("/games/Fallout Tactics"), t.path()).unwrap();
        assert_eq!(g.title, "Fallout Tactics Classic");
        assert_eq!(
            g.prefix,
            Some(
                t.path()
                    .join("Games/Irori/Prefixes/Fallout Tactics Classic")
            )
        );
        assert_eq!(g.source, Some(PrefixSource::Default));
    }

    #[test]
    fn the_folder_name_is_the_last_resort_for_a_gog_games_title() {
        let t = world();
        // No cache entry: the install folder's name is all there is.
        gog(
            &t,
            r#"{"installed":[{"install_path":"/games/Alpha","appName":"123"}]}"#,
        );
        write(
            &t,
            ".config/irori/settings.json",
            r#"{"defaultInstallPath":"~/Games/Irori"}"#,
        );
        let g = game(Path::new("/games/Alpha"), t.path()).unwrap();
        assert_eq!(g.title, "Alpha");
        assert_eq!(g.prefix, Some(t.path().join("Games/Irori/Prefixes/Alpha")));
    }

    #[test]
    fn a_sideloaded_game_names_its_prefix_after_its_settings() {
        let t = world();
        write(
            &t,
            ".config/irori/stores/sideload/library.json",
            r#"{"apps":[{"app_name":"sid1","title":"Sid","install_folder":"/games/Sid","prefix_name":"Sid's Prefix"}]}"#,
        );
        write(
            &t,
            ".config/irori/settings.json",
            r#"{"defaultWinePrefixDir":"~/Prefixes"}"#,
        );
        let g = game(Path::new("/games/Sid"), t.path()).unwrap();
        assert_eq!(g.id, "sid1");
        assert_eq!(g.title, "Sid");
        assert_eq!(g.library, Library::Sideload);
        assert_eq!(g.prefix, Some(t.path().join("Prefixes/Sid's Prefix")));
        assert_eq!(g.source, Some(PrefixSource::Default));
    }

    #[test]
    fn a_folder_outside_every_library_is_not_an_irori_game() {
        let t = world();
        assert!(game(Path::new("/games/Alpha"), t.path()).is_none());
        gog(
            &t,
            r#"{"installed":[{"install_path":"/games/Alpha","appName":"123"}]}"#,
        );
        // Found, but with no prefix set anywhere: still Irori's game.
        let g = game(Path::new("/games/Alpha"), t.path()).unwrap();
        assert_eq!(g.id, "123");
        assert_eq!(g.prefix, None);
        assert_eq!(g.source, None);
    }

    #[test]
    fn an_emulation_library_finds_games_by_folder() {
        let t = world();
        write(
            &t,
            ".config/irori/stores/emulation/library.json",
            r#"{"entries":[
                {"appName":"abc123","title":"Demon's Souls","root":"/roms/ps3/Demon's Souls","path":"/roms/ps3/Demon's Souls/EBOOT.BIN"},
                {"appName":"def456","title":"Gran Turismo 4","root":"/roms/ps2","path":"/roms/ps2/GT4.iso"}]}"#,
        );
        let g = game(Path::new("/roms/ps3/Demon's Souls"), t.path()).unwrap();
        assert_eq!(g.id, "abc123");
        assert_eq!(g.title, "Demon's Souls");
        assert_eq!(g.library, Library::Emulation);

        let g = game(Path::new("/roms/ps2/GT4.iso"), t.path()).unwrap();
        assert_eq!(g.id, "def456");
        assert_eq!(g.title, "Gran Turismo 4");
    }

    #[test]
    fn an_empty_recomp_library_is_handled() {
        let t = world();
        write(&t, ".config/irori/stores/recomp/installed.json", "{}");
        assert!(game(Path::new("/games/Alpha"), t.path()).is_none());
    }
}
