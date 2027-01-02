//! What this PC says about a game before anything is installed: the engine's
//! own checks, and where the game and its prefix are. It builds a panel, reads
//! it and drops it, so looking at a game leaves no install page open.

use crate::install::{level, CheckDto};
use crate::state;
use eax_restore::checks;
use eax_restore::engine::detect::Api;
use eax_restore::engine::identify::Store;
use eax_restore::engine::install::Engine;
use eax_restore::engine::prepare::Facts;
use eax_restore::games::{Entry, Status};
use eax_restore::panel::{Check, Gate, Panel, StatusLine};
use eax_restore::prefs::Prefs;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// A check that needs a look, as the facts a sentence is made from. The
/// engine's own lines are written for a terminal.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Concern {
    /// A file the game writes on first launch, and the settings waiting on it.
    Config {
        file: String,
        settings: Vec<String>,
    },
    /// What the engine says before asking "Install anyway?".
    Eax {
        text: String,
    },
    SharedPrefix,
    Companion {
        name: String,
    },
    Ntfs,
    NoLauncher,
    Api {
        found: &'static str,
        used: &'static str,
    },
    NoExe {
        exe: String,
    },
    NoWine,
    /// A Steam game's changes go through protontricks.
    NoProtontricks,
    /// One with no sentence yet, shown as the engine words it.
    Other {
        label: String,
        value: String,
    },
}

pub(crate) fn api_name(openal: bool) -> &'static str {
    if openal {
        "OpenAL"
    } else {
        "DirectSound3D"
    }
}

fn concerns(p: &Panel, lines: &[StatusLine], at: Check) -> Vec<Concern> {
    let f = &p.facts;
    let mut out = Vec::new();
    for l in lines.iter().filter(|l| l.level == at) {
        let other = || Concern::Other {
            label: l.label.to_string(),
            value: l.value.clone(),
        };
        out.push(match l.label {
            // These two are built from the facts below, one for each.
            "Config" | "Also" => continue,
            "EAX" => p
                .game
                .as_ref()
                .and_then(|g| checks::eax_caution_text(f, g, &p.name))
                .map_or_else(other, |text| Concern::Eax { text }),
            "Prefix" if f.prefix.is_some() => Concern::SharedPrefix,
            "Drive" => Concern::Ntfs,
            "Store" => Concern::NoLauncher,
            "Audio" => f.files_api.as_ref().map_or_else(other, |e| Concern::Api {
                found: api_name(e.api == Api::OpenAl),
                used: api_name(f.engine() == Engine::OpenAlSoft),
            }),
            "Exe" => Concern::NoExe {
                exe: f.exe_hint.clone(),
            },
            "Wine" if f.store == Some(Store::Steam) => Concern::NoProtontricks,
            "Wine" => Concern::NoWine,
            _ => other(),
        });
    }
    if at != Check::Warn {
        return out;
    }
    for c in f.companions.iter().filter(|c| c.prefix.is_none()) {
        out.push(Concern::Companion {
            name: c.name.clone(),
        });
    }
    let mut files: Vec<(String, Vec<String>)> = Vec::new();
    for fix in &p.fixes {
        let Some(file) = &fix.missing_file else {
            continue;
        };
        match files.iter_mut().find(|(name, _)| name == file) {
            Some((_, titles)) => titles.push(fix.title.clone()),
            None => files.push((file.clone(), vec![fix.title.clone()])),
        }
    }
    out.extend(
        files
            .into_iter()
            .map(|(file, settings)| Concern::Config { file, settings }),
    );
    out
}

/// Any of these may be the one a launcher starts, whatever the database names: GOG runs
/// Dungeon Keeper II's DKII-DX.exe, not DKII.EXE.
fn runnable(dir: &Path) -> Vec<String> {
    let Ok(files) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    files
        .flatten()
        .map(|f| f.path())
        .filter(|p| {
            p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"))
                && !eax_restore::engine::detect::exe_is_junk(p)
        })
        .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
        .collect()
}

/// Only the launchers with a link for starting a game: Faugus and Bottles
/// have none. Anything odd in an ID gives no link rather than a wrong one.
fn launch_url(f: &Facts) -> Option<String> {
    let plain = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    if let Some(h) = &f.heroic {
        return plain(&h.id).then(|| format!("heroic://launch?appName={}", h.id));
    }
    if let Some(g) = &f.irori {
        return plain(&g.id).then(|| format!("irori://launch/{}/{}", g.library.key(), g.id));
    }
    if let Some(l) = &f.wine_launcher {
        let (yml, _) = l.config.as_ref().filter(|_| l.launcher == "Lutris")?;
        let yml = std::fs::read_to_string(yml).ok()?;
        let slug = yml
            .lines()
            .find_map(|l| l.strip_prefix("game_slug:"))?
            .trim();
        return plain(slug).then(|| format!("lutris:rungame/{slug}"));
    }
    (f.store == Some(Store::Steam) && plain(&f.id)).then(|| format!("steam://rungameid/{}", f.id))
}

/// Which launcher walkthrough the steps dialog animates, and the database's names in it.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct HowTo {
    /// "steam_linux_branch", "steam_linux", "steam_rollback", "heroic" or "irori".
    pub scene: &'static str,
    /// The Steam beta branch, or the version to stay on; empty for "steam_linux".
    pub value: String,
}

fn how_to(p: &Panel) -> Option<HowTo> {
    let gate = p.gate?;
    let game = p.game.as_ref();
    let branch = game
        .and_then(|g| g.stores.steam.as_ref())
        .map_or("", |s| s.beta_branch.as_str());
    let scene = |scene, value: &str| {
        Some(HowTo {
            scene,
            value: value.to_string(),
        })
    };
    match (gate, p.facts.store?) {
        (Gate::LinuxBuild, Store::Steam) if branch.is_empty() => scene("steam_linux", ""),
        (Gate::LinuxBuild, Store::Steam) => scene("steam_linux_branch", branch),
        (Gate::NotRolledBack, Store::Steam) if !branch.is_empty() => {
            scene("steam_rollback", branch)
        }
        (Gate::NotRolledBack, Store::Gog) => {
            let version = game?.rollback_version(Some("gog"));
            match p.facts.launcher_key()? {
                "heroic" if !version.is_empty() => scene("heroic", version),
                "irori" if !version.is_empty() => scene("irori", version),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The launcher's name when it has no way back to an older version: one of those
/// with a version list missing (Heroic and Irori have one), and no steps of its own.
fn stuck_in<'a>(launcher: &str, gog: &eax_restore::db::Store) -> Option<&'a str> {
    let name = match launcher {
        "faugus" => "Faugus",
        "lutris" => "Lutris",
        "bottles" => "Bottles",
        _ => return None,
    };
    let own = gog.rollback_steps_by_launcher.get(launcher);
    own.is_none_or(|s| s.trim().is_empty()).then_some(name)
}

fn cant_roll_back(p: &Panel) -> Option<(&'static str, String)> {
    if p.gate != Some(Gate::NotRolledBack) || p.facts.store != Some(Store::Gog) {
        return None;
    }
    let game = p.game.as_ref()?;
    let name = stuck_in(p.facts.launcher_key()?, game.stores.gog.as_ref()?)?;
    Some((name, game.rollback_version(Some("gog")).to_string()))
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct StatusDto {
    /// "no_prefix", "linux_build" or "not_rolled_back".
    pub gate: Option<&'static str>,
    pub gate_lines: Vec<String>,
    pub how_to: Option<HowTo>,
    /// The launcher that can't take the game back to the build with EAX, and
    /// that build's version (empty when the database names none).
    pub cant_roll_back: Option<(&'static str, String)>,
    /// The launcher's link that starts a game still without a prefix.
    pub launch: Option<String>,
    /// The .exes in the game's folder, to tell when a game launched from here has run.
    pub exes: Vec<String>,
    /// The store says the game is on the build its rollback leads to (the
    /// beta branch, or a GOG build that keeps EAX), so the known issue is behind it.
    pub on_rollback_build: bool,
    /// Something wrong with the game's folder that stops the install.
    pub problem: Option<String>,
    /// The engine would refuse a fresh install.
    pub blocked: bool,
    pub checks: Vec<CheckDto>,
    pub warnings: Vec<Concern>,
    pub failures: Vec<Concern>,
    /// The library counts the fix as installed. An expansion covered by its
    /// base game's install has no record of its own, only this.
    pub enabled: bool,
    /// The launcher still to be set up when the files are there for another one.
    pub unfinished: Option<String>,
    /// The install is in a folder the game doesn't run from; `problem` says so.
    pub misplaced: bool,
    /// What a partly set up game is missing.
    pub missing: Option<&'static str>,
    /// What an installed fix put in, with versions when it recorded them.
    pub installed: Vec<String>,
    /// The newest builds, when swapping them in would change this install
    /// ("DSOAL r693 · OpenAL Soft 1.25.2").
    pub update: Option<String>,
    pub folder: String,
    pub prefix: Option<String>,
    /// How a retail copy (no store id) was recognised; None for a store's copy.
    pub identified: Option<Identified>,
}

/// The files in a retail game's folder that say which game it is.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Identified {
    /// "markers" (the profile's marker files) or "exe" (its program's name).
    pub by: &'static str,
    pub files: Vec<String>,
}

/// What matched a game with no store: its marker files, else its exe's name.
fn identified(entry: &Entry, dir: &Path) -> Option<Identified> {
    let g = entry.game.as_ref().filter(|_| entry.store.is_none())?;
    let found = |by, files: Vec<String>| (!files.is_empty()).then_some(Identified { by, files });
    if !g.marker_files.is_empty() {
        return found(
            "markers",
            eax_restore::library::markers_found(dir, &g.marker_files),
        );
    }
    found(
        "exe",
        eax_restore::library::markers_found(dir, std::slice::from_ref(&g.exe)),
    )
}

fn open(entry: &Entry, home: &Path, prefs: Prefs) -> Result<(Panel, bool), String> {
    let Some(dir) = entry.path.as_deref().filter(|p| p.is_dir()) else {
        return Err(format!("{} isn't on this PC.", entry.name));
    };
    // No build lookup: nothing here offers a build to pick.
    let panel = Panel::open_via(
        &entry.name,
        dir,
        entry.game.clone(),
        home,
        prefs,
        false,
        entry.via,
    );
    let enabled = matches!(entry.status, Status::Installed | Status::Manual);
    Ok((panel, enabled))
}

/// Whether an installed game is only partly set up, as its page would say.
pub fn partial(entry: &Entry, home: &Path, prefs: Prefs) -> bool {
    open(entry, home, prefs).is_ok_and(|(p, enabled)| enabled && p.missing().is_some())
}

/// The prefix the game's page shows, which is also the one a reset deletes.
pub fn shown_prefix(entry: &Entry, home: &Path) -> Option<PathBuf> {
    let (p, _) = open(entry, home, Prefs::default()).ok()?;
    p.facts.prefix.clone().filter(|d| d.is_dir())
}

/// The game's Wine prefix, for opening it. Resolved here so the window never
/// hands a path to the desktop.
pub fn prefix_of(home: &Path, own_db: Option<&Path>, key: &str) -> Result<PathBuf, String> {
    let entry = state::Scan::default().entry(home, own_db, key)?;
    let (p, _) = open(&entry, home, Prefs::default())?;
    p.facts
        .prefix
        .clone()
        .filter(|d| d.is_dir())
        .ok_or_else(|| {
            format!(
            "{} doesn't have a Wine prefix yet. Please launch the game at least once and close it.",
            p.name
        )
        })
}

#[cfg(test)]
pub fn status(
    home: &Path,
    own_db: Option<&Path>,
    prefs: Prefs,
    key: &str,
) -> Result<StatusDto, String> {
    let entry = state::Scan::default().entry(home, own_db, key)?;
    of(&entry, home, prefs, None)
}

/// The checks for a game the list showed.
pub fn of(
    entry: &Entry,
    home: &Path,
    prefs: Prefs,
    newest: Option<&crate::bulk::Newest>,
) -> Result<StatusDto, String> {
    let (p, enabled) = open(entry, home, prefs)?;
    let tilde = |d: &Path| eax_restore::library::tilde(d, home);
    let lines = p.status_lines();
    let installed = p.installed.as_ref().map_or_else(Vec::new, |i| {
        let named = |name: &str, v: &Option<String>| match v {
            Some(v) => format!("{name} {v}"),
            None => name.to_string(),
        };
        let openal = named("OpenAL Soft", &i.state.openal_version);
        match i.state.engine {
            Engine::Dsoal => vec![named("DSOAL", &i.state.dsoal_version), openal],
            Engine::OpenAlSoft => vec![openal],
        }
    });
    let unfinished = p.facts.via.clone().filter(|_| p.unfinished);
    // The card's "EAX is set up".
    let set_up = unfinished.is_none()
        && p.missing().is_none()
        && p.misplaced.is_none()
        && (enabled || !installed.is_empty());
    Ok(StatusDto {
        unfinished,
        misplaced: p.misplaced.is_some(),
        missing: p.missing(),
        gate: p.gate.map(|g| match g {
            Gate::NoPrefix => "no_prefix",
            Gate::LinuxBuild => "linux_build",
            Gate::NotRolledBack => "not_rolled_back",
        }),
        gate_lines: p.gate_lines().unwrap_or_default(),
        how_to: how_to(&p),
        cant_roll_back: cant_roll_back(&p),
        launch: (set_up || p.gate == Some(Gate::NoPrefix))
            .then(|| launch_url(&p.facts))
            .flatten(),
        exes: runnable(&p.facts.game_dir),
        on_rollback_build: p.game.as_ref().is_some_and(|g| {
            eax_restore::engine::prepare::on_rollback_build(
                g,
                p.facts.store,
                &p.facts.beta_branch,
                &p.facts.gog_build,
            ) == Some(true)
        }),
        problem: p.problem.clone(),
        blocked: p.blocked(),
        warnings: concerns(&p, &lines, Check::Warn),
        failures: concerns(&p, &lines, Check::Fail),
        checks: lines
            .into_iter()
            .map(|l| CheckDto {
                level: level(l.level),
                label: l.label.to_string(),
                value: l.value,
            })
            .collect(),
        enabled,
        installed,
        update: newest.filter(|n| p.update_wanted(n)).map(|n| {
            let dsoal = p
                .installed
                .as_ref()
                .is_some_and(|i| i.state.engine == eax_restore::engine::install::Engine::Dsoal);
            crate::bulk::builds_text(n.0.as_deref(), n.1.as_deref(), dsoal)
        }),
        folder: tilde(&p.facts.game_dir),
        prefix: p.facts.prefix.as_deref().map(tilde),
        identified: entry.path.as_deref().and_then(|d| identified(entry, d)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use std::fs;

    #[test]
    fn a_game_with_a_prefix_says_where_things_are() {
        let w = world();
        let s = status(&w.home, Some(&w.db), Prefs::default(), &w.key).unwrap();
        assert_eq!(s.gate, None);
        assert!(s.installed.is_empty() && !s.enabled);
        assert!(s.folder.starts_with('~'), "{}", s.folder);
        assert!(s.prefix.as_deref().is_some_and(|p| p.contains("424242")));
        assert!(!s.checks.is_empty());
    }

    #[test]
    fn a_game_with_older_builds_is_offered_the_newest() {
        let w = world();
        w.mark_installed();
        let ask = |n: Option<&crate::bulk::Newest>| {
            let entry = state::Scan::default()
                .entry(&w.home, Some(&w.db), &w.key)
                .unwrap();
            of(&entry, &w.home, Prefs::default(), n).unwrap().update
        };
        let newest: crate::bulk::Newest = (Some("r693".into()), Some("1.25.2".into()));
        assert_eq!(
            ask(Some(&newest)).as_deref(),
            Some("DSOAL r693 · OpenAL Soft 1.25.2")
        );
        assert_eq!(ask(None), None, "no lookup, no offer");
    }

    #[test]
    fn a_game_with_no_rollback_is_never_on_its_rollback_build() {
        let w = world();
        let s = status(&w.home, Some(&w.db), Prefs::default(), &w.key).unwrap();
        assert!(!s.on_rollback_build);
    }

    #[test]
    fn a_game_that_has_never_run_is_blocked() {
        let w = world();
        fs::remove_dir_all(w.prefix()).unwrap();
        let s = status(&w.home, Some(&w.db), Prefs::default(), &w.key).unwrap();
        assert_eq!(s.gate, Some("no_prefix"));
        assert!(s.blocked);
        assert!(!s.gate_lines.is_empty());
        assert!(
            s.launch
                .as_deref()
                .is_some_and(|u| u.starts_with("steam://rungameid/")),
            "{:?}",
            s.launch
        );
        assert_eq!(s.prefix, None);
        let err = prefix_of(&w.home, Some(&w.db), &w.key).unwrap_err();
        assert!(err.contains("doesn't have a Wine prefix yet"), "{err}");
    }

    #[test]
    fn an_irori_game_that_has_never_run_starts_from_iroris_link() {
        let db = crate::testing::DB.replace(
            r#""steam":{"id":424242}"#,
            r#""steam":{"id":424242},"gog":{"id":777}"#,
        );
        let w = crate::testing::world_with(&db);
        let game = w.home.join("Games/Irori/Delta");
        fs::create_dir_all(&game).unwrap();
        fs::copy(w.game_dir().join("game.exe"), game.join("delta.exe")).unwrap();
        let config = w.home.join(".config/irori");
        crate::testing::touch(
            &config.join("stores/gog/installed.json"),
            &format!(
                r#"{{"installed":[{{"appName":"777","install_path":"{}"}}]}}"#,
                game.display()
            ),
        );
        let lib =
            crate::state::library(&w.home, Some(&w.db), &w.tmp.path().join("p.json")).unwrap();
        let key = &lib
            .games
            .iter()
            .find(|g| g.via.as_deref() == Some("Irori"))
            .unwrap()
            .key;
        let s = status(&w.home, Some(&w.db), Prefs::default(), key).unwrap();
        assert_eq!(s.gate, Some("no_prefix"), "{:?}", s.gate_lines);
        assert_eq!(s.launch.as_deref(), Some("irori://launch/gog/777"));
    }

    #[test]
    fn a_linux_build_says_which_walkthrough_to_play() {
        for (steam, scene, value) in [
            (r#""id":424242"#, "steam_linux", ""),
            (
                r#""id":424242,"beta_branch":"old""#,
                "steam_linux_branch",
                "old",
            ),
        ] {
            let db = crate::testing::DB.replace(
                r#""steam":{"id":424242}"#,
                &format!(r#""steam":{{{steam}}}"#),
            );
            let w = crate::testing::world_with(&db);
            fs::remove_file(w.game_dir().join("game.exe")).unwrap();
            fs::write(w.game_dir().join("game.so"), b"\x7fELF\x02\x01\x01\0").unwrap();
            let s = status(&w.home, Some(&w.db), Prefs::default(), &w.key).unwrap();
            assert_eq!(s.gate, Some("linux_build"), "{:?}", s.gate_lines);
            let how = s.how_to.unwrap();
            assert_eq!((how.scene, how.value.as_str()), (scene, value));
        }
    }

    #[test]
    fn only_a_launcher_with_no_way_back_is_stuck() {
        let gog: eax_restore::db::Store = serde_json::from_str(
            r#"{"id":1,"rollback_steps_by_launcher":{"lutris":"Do this.","bottles":""}}"#,
        )
        .unwrap();
        assert_eq!(stuck_in("faugus", &gog), Some("Faugus"));
        assert_eq!(stuck_in("bottles", &gog), Some("Bottles"));
        assert_eq!(stuck_in("lutris", &gog), None, "it has steps of its own");
        assert_eq!(stuck_in("heroic", &gog), None);
    }

    #[test]
    fn the_prefix_to_open_is_found_from_the_key() {
        let w = world();
        let got = prefix_of(&w.home, Some(&w.db), &w.key).unwrap();
        assert!(got.starts_with(w.prefix()), "{got:?}");
    }

    #[test]
    fn settings_waiting_on_one_file_make_one_warning() {
        let w = world_with(
            r#"{"games":[{"id":"test-game","name":"Test Game","exe":"game.exe",
            "stores":{"steam":{"id":424242}},"eax":{"api":"directsound3d"},
            "game_config":{
              "files":{"a.ini":{"format":"ini","locations":["game_exe:a.ini"]}},
              "audio_settings":[{"title":"Enable EAX","verified":true,"changes":{"a.ini":{"A":{"b":"1"}}}}],
              "optional_settings":[{"title":"Fix textures","verified":true,"changes":{"a.ini":{"A":{"c":"1"}}}}]}}]}"#,
        );
        let s = status(&w.home, Some(&w.db), Prefs::default(), &w.key).unwrap();
        let config = Concern::Config {
            file: "a.ini".into(),
            settings: vec!["Enable EAX".into(), "Fix textures".into()],
        };
        assert!(s.warnings.contains(&config), "{:?}", s.warnings);
        assert!(!s
            .warnings
            .iter()
            .any(|c| matches!(c, Concern::Other { .. })));
    }

    #[test]
    fn every_real_exe_in_the_folder_can_be_the_running_game() {
        let w = world();
        for name in ["game-dx.EXE", "unins000.exe", "notes.txt"] {
            crate::testing::touch(&w.game_dir().join(name), "");
        }
        let mut got = status(&w.home, Some(&w.db), Prefs::default(), &w.key)
            .unwrap()
            .exes;
        got.sort();
        assert_eq!(got, ["game-dx.EXE", "game.exe"]);
    }

    #[test]
    fn an_installed_game_lists_what_it_has() {
        let w = world();
        w.mark_installed();
        let s = status(&w.home, Some(&w.db), Prefs::default(), &w.key).unwrap();
        assert_eq!(s.installed, ["DSOAL", "OpenAL Soft"]);
        assert!(s.enabled);
        // No button while the DLL override is missing.
        assert_eq!(s.launch, None);
        crate::testing::touch(
            &w.prefix().join("pfx/user.reg"),
            "[Software\\\\Wine\\\\DllOverrides]\n\"dsound\"=\"native,builtin\"\n",
        );
        let s = status(&w.home, Some(&w.db), Prefs::default(), &w.key).unwrap();
        assert_eq!(s.launch.as_deref(), Some("steam://rungameid/424242"));
    }

    fn retail(json: &str, store: Option<eax_restore::library::StoreKind>) -> Entry {
        let game: eax_restore::db::Game = serde_json::from_str(json).unwrap();
        let mut e = Entry::database_only(game);
        e.store = store;
        e
    }

    #[test]
    fn a_retail_copy_says_which_files_identified_it() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        fs::write(dir.join("Game.exe"), "x").unwrap();
        fs::create_dir(dir.join("Data")).unwrap();
        fs::write(dir.join("Data/core.pak"), "x").unwrap();

        let marked = retail(
            r#"{"id":"a","name":"A","exe":"game.exe","marker_files":["data/core.pak"]}"#,
            None,
        );
        let got = identified(&marked, dir).unwrap();
        assert_eq!(
            (got.by, got.files),
            ("markers", vec!["data/core.pak".to_string()])
        );

        let by_exe = retail(r#"{"id":"b","name":"B","exe":"game.exe"}"#, None);
        let got = identified(&by_exe, dir).unwrap();
        assert_eq!((got.by, got.files), ("exe", vec!["game.exe".to_string()]));

        let gone = retail(r#"{"id":"c","name":"C","exe":"other.exe"}"#, None);
        assert_eq!(identified(&gone, dir), None, "nothing to point at");
    }

    #[test]
    fn a_store_copy_is_found_by_its_store_id_so_it_says_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("game.exe"), "x").unwrap();
        let steam = retail(
            r#"{"id":"a","name":"A","exe":"game.exe"}"#,
            Some(eax_restore::library::StoreKind::Steam),
        );
        assert_eq!(identified(&steam, tmp.path()), None);
    }
}
