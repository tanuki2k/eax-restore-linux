//! The home list: database games and manual installs, each with a status for
//! this machine.

use crate::db::{Compat, Database, Game};
use crate::engine::install::Engine;
use crate::engine::installed::engine_in;
use crate::library::{self, Found, StoreKind};
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The fix is installed (a live manifest in the game's folder).
    Installed,
    /// In a library here (Steam, Heroic, Irori, Lutris, Bottles or Faugus), without the fix.
    OnThisPc,
    /// In the database, not found here.
    NotOnThisPc,
    /// A live install of a game the database doesn't list.
    Manual,
}

impl Status {}

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub status: Status,
    /// None for a manual game the database doesn't list.
    pub game: Option<Game>,
    pub store: Option<StoreKind>,
    /// "Heroic", "Irori", "Lutris", "Bottles" or "Faugus" when one of them
    /// runs this copy.
    pub via: Option<&'static str>,
    /// The game's folder: the install's folder when installed, else the store's.
    pub path: Option<PathBuf>,
    /// What a live install in `path` put there; None when nothing is installed.
    pub engine: Option<Engine>,
}

impl Entry {
    pub fn database_only(game: Game) -> Self {
        Entry {
            name: game.name.clone(),
            status: Status::NotOnThisPc,
            game: Some(game),
            store: None,
            via: None,
            path: None,
            engine: None,
        }
    }
}

fn is_match(g: &Game, f: &Found) -> bool {
    match f.store {
        StoreKind::Steam => g
            .stores
            .steam
            .as_ref()
            .is_some_and(|s| s.id.to_string() == f.id),
        StoreKind::Gog => g
            .stores
            .gog
            .as_ref()
            .is_some_and(|s| s.id.to_string() == f.id),
    }
}

/// The database game whose title is exactly this name, and only when no other
/// game has that title. A folder named after a game is a good guess at which
/// game it is, but two that could own the install are left to be told apart by
/// store instead of guessed between.
fn title_owner(games: &[Game], name: &str) -> Option<usize> {
    let mut hits = games
        .iter()
        .enumerate()
        .filter(|(_, g)| !g.name.is_empty() && g.name.eq_ignore_ascii_case(name))
        .map(|(i, _)| i);
    match (hits.next(), hits.next()) {
        (Some(i), None) => Some(i),
        _ => None,
    }
}

fn dir_has_file(dir: &Path, name: &str) -> bool {
    !name.is_empty()
        && std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name))
}

/// Folders a game's exe usually sits in, not its name.
const EXE_FOLDERS: [&str; 8] = [
    "bin", "system", "binaries", "win32", "win64", "x64", "x86", "release",
];

/// A name for a game the database doesn't know: the Steam folder it sits in, or
/// else its own folder's name (its parent's when that is only the exe folder).
pub fn folder_name(dir: &Path) -> String {
    let parts: Vec<_> = dir
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect();
    for w in parts.windows(3) {
        if w[0] == "steamapps" && w[1] == "common" {
            return w[2].to_string();
        }
    }
    let own = |d: &Path| d.file_name().map(|n| n.to_string_lossy().into_owned());
    match own(dir) {
        Some(n) if EXE_FOLDERS.iter().any(|f| n.eq_ignore_ascii_case(f)) => {
            dir.parent().and_then(own).unwrap_or(n)
        }
        Some(n) => n,
        None => dir.display().to_string(),
    }
}

/// The store a copy found by its exe came from, as far as its folder says:
/// inside a Steam library's `steamapps/common` it is Steam's, inside one of
/// Heroic's game folders it is GOG's. Only a store the database lists for the
/// game counts, and a copy anywhere else stays unknown.
fn store_of_copy(g: &Game, dir: &Path, heroic: &BTreeSet<PathBuf>) -> Option<StoreKind> {
    if library::under_steamapps(dir) && g.stores.steam.is_some() {
        Some(StoreKind::Steam)
    } else if heroic.iter().any(|h| dir.starts_with(h)) && g.stores.gog.is_some() {
        Some(StoreKind::Gog)
    } else {
        None
    }
}

pub fn build(db: &Database, home: &Path, state_file: &Path) -> Vec<Entry> {
    build_from(db, home, state_file, &Default::default())
}

/// `build`, leaving out the sources the player turned off (`library::SOURCES`
/// keys). A game already patched is still listed: its install is found by its
/// manifest, not by a library.
pub fn build_from(
    db: &Database,
    home: &Path,
    state_file: &Path,
    skipped: &std::collections::BTreeSet<String>,
) -> Vec<Entry> {
    let steam_ids: HashSet<u64> = db
        .games
        .iter()
        .filter_map(|g| g.stores.steam.as_ref().map(|s| s.id))
        .collect();
    let gog_ids: HashSet<String> = db
        .games
        .iter()
        .filter_map(|g| g.stores.gog.as_ref().map(|s| s.id.to_string()))
        .collect();
    // Lowercased exe name to the store and ID the script's scan matches a
    // Wine launcher's game by: GOG's when the game has both. Sorted, so the
    // order the Irori scan's fallback checks them in is the same every run.
    let mut exe_ids: std::collections::BTreeMap<String, (StoreKind, String)> = Default::default();
    // A game's name to the exe, store and ID that name identifies, so the Irori
    // scan can tell apart installs that share an exe by the record's title.
    let mut titles: std::collections::BTreeMap<String, (String, StoreKind, String)> =
        Default::default();
    for g in db.games.iter().filter(|g| !g.exe.is_empty()) {
        let (store, id) = match (&g.stores.gog, &g.stores.steam) {
            (Some(s), _) => (StoreKind::Gog, s.id.to_string()),
            (None, Some(s)) => (StoreKind::Steam, s.id.to_string()),
            (None, None) => continue,
        };
        titles
            .entry(crate::engine::detect::normalize_game_name(&g.name))
            .or_insert((g.exe.to_lowercase(), store, id.clone()));
        exe_ids.entry(g.exe.to_lowercase()).or_insert((store, id));
    }
    // Steam's copies first, so they are listed before a GOG copy of the same game.
    let on = |key: &str| !skipped.contains(key);
    let mut found = if on("steam") {
        library::scan_steam(home, &steam_ids)
    } else {
        Vec::new()
    };
    if on("heroic") {
        found.extend(library::scan_heroic(home, &gog_ids));
    }
    // Irori can record an install Heroic already recorded, and it stays one
    // entry: the folders the scans above found are not listed again.
    if on("irori") {
        let seen: BTreeSet<PathBuf> = found.iter().map(|f| f.path.clone()).collect();
        found.extend(library::scan_irori(
            home, &gog_ids, &exe_ids, &titles, &seen,
        ));
    }
    found.extend(
        library::scan_wine_launchers(home, &gog_ids, &exe_ids)
            .into_iter()
            .filter(|f| on(&f.via.to_lowercase())),
    );
    let live = library::live_manifest_dirs(home, state_file);
    let heroic = library::heroic_game_folders(home);

    let mut claimed: HashSet<&PathBuf> = HashSet::new();
    let mut entries: Vec<Entry> = Vec::new();
    // Where each database game's first entry is; a game has more than one when
    // it is found in more than one store.
    let mut first_entry: Vec<usize> = Vec::with_capacity(db.games.len());
    for g in &db.games {
        first_entry.push(entries.len());
        // One copy per store and launcher: a card is keyed by game, store and
        // launcher, and the list can't draw two cards under one key.
        let mut seen = HashSet::new();
        let copies: Vec<&Found> = found
            .iter()
            .filter(|f| is_match(g, f) && seen.insert((f.store.key(), f.via)))
            .collect();
        if copies.is_empty() {
            entries.push(Entry::database_only(g.clone()));
            continue;
        }
        // One row per copy, each with its own store and folder: a game installed
        // from both Steam and GOG is two installs, and each may have the fix.
        for f in copies {
            let mut e = Entry::database_only(g.clone());
            e.store = Some(f.store);
            e.via = Some(f.via);
            e.path = Some(f.path.clone());
            e.status = Status::OnThisPc;
            for d in live.iter().filter(|d| d.starts_with(&f.path)) {
                if e.status != Status::Installed {
                    e.status = Status::Installed;
                    e.path = Some(d.clone());
                    e.engine = engine_in(d);
                }
                claimed.insert(d);
            }
            entries.push(e);
        }
    }

    // An install the database lists under no store of its own: a GOG install
    // found by its goggame-<id>.info when the database has no GOG entry for
    // that game. A database game whose title is exactly its folder's name takes
    // it as one of its own, which keeps the game's profile and its cover; else
    // it gets a row of its own, named after its folder the way a hand-installed
    // game is, rather than being dropped.
    let matched = |f: &Found| db.games.iter().any(|g| is_match(g, f));
    let mut listed: HashSet<PathBuf> = HashSet::new();
    for f in found.iter().filter(|f| !matched(f)) {
        if !listed.insert(f.path.clone()) {
            continue;
        }
        let owner = title_owner(&db.games, &folder_name(&f.path));
        // A game with no copy yet is upgraded in place, so it stays one row; a
        // game that already has one gets the second install beside it.
        let at = match owner {
            Some(i) if entries[first_entry[i]].status == Status::NotOnThisPc => first_entry[i],
            Some(i) => {
                entries.push(Entry::database_only(db.games[i].clone()));
                entries.len() - 1
            }
            None => {
                entries.push(Entry {
                    name: folder_name(&f.path),
                    status: Status::OnThisPc,
                    game: None,
                    store: Some(f.store),
                    via: Some(f.via),
                    path: Some(f.path.clone()),
                    engine: None,
                });
                entries.len() - 1
            }
        };
        let e = &mut entries[at];
        e.status = Status::OnThisPc;
        e.store = Some(f.store);
        e.via = Some(f.via);
        e.path = Some(f.path.clone());
        for d in live.iter().filter(|d| d.starts_with(&f.path)) {
            if e.status != Status::Installed {
                e.status = Status::Installed;
                e.path = Some(d.clone());
                e.engine = engine_in(d);
            }
            claimed.insert(d);
        }
    }

    // The Wine launchers are read once, and only when some folder needs them.
    let hand: Vec<&PathBuf> = live.iter().filter(|d| !claimed.contains(d)).collect();
    let wine = std::cell::OnceCell::new();
    let launcher_of = |dir: &Path| {
        library::launcher_of_dir_among(home, dir, || {
            wine.get_or_init(|| crate::engine::wine_launchers::records(home))
                .clone()
        })
    };
    for dir in hand {
        // A game installed by hand outside any library: recognise it by its exe,
        // but only when exactly one database game owns that file name.
        let owners: Vec<usize> = db
            .games
            .iter()
            .enumerate()
            .filter(|(_, g)| dir_has_file(dir, &g.exe))
            .map(|(i, _)| i)
            .collect();
        // A game with no copy found has one entry, a database-only one.
        let found_before = |i: usize| entries[first_entry[i]].status == Status::NotOnThisPc;
        match owners[..] {
            [i] if found_before(i) => {
                let entry = &mut entries[first_entry[i]];
                entry.status = Status::Installed;
                entry.path = Some(dir.clone());
                entry.via = launcher_of(dir);
                entry.store = store_of_copy(&db.games[i], dir, &heroic);
                entry.engine = engine_in(dir);
            }
            // Another install of a game already listed: its own row.
            [i] => {
                let mut e = Entry::database_only(db.games[i].clone());
                e.status = Status::Installed;
                e.path = Some(dir.clone());
                e.via = launcher_of(dir);
                e.store = store_of_copy(&db.games[i], dir, &heroic);
                e.engine = engine_in(dir);
                entries.push(e);
            }
            _ => entries.push(Entry {
                name: folder_name(dir),
                status: Status::Manual,
                game: None,
                store: None,
                via: launcher_of(dir),
                path: Some(dir.clone()),
                engine: engine_in(dir),
            }),
        }
    }
    entries
}

/// What a game is starred under: its database id, else its folder.
pub fn favorite_key(e: &Entry) -> Option<String> {
    match (&e.game, &e.path) {
        (Some(g), _) if !g.id.is_empty() => Some(g.id.clone()),
        (_, Some(p)) => Some(p.display().to_string()),
        _ => None,
    }
}

/// An entry's own rating: its store's, else the game's; a game the database
/// doesn't list is unknown.
pub fn entry_compat(e: &Entry) -> Compat {
    let key = e.store.map(StoreKind::key);
    e.game.as_ref().map_or(Compat::Unknown, |g| g.compat(key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::tests::World;
    use std::fs;

    const DB: &str = r#"{"games":[
        {"id":"alpha","name":"Alpha","exe":"alpha.exe","stores":{"steam":{"id":10}}},
        {"id":"beta","name":"Beta","exe":"beta.exe","stores":{"steam":{"id":20}}},
        {"id":"gamma","name":"Gamma","exe":"gamma.exe","stores":{"gog":{"id":555}}},
        {"id":"delta","name":"Delta","exe":"delta.exe"}]}"#;

    fn by_name<'a>(entries: &'a [Entry], name: &str) -> &'a Entry {
        entries.iter().find(|e| e.name == name).unwrap()
    }

    #[test]
    fn marks_each_game_installed_on_this_pc_or_neither() {
        let w = World::new();
        w.steam_game(".local/share/Steam", 10, "Alpha");
        w.steam_game(".local/share/Steam", 20, "Beta");
        w.write(
            ".local/share/Steam/steamapps/common/Alpha/bin/.eax-restore-manifest.txt",
            "/x/dsound.dll\n",
        );
        let entries = build(
            &Database::parse(DB).unwrap(),
            w.home.path(),
            &w.state_file(),
        );
        let alpha = by_name(&entries, "Alpha");
        assert_eq!(alpha.status, Status::Installed);
        assert!(alpha.path.as_ref().unwrap().ends_with("Alpha/bin"));
        assert_eq!(by_name(&entries, "Beta").status, Status::OnThisPc);
        assert_eq!(by_name(&entries, "Gamma").status, Status::NotOnThisPc);
        assert_eq!(entries.len(), 4);
    }

    #[test]
    fn a_game_found_twice_by_one_store_is_listed_once() {
        // The GUI keys its cards by game, store and launcher, and one repeated
        // key empties the whole Library, so each combination appears once.
        let w = World::new();
        fs::create_dir_all(w.p("games2/steamapps")).unwrap();
        w.steam_game(".local/share/Steam", 10, "Alpha");
        w.steam_game("games2", 10, "Alpha");
        let entries = build(
            &Database::parse(DB).unwrap(),
            w.home.path(),
            &w.state_file(),
        );
        assert_eq!(entries.iter().filter(|e| e.name == "Alpha").count(), 1);
    }

    #[test]
    fn a_source_turned_off_is_not_scanned_but_a_live_install_still_shows() {
        let w = World::new();
        w.steam_game(".local/share/Steam", 10, "Alpha");
        w.steam_game(".local/share/Steam", 20, "Beta");
        w.write(
            ".local/share/Steam/steamapps/common/Alpha/.eax-restore-manifest.txt",
            "/x/dsound.dll\n",
        );
        w.write(".local/share/Steam/steamapps/common/Alpha/alpha.exe", "");
        let db = Database::parse(DB).unwrap();
        let skipped = ["steam".to_string()].into();
        let entries = build_from(&db, w.home.path(), &w.state_file(), &skipped);
        assert_eq!(by_name(&entries, "Beta").status, Status::NotOnThisPc);
        assert_eq!(by_name(&entries, "Alpha").status, Status::Installed);
        let entries = build_from(&db, w.home.path(), &w.state_file(), &Default::default());
        assert_eq!(by_name(&entries, "Beta").status, Status::OnThisPc);
    }

    #[test]
    fn an_install_records_whether_it_is_dsoal_or_openal_soft() {
        let w = World::new();
        w.steam_game(".local/share/Steam", 10, "Alpha");
        w.steam_game(".local/share/Steam", 20, "Beta");
        let alpha = w.p(".local/share/Steam/steamapps/common/Alpha");
        let beta = w.p(".local/share/Steam/steamapps/common/Beta");
        w.write(
            ".local/share/Steam/steamapps/common/Alpha/.eax-restore-manifest.txt",
            &format!("{}/OpenAL32.dll\n", alpha.display()),
        );
        w.write(
            ".local/share/Steam/steamapps/common/Beta/.eax-restore-manifest.txt",
            &format!("{0}/dsound.dll\n{0}/dsoal-aldrv.dll\n", beta.display()),
        );
        let entries = build(
            &Database::parse(DB).unwrap(),
            w.home.path(),
            &w.state_file(),
        );
        assert_eq!(by_name(&entries, "Alpha").engine, Some(Engine::OpenAlSoft));
        assert_eq!(by_name(&entries, "Beta").engine, Some(Engine::Dsoal));
        assert_eq!(by_name(&entries, "Gamma").engine, None);
    }

    #[test]
    fn a_live_install_nobody_claims_is_manual() {
        let w = World::new();
        w.write(
            "Games/Obscure Game/.eax-restore-manifest.txt",
            "/x/dsound.dll\n",
        );
        w.write(
            ".config/heroic/config.json",
            &format!(
                r#"{{"defaultSettings":{{"defaultInstallPath":"{}"}}}}"#,
                w.p("Games").display()
            ),
        );
        let entries = build(
            &Database::parse(DB).unwrap(),
            w.home.path(),
            &w.state_file(),
        );
        let m = by_name(&entries, "Obscure Game");
        assert_eq!(m.status, Status::Manual);
        assert!(m.game.is_none());
        assert_eq!(entries.len(), 5);
    }

    #[test]
    fn a_hand_installed_database_game_is_recognised_by_its_exe() {
        let w = World::new();
        w.write("Games/Whatever/delta.exe", "");
        w.write(
            "Games/Whatever/.eax-restore-manifest.txt",
            "/x/dsound.dll\n",
        );
        w.write(
            ".config/heroic/config.json",
            &format!(
                r#"{{"defaultSettings":{{"defaultInstallPath":"{}"}}}}"#,
                w.p("Games").display()
            ),
        );
        let entries = build(
            &Database::parse(DB).unwrap(),
            w.home.path(),
            &w.state_file(),
        );
        assert_eq!(by_name(&entries, "Delta").status, Status::Installed);
        assert_eq!(entries.len(), 4);
    }

    #[test]
    fn an_uninstalled_game_goes_back_to_on_this_pc() {
        let w = World::new();
        w.steam_game(".local/share/Steam", 10, "Alpha");
        w.write(
            ".local/share/Steam/steamapps/common/Alpha/.eax-restore-manifest.txt",
            "# EAX Restore: uninstalled 2026-01-01\n",
        );
        let entries = build(
            &Database::parse(DB).unwrap(),
            w.home.path(),
            &w.state_file(),
        );
        assert_eq!(by_name(&entries, "Alpha").status, Status::OnThisPc);
        fs::remove_dir_all(w.p(".local")).unwrap();
    }

    #[test]
    fn manual_games_inside_a_steam_library_are_named_for_their_folder() {
        assert_eq!(
            folder_name(Path::new("/h/steamapps/common/Cool Game/bin")),
            "Cool Game"
        );
        assert_eq!(folder_name(Path::new("/h/Games/Other")), "Other");
        assert_eq!(
            folder_name(Path::new("/h/Games/STALKER Clear Sky/bin")),
            "STALKER Clear Sky"
        );
    }

    #[test]
    fn a_second_install_of_a_listed_game_gets_its_own_row() {
        let w = World::new();
        w.steam_game(".local/share/Steam", 10, "Alpha");
        w.write(
            ".local/share/Steam/steamapps/common/Alpha/.eax-restore-manifest.txt",
            "/x\n",
        );
        w.write("Games/Alpha copy/alpha.exe", "");
        w.write("Games/Alpha copy/.eax-restore-manifest.txt", "/x\n");
        w.write(
            ".config/heroic/config.json",
            &format!(
                r#"{{"defaultSettings":{{"defaultInstallPath":"{}"}}}}"#,
                w.p("Games").display()
            ),
        );
        let entries = build(
            &Database::parse(DB).unwrap(),
            w.home.path(),
            &w.state_file(),
        );
        let alphas: Vec<_> = entries.iter().filter(|e| e.name == "Alpha").collect();
        assert_eq!(alphas.len(), 2);
        assert!(alphas
            .iter()
            .all(|e| e.status == Status::Installed && e.game.is_some()));
    }

    #[test]
    fn a_game_installed_outside_every_library_still_gets_a_row() {
        let w = World::new();
        w.write("mnt/games/Obscure/.eax-restore-manifest.txt", "/x\n");
        w.write(
            ".local/state/eax-restore-linux/installed-games.txt",
            &format!("{}\n", w.p("mnt/games/Obscure").display()),
        );
        let entries = build(
            &Database::parse(DB).unwrap(),
            w.home.path(),
            &w.state_file(),
        );
        assert_eq!(by_name(&entries, "Obscure").status, Status::Manual);
    }

    #[test]
    fn a_gog_install_the_database_has_no_gog_entry_for_joins_the_game_by_its_title() {
        // BioShock's shape: the database lists it under Steam only, while the
        // install is a GOG one Irori recorded.
        const STEAM_ONLY_DB: &str = r#"{"games":[
            {"id":"bioshock","name":"BioShock","exe":"Bioshock.exe",
             "stores":{"steam":{"id":7670}}}]}"#;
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
        let entries = build(
            &Database::parse(STEAM_ONLY_DB).unwrap(),
            w.home.path(),
            &w.state_file(),
        );
        // One row, the database's own, carrying the install: the title matches
        // and only one game has it, so the game keeps its profile and its cover.
        assert_eq!(entries.len(), 1);
        let row = &entries[0];
        assert_eq!(row.name, "BioShock");
        assert_eq!(row.status, Status::OnThisPc);
        assert_eq!(row.store, Some(StoreKind::Gog));
        assert_eq!(row.via, Some("Irori"));
        assert_eq!(row.path.as_deref(), Some(game.as_path()));
        assert!(row.game.is_some(), "the database profile is kept");
    }

    #[test]
    fn a_gog_install_of_two_games_sharing_a_title_is_its_own_row() {
        const TWINS_DB: &str = r#"{"games":[
            {"id":"a","name":"Twin","exe":"a.exe","stores":{"steam":{"id":80}}},
            {"id":"b","name":"Twin","exe":"b.exe","stores":{"steam":{"id":81}}}]}"#;
        let w = World::new();
        let game = w.p("Games/Irori/Twin");
        fs::create_dir_all(&game).unwrap();
        w.write(
            "Games/Irori/Twin/goggame-2022341186.info",
            r#"{"gameId":2022341186,"rootGameId":2022341186,"name":"Twin"}"#,
        );
        w.write(
            ".config/irori/stores/gog/installed.json",
            &format!(
                r#"{{"installed":[{{"install_path":"{}","appName":"2022341186"}}]}}"#,
                game.display()
            ),
        );
        let entries = build(
            &Database::parse(TWINS_DB).unwrap(),
            w.home.path(),
            &w.state_file(),
        );
        // Two games could own it, so neither is guessed at: the install is a row
        // of its own and both database games stay "not on this PC".
        let row = entries
            .iter()
            .find(|e| e.via == Some("Irori"))
            .expect("the install is listed");
        assert_eq!(row.name, "Twin");
        assert!(row.game.is_none());
        assert_eq!(
            entries
                .iter()
                .filter(|e| e.game.is_some() && e.status == Status::NotOnThisPc)
                .count(),
            2
        );
    }

    #[test]
    fn a_gog_install_beside_the_steam_copy_of_the_same_game_is_a_second_row() {
        const STEAM_ONLY_DB: &str = r#"{"games":[
            {"id":"bioshock","name":"BioShock","exe":"Bioshock.exe",
             "stores":{"steam":{"id":7670}}}]}"#;
        let w = World::new();
        // The Steam copy, found by the database's Steam id.
        w.steam_game(".local/share/Steam", 7670, "BioShock");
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
        let entries = build(
            &Database::parse(STEAM_ONLY_DB).unwrap(),
            w.home.path(),
            &w.state_file(),
        );
        // The game already had a copy, so the GOG install is a second row that
        // still carries the profile, rather than replacing the Steam one.
        assert_eq!(entries.len(), 2);
        assert!(
            entries
                .iter()
                .all(|e| e.name == "BioShock" && e.game.is_some()),
            "both rows are the database's game"
        );
        assert!(entries.iter().any(|e| e.store == Some(StoreKind::Gog)));
        assert!(entries.iter().any(|e| e.store == Some(StoreKind::Steam)));
    }

    #[test]
    fn a_gog_install_with_no_database_id_at_all_gets_no_row() {
        let w = World::new();
        fs::create_dir_all(w.p("Games/Irori/Unknown")).unwrap();
        w.write(
            ".config/irori/stores/gog/installed.json",
            &format!(
                r#"{{"installed":[{{"install_path":"{}","appName":"9999"}}]}}"#,
                w.p("Games/Irori/Unknown").display()
            ),
        );
        let entries = build(
            &Database::parse(DB).unwrap(),
            w.home.path(),
            &w.state_file(),
        );
        assert!(!entries.iter().any(|e| e.name == "Unknown"));
    }

    const BOTH_DB: &str = r#"{"games":[
        {"id":"both","name":"Both","exe":"both.exe","stores":{"steam":{"id":70},"gog":{"id":71}}},
        {"id":"steamonly","name":"Steam Only","exe":"so.exe","stores":{"steam":{"id":72}}}]}"#;

    fn heroic_config(w: &World) {
        w.write(
            ".config/heroic/config.json",
            &format!(
                r#"{{"defaultSettings":{{"defaultInstallPath":"{}"}}}}"#,
                w.p("Games/Heroic").display()
            ),
        );
    }

    fn copies<'a>(entries: &'a [Entry], name: &str) -> Vec<&'a Entry> {
        entries.iter().filter(|e| e.name == name).collect()
    }

    #[test]
    fn copies_found_by_their_exe_get_the_store_their_folder_says() {
        let w = World::new();
        // Neither has an appmanifest or a Heroic record, so only the exe finds them.
        w.write(".local/share/Steam/steamapps/common/Both/both.exe", "");
        w.write(
            ".local/share/Steam/steamapps/common/Both/.eax-restore-manifest.txt",
            "/x\n",
        );
        w.write("Games/Heroic/Both GOTY/both.exe", "");
        w.write("Games/Heroic/Both GOTY/.eax-restore-manifest.txt", "/x\n");
        heroic_config(&w);
        let entries = build(
            &Database::parse(BOTH_DB).unwrap(),
            w.home.path(),
            &w.state_file(),
        );
        let both = copies(&entries, "Both");
        assert_eq!(both.len(), 2);
        let store_at = |part: &str| {
            both.iter()
                .find(|e| {
                    e.path
                        .as_ref()
                        .is_some_and(|p| p.to_string_lossy().contains(part))
                })
                .and_then(|e| e.store)
        };
        assert_eq!(store_at("steamapps/common"), Some(StoreKind::Steam));
        assert_eq!(store_at("Heroic/Both GOTY"), Some(StoreKind::Gog));
    }

    #[test]
    fn a_copy_elsewhere_or_in_a_store_that_does_not_sell_the_game_stays_unknown() {
        let w = World::new();
        w.write("mnt/games/Both/both.exe", "");
        w.write("mnt/games/Both/.eax-restore-manifest.txt", "/x\n");
        // In Heroic's folder, but this game is not sold on GOG.
        w.write("Games/Heroic/So/so.exe", "");
        w.write("Games/Heroic/So/.eax-restore-manifest.txt", "/x\n");
        heroic_config(&w);
        w.write(
            ".local/state/eax-restore-linux/installed-games.txt",
            &format!("{}\n", w.p("mnt/games/Both").display()),
        );
        let entries = build(
            &Database::parse(BOTH_DB).unwrap(),
            w.home.path(),
            &w.state_file(),
        );
        assert_eq!(copies(&entries, "Both")[0].store, None);
        assert_eq!(copies(&entries, "Steam Only")[0].store, None);
    }

    #[test]
    fn each_copy_carries_its_own_store() {
        let w = World::new();
        w.write(".local/share/Steam/steamapps/common/Both/both.exe", "");
        w.write(
            ".local/share/Steam/steamapps/common/Both/.eax-restore-manifest.txt",
            "/x\n",
        );
        w.write("Games/Heroic/Both GOTY/both.exe", "");
        w.write("Games/Heroic/Both GOTY/.eax-restore-manifest.txt", "/x\n");
        heroic_config(&w);
        let entries = build(
            &Database::parse(BOTH_DB).unwrap(),
            w.home.path(),
            &w.state_file(),
        );
        let shown = |store: StoreKind| -> Vec<String> {
            copies(&entries, "Both")
                .into_iter()
                .filter(|e| e.store == Some(store))
                .map(|e| e.path.as_ref().unwrap().display().to_string())
                .collect()
        };
        let (steam, gog) = (shown(StoreKind::Steam), shown(StoreKind::Gog));
        assert_eq!((steam.len(), gog.len()), (1, 1));
        assert!(steam[0].contains("steamapps/common"));
        assert!(gog[0].contains("Heroic"));
    }

    /// Two games share the exe name, as the STALKER ones do; the first is sold on
    /// both stores.
    const SHARED_EXE_DB: &str = r#"{"games":[
        {"name":"Pripyat","exe":"xrEngine.exe","stores":{"steam":{"id":80},"gog":{"id":81}}},
        {"name":"Clear Sky","exe":"xrEngine.exe","stores":{"steam":{"id":82},"gog":{"id":83}}}]}"#;

    /// Pripyat installed from both stores: Steam through an appmanifest, GOG through
    /// Heroic's record. The exe sits in `bin/`, where the fix goes.
    fn pripyat_world(steam_fix: bool, gog_fix: bool) -> World {
        let w = World::new();
        w.steam_game(".local/share/Steam", 80, "Pripyat");
        w.write(
            ".local/share/Steam/steamapps/common/Pripyat/bin/xrEngine.exe",
            "",
        );
        w.write("Games/Heroic/Pripyat/bin/xrEngine.exe", "");
        w.write(
            ".config/heroic/gog_store/installed.json",
            &format!(
                r#"{{"installed":[{{"appName":"81","install_path":"{}"}}]}}"#,
                w.p("Games/Heroic/Pripyat").display()
            ),
        );
        if steam_fix {
            w.write(
                ".local/share/Steam/steamapps/common/Pripyat/bin/.eax-restore-manifest.txt",
                "/x\n",
            );
        }
        if gog_fix {
            w.write("Games/Heroic/Pripyat/bin/.eax-restore-manifest.txt", "/x\n");
        }
        w
    }

    fn pripyat_rows(w: &World) -> Vec<Entry> {
        let db = Database::parse(SHARED_EXE_DB).unwrap();
        build(&db, w.home.path(), &w.state_file())
    }

    #[test]
    fn a_game_installed_from_both_stores_is_two_rows_each_with_its_own_store() {
        let w = pripyat_world(true, true);
        let entries = pripyat_rows(&w);
        let both = copies(&entries, "Pripyat");
        assert_eq!(both.len(), 2);
        assert!(both.iter().all(|e| e.status == Status::Installed));
        let gog = both
            .iter()
            .find(|e| e.store == Some(StoreKind::Gog))
            .unwrap();
        assert!(gog.path.as_ref().unwrap().ends_with("Heroic/Pripyat/bin"));
        assert!(both.iter().any(|e| e.store == Some(StoreKind::Steam)));
        // The shared exe name no longer matters: nothing is left to guess at.
        assert!(entries.iter().all(|e| e.status != Status::Manual));
        assert_eq!(entries.len(), 3, "Pripyat twice and Clear Sky once");
    }

    #[test]
    fn only_the_copy_with_the_fix_is_installed() {
        let entries = pripyat_rows(&pripyat_world(true, false));
        let both = copies(&entries, "Pripyat");
        assert_eq!(both.len(), 2);
        let status_of = |k| both.iter().find(|e| e.store == Some(k)).unwrap().status;
        assert_eq!(status_of(StoreKind::Steam), Status::Installed);
        assert_eq!(status_of(StoreKind::Gog), Status::OnThisPc);
    }

    #[test]
    fn two_copies_without_the_fix_are_two_rows_on_this_pc() {
        let entries = pripyat_rows(&pripyat_world(false, false));
        let both = copies(&entries, "Pripyat");
        assert_eq!(both.len(), 2);
        assert!(both.iter().all(|e| e.status == Status::OnThisPc));
    }

    #[test]
    fn a_hand_install_is_still_found_by_its_exe_after_games_with_two_rows() {
        // A game with two rows ahead of it in the list must not shift the lookup
        // of a later game that is matched by its exe.
        let w = pripyat_world(true, true);
        w.write("mnt/games/Later/later.exe", "");
        w.write("mnt/games/Later/.eax-restore-manifest.txt", "/x\n");
        w.write(
            ".local/state/eax-restore-linux/installed-games.txt",
            &format!("{}\n", w.p("mnt/games/Later").display()),
        );
        let db = Database::parse(
            r#"{"games":[
            {"name":"Pripyat","exe":"xrEngine.exe","stores":{"steam":{"id":80},"gog":{"id":81}}},
            {"name":"Later","exe":"later.exe","stores":{"steam":{"id":99}}}]}"#,
        )
        .unwrap();
        let entries = build(&db, w.home.path(), &w.state_file());
        let later = copies(&entries, "Later");
        assert_eq!(later.len(), 1);
        assert_eq!(later[0].status, Status::Installed);
        assert!(later[0].path.as_ref().unwrap().ends_with("mnt/games/Later"));
        assert!(entries.iter().all(|e| e.status != Status::Manual));
    }
}
