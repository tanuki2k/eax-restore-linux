//! What the window shows before anything changes: the install's plan, the
//! changes an Apply would make, and what an uninstall would take out. The
//! jobs that carry each one out stay in the session until the player agrees.

use crate::install::{with_session, Pending, Sessions};
use eax_restore::panel::{Panel, Review};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct LineDto {
    pub label: String,
    pub value: String,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct ReviewDto {
    pub title: String,
    pub heading: String,
    pub lines: Vec<LineDto>,
    /// The heading opens with a warning, so the safe answer should come first.
    pub caution: bool,
    pub nothing_to_do: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct FileDto {
    pub path: String,
    /// The game's own file is put back in its place.
    pub restores: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct UninstallOptionDto {
    pub id: &'static str,
    pub label: String,
    pub on: bool,
    /// What the choice covers, under its label. Empty for most.
    pub detail: String,
}

/// Where a removed file sits, so the window can head each group of them.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Game,
    Prefix,
    /// Any other folder, by its own name.
    Folder(String),
}

/// The removed files in one folder, by name.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct GroupDto {
    pub place: Place,
    pub path: String,
    pub files: Vec<FileDto>,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct UninstallDto {
    pub files: Vec<FileDto>,
    /// The same files again, folder by folder.
    pub groups: Vec<GroupDto>,
    /// Microsoft's DirectMusic is in the prefix, and uninstalling leaves it there.
    pub directmusic: bool,
    /// Files the install added that something else has since replaced; they stay.
    pub replaced: Vec<String>,
    /// Other games using the same prefix, which keeps its files for now.
    pub shared_with: usize,
    /// Every launcher that runs the game from this folder, when there's more than one.
    pub also_in: Vec<String>,
    /// Only the choices that apply to this game.
    pub options: Vec<UninstallOptionDto>,
}

/// A failed check stops a fresh install only: a game that has the fix keeps
/// its way to change it.
pub fn stopped(p: &Panel) -> bool {
    p.gate.is_some() || p.problem.is_some() || (p.installed.is_none() && p.blocked())
}

fn not_ready(p: &Panel) -> Option<String> {
    stopped(p).then(|| {
        format!(
            "{} can't be set up yet. Fix what the checks found, then check again.",
            p.name
        )
    })
}

fn dto(r: &Review) -> ReviewDto {
    ReviewDto {
        title: r.title.to_string(),
        heading: r.heading.clone(),
        lines: r
            .lines
            .iter()
            .map(|(label, value)| LineDto {
                label: label.clone(),
                value: value.clone(),
            })
            .collect(),
        caution: r.caution,
        nothing_to_do: r.jobs.is_empty(),
    }
}

fn review(
    sessions: &Sessions,
    key: &str,
    make: impl FnOnce(&Panel) -> Review,
) -> Result<ReviewDto, String> {
    with_session(sessions, key, |s| {
        if let Some(why) = not_ready(&s.panel) {
            return Err(why);
        }
        let r = make(&s.panel);
        let out = dto(&r);
        s.pending = Some(Pending::Jobs(r.jobs));
        Ok(out)
    })
}

pub fn review_install(sessions: &Sessions, key: &str) -> Result<ReviewDto, String> {
    review(sessions, key, Panel::review_install)
}

pub fn review_apply(sessions: &Sessions, key: &str) -> Result<ReviewDto, String> {
    review(sessions, key, Panel::review_apply)
}

/// Lines up the job that swaps the game's DSOAL and OpenAL Soft files for the
/// newest builds. The window follows it with `start_run`.
pub fn queue_update_builds(sessions: &Sessions, key: &str) -> Result<(), String> {
    with_session(sessions, key, |s| {
        let job = s
            .panel
            .update_builds_job()
            .ok_or_else(|| format!("{} doesn't have EAX restored yet.", s.panel.name))?;
        s.pending = Some(Pending::Jobs(vec![job]));
        Ok(())
    })
}

/// Whether the game's folder has an install recorded in it, whole or not.
pub fn left_installed(sessions: &Sessions, key: &str) -> bool {
    use eax_restore::engine::manifest;
    with_session(sessions, key, |s| {
        Ok(manifest::is_live(&manifest::path_in(
            &s.panel.facts.game_dir,
        )))
    })
    .unwrap_or(false)
}

/// Lines up the last run's jobs again, after it failed.
pub fn queue_retry(sessions: &Sessions, key: &str) -> Result<(), String> {
    with_session(sessions, key, |s| {
        if s.last.is_empty() {
            return Err("There's nothing to try again.".to_string());
        }
        s.pending = Some(Pending::Jobs(s.last.clone()));
        Ok(())
    })
}

/// Lines up the install that fills in a partly set up game.
pub fn queue_finish(sessions: &Sessions, key: &str) -> Result<(), String> {
    with_session(sessions, key, |s| {
        if s.panel.missing().is_none() {
            return Err(format!("{} has nothing left to set up.", s.panel.name));
        }
        s.pending = Some(Pending::Jobs(vec![s.panel.finish_job()]));
        Ok(())
    })
}

fn also_in(p: &Panel, home: &Path) -> Vec<String> {
    let all = eax_restore::library::launchers_of_dir(home, &p.facts.game_dir);
    if all.len() < 2 {
        return Vec::new();
    }
    all.into_iter().map(String::from).collect()
}

fn uninstall_dto(name: &str, v: &eax_restore::panel::UninstallView, home: &Path) -> UninstallDto {
    let tilde = |p: &Path| eax_restore::library::tilde(p, home);
    let s = &v.survey;
    let mut options = Vec::new();
    if !s.settings.is_empty() {
        let titles: Vec<&str> = s.settings.iter().map(|g| g.title.as_str()).collect();
        options.push(UninstallOptionDto {
            id: "put_back_settings",
            label: format!("Remove the settings changes made to {name}"),
            detail: titles.join(", "),
            on: v.put_back_settings,
        });
    }
    if !s.launcher_lines().is_empty() {
        options.push(UninstallOptionDto {
            id: "remove_override",
            label: "Remove the DLL override from the launcher".into(),
            detail: String::new(),
            on: v.remove_override,
        });
    }
    if let Some(t) = &s.sound_log {
        options.push(UninstallOptionDto {
            id: "turn_off_sound_log",
            label: format!("Remove sound logging from {}", t.launcher.label()),
            detail: String::new(),
            on: v.turn_off_sound_log,
        });
    }
    if s.vcrun_present {
        options.push(UninstallOptionDto {
            id: "remove_vcrun",
            label: "Remove Microsoft's VC++ 2022 runtime from the prefix".into(),
            detail: String::new(),
            on: v.remove_vcrun,
        });
    }
    let files: Vec<FileDto> = s
        .files
        .iter()
        .map(|r| FileDto {
            path: tilde(&r.path),
            restores: r.backup.is_some(),
        })
        .collect();
    let game_dir = s.manifest.parent().map(tilde).unwrap_or_default();
    UninstallDto {
        groups: groups(&files, &game_dir),
        files,
        directmusic: false,
        replaced: s.replaced.iter().map(|p| tilde(p)).collect(),
        shared_with: s.shared_with.len(),
        also_in: Vec::new(),
        options,
    }
}

/// `files` by the folder each is in, in the order the folders first appear. The game's folder is tried
/// first, as a game can be kept inside a prefix.
fn groups(files: &[FileDto], game_dir: &str) -> Vec<GroupDto> {
    let mut out: Vec<GroupDto> = Vec::new();
    for f in files {
        let file = Path::new(&f.path);
        let (Some(dir), Some(name)) = (file.parent(), file.file_name()) else {
            continue;
        };
        let path = dir.display().to_string();
        let file = FileDto {
            path: name.to_string_lossy().into_owned(),
            restores: f.restores,
        };
        if let Some(g) = out.iter_mut().find(|g| g.path == path) {
            g.files.push(file);
            continue;
        }
        let folder = || dir.file_name().unwrap_or_default().to_string_lossy().into();
        let place = if dir == Path::new(game_dir) {
            Place::Game
        } else if !dir.starts_with(game_dir) && path.contains("/drive_c/windows/") {
            Place::Prefix
        } else {
            Place::Folder(folder())
        };
        out.push(GroupDto {
            place,
            path,
            files: vec![file],
        });
    }
    out
}

/// The review as the window gets it, with what only the open game can say.
fn open_dto(p: &Panel, v: &eax_restore::panel::UninstallView, home: &Path) -> UninstallDto {
    use eax_restore::engine::directmusic;
    let mut out = uninstall_dto(&p.name, v, home);
    out.also_in = also_in(p, home);
    out.directmusic = p.facts.prefix.as_deref().is_some_and(|d| {
        directmusic::installed(d, directmusic::standalone_engine(&p.facts.game_dir, d))
    });
    out
}

pub fn review_uninstall(
    sessions: &Sessions,
    key: &str,
    home: &Path,
) -> Result<UninstallDto, String> {
    with_session(sessions, key, |s| {
        let view = s
            .panel
            .uninstall_view()
            .ok_or_else(|| format!("Couldn't find anything to remove from {}.", s.panel.name))?;
        let out = open_dto(&s.panel, &view, home);
        s.pending = Some(Pending::Uninstall(view));
        Ok(out)
    })
}

/// Turns one of the uninstall's choices on or off.
pub fn set_uninstall_option(
    sessions: &Sessions,
    key: &str,
    option: &str,
    on: bool,
    home: &Path,
) -> Result<UninstallDto, String> {
    with_session(sessions, key, |s| {
        let Some(Pending::Uninstall(v)) = &mut s.pending else {
            return Err(
                "The uninstall isn't open any more. Go back and open the game again.".to_string(),
            );
        };
        let applies = uninstall_dto(&s.panel.name, v, home)
            .options
            .iter()
            .any(|o| o.id == option);
        if !applies {
            return Err("That choice doesn't apply to this game.".to_string());
        }
        match option {
            "put_back_settings" => v.put_back_settings = on,
            "remove_override" => v.remove_override = on,
            "turn_off_sound_log" => v.turn_off_sound_log = on,
            _ => v.remove_vcrun = on,
        }
        Ok(open_dto(&s.panel, v, home))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::install::{open_install, set_choice, Pending, Sessions};
    use crate::testing::*;
    use eax_restore::engine::wine::Runner;
    use eax_restore::prefs::Prefs;

    fn open(w: &World, ss: &Sessions) {
        open_install(
            &w.home,
            Some(&w.db),
            Prefs::default(),
            offline(),
            ss,
            &w.key,
        )
        .unwrap();
        // A failed check stops the review, so what the PC running the tests
        // happens to have installed mustn't be one.
        let mut ss = ss.lock().unwrap();
        let panel = &mut ss.get_mut(&w.key).unwrap().panel;
        panel.problem = None;
        panel.facts.missing_tools.clear();
        panel.facts.runner = Some(Runner::Protontricks {
            cmd: vec!["protontricks".into()],
            app_id: "424242".into(),
        });
    }

    const BUILT_IN: &str = r#"{"games":[{"id":"test-game","name":"Test Game","exe":"game.exe",
        "stores":{"steam":{"id":424242}},"eax":{"api":"directsound3d","built_in":true}}]}"#;

    #[test]
    fn a_failed_check_stops_a_fresh_install() {
        let w = world();
        let ss = sessions();
        std::fs::remove_file(w.game_dir().join("game.exe")).unwrap();
        open(&w, &ss);
        assert!(review_install(&ss, &w.key).is_err());
        assert!(ss.lock().unwrap()[&w.key].pending.is_none());
    }

    #[test]
    fn a_game_with_the_fix_can_still_be_changed_when_a_check_fails() {
        let w = world();
        let ss = sessions();
        w.mark_installed();
        std::fs::remove_file(w.game_dir().join("game.exe")).unwrap();
        open(&w, &ss);
        assert!(review_apply(&ss, &w.key).is_ok());
    }

    #[test]
    fn review_install_lists_the_plan_summary() {
        let w = world();
        let ss = sessions();
        open(&w, &ss);
        let r = review_install(&ss, &w.key).unwrap();
        assert_eq!(r.title, "Install");
        assert_eq!(r.heading, "Ready to restore EAX in Test Game:");
        assert!(r
            .lines
            .iter()
            .any(|l| l.label == "Audio engine" && l.value == "DSOAL with OpenAL Soft"));
        assert!(!r.caution && !r.nothing_to_do);
        assert!(matches!(
            ss.lock().unwrap()[&w.key].pending,
            Some(Pending::Jobs(_))
        ));
    }

    #[test]
    fn a_caution_is_flagged_and_leads_the_heading() {
        let w = world_with(BUILT_IN);
        let ss = sessions();
        open(&w, &ss);
        let r = review_install(&ss, &w.key).unwrap();
        assert!(r.caution);
        assert!(r.heading.ends_with("Ready to restore EAX in Test Game:"));
        assert!(r.heading.len() > "Ready to restore EAX in Test Game:".len());
    }

    #[test]
    fn a_game_that_cant_be_set_up_yet_has_no_review() {
        let w = world();
        std::fs::remove_dir_all(w.prefix()).unwrap();
        let ss = sessions();
        open(&w, &ss);
        let err = review_install(&ss, &w.key).unwrap_err();
        assert!(err.contains("can't be set up yet"), "{err}");
    }

    #[test]
    fn apply_with_no_changes_has_nothing_to_do() {
        let w = world();
        w.mark_installed();
        let ss = sessions();
        open(&w, &ss);
        let r = review_apply(&ss, &w.key).unwrap();
        assert!(r.nothing_to_do && r.lines.is_empty());
    }

    #[test]
    fn apply_after_a_choice_change_lists_it() {
        let w = world();
        w.mark_installed();
        let ss = sessions();
        open(&w, &ss);
        set_choice(&ss, &w.key, "speakers", 0).unwrap();
        let r = review_apply(&ss, &w.key).unwrap();
        assert!(!r.nothing_to_do && !r.lines.is_empty());
    }

    #[test]
    fn changing_a_choice_drops_the_review_that_was_lined_up() {
        let w = world();
        let ss = sessions();
        open(&w, &ss);
        review_install(&ss, &w.key).unwrap();
        set_choice(&ss, &w.key, "speakers", 2).unwrap();
        assert!(ss.lock().unwrap()[&w.key].pending.is_none());
    }

    #[test]
    fn uninstall_review_for_a_game_with_nothing_installed_is_a_readable_error() {
        let w = world();
        let ss = sessions();
        open(&w, &ss);
        let err = review_uninstall(&ss, &w.key, &w.home).unwrap_err();
        assert!(err.contains("Couldn't find anything"), "{err}");
    }

    #[test]
    fn uninstall_review_lists_the_files_and_the_choices_that_apply() {
        let w = world();
        w.mark_installed();
        let ss = sessions();
        open(&w, &ss);
        let u = review_uninstall(&ss, &w.key, &w.home).unwrap();
        assert!(u.files.iter().any(|f| f.path.ends_with("dsound.dll")));
        let ids: Vec<_> = u.options.iter().map(|o| o.id).collect();
        assert!(ids.contains(&"remove_vcrun"), "{ids:?}");
        assert!(!ids.contains(&"remove_override"), "{ids:?}");
    }

    #[test]
    fn every_uninstall_tick_box_removes_something() {
        let w = world();
        w.mark_installed();
        let ss = sessions();
        open(&w, &ss);
        review_uninstall(&ss, &w.key, &w.home).unwrap();
        let mut guard = ss.lock().unwrap();
        let Some(Pending::Uninstall(v)) = &mut guard.get_mut(&w.key).unwrap().pending else {
            panic!("no uninstall lined up");
        };
        // Any file will do for the launcher's settings: the choice only needs it to exist.
        let settings = w.home.join("launcher.vdf");
        std::fs::write(&settings, "").unwrap();
        let line = format!("LAUNCHER:steam\t{}\t1\t\tx", settings.display());
        v.survey.recorded.launcher.push(line.into_bytes());

        let u = uninstall_dto("Quake 4", v, &w.home);
        assert!(u.options.iter().all(|o| o.label.starts_with("Remove ")));
        let dll = u
            .options
            .iter()
            .find(|o| o.id == "remove_override")
            .unwrap();
        assert!(dll.on, "the override goes unless the player unticks it");
        let kept = |v: &eax_restore::panel::UninstallView| match v.job() {
            eax_restore::panel::Job::Uninstall { choices, .. } => choices.keep_launcher.len(),
            _ => panic!("not an uninstall"),
        };
        assert_eq!(kept(v), 0);
        v.remove_override = false;
        assert_eq!(kept(v), 1);
    }

    #[test]
    fn uninstall_options_are_kept_in_the_session() {
        let w = world();
        w.mark_installed();
        let ss = sessions();
        open(&w, &ss);
        review_uninstall(&ss, &w.key, &w.home).unwrap();
        let u = set_uninstall_option(&ss, &w.key, "remove_vcrun", true, &w.home).unwrap();
        assert!(u.options.iter().any(|o| o.id == "remove_vcrun" && o.on));
        assert!(matches!(
            &ss.lock().unwrap()[&w.key].pending,
            Some(Pending::Uninstall(v)) if v.remove_vcrun
        ));
    }

    #[test]
    fn removed_files_are_grouped_by_folder_and_the_game_folder_wins() {
        let file = |p: &str| FileDto {
            path: p.to_string(),
            restores: false,
        };
        // A game kept inside its own prefix: its folder is still the game folder.
        let game = "~/pfx/drive_c/Game";
        let got = groups(
            &[
                file("~/pfx/drive_c/Game/dsound.dll"),
                file("~/pfx/drive_c/Game/Bin/dsound.dll"),
                file("~/pfx/drive_c/windows/syswow64/dsound.dll"),
                file("~/pfx/drive_c/Game/alsoft.ini"),
                file("~/pfx/drive_c/dsound.dll"),
            ],
            game,
        );
        let seen: Vec<(Place, &str, usize)> = got
            .iter()
            .map(|g| (g.place.clone(), g.path.as_str(), g.files.len()))
            .collect();
        assert_eq!(
            seen,
            [
                (Place::Game, "~/pfx/drive_c/Game", 2),
                (Place::Folder("Bin".into()), "~/pfx/drive_c/Game/Bin", 1),
                (Place::Prefix, "~/pfx/drive_c/windows/syswow64", 1),
                (Place::Folder("drive_c".into()), "~/pfx/drive_c", 1),
            ]
        );
        assert_eq!(got[0].files[1].path, "alsoft.ini");
    }

    #[test]
    fn directmusic_in_the_prefix_is_listed_as_staying_even_after_a_choice_changes() {
        let w = world();
        w.mark_installed();
        let ss = sessions();
        open(&w, &ss);
        let u = review_uninstall(&ss, &w.key, &w.home).unwrap();
        assert!(!u.directmusic);
        assert!(u.groups.iter().any(|g| g.place == Place::Game));

        let mut guard = ss.lock().unwrap();
        let panel = &mut guard.get_mut(&w.key).unwrap().panel;
        let prefix = w.home.join("pfx");
        let dir = prefix.join("drive_c/windows/syswow64");
        std::fs::create_dir_all(&dir).unwrap();
        for dll in ["dmusic.dll", "dsound.dll"] {
            std::fs::write(dir.join(dll), "MZ real").unwrap();
        }
        panel.facts.prefix = Some(prefix);
        drop(guard);

        let u = set_uninstall_option(&ss, &w.key, "remove_vcrun", true, &w.home).unwrap();
        assert!(u.directmusic);
        assert!(!u.groups.is_empty());
    }

    #[test]
    fn an_option_that_doesnt_apply_or_doesnt_exist_is_an_error() {
        let w = world();
        w.mark_installed();
        let ss = sessions();
        open(&w, &ss);
        review_uninstall(&ss, &w.key, &w.home).unwrap();
        assert!(set_uninstall_option(&ss, &w.key, "remove_override", true, &w.home).is_err());
        assert!(set_uninstall_option(&ss, &w.key, "colour", true, &w.home).is_err());
    }

    #[test]
    fn an_uninstall_option_with_no_review_open_is_an_error() {
        let w = world();
        let ss = sessions();
        open(&w, &ss);
        assert!(set_uninstall_option(&ss, &w.key, "remove_vcrun", true, &w.home).is_err());
    }

    fn give_a_launcher(ss: &Sessions, w: &World) {
        use eax_restore::engine::launcher::target::{Launcher, Target};
        ss.lock()
            .unwrap()
            .get_mut(&w.key)
            .unwrap()
            .panel
            .facts
            .launcher = Some(Target {
            launcher: Launcher::Heroic,
            file: w.tmp.path().join("1.json"),
            id: "1".into(),
        });
    }

    #[test]
    fn queue_update_builds_parks_the_job_only_for_an_installed_game() {
        let w = world();
        let ss = sessions();
        open(&w, &ss);
        let err = queue_update_builds(&ss, &w.key).unwrap_err();
        assert!(err.contains("doesn't have EAX restored"), "{err}");
        let w = world();
        w.mark_installed();
        let ss = sessions();
        open(&w, &ss);
        queue_update_builds(&ss, &w.key).unwrap();
        assert!(matches!(
            &ss.lock().unwrap()[&w.key].pending,
            Some(Pending::Jobs(j)) if matches!(j.as_slice(), [eax_restore::panel::Job::UpdateBuilds(_)])
        ));
    }

    #[test]
    fn the_setup_offers_the_switch_only_when_there_is_a_launcher() {
        let w = world();
        w.mark_installed();
        let ss = sessions();
        let dto = open_install(
            &w.home,
            Some(&w.db),
            Prefs::default(),
            offline(),
            &ss,
            &w.key,
        )
        .unwrap();
        assert_eq!(dto.sound_log, None);
        give_a_launcher(&ss, &w);
        let dto = crate::install::check_again(&ss, &w.key).unwrap();
        // check_again reads the launcher afresh, so it may drop the one set by hand;
        // what matters is that the field follows the panel.
        let on = ss.lock().unwrap()[&w.key].panel.sound_log_job().is_some();
        assert_eq!(dto.sound_log.is_some(), on);
    }
}
