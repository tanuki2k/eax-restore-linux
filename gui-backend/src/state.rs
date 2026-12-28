//! What the commands do, as plain functions over paths so tests can aim them
//! at a temporary home. The player's own files are only touched through the
//! engine's loaders and the one atomic writer below.

use crate::{artwork, icons, model};
use eax_restore::games::Entry;
use eax_restore::prefs::{BuildPref, OverridePref, Prefs, SpeakerPref, VcPref, ViewPref};
use eax_restore::{fetch, games, library};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub struct AppState {
    pub home: PathBuf,
    /// A database named with `EAX_RESTORE_GAME_DATABASE_FILE`, as `core` reads it.
    pub database: Option<PathBuf>,
    /// The preferences file (`gui.json`).
    pub prefs_file: Option<PathBuf>,
    /// The window's own settings file (Editor mode), beside it.
    pub gui_config: PathBuf,
    /// The DSOAL and OpenAL Soft build lists, once GitHub (or the saved
    /// lookup) has answered; the settings screen lists only saved choices until then.
    pub builds: std::sync::Mutex<Option<eax_restore::build_choice::BuildInfo>>,
    /// The games as last scanned, for the pages opened from the list.
    pub scan: std::sync::Arc<Scan>,
    /// The install pages that are open, by game.
    pub sessions: std::sync::Arc<crate::install::Sessions>,
    /// The install, change or uninstall that is running or has just finished.
    pub run: std::sync::Arc<crate::runner::RunSlot>,
}

impl AppState {
    pub fn from_env() -> Result<Self, String> {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or("Couldn't find your home folder.")?;
        Ok(AppState {
            home: home.clone(),
            database: std::env::var_os("EAX_RESTORE_GAME_DATABASE_FILE").map(PathBuf::from),
            prefs_file: eax_restore::prefs::path(),
            gui_config: crate::editor::config::path(&home),
            builds: std::sync::Mutex::new(None),
            scan: Default::default(),
            sessions: Default::default(),
            run: Default::default(),
        })
    }

    pub fn prefs_file(&self) -> Result<&Path, String> {
        self.prefs_file
            .as_deref()
            .ok_or_else(|| "Couldn't find your home folder.".to_string())
    }
}

/// The last scan of this PC's games. A scan takes a fifth of a second or more,
/// which a game page would pay twice over before it could finish drawing, so it
/// reads what the list was built from: each game's folder, status and database
/// record. The checks still look at the game itself each time. The list scans
/// anew whenever it loads; anything else that changes what a scan would find
/// has to `forget` it.
#[derive(Default)]
pub struct Scan {
    kept: std::sync::Mutex<Option<std::sync::Arc<Vec<Entry>>>>,
    /// The sources the player turned off, as of the last list load.
    skipped: std::sync::Mutex<BTreeSet<String>>,
}

impl Scan {
    fn kept(&self) -> std::sync::MutexGuard<'_, Option<std::sync::Arc<Vec<Entry>>>> {
        self.kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// An install or uninstall has changed what a scan would find.
    pub fn forget(&self) {
        *self.kept() = None;
    }

    fn fresh(
        &self,
        home: &Path,
        own_db: Option<&Path>,
    ) -> Result<std::sync::Arc<Vec<Entry>>, String> {
        let skipped = self
            .skipped
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let entries = std::sync::Arc::new(entries_skipping(home, own_db, &skipped)?);
        *self.kept() = Some(entries.clone());
        Ok(entries)
    }

    /// The game a card's key names, scanning again for one the kept scan
    /// doesn't have.
    /// The games as last scanned, scanning when they haven't been.
    pub fn all(
        &self,
        home: &Path,
        own_db: Option<&Path>,
    ) -> Result<std::sync::Arc<Vec<Entry>>, String> {
        let kept = self.kept().clone();
        match kept {
            Some(all) => Ok(all),
            None => self.fresh(home, own_db),
        }
    }

    pub fn entry(&self, home: &Path, own_db: Option<&Path>, key: &str) -> Result<Entry, String> {
        let find = |all: &[Entry]| {
            all.iter()
                .find(|e| model::card(e, &BTreeSet::new(), None, None).key == key)
                .cloned()
        };
        let kept = self.kept().clone();
        if let Some(found) = kept.and_then(|all| find(&all)) {
            return Ok(found);
        }
        find(&self.fresh(home, own_db)?).ok_or_else(|| {
            "That game isn't in your library any more. Go back to the library and pick another."
                .to_string()
        })
    }

    /// The list for the window, always from a new scan.
    pub fn library(
        &self,
        home: &Path,
        own_db: Option<&Path>,
        prefs_file: &Path,
    ) -> Result<LibraryDto, String> {
        *self
            .skipped
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Prefs::load_from(prefs_file).skipped_sources;
        let entries = self.fresh(home, own_db)?;
        Ok(cards(&entries, home, prefs_file))
    }
}

#[derive(Serialize, Debug)]
pub struct LibraryDto {
    pub games: Vec<model::GameCard>,
}

/// What a settings change carries: only the fields the player changed.
#[derive(Deserialize, Default, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct PrefsPatch {
    pub view: Option<ViewPref>,
    pub dsoal_build: Option<BuildPref>,
    pub openal_build: Option<BuildPref>,
    pub over: Option<OverridePref>,
    pub vcrun: Option<VcPref>,
    pub speakers: Option<SpeakerPref>,
}

/// The database and this PC's games, as `core` builds them.
pub fn entries(home: &Path, own_db: Option<&Path>) -> Result<Vec<games::Entry>, String> {
    entries_skipping(home, own_db, &BTreeSet::new())
}

fn entries_skipping(
    home: &Path,
    own_db: Option<&Path>,
    skipped: &BTreeSet<String>,
) -> Result<Vec<games::Entry>, String> {
    let (db, _) = fetch::reload(own_db, home).map_err(|e| {
        let why = format!("{e:#}");
        if why.contains("game database") {
            why
        } else {
            format!("Couldn't load the game database. {why}")
        }
    })?;
    Ok(games::build_from(
        &db,
        home,
        &library::installed_games_file(home),
        skipped,
    ))
}

fn cards(entries: &[Entry], home: &Path, prefs_file: &Path) -> LibraryDto {
    let favourites = Prefs::load_from(prefs_file).favorites;
    LibraryDto {
        games: entries
            .iter()
            .map(|e| {
                model::card(
                    e,
                    &favourites,
                    artwork::cover_for(e, home),
                    icons::icon_for(e, home),
                )
            })
            .collect(),
    }
}

#[cfg(test)]
pub fn library(
    home: &Path,
    own_db: Option<&Path>,
    prefs_file: &Path,
) -> Result<LibraryDto, String> {
    Scan::default().library(home, own_db, prefs_file)
}

#[cfg(test)]
pub fn game_detail(
    home: &Path,
    own_db: Option<&Path>,
    key: &str,
) -> Result<crate::detail::GameDetail, String> {
    Ok(crate::detail::detail(
        &Scan::default().entry(home, own_db, key)?,
    ))
}

/// Why a file operation failed, in words rather than an OS error number.
fn why(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => "because permission was denied".to_string(),
        kind => format!("({kind})"),
    }
}

/// Re-reads the file, changes what `edit` changes and writes it back beside
/// itself, so anything else that wrote to it
/// since is kept. A file that can't be read is left alone.
pub fn update_prefs(file: &Path, edit: impl FnOnce(&mut Map<String, Value>)) -> Result<(), String> {
    let mut map = match fs::read_to_string(file) {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(m)) => m,
            _ => {
                return Err(format!(
                    "Couldn't read your settings file, {}, so it's been left unchanged.",
                    file.display()
                ))
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(e) => return Err(format!("Couldn't read your settings file {}.", why(&e))),
    };
    edit(&mut map);
    let text = serde_json::to_string_pretty(&Value::Object(map)).map_err(|e| e.to_string())? + "\n";
    let saved = || -> std::io::Result<()> {
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = file.with_extension("json.tmp");
        // The file is owner-only when it holds an artwork key; the new one must be too, before anything is in it.
        fs::write(&tmp, "")?;
        if let Ok(meta) = fs::metadata(file) {
            fs::set_permissions(&tmp, meta.permissions())?;
        }
        fs::write(&tmp, text)?;
        fs::rename(&tmp, file)
    };
    saved().map_err(|e| {
        format!(
            "Couldn't save your settings to {} {}.",
            file.display(),
            why(&e)
        )
    })
}

pub fn toggle_favourite(prefs_file: &Path, key: &str, on: bool) -> Result<(), String> {
    update_prefs(prefs_file, |map| {
        let mut set: BTreeSet<String> = map
            .get("favorites")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        if on {
            set.insert(key.to_string());
        } else {
            set.remove(key);
        }
        map.insert(
            "favorites".into(),
            Value::Array(set.into_iter().map(Value::String).collect()),
        );
    })
}

pub fn apply_patch(prefs_file: &Path, patch: &PrefsPatch) -> Result<(), String> {
    fn put<T: Serialize>(map: &mut Map<String, Value>, key: &str, v: &Option<T>) {
        if let Some(v) = v {
            if let Ok(v) = serde_json::to_value(v) {
                map.insert(key.into(), v);
            }
        }
    }
    update_prefs(prefs_file, |map| {
        put(map, "view", &patch.view);
        put(map, "dsoal_build", &patch.dsoal_build);
        put(map, "openal_build", &patch.openal_build);
        put(map, "over", &patch.over);
        put(map, "vcrun", &patch.vcrun);
        put(map, "speakers", &patch.speakers);
    })
}

/// The keys Reset to defaults removes: a missing one reads as its default. Favourites, the artwork key,
/// dismissed notices and anything unknown are the user's data and stay, so a new setting goes here.
const SETTINGS_KEYS: [&str; 12] = [
    "view",
    "show", // what `view` was once saved as
    "dsoal_build",
    "openal_build",
    "over",
    "vcrun",
    "speakers",
    "skipped_sources",
    "theme",
    "editor_panel",
    "editor_strip",
    "editor",
];

pub fn reset_settings(prefs_file: &Path) -> Result<(), String> {
    update_prefs(prefs_file, |map| {
        for key in SETTINGS_KEYS {
            map.remove(key);
        }
    })
}

/// One place the library looks for games, and whether it is on.
#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct SourceRow {
    pub key: &'static str,
    pub label: &'static str,
    pub on: bool,
}

pub fn sources(prefs_file: &Path) -> Vec<SourceRow> {
    let skipped = Prefs::load_from(prefs_file).skipped_sources;
    library::SOURCES
        .iter()
        .map(|&(key, label)| SourceRow {
            key,
            label,
            on: !skipped.contains(key),
        })
        .collect()
}

/// Turns one source on or off. Only a key `library::SOURCES` names is saved.
pub fn set_source(prefs_file: &Path, key: &str, on: bool) -> Result<(), String> {
    if !library::SOURCES.iter().any(|(k, _)| *k == key) {
        return Err("That isn't a place the library looks for games.".into());
    }
    if !on && sources(prefs_file).iter().all(|s| !s.on || s.key == key) {
        return Err("At least one launcher needs to stay on.".into());
    }
    update_prefs(prefs_file, |map| {
        let mut off: BTreeSet<String> = map
            .get("skipped_sources")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        if on {
            off.remove(key);
        } else {
            off.insert(key.to_string());
        }
        map.insert("skipped_sources".into(), serde_json::json!(off));
    })
}

/// Downloads covers for the listed games that no launcher has art for,
/// including the ones that aren't on this PC, which the Library also shows.
/// Returns how many it saved, so the window knows whether to reload.
pub fn fetch_covers(
    home: &Path,
    own_db: Option<&Path>,
    get: crate::artwork::Get,
    sgdb: Option<(&str, artwork::GetAuth)>,
) -> Result<usize, String> {
    let wants: Vec<_> = entries(home, own_db)?
        .iter()
        .map(|e| (e, artwork::Want::of(e, home)))
        .filter(|(e, w)| {
            artwork::needs_cover(
                home,
                artwork::poster_for(e, home).as_deref(),
                w,
                sgdb.is_some(),
            )
        })
        .map(|(_, w)| w)
        .collect();
    let covers = artwork::fetch(home, &wants, get, sgdb);
    // The list view's small icons: SteamGridDB's, for the games no launcher has an icon for.
    let icons: Vec<_> = entries(home, own_db)?
        .iter()
        .filter(|e| icons::store_icon(e, home).is_none())
        .map(|e| artwork::Want::of(e, home))
        .collect();
    Ok(covers + artwork::fetch_icons(home, &icons, get, sgdb))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eax_restore::prefs::{Prefs, ViewPref};
    use std::fs;
    use std::path::{Path, PathBuf};

    #[test]
    fn a_source_switched_off_is_kept_and_other_settings_survive() {
        let t = tempfile::tempdir().unwrap();
        let file = t.path().join("gui.json");
        fs::write(&file, r#"{"view":"patched"}"#).unwrap();
        assert!(sources(&file).iter().all(|s| s.on));
        set_source(&file, "lutris", false).unwrap();
        set_source(&file, "steam", false).unwrap();
        set_source(&file, "steam", true).unwrap();
        let off: Vec<_> = sources(&file)
            .into_iter()
            .filter(|s| !s.on)
            .map(|s| s.key)
            .collect();
        assert_eq!(off, ["lutris"]);
        assert_eq!(Prefs::load_from(&file).view, ViewPref::Patched);
        assert!(set_source(&file, "gog", false).is_err());
        for key in ["steam", "heroic", "irori", "bottles"] {
            set_source(&file, key, false).unwrap();
        }
        assert!(set_source(&file, "faugus", false).is_err());
        assert!(sources(&file).iter().any(|s| s.on));
    }

    #[test]
    fn a_kept_scan_is_reused_until_its_forgotten() {
        use crate::testing::world;
        let w = world();
        let scan = Scan::default();
        let on_pc = |scan: &Scan| {
            scan.entry(&w.home, Some(&w.db), &w.key)
                .map(|e| e.status)
                .unwrap()
        };
        let before = on_pc(&scan);
        w.mark_installed();
        assert_eq!(on_pc(&scan), before, "the scan was read again");
        scan.forget();
        assert_ne!(on_pc(&scan), before);
        assert!(scan.entry(&w.home, Some(&w.db), "no-such-game").is_err());
    }

    const DB: &str = r#"{"games":[
        {"id":"deus-ex","name":"Deus Ex","released":"2000-06-23","compatibility":"verified"},
        {"id":"thief-2","name":"Thief II","released":"2000-03-23"}]}"#;

    fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
        let p = dir.join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, text).unwrap();
        p
    }

    #[test]
    fn a_missing_database_gives_a_readable_error() {
        let t = tempfile::tempdir().unwrap();
        let err = library(
            t.path(),
            Some(&t.path().join("nope.json")),
            &t.path().join("p.json"),
        )
        .unwrap_err();
        assert!(err.contains("game database"), "{err}");
    }

    #[test]
    fn an_empty_database_gives_a_readable_error() {
        let t = tempfile::tempdir().unwrap();
        let db = write(t.path(), "db.json", r#"{"games":[]}"#);
        let err = library(t.path(), Some(&db), &t.path().join("p.json")).unwrap_err();
        assert!(err.contains("no games"), "{err}");
    }

    #[test]
    fn the_library_lists_database_games_with_their_favourites() {
        let t = tempfile::tempdir().unwrap();
        let db = write(t.path(), "db.json", DB);
        let prefs = write(t.path(), "p.json", r#"{"favorites":["deus-ex"]}"#);
        let lib = library(t.path(), Some(&db), &prefs).unwrap();
        assert_eq!(lib.games.len(), 2);
        let deus = lib.games.iter().find(|g| g.name == "Deus Ex").unwrap();
        let thief = lib.games.iter().find(|g| g.name == "Thief II").unwrap();
        assert!(deus.favourite && !thief.favourite);
        assert_eq!(deus.year, "2000");
    }

    #[test]
    fn a_favourite_added_by_another_copy_in_between_is_kept() {
        let t = tempfile::tempdir().unwrap();
        let prefs = write(t.path(), "p.json", r#"{"favorites":["a"]}"#);
        toggle_favourite(&prefs, "b", true).unwrap();
        assert_eq!(
            Prefs::load_from(&prefs).favorites,
            ["a".to_string(), "b".to_string()].into()
        );
    }

    #[test]
    fn unfavouriting_removes_only_that_key() {
        let t = tempfile::tempdir().unwrap();
        let prefs = write(t.path(), "p.json", r#"{"favorites":["a","b"]}"#);
        toggle_favourite(&prefs, "a", false).unwrap();
        assert_eq!(Prefs::load_from(&prefs).favorites, ["b".to_string()].into());
    }

    #[test]
    fn a_missing_prefs_file_is_created() {
        let t = tempfile::tempdir().unwrap();
        let prefs = t.path().join("sub/p.json");
        toggle_favourite(&prefs, "a", true).unwrap();
        assert_eq!(Prefs::load_from(&prefs).favorites, ["a".to_string()].into());
    }

    #[test]
    fn unknown_fields_survive_a_save() {
        let t = tempfile::tempdir().unwrap();
        let prefs = write(
            t.path(),
            "p.json",
            r#"{"favorites":[],"from_a_newer_version":{"x":1}}"#,
        );
        toggle_favourite(&prefs, "a", true).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&prefs).unwrap()).unwrap();
        assert_eq!(v["from_a_newer_version"]["x"], 1);
    }

    #[test]
    fn a_corrupt_prefs_file_is_not_overwritten() {
        let t = tempfile::tempdir().unwrap();
        let prefs = write(t.path(), "p.json", "{ not json");
        assert!(toggle_favourite(&prefs, "a", true).is_err());
        assert_eq!(fs::read_to_string(&prefs).unwrap(), "{ not json");
    }

    #[test]
    fn a_patch_changes_only_the_named_field() {
        let t = tempfile::tempdir().unwrap();
        let prefs = write(t.path(), "p.json", r#"{"favorites":["a"]}"#);
        let patch = PrefsPatch {
            view: Some(ViewPref::Favorites),
            ..Default::default()
        };
        apply_patch(&prefs, &patch).unwrap();
        let after = Prefs::load_from(&prefs);
        assert_eq!(after.view, ViewPref::Favorites);
        assert_eq!(after.favorites, ["a".to_string()].into());
        assert_eq!(after.speakers, Prefs::default().speakers);
    }

    #[test]
    fn a_game_is_found_by_its_card_key() {
        let t = tempfile::tempdir().unwrap();
        let db = write(t.path(), "db.json", DB);
        let prefs = t.path().join("p.json");
        let lib = library(t.path(), Some(&db), &prefs).unwrap();
        let key = &lib.games.iter().find(|g| g.name == "Deus Ex").unwrap().key;
        let d = game_detail(t.path(), Some(&db), key).unwrap();
        assert_eq!(d.name, "Deus Ex");
        assert_eq!(d.description, "");
    }

    #[test]
    fn an_unknown_key_gives_a_readable_error() {
        let t = tempfile::tempdir().unwrap();
        let db = write(t.path(), "db.json", DB);
        let err = game_detail(t.path(), Some(&db), "nope|").unwrap_err();
        assert!(err.contains("isn't in your library"), "{err}");
    }

    #[test]
    fn a_key_asks_steamgriddb_only_for_games_with_just_the_wide_header() {
        let w = crate::testing::world_with(
            r#"{"games":[
              {"id":"wide","name":"Wide","exe":"w.exe","stores":{"steam":{"id":11}},"eax":{"api":"directsound3d"}},
              {"id":"tall","name":"Tall","exe":"t.exe","stores":{"steam":{"id":22}},"eax":{"api":"directsound3d"}}]}"#,
        );
        let jpeg: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 1];
        let dir = crate::artwork::dir(&w.home);
        fs::create_dir_all(&dir).unwrap();
        for id in ["steam-11", "steam-22"] {
            fs::write(dir.join(format!("{id}.jpg")), jpeg).unwrap();
        }
        fs::write(dir.join("steam-11.wide"), b"").unwrap();
        let asked = std::sync::Mutex::new(vec![]);
        let get = |_: &str| Err(artwork::Lost::Gone);
        let auth = |url: &str, _: &str| {
            asked.lock().unwrap().push(url.to_string());
            Err(artwork::Lost::Gone)
        };
        assert_eq!(
            fetch_covers(&w.home, Some(&w.db), &get, Some(("K", &auth))).unwrap(),
            0
        );
        // Icons are looked up for every game without one, so only the cover requests are told apart here.
        let asked: Vec<String> = asked
            .lock()
            .unwrap()
            .iter()
            .filter(|u| !u.contains("/icons/") && !u.ends_with("/search/autocomplete/Tall"))
            .cloned()
            .collect();
        // The icon lookup repeats the name search the cover lookup made.
        let mut asked = asked;
        asked.dedup();
        // Only the game with the wide header is asked about: by its Steam id, then, SteamGridDB not knowing that, by name.
        assert_eq!(asked.len(), 2, "{asked:?}");
        assert!(asked[0].contains("/grids/steam/11?"), "{asked:?}");
        assert!(asked[1].contains("/search/autocomplete/Wide"), "{asked:?}");
        assert!(
            asked
                .iter()
                .all(|u| !u.contains("22") && !u.contains("Tall")),
            "{asked:?}"
        );
    }

    /// Steam's own library_600x900.jpg for the test game.
    fn steam_art(home: &Path, bytes: &[u8]) -> PathBuf {
        let p = home.join(".steam/steam/appcache/librarycache/424242/library_600x900.jpg");
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, bytes).unwrap();
        p
    }

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 1, 2, 3];
    const JPEG_BYTES: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3];

    #[test]
    fn steams_generated_stand_in_is_replaced_by_a_steamgriddb_cover_when_a_key_is_set() {
        let w = crate::testing::world_with(
            r#"{"games":[{"id":"here","name":"Test Game","exe":"game.exe","stores":{"steam":{"id":424242}},"eax":{"api":"directsound3d"}}]}"#,
        );
        let stand_in = steam_art(&w.home, PNG);
        let e = &entries(&w.home, Some(&w.db)).unwrap()[0];
        // With no key, and for the player's eyes, Steam's file is still the cover.
        assert_eq!(artwork::cover_for(e, &w.home), Some(stand_in.clone()));
        let get = |_: &str| Err(artwork::Lost::Gone);
        let list: &[u8] = br#"{"data":[{"url":"https://cdn.steamgriddb.com/grid/a.jpg"}]}"#;
        let tall = |u: &str| {
            (u == "https://cdn.steamgriddb.com/grid/a.jpg")
                .then(|| JPEG_BYTES.to_vec())
                .ok_or(artwork::Lost::Gone)
        };
        let auth = |u: &str, _: &str| {
            u.contains("/grids/steam/424242?")
                .then(|| list.to_vec())
                .ok_or(artwork::Lost::Gone)
        };
        assert_eq!(fetch_covers(&w.home, Some(&w.db), &get, None).unwrap(), 0);
        assert_eq!(
            fetch_covers(&w.home, Some(&w.db), &tall, Some(("K", &auth))).unwrap(),
            1
        );
        let shown = artwork::cover_for(e, &w.home).unwrap();
        assert!(shown.starts_with(crate::artwork::dir(&w.home)), "{shown:?}");
    }

    #[test]
    fn steams_real_tall_art_is_never_replaced() {
        let w = crate::testing::world_with(
            r#"{"games":[{"id":"here","name":"Test Game","exe":"game.exe","stores":{"steam":{"id":424242}},"eax":{"api":"directsound3d"}}]}"#,
        );
        steam_art(&w.home, JPEG_BYTES);
        let asked = std::sync::atomic::AtomicBool::new(false);
        let auth = |url: &str, _: &str| {
            // Its icon may be looked up; its cover may not.
            if !url.contains("/icons/") && !url.contains("/search/") {
                asked.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            Err(artwork::Lost::Gone)
        };
        fetch_covers(
            &w.home,
            Some(&w.db),
            &|_: &str| Err(artwork::Lost::Gone),
            Some(("K", &auth)),
        )
        .unwrap();
        assert!(!asked.load(std::sync::atomic::Ordering::Relaxed));
    }

    #[test]
    fn covers_are_fetched_for_listed_games_that_are_not_on_this_pc() {
        let w = crate::testing::world_with(
            r#"{"games":[
              {"id":"here","name":"Test Game","exe":"game.exe","stores":{"steam":{"id":424242}},"eax":{"api":"directsound3d"}},
              {"id":"away","name":"Elsewhere","exe":"a.exe","stores":{"steam":{"id":999}},"eax":{"api":"directsound3d"}}]}"#,
        );
        let jpeg = |_: &str| Ok(vec![0xFF, 0xD8, 0xFF, 0xE0, 1]);
        assert_eq!(fetch_covers(&w.home, Some(&w.db), &jpeg, None).unwrap(), 2);
        assert!(crate::artwork::dir(&w.home).join("steam-999.jpg").is_file());
    }
}
