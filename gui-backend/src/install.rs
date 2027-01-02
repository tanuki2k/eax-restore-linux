//! The install page's sessions: one `Panel` per open game, held between the
//! window's calls so a choice made now is still there when the review asks
//! for the plan. The panel is `core`'s model, so the rows, the checks
//! and the plan come from the same code in both apps.

use crate::status::api_name;
use crate::{model, state};
use eax_restore::build_choice::BuildInfo;
use eax_restore::engine::detect::Api;
use eax_restore::engine::game_settings::{Category, Status};
use eax_restore::engine::launcher::changes::LogLevel;
use eax_restore::panel::{Check, Panel, RowKind};
use eax_restore::prefs::Prefs;
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// What a review has lined up to run once the player agrees.
pub enum Pending {
    Jobs(Vec<eax_restore::panel::Job>),
    Uninstall(eax_restore::panel::UninstallView),
}

/// An open install page: the panel, and the review the player is looking at.
pub struct Session {
    pub panel: Panel,
    pub pending: Option<Pending>,
    /// The last run's jobs, for Try again.
    pub last: Vec<eax_restore::panel::Job>,
}

pub type Sessions = Mutex<HashMap<String, Session>>;

const BUSY: &str = "The install page is busy. Try again in a moment.";
const NOT_OPEN: &str = "That page isn't open any more. Go back and open the game again.";

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct OptionDto {
    pub label: String,
    pub help: String,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct RowDto {
    /// The row's name, as `set_choice` takes it.
    pub kind: String,
    pub title: String,
    pub options: Vec<OptionDto>,
    pub chosen: usize,
    pub original: usize,
    /// The opening value came from this PC or the game's profile.
    pub detected: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct SectionDto {
    pub title: String,
    pub rows: Vec<RowDto>,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct CheckDto {
    /// "ok", "warn", "fail" or "unknown".
    pub level: &'static str,
    pub label: String,
    pub value: String,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct SettingRowDto {
    pub title: String,
    /// "audio" (needed for EAX) or "optional".
    pub category: &'static str,
    pub reason: String,
    pub follow_up: String,
    pub ticked: bool,
    pub tickable: bool,
    /// "offer", "already", "applied", "missing", "absent", "skip" or "invalid".
    pub status: &'static str,
}

pub use eax_restore::panel::ExtrasOn;

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct SetupDto {
    pub key: String,
    pub name: String,
    /// The launcher an install would set up.
    pub launcher: Option<String>,
    pub installed: bool,
    /// Why there's nothing to choose yet, in the engine's own words.
    pub gate: Option<Vec<String>>,
    /// Something wrong with the game's folder that stops the install.
    pub problem: Option<String>,
    /// There's nothing to review until what the checks found is fixed.
    pub stopped: bool,
    pub verdict: String,
    pub checks: Vec<CheckDto>,
    pub sections: Vec<SectionDto>,
    pub settings: Vec<SettingRowDto>,
    /// Whether the game's sound log is on, for a game that has the fix and a
    /// launcher to put the log in; None when there's no switch to show.
    pub sound_log: Option<bool>,
    /// The log has a Basic and a Full level for this game.
    pub sound_log_levels: bool,
    /// The level chosen, "basic" or "full".
    pub sound_log_level: &'static str,
    /// An installed game has changes to apply.
    pub changed: bool,
    /// A fresh install has a warning to show, so Review can't be skipped.
    pub caution: bool,
    /// What the game's files point to and what its profile says, when they differ.
    pub api_conflict: Option<(&'static str, &'static str)>,
    /// For an installed game.
    pub extras_on: Option<ExtrasOn>,
    /// The folder and prefix rows of the install's summary.
    pub paths: Vec<(String, String)>,
}

const KINDS: [(&str, RowKind); 13] = [
    ("engine", RowKind::Engine),
    ("dsoal_build", RowKind::DsoalBuild),
    ("openal_build", RowKind::OpenalBuild),
    ("speakers", RowKind::Speakers),
    ("profile", RowKind::Profile),
    ("override", RowKind::Override),
    ("vcrun", RowKind::Vcrun),
    ("arch", RowKind::Arch),
    ("com", RowKind::Com),
    ("limits", RowKind::Limits),
    ("eax_unified", RowKind::EaxUnified),
    ("direct_music", RowKind::DirectMusic),
    ("cpu_limit", RowKind::CpuLimit),
];

fn kind_name(k: RowKind) -> &'static str {
    KINDS.iter().find(|(_, x)| *x == k).map_or("", |(n, _)| n)
}

fn kind_from(name: &str) -> Option<RowKind> {
    KINDS.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
}

pub fn level(c: Check) -> &'static str {
    match c {
        Check::Ok => "ok",
        Check::Warn => "warn",
        Check::Fail => "fail",
        Check::Unknown => "unknown",
    }
}

fn fix_status(s: Status) -> &'static str {
    match s {
        Status::Offer => "offer",
        Status::Already => "already",
        Status::Applied => "applied",
        Status::Missing => "missing",
        Status::Absent => "absent",
        Status::Skip => "skip",
        Status::Invalid => "invalid",
    }
}

/// The panel as the window shows it. Takes the build lists once they've arrived.
fn setup(key: &str, p: &mut Panel) -> SetupDto {
    p.tick();
    SetupDto {
        key: key.to_string(),
        name: p.name.clone(),
        installed: p.installed.is_some(),
        launcher: p.facts.via.clone(),
        sound_log: p.has_sound_log_target().then_some(p.sound_log_want),
        sound_log_levels: p.has_sound_log_target() && p.sound_log_has_levels(),
        sound_log_level: match p.sound_log_level_staged() {
            LogLevel::Basic => "basic",
            LogLevel::Full => "full",
        },
        changed: p.installed.is_some() && p.has_changes(),
        caution: p.installed.is_none() && p.gate.is_none() && p.eax_caution_text().is_some(),
        api_conflict: p
            .facts
            .files_api
            .as_ref()
            .filter(|_| p.facts.api_disagrees())
            .map(|e| {
                (
                    api_name(e.api == Api::OpenAl),
                    api_name(p.facts.profile_api.as_deref() == Some("openal")),
                )
            }),
        extras_on: p.extras_on(),
        paths: p
            .plan()
            .summary(&p.home)
            .into_iter()
            .take_while(|(label, _)| label != "Architecture")
            .collect(),
        gate: p.gate_lines(),
        problem: p.problem.clone(),
        stopped: crate::review::stopped(p),
        verdict: p.preflight_verdict().to_string(),
        checks: p
            .status_lines()
            .into_iter()
            .map(|l| CheckDto {
                level: level(l.level),
                label: l.label.to_string(),
                value: l.value,
            })
            .collect(),
        sections: p
            .sections
            .iter()
            .map(|sec| SectionDto {
                title: sec.title.to_string(),
                rows: sec
                    .rows
                    .iter()
                    .map(|r| RowDto {
                        kind: kind_name(r.kind).to_string(),
                        title: r.title.to_string(),
                        options: r
                            .options
                            .iter()
                            .map(|o| OptionDto {
                                label: o.label.clone(),
                                help: o.help.clone(),
                            })
                            .collect(),
                        chosen: r.chosen,
                        original: r.original,
                        detected: r.detected,
                    })
                    .collect(),
            })
            .collect(),
        settings: p
            .fixes
            .iter()
            .map(|f| SettingRowDto {
                title: f.title.clone(),
                category: match f.category {
                    Category::Audio => "audio",
                    Category::Optional => "optional",
                },
                reason: f.reason.clone(),
                follow_up: f.follow_up.clone(),
                ticked: p.ticked.contains(&f.title),
                tickable: Panel::tickable(f),
                status: fix_status(f.status),
            })
            .collect(),
    }
}

/// Opens the install page for the game a card's key names, replacing any
/// page already open for it. `builds` are the build lists when the window has
/// them; without them the panel looks them up itself.
pub fn open_install(
    home: &Path,
    own_db: Option<&Path>,
    prefs: Prefs,
    builds: Option<&BuildInfo>,
    sessions: &Sessions,
    key: &str,
) -> Result<SetupDto, String> {
    let scan = state::Scan::default();
    open_install_from(&scan, home, own_db, prefs, builds, sessions, key)
}

/// `open_install` for a page that is waiting to draw: the game comes from the
/// last scan, which takes several times longer to redo than the rest of this.
pub fn open_install_from(
    scan: &state::Scan,
    home: &Path,
    own_db: Option<&Path>,
    prefs: Prefs,
    builds: Option<&BuildInfo>,
    sessions: &Sessions,
    key: &str,
) -> Result<SetupDto, String> {
    // A folder the player added by hand has no library entry to look up.
    if let Some(rest) = key.strip_prefix("folder:") {
        // `folder:<path>`, or `folder:<launcher>|<path>` when the player chose one.
        let (launcher, path) = match rest.split_once('|') {
            Some((l, p)) if !l.contains('/') => (Some(l), p),
            _ => (None, rest),
        };
        return match open_folder(home, own_db, prefs, builds, sessions, path, launcher)? {
            OpenedFolder::Unlisted(dto) => Ok(dto),
            OpenedFolder::Listed { .. } => {
                Err("That game is already in your library. Open it there.".to_string())
            }
            OpenedFolder::Choose { .. } => Err(
                "That folder is set up in more than one launcher. Add it again and pick one."
                    .to_string(),
            ),
        };
    }
    let entry = scan.entry(home, own_db, key)?;
    let Some(dir) = entry.path.as_deref().filter(|p| p.is_dir()) else {
        return Err(format!(
            "{} isn't on this PC, so there's nothing to install into.",
            entry.name
        ));
    };
    start(
        home,
        prefs,
        builds,
        sessions,
        key,
        &entry.name,
        dir,
        entry.game.clone(),
        entry.via,
    )
}

/// Opens the panel for a folder and keeps it as the session for `key`.
#[allow(clippy::too_many_arguments)]
fn start(
    home: &Path,
    prefs: Prefs,
    builds: Option<&BuildInfo>,
    sessions: &Sessions,
    key: &str,
    name: &str,
    dir: &Path,
    game: Option<eax_restore::db::Game>,
    launcher: Option<&str>,
) -> Result<SetupDto, String> {
    let mut panel = Panel::open_via(name, dir, game, home, prefs, builds.is_none(), launcher);
    if let Some(info) = builds {
        panel.set_build_info(info.clone());
    }
    let dto = setup(key, &mut panel);
    sessions.lock().map_err(|_| BUSY.to_string())?.insert(
        key.to_string(),
        Session {
            panel,
            pending: None,
            last: Vec::new(),
        },
    );
    Ok(dto)
}

/// A game the player added to a launcher that the Library doesn't list.
#[derive(Serialize)]
pub struct LauncherGameDto {
    pub name: String,
    pub launcher: String,
    /// The folder of its program, for `open_folder`.
    pub folder: String,
    pub icon: Option<String>,
}

pub fn launcher_games(
    home: &Path,
    own_db: Option<&Path>,
    prefs_file: &Path,
) -> Result<Vec<LauncherGameDto>, String> {
    let skipped = Prefs::load_from(prefs_file).skipped_sources;
    let listed: Vec<(Option<&str>, PathBuf)> = state::entries(home, own_db)?
        .iter()
        .filter_map(|e| Some((e.via, e.path.as_deref()?.canonicalize().ok()?)))
        .collect();
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (launcher, title, exe) in eax_restore::library::hand_added(home) {
        if skipped.contains(launcher) {
            continue;
        }
        let Some(dir) = exe.parent().and_then(|d| d.canonicalize().ok()) else {
            continue;
        };
        let in_library = listed
            .iter()
            .any(|(via, p)| *via == Some(launcher) && dir.starts_with(p));
        if in_library || !seen.insert((launcher, dir.clone())) {
            continue;
        }
        let name = if title.is_empty() {
            eax_restore::games::folder_name(&dir)
        } else {
            title
        };
        let stem = crate::artwork::name_stem(&name);
        let icon = crate::icons::exe_icon(home, &stem, &exe)
            .or_else(|| crate::heroic::heroic_picture(home, &dir))
            .map(|p| p.display().to_string());
        out.push(LauncherGameDto {
            name,
            launcher: launcher.to_string(),
            folder: dir.display().to_string(),
            icon,
        });
    }
    out.sort_by_key(|g| (g.name.to_lowercase(), g.launcher.clone()));
    Ok(out)
}

/// What a folder the player picked turned out to be.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
// Returned once per folder picked, so its size costs nothing.
#[allow(clippy::large_enum_variant)]
pub enum OpenedFolder {
    /// It belongs to a game the libraries already list: open that game's page.
    Listed { key: String },
    /// A game of its own, with its install page open under a `folder:` key.
    Unlisted(SetupDto),
    /// More than one launcher runs it: the player picks one, then it opens again.
    Choose { launchers: Vec<String> },
}

/// Opens any folder as a game. One a library already lists goes to that game;
/// the rest get a session keyed by the folder's full path, so two folders with
/// one name stay apart. A folder more than one launcher records comes back as
/// `Choose` until `launcher` says which, as the script asks.
pub fn open_folder(
    home: &Path,
    own_db: Option<&Path>,
    prefs: Prefs,
    builds: Option<&BuildInfo>,
    sessions: &Sessions,
    path: &str,
    launcher: Option<&str>,
) -> Result<OpenedFolder, String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("Choose the game's folder first.".to_string());
    }
    let given = Path::new(path);
    if !given.exists() {
        return Err("That folder isn't there.".to_string());
    }
    if !given.is_dir() {
        return Err("That's a file, not a folder.".to_string());
    }
    let dir = given
        .canonicalize()
        .map_err(|_| "That folder isn't there.".to_string())?;
    let known = eax_restore::library::launchers_of_dir(home, &dir);
    if launcher.is_none() && known.len() > 1 {
        return Ok(OpenedFolder::Choose {
            launchers: known.iter().map(|l| (*l).to_string()).collect(),
        });
    }
    if launcher.is_some_and(|l| !known.contains(&l)) {
        return Err("That launcher doesn't have this folder.".to_string());
    }
    let entries = state::entries(home, own_db)?;
    let listed = entries.iter().find(|e| {
        launcher.is_none_or(|l| e.via == Some(l))
            && e.path
                .as_deref()
                .and_then(|p| p.canonicalize().ok())
                .is_some_and(|p| dir == p || dir.starts_with(&p))
    });
    if let Some(e) = listed {
        return Ok(OpenedFolder::Listed {
            key: model::card(e, &BTreeSet::new(), None, None).key,
        });
    }
    let key = match launcher {
        Some(l) => format!("folder:{l}|{}", dir.display()),
        None => format!("folder:{}", dir.display()),
    };
    let name = eax_restore::games::folder_name(&dir);
    start(
        home, prefs, builds, sessions, &key, &name, &dir, None, launcher,
    )
    .map(OpenedFolder::Unlisted)
}

/// Runs `f` on the open session for `key`.
pub fn with_session<T>(
    sessions: &Sessions,
    key: &str,
    f: impl FnOnce(&mut Session) -> Result<T, String>,
) -> Result<T, String> {
    let mut all = sessions.lock().map_err(|_| BUSY.to_string())?;
    f(all.get_mut(key).ok_or(NOT_OPEN)?)
}

/// Runs `f` on the panel. Any change to the choices makes the review the
/// player was looking at out of date, so it's dropped.
fn with_panel<T>(
    sessions: &Sessions,
    key: &str,
    f: impl FnOnce(&mut Panel) -> Result<T, String>,
) -> Result<T, String> {
    with_session(sessions, key, |s| {
        s.pending = None;
        f(&mut s.panel)
    })
}

/// The open session's setup as it stands, for the review page to edit in
/// place. Unlike `open_install` it keeps the choices already made, and unlike
/// the setters it leaves a lined-up review alone.
pub fn current_setup(sessions: &Sessions, key: &str) -> Result<SetupDto, String> {
    with_session(sessions, key, |s| Ok(setup(key, &mut s.panel)))
}

pub fn set_choice(
    sessions: &Sessions,
    key: &str,
    row: &str,
    index: usize,
) -> Result<SetupDto, String> {
    with_panel(sessions, key, |p| {
        let kind = kind_from(row).ok_or("There's no choice with that name.")?;
        if !p.set_row(kind, index) {
            return Err("That choice isn't available.".to_string());
        }
        Ok(setup(key, p))
    })
}

pub fn set_sound_log(sessions: &Sessions, key: &str, on: bool) -> Result<SetupDto, String> {
    with_panel(sessions, key, |p| {
        if !p.set_sound_log(on) {
            return Err("This game has no launcher settings to hold the sound log.".to_string());
        }
        Ok(setup(key, p))
    })
}

pub fn set_sound_log_level(
    sessions: &Sessions,
    key: &str,
    level: &str,
) -> Result<SetupDto, String> {
    let level = match level {
        "basic" => LogLevel::Basic,
        "full" => LogLevel::Full,
        _ => return Err("That isn't a log level.".to_string()),
    };
    with_panel(sessions, key, |p| {
        if !p.set_sound_log_level(level) {
            return Err("This game has no launcher settings to hold the sound log.".to_string());
        }
        Ok(setup(key, p))
    })
}

pub fn set_tick(sessions: &Sessions, key: &str, title: &str, on: bool) -> Result<SetupDto, String> {
    with_panel(sessions, key, |p| {
        if !p.set_ticked(title, on) {
            return Err("That game setting can't be changed.".to_string());
        }
        Ok(setup(key, p))
    })
}

/// Reads the game again, after the player fixed what a check found.
pub fn check_again(sessions: &Sessions, key: &str) -> Result<SetupDto, String> {
    with_panel(sessions, key, |p| {
        p.reload();
        Ok(setup(key, p))
    })
}

pub fn close_install(sessions: &Sessions, key: &str) {
    if let Ok(mut all) = sessions.lock() {
        all.remove(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use eax_restore::engine::builds::{Build, Cache, Net};
    use eax_restore::engine::install::{self, Engine, InstallHost, Vcrun};
    use eax_restore::engine::launcher::target::{Launcher, Target};
    use eax_restore::engine::manifest::Companion;
    use eax_restore::engine::uninstall::{self, RegistryWork, UninstallHost};
    use eax_restore::panel::Job;
    use std::collections::BTreeSet;
    use std::fs;

    fn row<'a>(s: &'a SetupDto, kind: &str) -> &'a RowDto {
        s.sections
            .iter()
            .flat_map(|sec| &sec.rows)
            .find(|r| r.kind == kind)
            .unwrap_or_else(|| panic!("no {kind} row"))
    }

    fn folder(w: &World, name: &str) -> std::path::PathBuf {
        let dir = w.tmp.path().join("elsewhere").join(name);
        touch(&dir.join("game.exe"), "MZ");
        dir
    }

    fn open_dir(w: &World, path: &str, ss: &Sessions) -> Result<OpenedFolder, String> {
        open_folder(
            &w.home,
            Some(&w.db),
            Prefs::default(),
            offline(),
            ss,
            path,
            None,
        )
    }

    #[test]
    fn a_folder_nobody_lists_opens_as_a_game_of_its_own() {
        let w = world();
        let dir = folder(&w, "My Cool Game");
        let ss = sessions();
        let OpenedFolder::Unlisted(dto) = open_dir(&w, dir.to_str().unwrap(), &ss).unwrap() else {
            panic!("should be unlisted");
        };
        assert_eq!(dto.name, "My Cool Game");
        assert!(dto.key.starts_with("folder:"), "{}", dto.key);
        // Its session is open, so the setup page's choices work on it.
        assert!(set_choice(&ss, &dto.key, "speakers", 0).is_ok());
    }

    #[test]
    fn a_listed_games_folder_opens_that_game() {
        let w = world();
        let got = open_dir(&w, w.game_dir().to_str().unwrap(), &sessions()).unwrap();
        assert!(matches!(got, OpenedFolder::Listed { key } if key == w.key));
    }

    #[test]
    fn a_blank_missing_or_file_path_is_a_sentence() {
        let w = world();
        let ss = sessions();
        assert_eq!(
            open_dir(&w, "   ", &ss).err().as_deref(),
            Some("Choose the game's folder first.")
        );
        let gone = w.tmp.path().join("nope");
        assert_eq!(
            open_dir(&w, gone.to_str().unwrap(), &ss).err().as_deref(),
            Some("That folder isn't there.")
        );
        let file = w.tmp.path().join("a.txt");
        touch(&file, "x");
        assert_eq!(
            open_dir(&w, file.to_str().unwrap(), &ss).err().as_deref(),
            Some("That's a file, not a folder.")
        );
    }

    #[test]
    fn every_hand_added_game_is_offered_and_opens_through_its_launcher() {
        let w = world();
        let exe = |name: &str| {
            let exe = w.home.join("Games").join(name).join("unknown.exe");
            touch(&exe, "MZ");
            exe.display().to_string()
        };
        touch(
            &w.home.join(".config/heroic/sideload_apps/library.json"),
            &serde_json::json!({"games": [{"app_name": "h1", "title": "From Heroic",
                "install": {"executable": exe("h"), "platform": "windows"},
                "folder_name": w.home.join("Games/h")}]})
            .to_string(),
        );
        touch(
            &w.home.join(".config/irori/stores/sideload/library.json"),
            &serde_json::json!({"apps": [{"app_name": "i1", "title": "From Irori",
                "platform": "windows", "executable": exe("i")}]})
            .to_string(),
        );
        touch(
            &w.home.join(".config/faugus-launcher/games.json"),
            &serde_json::json!([{"gameid": "f1", "title": "From Faugus", "path": exe("f"),
                "prefix": w.home.join("Faugus/f1")}])
            .to_string(),
        );
        std::fs::create_dir_all(w.home.join(".local/share/Steam/steamapps")).unwrap();
        let mut vdf =
            b"\0shortcuts\0\x000\0\x02appid\0\x0d\x00\x80\xdc\x01AppName\0From Steam\0\x01Exe\0"
                .to_vec();
        vdf.extend(exe("s").bytes());
        vdf.extend(b"\0\x08\x08\x08");
        let file = w
            .home
            .join(".local/share/Steam/userdata/1/config/shortcuts.vdf");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, vdf).unwrap();

        let prefs = w.tmp.path().join("gui.json");
        let games = launcher_games(&w.home, Some(&w.db), &prefs).unwrap();
        let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(
            names,
            ["From Faugus", "From Heroic", "From Irori", "From Steam"]
        );
        for g in &games {
            let got = open_folder(
                &w.home,
                Some(&w.db),
                Prefs::default(),
                offline(),
                &sessions(),
                &g.folder,
                Some(&g.launcher),
            );
            assert!(
                matches!(got, Ok(OpenedFolder::Unlisted(_))),
                "{}: {:?}",
                g.name,
                got.err()
            );
        }
        // A launcher switched off in Settings offers nothing.
        touch(&prefs, r#"{"skipped_sources": ["Faugus"]}"#);
        let games = launcher_games(&w.home, Some(&w.db), &prefs).unwrap();
        assert!(games.iter().all(|g| g.launcher != "Faugus"));
    }

    #[test]
    fn a_folder_key_reopens_the_folders_page() {
        let w = world();
        let dir = folder(&w, "Reopen Me");
        let key = format!("folder:{}", dir.canonicalize().unwrap().display());
        let ss = sessions();
        let dto =
            open_install(&w.home, Some(&w.db), Prefs::default(), offline(), &ss, &key).unwrap();
        assert_eq!(
            (dto.name.as_str(), dto.key.as_str()),
            ("Reopen Me", key.as_str())
        );
        // A folder that has since become a listed game says so instead of opening a copy.
        let listed = format!("folder:{}", w.game_dir().canonicalize().unwrap().display());
        let err = open_install(
            &w.home,
            Some(&w.db),
            Prefs::default(),
            offline(),
            &ss,
            &listed,
        )
        .unwrap_err();
        assert!(err.contains("library"), "{err}");
    }

    #[test]
    fn two_folders_with_one_name_get_two_sessions() {
        let w = world();
        let (a, b) = (folder(&w, "Same"), w.tmp.path().join("other/Same"));
        touch(&b.join("game.exe"), "MZ");
        let ss = sessions();
        let key = |p: &std::path::Path| match open_dir(&w, p.to_str().unwrap(), &ss).unwrap() {
            OpenedFolder::Unlisted(d) => d.key,
            OpenedFolder::Listed { key } => key,
            OpenedFolder::Choose { .. } => panic!("no launcher records these"),
        };
        assert_ne!(key(&a), key(&b));
    }

    #[test]
    fn a_folder_two_launchers_record_asks_which_then_opens_through_it() {
        let w = world();
        let dir = folder(&w, "Both");
        // Heroic and Lutris both record it.
        touch(
            &w.home.join(".config/heroic/gog_store/installed.json"),
            &format!(
                r#"{{"installed":[{{"appName":"7","install_path":"{}"}}]}}"#,
                dir.display()
            ),
        );
        touch(
            &w.home.join(".local/share/lutris/games/both-1.yml"),
            &format!("game:\n  exe: {}\n", dir.join("game.exe").display()),
        );
        let ss = sessions();
        let path = dir.to_str().unwrap();
        let OpenedFolder::Choose { launchers } = open_dir(&w, path, &ss).unwrap() else {
            panic!("should ask which");
        };
        assert_eq!(launchers, ["Heroic", "Lutris"]);
        let open = |l| {
            open_folder(
                &w.home,
                Some(&w.db),
                Prefs::default(),
                offline(),
                &ss,
                path,
                l,
            )
        };
        // The library lists the Lutris copy, so the choice opens that row's page.
        let OpenedFolder::Listed { key } = open(Some("Lutris")).unwrap() else {
            panic!("should open the Lutris copy");
        };
        assert!(key.ends_with("|Lutris"), "{key}");
        assert!(open(Some("Faugus")).is_err());
    }

    #[test]
    fn opening_gives_the_rows_checks_and_a_verdict() {
        let w = world();
        let (home, db, key) = (w.home.clone(), w.db.clone(), w.key.clone());
        let s = open_install(
            &home,
            Some(&db),
            Prefs::default(),
            offline(),
            &sessions(),
            &key,
        )
        .unwrap();
        assert_eq!(s.name, "Test Game");
        assert!(!s.installed && s.gate.is_none());
        assert!(!s.verdict.is_empty());
        assert!(!s.checks.is_empty());
        let kinds: Vec<_> = s
            .sections
            .iter()
            .flat_map(|sec| sec.rows.iter().map(|r| r.kind.as_str()))
            .collect();
        assert!(
            kinds.contains(&"engine") && kinds.contains(&"speakers"),
            "{kinds:?}"
        );
        let sp = row(&s, "speakers");
        assert!(sp.options.len() > 3 && sp.chosen < sp.options.len());
    }

    #[test]
    fn files_that_disagree_with_the_profile_are_reported() {
        let w = world();
        let open = || {
            open_install(
                &w.home,
                Some(&w.db),
                Prefs::default(),
                offline(),
                &sessions(),
                &w.key,
            )
            .unwrap()
            .api_conflict
        };
        crate::testing::touch(&w.game_dir().join("game.exe"), "MZ dsound.dll");
        assert_eq!(open(), None);
        crate::testing::touch(&w.game_dir().join("game.exe"), "MZ OpenAL32.dll");
        assert_eq!(open(), Some(("OpenAL", "DirectSound3D")));
    }

    #[test]
    fn a_game_with_no_prefix_has_a_gate_and_says_why() {
        let w = world();
        let (home, db, key) = (w.home.clone(), w.db.clone(), w.key.clone());
        fs::remove_dir_all(home.join(".local/share/Steam/steamapps/compatdata/424242")).unwrap();
        let s = open_install(
            &home,
            Some(&db),
            Prefs::default(),
            offline(),
            &sessions(),
            &key,
        )
        .unwrap();
        let why = s.gate.expect("a gate").join(" ");
        assert!(why.contains("Wine prefix"), "{why}");
    }

    #[test]
    fn setting_a_choice_changes_the_stored_plan() {
        let w = world();
        let (home, db, key) = (w.home.clone(), w.db.clone(), w.key.clone());
        let ss = sessions();
        let before =
            open_install(&home, Some(&db), Prefs::default(), offline(), &ss, &key).unwrap();
        let after = set_choice(&ss, &key, "speakers", 2).unwrap();
        assert_eq!(row(&after, "speakers").chosen, 2);
        assert_ne!(row(&before, "speakers").chosen, 2);
        let speakers = ss.lock().unwrap()[&key].panel.plan().speakers;
        let default = ss.lock().unwrap()[&key].panel.facts.default_plan().speakers;
        assert_ne!(speakers, default);
    }

    #[test]
    fn the_current_setup_keeps_the_choices_already_made() {
        let w = world();
        let (home, db, key) = (w.home.clone(), w.db.clone(), w.key.clone());
        let ss = sessions();
        open_install(&home, Some(&db), Prefs::default(), offline(), &ss, &key).unwrap();
        set_choice(&ss, &key, "speakers", 2).unwrap();
        assert_eq!(
            row(&current_setup(&ss, &key).unwrap(), "speakers").chosen,
            2
        );
        assert!(current_setup(&ss, "nothing open").is_err());
    }

    #[test]
    fn an_unknown_row_or_option_is_an_error_not_a_panic() {
        let w = world();
        let (home, db, key) = (w.home.clone(), w.db.clone(), w.key.clone());
        let ss = sessions();
        open_install(&home, Some(&db), Prefs::default(), offline(), &ss, &key).unwrap();
        assert!(set_choice(&ss, &key, "colour", 0).is_err());
        assert!(set_choice(&ss, &key, "speakers", 999).is_err());
        assert!(set_choice(&ss, "nothing open|", "speakers", 0).is_err());
    }

    #[test]
    fn a_log_level_picked_before_the_switch_is_kept() {
        let w = world();
        let (home, db, key) = (w.home.clone(), w.db.clone(), w.key.clone());
        let ss = sessions();
        open_install(&home, Some(&db), Prefs::default(), offline(), &ss, &key).unwrap();
        // The test game has no launcher of its own to hold the log.
        ss.lock()
            .unwrap()
            .get_mut(&key)
            .unwrap()
            .panel
            .facts
            .launcher = Some(Target {
            launcher: Launcher::Heroic,
            file: w.tmp.path().join("1.json"),
            id: "1".into(),
        });
        let picked = set_sound_log_level(&ss, &key, "full").unwrap();
        assert_eq!(picked.sound_log, Some(false), "a level doesn't turn it on");
        assert!(picked.sound_log_levels);
        assert_eq!(picked.sound_log_level, "full");
        let on = set_sound_log(&ss, &key, true).unwrap();
        assert_eq!(on.sound_log_level, "full");
    }

    #[test]
    fn an_unknown_game_setting_is_an_error() {
        let w = world();
        let (home, db, key) = (w.home.clone(), w.db.clone(), w.key.clone());
        let ss = sessions();
        open_install(&home, Some(&db), Prefs::default(), offline(), &ss, &key).unwrap();
        assert!(set_tick(&ss, &key, "No such setting", true).is_err());
    }

    #[test]
    fn a_game_whose_folder_has_gone_is_a_readable_error() {
        let w = world();
        let (home, db, key) = (w.home.clone(), w.db.clone(), w.key.clone());
        fs::remove_dir_all(home.join(".local/share/Steam/steamapps/common/Test Game")).unwrap();
        let err = open_install(
            &home,
            Some(&db),
            Prefs::default(),
            offline(),
            &sessions(),
            &key,
        )
        .unwrap_err();
        assert!(err.contains("isn't in your library any more"), "{err}");
    }

    #[test]
    fn a_database_game_that_isnt_here_cant_be_opened() {
        let w = world();
        let (t, home) = (&w.tmp, w.home.clone());
        let db = t.path().join("two.json");
        touch(
            &db,
            r#"{"games":[{"id":"test-game","name":"Test Game","exe":"game.exe",
                "stores":{"steam":{"id":424242}}},
                {"id":"other","name":"Other Game","exe":"o.exe"}]}"#,
        );
        let lib = crate::state::library(&home, Some(&db), &t.path().join("p.json")).unwrap();
        let other = lib.games.iter().find(|g| g.name == "Other Game").unwrap();
        let err = open_install(
            &home,
            Some(&db),
            Prefs::default(),
            offline(),
            &sessions(),
            &other.key,
        )
        .unwrap_err();
        assert!(err.contains("isn't on this PC"), "{err}");
    }

    #[test]
    fn opening_twice_starts_again_from_the_defaults() {
        let w = world();
        let (home, db, key) = (w.home.clone(), w.db.clone(), w.key.clone());
        let ss = sessions();
        open_install(&home, Some(&db), Prefs::default(), offline(), &ss, &key).unwrap();
        set_choice(&ss, &key, "speakers", 2).unwrap();
        let again = open_install(&home, Some(&db), Prefs::default(), offline(), &ss, &key).unwrap();
        assert_ne!(row(&again, "speakers").chosen, 2);
        assert_eq!(ss.lock().unwrap().len(), 1);
    }

    #[test]
    fn closing_drops_the_session() {
        let w = world();
        let (home, db, key) = (w.home.clone(), w.db.clone(), w.key.clone());
        let ss = sessions();
        open_install(&home, Some(&db), Prefs::default(), offline(), &ss, &key).unwrap();
        close_install(&ss, &key);
        assert!(ss.lock().unwrap().is_empty());
    }

    #[test]
    fn check_again_reads_the_game_again() {
        let w = world();
        let (home, db, key) = (w.home.clone(), w.db.clone(), w.key.clone());
        let ss = sessions();
        let prefix = home.join(".local/share/Steam/steamapps/compatdata/424242");
        let moved = home.join("prefix-away");
        fs::rename(&prefix, &moved).unwrap();
        assert!(
            open_install(&home, Some(&db), Prefs::default(), offline(), &ss, &key)
                .unwrap()
                .gate
                .is_some()
        );
        fs::rename(&moved, &prefix).unwrap();
        assert!(check_again(&ss, &key).unwrap().gate.is_none());
    }

    /// One folder, side-loaded into Heroic and added to Steam: a card for each.
    fn two_launchers() -> (crate::testing::World, std::path::PathBuf) {
        let w = world_with(
            r#"{"games":[{"id":"both","name":"Both","exe":"game.exe",
                "marker_files":["game.exe"],"eax":{"api":"directsound3d"},"non_store":{}}]}"#,
        );
        let dir = folder(&w, "Both");
        let pfx = w.home.join("Games/Heroic/Prefixes/Both");
        std::fs::create_dir_all(pfx.join("drive_c/windows/syswow64")).unwrap();
        touch(
            &w.home.join(".config/heroic/sideload_apps/library.json"),
            &serde_json::json!({"games": [{"app_name": "h1", "title": "Both",
                "install": {"executable": dir.join("game.exe"), "platform": "windows"},
                "folder_name": dir}]})
            .to_string(),
        );
        touch(
            &w.home.join(".config/heroic/GamesConfig/h1.json"),
            &format!(
                "{{\n  \"h1\": {{\n    \"winePrefix\": \"{}\"\n  }}\n}}\n",
                pfx.display()
            ),
        );
        // The shortcut's appid is the four bytes below, 3699376141.
        std::fs::create_dir_all(
            w.home
                .join(".local/share/Steam/steamapps/compatdata/3699376141/pfx/drive_c"),
        )
        .unwrap();
        let mut vdf =
            b"\0shortcuts\0\x000\0\x02appid\0\x0d\x00\x80\xdc\x01AppName\0Both\0\x01Exe\0".to_vec();
        vdf.extend(dir.join("game.exe").display().to_string().bytes());
        vdf.extend(b"\0\x08\x08\x08");
        let file = w
            .home
            .join(".local/share/Steam/userdata/1/config/shortcuts.vdf");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, vdf).unwrap();
        (w, dir)
    }

    fn card_key(w: &crate::testing::World, via: &str) -> String {
        state::entries(&w.home, Some(&w.db))
            .unwrap()
            .iter()
            .map(|e| model::card(e, &BTreeSet::new(), None, None))
            .find(|c| c.via.as_deref() == Some(via))
            .unwrap_or_else(|| panic!("no {via} card"))
            .key
    }

    fn launcher_of_session(ss: &Sessions, key: &str) -> Option<Launcher> {
        with_session(ss, key, |s| {
            Ok(s.panel.facts.launcher.as_ref().map(|t| t.launcher))
        })
        .unwrap()
    }

    #[test]
    fn each_card_of_a_game_in_two_launchers_stays_with_its_launcher() {
        let (w, _) = two_launchers();
        let ss = sessions();
        for (via, launcher) in [("Heroic", Launcher::Heroic), ("Steam", Launcher::Steam)] {
            let key = card_key(&w, via);
            open_install(&w.home, Some(&w.db), Prefs::default(), offline(), &ss, &key).unwrap();
            assert_eq!(launcher_of_session(&ss, &key), Some(launcher), "opened");
            check_again(&ss, &key).unwrap();
            assert_eq!(
                launcher_of_session(&ss, &key),
                Some(launcher),
                "checked again"
            );
        }
    }

    #[test]
    fn a_second_launcher_is_not_set_up_by_the_firsts_install() {
        let (w, dir) = two_launchers();
        let steam = w
            .home
            .join(".local/share/Steam/steamapps/compatdata/3699376141/pfx");
        let dll = steam.join("drive_c/windows/syswow64/dsound.dll");
        touch(&dll, "DSOAL");
        touch(
            &dir.join(eax_restore::engine::manifest::FILE_NAME),
            &format!(
                "{}\n{}/dsound.dll\n{}\nLAUNCHER:steam\tf\t1\t__ABSENT__\tx\n",
                eax_restore::engine::manifest::HEADER,
                dir.display(),
                dll.display()
            ),
        );
        let ss = sessions();
        for (via, installed) in [("Steam", true), ("Heroic", false)] {
            let key = card_key(&w, via);
            let dto =
                open_install(&w.home, Some(&w.db), Prefs::default(), offline(), &ss, &key).unwrap();
            assert_eq!(dto.installed, installed, "{via}");
            assert_eq!(dto.launcher.as_deref(), Some(via));
            let row = state::entries(&w.home, Some(&w.db)).unwrap();
            let row = row.iter().find(|e| e.via == Some(via)).unwrap();
            assert_eq!(
                row.status == eax_restore::games::Status::Installed,
                installed,
                "{via} in the library"
            );
            let status =
                crate::status::status(&w.home, Some(&w.db), Prefs::default(), &key).unwrap();
            assert_eq!(
                status.unfinished.as_deref(),
                (!installed).then_some(via),
                "{via}"
            );
            // Either card can still take the shared files out, and says what that does.
            let un = crate::review::review_uninstall(&ss, &key, &w.home).unwrap();
            assert_eq!(un.also_in, ["Steam", "Heroic"], "{via}");
        }
    }

    #[test]
    fn a_folder_in_two_launchers_is_not_set_up_unless_one_is_named() {
        let (w, dir) = two_launchers();
        let mut panel = Panel::open_via("Both", &dir, None, &w.home, Prefs::default(), false, None);
        assert_eq!(
            panel.problem.as_deref(),
            Some("Both is set up in Steam and Heroic, so start the install from the card for the launcher you play it in.")
        );
        // A guess is never remembered: reading it again still refuses.
        panel.reload();
        assert_eq!(
            panel.problem.as_deref(),
            Some("Both is set up in Steam and Heroic, so start the install from the card for the launcher you play it in.")
        );
    }

    struct Quiet;
    impl eax_restore::engine::apply::Host for Quiet {
        fn game_running(&mut self) -> bool {
            false
        }
        fn registry_quiet(&mut self) -> bool {
            true
        }
    }
    struct Offline;
    impl Net for Offline {
        fn reachable(&mut self) -> bool {
            false
        }
        fn get(&mut self, _: &str) -> String {
            String::new()
        }
        fn location(&mut self, _: &str) -> String {
            String::new()
        }
        fn download(&mut self, _: &str, _: &std::path::Path) -> bool {
            false
        }
    }
    impl InstallHost for Quiet {
        fn launcher_closed(&mut self, _: &Target) -> bool {
            true
        }
        fn net(&mut self) -> &mut dyn Net {
            Box::leak(Box::new(Offline))
        }
    }
    impl UninstallHost for Quiet {
        fn launcher_closed(&mut self, _: &Target) -> bool {
            true
        }
        fn remove_registry(&mut self, _: &RegistryWork) -> bool {
            true
        }
        fn remove_vcrun(&mut self) {}
        fn remove_eax_unified(&mut self) -> bool {
            true
        }
        fn clean_companion(&mut self, _: &Companion, _: bool) {}
    }

    #[test]
    fn installing_through_the_second_launcher_sets_it_up_and_uninstalling_clears_both() {
        let (w, dir) = two_launchers();
        let cache = Cache::new(&w.home);
        touch(
            &cache.dsoal_build("r693").join("DSOAL/Win32/dsound.dll"),
            "DSOAL",
        );
        touch(
            &cache.openal_build("1.25.2").join("bin/Win32/soft_oal.dll"),
            "OpenAL Soft",
        );
        let ss = sessions();
        let manifest = dir.join(eax_restore::engine::manifest::FILE_NAME);
        let record = || std::fs::read_to_string(&manifest).unwrap_or_default();
        let heroic = w.home.join(".config/heroic/GamesConfig/h1.json");
        let shortcuts = w
            .home
            .join(".local/share/Steam/userdata/1/config/shortcuts.vdf");
        let steam_override =
            || String::from_utf8_lossy(&std::fs::read(&shortcuts).unwrap()).contains("dsound=n,b");
        let heroic_override = || {
            std::fs::read_to_string(&heroic)
                .unwrap()
                .contains("dsound=n,b")
        };
        // Through Steam first, then through Heroic over the top.
        for via in ["Steam", "Heroic"] {
            let key = card_key(&w, via);
            open_install(&w.home, Some(&w.db), Prefs::default(), offline(), &ss, &key).unwrap();
            let mut plan = with_session(&ss, &key, |s| Ok(s.panel.plan())).unwrap();
            plan.engine = Engine::Dsoal;
            plan.arch = 32;
            plan.vcrun = Vcrun::Skip;
            plan.dsoal_build = Build::Exact("r693".into());
            plan.openal_build = Build::Exact("1.25.2".into());
            if let Some(p) = &mut plan.prefix {
                p.runner = None;
            }
            let installer = eax_restore::engine::eax_unified::Installer::for_branch("main");
            let r = install::execute(&plan, &cache, &installer, &mut Quiet);
            assert!(r.failures.is_empty(), "{via}: {:?}", r.failures);
        }
        assert!(record().contains("LAUNCHER:steam"), "{}", record());
        assert!(record().contains("LAUNCHER:heroic"), "{}", record());
        assert!(steam_override() && heroic_override());

        let key = card_key(&w, "Heroic");
        open_install(&w.home, Some(&w.db), Prefs::default(), offline(), &ss, &key).unwrap();
        let job = with_session(&ss, &key, |s| Ok(s.panel.uninstall_view().unwrap().job())).unwrap();
        let Job::Uninstall { survey, choices } = job else {
            panic!("not an uninstall job");
        };
        uninstall::execute(&survey, &choices, &mut Quiet, "now");
        assert!(!dir.join("dsound.dll").exists());
        assert!(!steam_override() && !heroic_override());
    }
}
