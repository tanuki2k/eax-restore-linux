//! The install page's sessions: one `Panel` per open game, held between the
//! window's calls so a choice made now is still there when the review asks
//! for the plan. The panel is the TUI's own model, so the rows, the checks
//! and the plan come from the same code in both apps.

use crate::{model, state};
use eax_restore::build_choice::BuildInfo;
use eax_restore::engine::game_settings::{Category, Status};
use eax_restore::panel::{Check, Panel, RowKind};
use eax_restore::prefs::Prefs;
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::Mutex;

pub type Sessions = Mutex<HashMap<String, Panel>>;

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

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct SetupDto {
    pub key: String,
    pub name: String,
    pub installed: bool,
    /// Why there's nothing to choose yet, in the engine's own words.
    pub gate: Option<Vec<String>>,
    /// Something wrong with the game's folder that stops the install.
    pub problem: Option<String>,
    pub verdict: String,
    pub checks: Vec<CheckDto>,
    pub sections: Vec<SectionDto>,
    pub settings: Vec<SettingRowDto>,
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

fn level(c: Check) -> &'static str {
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
        gate: p.gate_lines(),
        problem: p.problem.clone(),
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
    let entries = state::entries(home, own_db)?;
    let entry = entries
        .iter()
        .find(|e| model::card(e, &BTreeSet::new(), None).key == key)
        .ok_or(
            "That game isn't in your library any more. Go back to the library and pick another.",
        )?;
    let Some(dir) = entry.path.as_deref().filter(|p| p.is_dir()) else {
        return Err(format!(
            "{} isn't on this PC, so there's nothing to install into.",
            entry.name
        ));
    };
    let mut panel = Panel::open_with(
        &entry.name,
        dir,
        entry.game.clone(),
        home,
        prefs,
        builds.is_none(),
    );
    if let Some(info) = builds {
        panel.set_build_info(info.clone());
    }
    let dto = setup(key, &mut panel);
    sessions
        .lock()
        .map_err(|_| BUSY.to_string())?
        .insert(key.to_string(), panel);
    Ok(dto)
}

fn with_panel<T>(
    sessions: &Sessions,
    key: &str,
    f: impl FnOnce(&mut Panel) -> Result<T, String>,
) -> Result<T, String> {
    let mut all = sessions.lock().map_err(|_| BUSY.to_string())?;
    let panel = all.get_mut(key).ok_or(NOT_OPEN)?;
    f(panel)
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
    use std::fs;
    use std::path::{Path, PathBuf};

    const DB: &str = r#"{"games":[{"id":"test-game","name":"Test Game","released":"2000-01-01",
        "exe":"game.exe","stores":{"steam":{"id":424242}},"eax":{"api":"directsound3d"}}]}"#;

    fn touch(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// A Steam game with a prefix, as the TUI's own panel tests build one.
    fn world() -> (tempfile::TempDir, PathBuf, PathBuf, String) {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let steam = home.join(".local/share/Steam/steamapps");
        touch(
            &steam.join("appmanifest_424242.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"424242\"\n\t\"name\"\t\t\"Test Game\"\n\t\"installdir\"\t\t\"Test Game\"\n}\n",
        );
        touch(
            &steam.join("libraryfolders.vdf"),
            &format!(
                "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
                steam.parent().unwrap().display()
            ),
        );
        fs::create_dir_all(steam.join("compatdata/424242/pfx/drive_c/windows/syswow64")).unwrap();
        let game = steam.join("common/Test Game");
        fs::create_dir_all(&game).unwrap();
        let exe = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/pe32.exe");
        fs::copy(exe, game.join("game.exe")).unwrap();
        let db = tmp.path().join("db.json");
        touch(&db, DB);
        let lib = crate::state::library(&home, Some(&db), &tmp.path().join("p.json")).unwrap();
        let key = lib.games[0].key.clone();
        (tmp, home, db, key)
    }

    /// Build lists already in hand, so nothing asks GitHub.
    fn offline() -> Option<&'static BuildInfo> {
        static INFO: std::sync::OnceLock<BuildInfo> = std::sync::OnceLock::new();
        Some(INFO.get_or_init(BuildInfo::default))
    }

    fn sessions() -> Sessions {
        Sessions::default()
    }

    fn row<'a>(s: &'a SetupDto, kind: &str) -> &'a RowDto {
        s.sections
            .iter()
            .flat_map(|sec| &sec.rows)
            .find(|r| r.kind == kind)
            .unwrap_or_else(|| panic!("no {kind} row"))
    }

    #[test]
    fn opening_gives_the_rows_checks_and_a_verdict() {
        let (_t, home, db, key) = world();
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
    fn a_game_with_no_prefix_has_a_gate_and_says_why() {
        let (_t, home, db, key) = world();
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
        let (_t, home, db, key) = world();
        let ss = sessions();
        let before =
            open_install(&home, Some(&db), Prefs::default(), offline(), &ss, &key).unwrap();
        let after = set_choice(&ss, &key, "speakers", 2).unwrap();
        assert_eq!(row(&after, "speakers").chosen, 2);
        assert_ne!(row(&before, "speakers").chosen, 2);
        let speakers = ss.lock().unwrap()[&key].plan().speakers;
        let default = ss.lock().unwrap()[&key].facts.default_plan().speakers;
        assert_ne!(speakers, default);
    }

    #[test]
    fn an_unknown_row_or_option_is_an_error_not_a_panic() {
        let (_t, home, db, key) = world();
        let ss = sessions();
        open_install(&home, Some(&db), Prefs::default(), offline(), &ss, &key).unwrap();
        assert!(set_choice(&ss, &key, "colour", 0).is_err());
        assert!(set_choice(&ss, &key, "speakers", 999).is_err());
        assert!(set_choice(&ss, "nothing open|", "speakers", 0).is_err());
    }

    #[test]
    fn an_unknown_game_setting_is_an_error() {
        let (_t, home, db, key) = world();
        let ss = sessions();
        open_install(&home, Some(&db), Prefs::default(), offline(), &ss, &key).unwrap();
        assert!(set_tick(&ss, &key, "No such setting", true).is_err());
    }

    #[test]
    fn a_game_whose_folder_has_gone_is_a_readable_error() {
        let (_t, home, db, key) = world();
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
        let (t, home, _db, _key) = world();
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
        let (_t, home, db, key) = world();
        let ss = sessions();
        open_install(&home, Some(&db), Prefs::default(), offline(), &ss, &key).unwrap();
        set_choice(&ss, &key, "speakers", 2).unwrap();
        let again = open_install(&home, Some(&db), Prefs::default(), offline(), &ss, &key).unwrap();
        assert_ne!(row(&again, "speakers").chosen, 2);
        assert_eq!(ss.lock().unwrap().len(), 1);
    }

    #[test]
    fn closing_drops_the_session() {
        let (_t, home, db, key) = world();
        let ss = sessions();
        open_install(&home, Some(&db), Prefs::default(), offline(), &ss, &key).unwrap();
        close_install(&ss, &key);
        assert!(ss.lock().unwrap().is_empty());
    }

    #[test]
    fn check_again_reads_the_game_again() {
        let (_t, home, db, key) = world();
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
}
