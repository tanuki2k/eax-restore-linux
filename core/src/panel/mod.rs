//! The game panel: everything for one game. Its status, every choice an
//! install takes, its own settings, then one action, which runs inside the
//! program showing it (`run`). State only: the window draws it and sets it
//! with `set_row` and `set_ticked`.

pub mod run;
#[cfg(test)]
mod testing;

use crate::db::Game;
use crate::engine::apply::RevertGroup;
use crate::engine::game_settings::{Category, Fix, Purpose, Status};
use crate::engine::identify::Store;
use crate::engine::install::{Engine, Override, Plan, Vcrun};
use crate::engine::installed::{Installed, OverrideKind};
use crate::engine::launcher::changes::{self, LogLevel};
use crate::engine::launcher::target::Launcher;
use crate::engine::ops;
use crate::engine::prepare::{self, EaxCaution, Facts};
use crate::engine::speakers::{Layout, Listening, Speakers};
use crate::engine::uninstall::{self, Choices, Location, Surveyed};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

/// One value a row can take, and a sentence about it.
#[derive(Debug, Clone)]
pub struct Opt {
    pub label: String,
    pub help: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Engine,
    DsoalBuild,
    OpenalBuild,
    Speakers,
    /// The profile's alsoft.ini values.
    Profile,
    Override,
    Vcrun,
    Arch,
    Com,
    Limits,
    EaxUnified,
    DirectMusic,
    CpuLimit,
}

#[derive(Debug, Clone)]
pub struct Row {
    pub kind: RowKind,
    pub title: &'static str,
    pub options: Vec<Opt>,
    pub chosen: usize,
    /// What it was when the panel opened: the installed choice, or the default.
    pub original: usize,
    /// The opening value came from this PC or the game's profile, not a
    /// default; shown as "(detected)" until it's changed.
    pub detected: bool,
    /// A key per option, for rows whose options can change while the page
    /// is open (the build lists); empty for the others.
    pub keys: Vec<String>,
}

/// One numbered box of choices, in the order the script asks them.
#[derive(Debug, Clone)]
pub struct Section {
    pub title: &'static str,
    pub rows: Vec<Row>,
}

impl Row {
    fn new(kind: RowKind, title: &'static str, options: Vec<(&str, &str)>, chosen: usize) -> Self {
        Row {
            kind,
            title,
            options: options
                .into_iter()
                .map(|(l, h)| Opt {
                    label: l.into(),
                    help: h.into(),
                })
                .collect(),
            chosen,
            original: chosen,
            detected: false,
            keys: Vec::new(),
        }
    }
    fn detected(mut self, yes: bool) -> Self {
        self.detected = yes;
        self
    }
    pub fn value(&self) -> &str {
        &self.options[self.chosen].label
    }
    fn changed(&self) -> bool {
        self.chosen != self.original
    }
}

/// The speaker setups the panel offers, in its order.
pub fn speaker_choices() -> Vec<(&'static str, &'static str, Speakers)> {
    vec![
        (
            "Headphones, with 3D positioning",
            "Sounds come from all around you, including above and below.",
            Speakers::stereo(Listening::Headphones, true),
        ),
        (
            "Headphones",
            "Plain stereo for headphones.",
            Speakers::stereo(Listening::Headphones, false),
        ),
        (
            "Stereo speakers",
            "Two speakers in front of you.",
            Speakers::stereo(Listening::Speakers, false),
        ),
        (
            "Headphones or speakers, automatic",
            "The sound engine works out which of the two you're listening on.",
            Speakers::stereo(Listening::Auto, true),
        ),
        (
            "Pro Logic surround sound",
            "Stereo that a receiver or soundbar decodes into surround.",
            Speakers::matrix(),
        ),
        (
            "4.0 surround sound",
            "Front left and right, rear left and right.",
            Speakers::surround(Layout::Quad),
        ),
        (
            "5.1 surround sound",
            "Front left, centre and right, two surrounds and a subwoofer.",
            Speakers::surround(Layout::Surround51),
        ),
        (
            "6.1 surround sound",
            "5.1 plus a rear centre speaker.",
            Speakers::surround(Layout::Surround61),
        ),
        (
            "7.1 surround sound",
            "5.1 plus rear left and right speakers.",
            Speakers::surround(Layout::Surround71),
        ),
    ]
}

/// The panel's name for a speaker setup, or the engine's for one it doesn't offer.
pub fn speakers_label(s: &Speakers) -> String {
    speaker_choices()
        .into_iter()
        .find(|(_, _, x)| x == s)
        .map_or_else(|| s.label(), |(l, _, _)| l.to_string())
}

/// A job for the worker.
#[derive(Debug, Clone)]
pub enum Job {
    /// An install or reinstall; then put back the settings unticked.
    Install {
        plan: Box<Plan>,
        revert: Vec<RevertGroup>,
        /// Every audio setting is on, so the game's own EAX switch needs no
        /// step at the end.
        audio_done: bool,
    },
    /// The DSOAL and OpenAL Soft files swapped for the newest builds on a game
    /// that has the fix, and nothing else.
    UpdateBuilds(Box<Plan>),
    /// The VC++ runtime on its own, on a game that has the fix.
    Vcrun(Box<Plan>),
    /// The VC++ runtime taken out on its own.
    VcrunRemove(Box<Plan>),
    /// EAX Unified on its own, on a game that has the fix.
    EaxUnified(Box<Plan>),
    /// DirectMusic on its own, into any game with a prefix.
    DirectMusic(Engine),
    Speakers(Speakers),
    Settings {
        revert: Vec<RevertGroup>,
        plan: Vec<crate::engine::game_settings::PlanRow>,
    },
    SoundLog(Option<LogLevel>),
    Uninstall {
        survey: Box<uninstall::Survey>,
        choices: Box<Choices>,
    },
}

/// What a front end shows before Install or Apply changes anything.
#[derive(Debug, Clone)]
pub struct Review {
    /// "Install" or "Apply changes".
    pub title: &'static str,
    /// The line above the list; after a caution it starts with that.
    pub heading: String,
    pub lines: Vec<(String, String)>,
    /// The heading starts with a warning, so the safe answer should come first.
    pub caution: bool,
    pub jobs: Vec<Job>,
}

/// The uninstall screen's choices.
#[derive(Debug, Clone)]
pub struct UninstallView {
    pub survey: Box<uninstall::Survey>,
    pub put_back_settings: bool,
    pub remove_override: bool,
    pub turn_off_sound_log: bool,
    pub remove_vcrun: bool,
}

impl UninstallView {
    /// The job Uninstall runs for these choices.
    pub fn job(&self) -> Job {
        let u = self;
        let choices = Choices {
            remove: u.survey.files.iter().map(|f| f.path.clone()).collect(),
            keep_launcher: if u.remove_override {
                Vec::new()
            } else {
                u.survey.launcher_lines()
            },
            keep_sound_log: !u.turn_off_sound_log,
            registry_without_manifest: false,
            remove_vcrun: u.remove_vcrun,
            companion_vcrun: if u.remove_vcrun {
                u.survey
                    .recorded
                    .companions
                    .iter()
                    .map(|c| c.app_id.clone())
                    .collect()
            } else {
                Vec::new()
            },
            revert: if u.put_back_settings {
                u.survey.settings.clone()
            } else {
                Vec::new()
            },
        };
        Job::Uninstall {
            survey: u.survey.clone(),
            choices: Box::new(choices),
        }
    }
}

/// How long the question about closing a launcher waits before it answers
/// Yes, as the script's does.
pub const COUNTDOWN: std::time::Duration = std::time::Duration::from_secs(25);

/// Why the page has nothing to choose: the game hasn't made its Wine prefix
/// yet, or it's installed as its Linux version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    NoPrefix,
    LinuxBuild,
    /// On a build an update took EAX out of, which the store says isn't the
    /// rolled-back one.
    NotRolledBack,
}

/// [`Panel::extras_on`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ExtrasOn {
    pub profile_values: bool,
    pub eax_unified: bool,
    pub directmusic: bool,
}

pub struct Panel {
    pub name: String,
    pub facts: Facts,
    pub game: Option<Game>,
    pub installed: Option<Installed>,
    /// An uninstall undid restoring EAX but the player kept part of it (the
    /// DLL override, or game settings): shown as not installed, with
    /// Uninstall still there to take the rest out.
    pub kept: Option<Installed>,
    /// The files are in the game's folder, but this launcher isn't set up to
    /// load them: another one's install put them there.
    pub unfinished: bool,
    /// A Linux build or a missing prefix: there's nothing to choose yet.
    pub problem: Option<String>,
    /// The folder the game runs from, when the install is in one above it
    /// (made before the profile named the exe).
    pub misplaced: Option<String>,
    /// The page has nothing to choose yet, so the window says why
    /// instead of it.
    pub gate: Option<Gate>,
    pub sections: Vec<Section>,
    /// Audio settings first, then optional ones, as the page lists them.
    pub fixes: Vec<Fix>,
    pub ticked: HashSet<String>,
    pub ticked_before: HashSet<String>,
    pub sound_log_on: bool,
    /// The level the launcher has the log at; None when it's off.
    pub sound_log_level: Option<LogLevel>,
    /// What the player has the sound-log switch at on the game's page; it only
    /// changes the launcher when the changes are applied.
    pub sound_log_want: bool,
    /// The level the player has chosen for it; only used where there are two.
    pub sound_log_level_want: LogLevel,
    /// The player's home folder, for showing paths with ~.
    pub home: PathBuf,
    untested: bool,
    /// The player's defaults for a new install, from the settings screen.
    pub prefs: crate::prefs::Prefs,
    /// The build lists and the versions the "Latest" options stand for,
    /// while they're looked up, then once they're here.
    builds_rx: Option<Receiver<crate::build_choice::BuildInfo>>,
    pub build_info: Option<crate::build_choice::BuildInfo>,
    /// The DSOAL build row while the audio engine is OpenAL Soft on its own,
    /// which doesn't use DSOAL; it comes back as it was if DSOAL is chosen.
    dsoal_row: Option<Row>,
}

/// One line of the Status box: fine, or a problem worth a look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusLine {
    pub level: Check,
    pub label: &'static str,
    pub value: String,
}

/// How a preflight line came out: matches the profile (or is simply there),
/// worth a look, stops the install, or nothing to check it against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    Ok,
    Warn,
    Fail,
    Unknown,
}

impl Panel {
    /// [`Panel::open_with`] as the tests want it: the shipped defaults,
    /// whatever this PC saved, and no asking GitHub for the build lists.
    #[cfg(test)]
    fn open(name: &str, dir: &Path, game: Option<Game>, home: &Path) -> Self {
        let prefs = crate::prefs::Prefs::default();
        Self::open_with(name, dir, game, home, prefs, false)
    }

    /// Looks at the game folder and everything around it, with the player's
    /// defaults handed in, and whether to look the build lists up from GitHub
    /// (a front end that has them already hands them over with
    /// `set_build_info`).
    pub fn open_with(
        name: &str,
        dir: &Path,
        game: Option<Game>,
        home: &Path,
        prefs: crate::prefs::Prefs,
        look_up_builds: bool,
    ) -> Self {
        Self::open_via(name, dir, game, home, prefs, look_up_builds, None)
    }

    /// `open_with` for a library row, whose `via` names the launcher to set
    /// the game up through (see `prepare::gather_via`).
    pub fn open_via(
        name: &str,
        dir: &Path,
        game: Option<Game>,
        home: &Path,
        prefs: crate::prefs::Prefs,
        look_up_builds: bool,
        launcher: Option<&str>,
    ) -> Self {
        let pt = crate::checks::protontricks();
        // A library hands over the install's top folder; the game's files
        // go next to its exe, which can be folders below it.
        let launcher_exe = crate::engine::wine_launchers::launcher_exe_for_root(home, dir);
        let root = dir;
        let (mut dir, _) = crate::engine::detect::exe_folder_with(
            dir,
            game.as_ref().map_or("", |g| g.exe.as_str()),
            launcher_exe.as_deref(),
        );
        // An install made in a folder above the exe's is still this game's,
        // so it can be seen and uninstalled.
        let mut misplaced = None;
        let live =
            |d: &Path| crate::engine::manifest::is_live(&crate::engine::manifest::path_in(d));
        if !live(&dir) {
            let above = dir
                .ancestors()
                .skip(1)
                .take_while(|a| a.starts_with(root))
                .find(|a| live(a));
            if let Some(above) = above.map(Path::to_path_buf) {
                misplaced = dir.file_name().map(|n| n.to_string_lossy().into_owned());
                dir = above;
            }
        }
        let facts = prepare::gather_via(&dir, game.as_ref(), home, &pt, launcher);
        let read = Installed::read(&facts.game_dir, home);
        // The files are shared by every launcher of the folder; the override isn't.
        let unfinished = read.as_ref().is_some_and(|i| !i.only_kept)
            && crate::engine::installed::set_up_elsewhere(
                &facts.game_dir,
                facts.launcher.as_ref(),
                facts.prefix.as_deref(),
            );
        let (installed, kept) = match read {
            Some(i) if i.only_kept || unfinished => (None, Some(i)),
            other => (other, None),
        };
        let name = game
            .as_ref()
            .map_or_else(|| name.to_string(), |g| g.name.clone());
        let mut p = Panel {
            name,
            facts,
            game,
            installed,
            kept,
            unfinished,
            problem: None,
            misplaced,
            gate: None,
            sections: Vec::new(),
            fixes: Vec::new(),
            ticked: HashSet::new(),
            ticked_before: HashSet::new(),
            sound_log_on: false,
            sound_log_level: None,
            sound_log_want: false,
            sound_log_level_want: LogLevel::Basic,
            home: home.to_path_buf(),
            untested: prefs.unverified_settings || ops::untested_from_env(),
            prefs,
            dsoal_row: None,
            builds_rx: look_up_builds.then(|| crate::build_choice::spawn(home.to_path_buf())),
            build_info: None,
        };
        p.build();
        p
    }

    /// The Status box: where the game is, what's installed, and what was
    /// found around it. A line that isn't `ok` is a problem the page knows of.
    pub fn status_lines(&self) -> Vec<StatusLine> {
        let f = &self.facts;
        let line = |level, label, value: String| StatusLine {
            level,
            label,
            value,
        };
        // Full paths, with ~ for the home folder.
        let tilde = |p: &Path| crate::library::tilde(p, &self.home);
        let mut out = Vec::new();

        let wanted = &f.exe_hint;
        out.push(match &f.exe {
            Some(e) if wanted.is_empty() || e.eq_ignore_ascii_case(wanted) => {
                line(Check::Ok, "Exe", e.clone())
            }
            _ if !wanted.is_empty() => line(Check::Fail, "Exe", format!("{wanted} not found")),
            _ => line(Check::Fail, "Exe", "no .exe found".into()),
        });
        out.push(line(Check::Ok, "Location", tilde(&f.game_dir)));

        match (f.store, &f.heroic, &f.irori) {
            (Some(Store::Steam), _, _) => {
                out.push(line(Check::Ok, "Store", "Steam".into()));
                out.push(line(Check::Ok, "ID", f.id.clone()));
            }
            _ if f.wine_launcher.is_some() => {
                let via = f.wine_launcher.as_ref().map_or("", |w| w.launcher);
                // Every launcher but Steam is presented as a GOG launcher.
                out.push(line(Check::Ok, "Store", format!("GOG, through {via}")));
                if !f.id.is_empty() {
                    out.push(line(Check::Ok, "ID", f.id.clone()));
                }
            }
            (Some(Store::Gog), _, Some(_)) => {
                out.push(line(Check::Ok, "Store", "GOG, through Irori".into()));
                if !f.id.is_empty() {
                    out.push(line(Check::Ok, "ID", f.id.clone()));
                }
            }
            (_, _, Some(_)) => {
                out.push(line(Check::Ok, "Store", "Irori".into()));
                if !f.id.is_empty() {
                    out.push(line(Check::Ok, "ID", f.id.clone()));
                }
            }
            (Some(Store::Gog), _, _) | (_, Some(_), _) => {
                out.push(line(Check::Ok, "Store", "GOG, through Heroic".into()));
                if !f.id.is_empty() {
                    out.push(line(Check::Ok, "ID", f.id.clone()));
                }
            }
            _ => out.push(line(Check::Warn, "Store", "not in a launcher".into())),
        }

        let api = |e: Engine| match e {
            Engine::Dsoal => "DirectSound3D",
            Engine::OpenAlSoft => "OpenAL",
        };
        let using = api(f.engine());
        out.push(match (&f.profile_api, &f.files_api) {
            (Some(_), Some(e)) if f.api_disagrees() => {
                let found = match e.api {
                    crate::engine::detect::Api::OpenAl => "OpenAL",
                    _ => "DirectSound3D",
                };
                line(
                    Check::Warn,
                    "Audio",
                    format!("files say {found}, profile says {using}"),
                )
            }
            (_, Some(e)) => {
                let file = match f.engine() {
                    Engine::OpenAlSoft if !e.openal_file.is_empty() => &e.openal_file,
                    _ if !e.ds_file.is_empty() => &e.ds_file,
                    _ => &e.openal_file,
                };
                let file = Path::new(file)
                    .file_name()
                    .map_or(String::new(), |n| n.to_string_lossy().into_owned());
                line(Check::Ok, "Audio", format!("{using} ({file})"))
            }
            (Some(_), None) => line(Check::Ok, "Audio", format!("{using} (profile)")),
            (None, None) => line(Check::Unknown, "Audio", format!("unknown, using {using}")),
        });

        if let Some(c) = self.game.as_ref().and_then(|g| f.eax_caution(g)) {
            let (level, text) = match c {
                EaxCaution::BuiltIn => (Check::Warn, "already works without the fix"),
                EaxCaution::RemovedByPatch => (Check::Warn, "a patch removed it from this build"),
                EaxCaution::NotRolledBack => (Check::Fail, "update removed it: roll the game back"),
            };
            out.push(line(level, "EAX", text.into()));
        } else if self
            .game
            .as_ref()
            .is_some_and(|g| f.irori_rollback_unpinned(g))
        {
            // On the right build, but Irori's next update would undo it.
            out.push(line(
                Check::Warn,
                "EAX",
                "right version, but Irori isn't keeping it there: tick Stay on a specific version"
                    .into(),
            ));
        }

        out.push(match (f.linux_build, f.arch) {
            (true, _) => line(
                Check::Fail,
                "Arch",
                "Linux version: needs the Windows one".into(),
            ),
            (false, Some(a)) => line(Check::Ok, "Arch", format!("{a}-bit")),
            (false, None) => line(Check::Unknown, "Arch", "unknown, using 32-bit".into()),
        });

        let shared = if f
            .heroic
            .as_ref()
            .is_some_and(|h| h.source == Some(crate::engine::detect::PrefixSource::Shared))
        {
            Some("Heroic's shared one")
        } else if f
            .irori
            .as_ref()
            .is_some_and(|i| i.source == Some(crate::engine::irori::PrefixSource::Global))
        {
            Some("Irori's global one")
        } else {
            None
        };
        out.push(match &f.prefix {
            // Other games run in it too, and get the same DLLs in system32.
            Some(p) => match shared {
                Some(whose) => line(Check::Warn, "Prefix", format!("{}, {whose}", tilde(p))),
                None => line(Check::Ok, "Prefix", tilde(p)),
            },
            None => line(Check::Fail, "Prefix", "none yet: run the game once".into()),
        });
        if f.prefix.is_some() {
            out.push(match &f.runner {
                Some(crate::engine::wine::Runner::Protontricks { .. }) => {
                    line(Check::Ok, "Wine", "Proton".into())
                }
                Some(crate::engine::wine::Runner::Wine { .. }) => {
                    let text = if f.irori.is_some() {
                        "Irori's Wine"
                    } else if f.heroic.is_some() {
                        "Heroic's Wine"
                    } else {
                        "plain Wine"
                    };
                    line(Check::Ok, "Wine", text.into())
                }
                None if f.store == Some(Store::Steam) => {
                    line(Check::Fail, "Wine", "protontricks isn't installed".into())
                }
                None => line(Check::Fail, "Wine", "none found".into()),
            });
        }
        if self.installed.as_ref().is_some_and(|i| !i.only_kept) {
            use crate::engine::installed::{override_in_place, OverrideKind};
            let found = override_in_place(f.launcher.as_ref(), f.prefix.as_deref());
            out.push(match (found, &f.launcher) {
                (Some(OverrideKind::Launcher), Some(t)) => line(
                    Check::Ok,
                    "DLL override",
                    format!("in {}", crate::engine::install::override_where(t.launcher)),
                ),
                (Some(_), _) => line(Check::Ok, "DLL override", "in the prefix's registry".into()),
                (None, _) => line(Check::Warn, "DLL override", "not set".into()),
            });
        }
        if !f.missing_tools.is_empty() {
            out.push(line(
                Check::Fail,
                "Tools",
                format!("{} missing", f.missing_tools.join(", ")),
            ));
        }

        // The script leaves a companion app with no prefix as it is.
        for c in f.companions.iter().filter(|c| c.prefix.is_none()) {
            out.push(line(
                Check::Warn,
                "Also",
                format!("{} has no prefix yet: run it once", c.name),
            ));
        }
        if f.unwritable.is_empty() && f.game_mount.as_ref().is_some_and(|m| m.is_ntfs()) {
            out.push(line(
                Check::Warn,
                "Drive",
                "NTFS: a Linux filesystem works better".into(),
            ));
        }

        // A config file its settings change that the game hasn't made yet.
        let mut missing: Vec<&str> = self
            .fixes
            .iter()
            .filter_map(|x| x.missing_file.as_deref())
            .collect();
        missing.dedup();
        for file in missing {
            out.push(line(
                Check::Warn,
                "Config",
                format!("no {file} yet: run the game once"),
            ));
        }
        out
    }

    /// The script's "Install anyway? (y/N)" and what it says first.
    /// What a fresh install would warn about before going ahead.
    pub fn eax_caution_text(&self) -> Option<String> {
        let g = self.game.as_ref()?;
        crate::checks::eax_caution_text(&self.facts, g, &self.name)
            .map(|t| format!("{t} Install anyway?"))
    }

    /// Whether a fresh install is stopped: something has to be done first, or
    /// a check failed, which the script stops at before it changes anything.
    pub fn blocked(&self) -> bool {
        self.problem.is_some()
            || self.gate.is_some()
            || self.status_lines().iter().any(|l| l.level == Check::Fail)
    }

    /// The job the sound-log button runs: switches the log on when it's off
    /// and off when it's on. None when the game has no fix yet, or no
    /// launcher settings to add the log to. The log starts at the basic level.
    pub fn sound_log_job(&self) -> Option<Job> {
        (self.installed.is_some() && self.has_sound_log_target())
            .then(|| Job::SoundLog((!self.sound_log_on).then_some(LogLevel::Basic)))
    }

    /// Whether the sound-log switch can be offered: the game has launcher
    /// settings to hold the log, installed yet or not.
    pub fn has_sound_log_target(&self) -> bool {
        self.facts.launcher.is_some()
    }

    /// DSOAL is the game's dsound.dll, so its own log, and the choice between
    /// the basic and full level, exists. Without it only OpenAL Soft's basic log does.
    pub fn has_dsoal_log(&self) -> bool {
        self.facts.game_dir.join("dsoal-aldrv.dll").exists()
    }

    /// The sound log set to a level (`Some`) or off (`None`), for a table that
    /// sets many games at once. `sound_log_job` flips whatever it finds, which
    /// would turn off a log the player asked to turn on. None when the game is
    /// already at that level, has no fix, or has no launcher settings.
    pub fn sound_log_job_at(&self, level: Option<LogLevel>) -> Option<Job> {
        if self.installed.is_none() || !self.has_sound_log_target() {
            return None;
        }
        // Without DSOAL there's only the one level, so Full would change nothing.
        let level = level.map(|l| {
            if self.has_dsoal_log() {
                l
            } else {
                LogLevel::Basic
            }
        });
        let now = self
            .sound_log_on
            .then(|| self.sound_log_level.unwrap_or(LogLevel::Basic));
        (now != level).then_some(Job::SoundLog(level))
    }

    /// The newest builds of DSOAL and OpenAL Soft in place of the installed
    /// ones, without a reinstall. None for a game that has no install.
    pub fn update_builds_job(&self) -> Option<Job> {
        use crate::engine::builds::Build;
        let installed = self.installed.as_ref()?;
        let mut plan = self.plan();
        // Which files to swap is what the install put in, not what the rows
        // would pick for a new install.
        plan.engine = installed.state.engine;
        if let Some(arch) = installed.state.arch {
            plan.arch = arch;
        }
        plan.dsoal_build = Build::Numbered;
        plan.openal_build = Build::Numbered;
        Some(Job::UpdateBuilds(Box::new(plan)))
    }

    /// The VC++ runtime on its own, into a game that has the fix. None without
    /// a prefix, or when the prefix already has it.
    pub fn vcrun_job(&self) -> Option<Job> {
        (self.installed.is_some() && self.facts.prefix.is_some() && !self.facts.vcrun_present)
            .then(|| Job::Vcrun(Box::new(self.plan())))
    }

    /// The VC++ runtime taken out of a game's prefix, on its own. None without
    /// a fix or a prefix, or when the prefix doesn't have it.
    pub fn vcrun_remove_job(&self) -> Option<Job> {
        (self.installed.is_some() && self.facts.prefix.is_some() && self.facts.vcrun_present)
            .then(|| Job::VcrunRemove(Box::new(self.plan())))
    }

    /// EAX Unified on its own, into a game that has the fix and whose profile
    /// asks for it. None without a prefix, or when the prefix already has it.
    /// Which of the things a screen lists beside the game settings an installed game has now.
    pub fn extras_on(&self) -> Option<ExtrasOn> {
        use crate::engine::directmusic;
        let installed = self.installed.as_ref()?;
        let values = self
            .game
            .as_ref()
            .map(|g| ops::alsoft_values(g, self.untested))
            .unwrap_or_default();
        Some(ExtrasOn {
            profile_values: self.has_profile_values(&values),
            eax_unified: installed.state.eax_unified,
            directmusic: self.facts.prefix.as_deref().is_some_and(|p| {
                directmusic::installed(p, directmusic::standalone_engine(&self.facts.game_dir, p))
            }),
        })
    }

    /// Whether the installed game's alsoft.ini holds all of the profile's values. Read from the file,
    /// as nothing records whether they were taken.
    fn has_profile_values(&self, values: &[(String, String, String)]) -> bool {
        use crate::engine::config::{get_file, Format};
        let file = self.installed.as_ref().and_then(|i| i.alsoft_files.first());
        !values.is_empty()
            && file.is_some_and(|f| {
                values.iter().all(|(sec, key, v)| {
                    get_file(f, Format::Ini, sec, key).as_bytes() == v.as_bytes()
                })
            })
    }

    pub fn eax_unified_job(&self) -> Option<Job> {
        let prefix = self.facts.prefix.as_deref()?;
        let asked = self.facts.wants_eax_unified
            || self.installed.as_ref().is_some_and(|i| i.state.eax_unified);
        (self.installed.is_some()
            && asked
            && crate::engine::eax_unified::installed_dll(prefix).is_none())
        .then(|| Job::EaxUnified(Box::new(self.plan())))
    }

    /// DirectMusic on its own, as the script's Music install tool does it. None
    /// without a prefix, or when the prefix already has what it needs.
    pub fn directmusic_job(&self) -> Option<Job> {
        use crate::engine::directmusic;
        let prefix = self
            .facts
            .prefix
            .as_deref()
            .filter(|p| p.join("drive_c").is_dir())?;
        let engine = directmusic::standalone_engine(&self.facts.game_dir, prefix);
        (!directmusic::installed(prefix, engine)).then_some(Job::DirectMusic(engine))
    }

    /// The install page's verdict line: what happens next.
    pub fn preflight_verdict(&self) -> &'static str {
        if self.blocked() {
            "Not ready."
        } else if self.installed.is_some() {
            "Already installed."
        } else {
            "Ready to install."
        }
    }

    /// What is said in place of the choices, a paragraph per line.
    pub fn gate_lines(&self) -> Option<Vec<String>> {
        let name = &self.name;
        Some(match self.gate? {
            Gate::NoPrefix => vec![crate::checks::no_prefix_line(name)],
            Gate::NotRolledBack => {
                let g = self.game.as_ref()?;
                crate::checks::not_rolled_back_lines(&self.facts, g, name, "check again")?
            }
            Gate::LinuxBuild => crate::checks::linux_build_lines(
                self.game.as_ref(),
                name,
                self.facts.store,
                self.facts.launcher_key(),
            ),
        })
    }

    /// Rebuilds the page from the facts. Public for the drawing tests, which change them.
    pub fn build(&mut self) {
        let f = &self.facts;
        let name = &self.name;
        self.gate = None;
        self.problem = if let Some(folder) = &self.misplaced {
            Some(format!("{name} runs from its {folder} folder, but the EAX files aren't in it, so uninstall EAX and then restore it again."))
        } else if !f.shared.is_empty() {
            Some(format!(
                "{name} is set up in {}, so start the install from the card for the launcher you play it in.",
                f.shared.join(" and ")
            ))
        } else if f.linux_build && self.installed.is_none() {
            self.gate = Some(Gate::LinuxBuild);
            Some(format!("{name} is installed as its Linux version, so EAX can't be restored on it. Switch it to the Windows version in its launcher, then check again."))
        } else if let Some(why) = crate::checks::unwritable_problem(f, &self.home, "check again")
            .filter(|_| self.installed.is_none())
        {
            Some(why)
        } else if let Some(why) = crate::checks::tools_problem(f, name, "check again")
            .filter(|_| self.installed.is_none())
        {
            Some(why)
        } else if let Some(lines) = self
            .game
            .as_ref()
            .and_then(|g| crate::checks::not_rolled_back_lines(f, g, name, "check again"))
            .filter(|_| self.installed.is_none())
        {
            self.gate = Some(Gate::NotRolledBack);
            Some(lines.join(" "))
        } else if f.prefix.is_none() && self.installed.is_none() {
            self.gate = Some(Gate::NoPrefix);
            Some(format!("{name} doesn't have a Wine prefix yet. If you just installed {name}, its launcher creates it the first time it runs. Please launch the game at least once, close it, and check again."))
        } else {
            None
        };
        let st = self.installed.as_ref().map(|i| i.state.clone());
        let plan = f.default_plan();

        let installed = self.installed.is_some();
        let engine = st.as_ref().map_or(plan.engine, |s| s.engine);
        let mut sound = vec![Row::new(
            RowKind::Engine,
            "Audio engine",
            vec![
                (
                    "DSOAL with OpenAL Soft",
                    "For a game that plays its sound through DirectSound3D.",
                ),
                (
                    "OpenAL Soft",
                    "For a game that plays its sound through OpenAL.",
                ),
            ],
            usize::from(engine == Engine::OpenAlSoft),
        )
        .detected(installed || f.profile_api.is_some() || f.files_api.is_some())];
        let prefs = self.prefs.clone();
        let start = |pref: &crate::prefs::BuildPref| {
            if installed {
                crate::build_choice::KEEP.to_string()
            } else {
                pref.0.clone()
            }
        };
        let (dsoal_at, openal_at) = (start(&prefs.dsoal_build), start(&prefs.openal_build));
        let mut d = Row::new(RowKind::DsoalBuild, "DSOAL build", Vec::new(), 0).detected(installed);
        let mut o =
            Row::new(RowKind::OpenalBuild, "OpenAL Soft build", Vec::new(), 0).detected(installed);
        self.fill_build_row(&mut d, &dsoal_at, &dsoal_at);
        self.fill_build_row(&mut o, &openal_at, &openal_at);
        sound.push(d);
        sound.push(o);
        let current = self
            .installed
            .as_ref()
            .and_then(Installed::speakers)
            .unwrap_or_else(|| {
                if installed {
                    plan.speakers
                } else {
                    speaker_choices()[prefs.speakers.index()].2
                }
            });
        let mut sp: Vec<(String, String)> = speaker_choices()
            .into_iter()
            .map(|(l, h, _)| (l.to_string(), h.to_string()))
            .collect();
        let at = speaker_choices()
            .iter()
            .position(|(_, _, s)| *s == current)
            .unwrap_or_else(|| {
                sp.push((current.label(), "The setup the game has now.".into()));
                sp.len() - 1
            });
        let speakers_found = self
            .installed
            .as_ref()
            .and_then(Installed::speakers)
            .is_some();
        let mut sprow =
            Row::new(RowKind::Speakers, "Speakers", Vec::new(), at).detected(speakers_found);
        sprow.options = sp
            .into_iter()
            .map(|(label, help)| Opt { label, help })
            .collect();
        sound.push(sprow);
        if let Some(g) = &self.game {
            let values = ops::alsoft_values(g, self.untested);
            if !values.is_empty() {
                let list: Vec<String> = values
                    .iter()
                    .map(|(s, k, v)| format!("{s} {k} = {v}"))
                    .collect();
                let help = format!("The game's profile sets {} in alsoft.ini.", list.join(", "));
                let mut r = Row::new(
                    RowKind::Profile,
                    "Profile's sound values",
                    vec![("Use them", ""), ("Leave them out", "")],
                    // An installed game opens on what it has, so a reinstall keeps it.
                    usize::from(self.installed.is_some() && !self.has_profile_values(&values)),
                )
                .detected(true);
                r.options[0].help = help.clone();
                r.options[1].help = help;
                sound.push(r);
            }
        }

        let mut over: Vec<(String, String)> = Vec::new();
        if let Some(t) = &f.launcher {
            let (l, h) = match t.launcher {
                Launcher::Steam => (
                    "Steam's launch options",
                    "Adds WINEDLLOVERRIDES to the game's launch options in Steam.",
                ),
                Launcher::Heroic => (
                    "Heroic's environment variables",
                    "Adds WINEDLLOVERRIDES to the game's environment variables in Heroic.",
                ),
                Launcher::Irori => (
                    "Irori's DLL overrides",
                    "Adds the DLL override to the game's DLL overrides in Irori.",
                ),
                Launcher::Faugus => (
                    "Faugus's launch arguments",
                    "Adds WINEDLLOVERRIDES to the game's launch arguments in Faugus.",
                ),
                Launcher::Lutris => (
                    "Lutris's runner options",
                    "Adds the DLL overrides to the game's runner options in Lutris.",
                ),
            };
            over.push((l.into(), h.into()));
        }
        over.push((
            "The prefix's registry".into(),
            "Sets the override in the game's Wine prefix.".into(),
        ));
        over.push((
            "I'll set it myself".into(),
            "Shows the line to add yourself.".into(),
        ));
        let has_launcher = f.launcher.is_some();
        // Where an override is set right now, whatever the manifest says: it
        // may be one an uninstall kept, or one set by hand.
        let found =
            crate::engine::installed::override_in_place(f.launcher.as_ref(), f.prefix.as_deref())
                .filter(|k| *k != OverrideKind::Launcher || has_launcher);
        let over_at = match found.or(st.as_ref().map(|s| s.over)) {
            Some(OverrideKind::Launcher) if has_launcher => 0,
            Some(OverrideKind::Registry) => usize::from(has_launcher),
            Some(OverrideKind::Manual) => usize::from(has_launcher) + 1,
            _ if installed => match plan.over {
                Override::Launcher(_) => 0,
                Override::Registry => usize::from(has_launcher),
                Override::Manual => usize::from(has_launcher) + 1,
            },
            // A new install starts on the player's default; launch options
            // fall back to the registry when there's no launcher to use.
            _ => match prefs.over {
                crate::prefs::OverridePref::LaunchOptions => 0,
                crate::prefs::OverridePref::Registry => usize::from(has_launcher),
                crate::prefs::OverridePref::Manual => usize::from(has_launcher) + 1,
            },
        };
        // Detected when an override is really there, as other rows are when
        // something is found on the PC.
        let mut orow = Row::new(RowKind::Override, "DLL override", Vec::new(), over_at)
            .detected(found.is_some());
        orow.options = over
            .into_iter()
            .map(|(label, help)| Opt { label, help })
            .collect();
        let mut setup = vec![orow];
        let vc = if f.vcrun_present || st.as_ref().is_some_and(|s| s.vcrun) {
            Row::new(
                RowKind::Vcrun,
                "VC++ runtime",
                vec![
                    (
                        "Already there",
                        "Tells Wine to use Microsoft's VC++ files the prefix already has.",
                    ),
                    ("Leave it alone", "Doesn't touch the VC++ runtime."),
                ],
                usize::from(!installed && prefs.vcrun == crate::prefs::VcPref::LeaveAlone),
            )
            .detected(true)
        } else {
            Row::new(
                RowKind::Vcrun,
                "VC++ runtime",
                vec![
                    (
                        "Skip",
                        "Some builds need Microsoft's VC++ runtime; most games run without it.",
                    ),
                    (
                        "Install it",
                        "Installs Microsoft's VC++ 2022 runtime into the prefix.",
                    ),
                ],
                usize::from(!installed && prefs.vcrun == crate::prefs::VcPref::InstallIfMissing),
            )
        };
        setup.push(vc);
        let arch = st.as_ref().and_then(|s| s.arch).unwrap_or(plan.arch);
        setup.push(
            Row::new(
                RowKind::Arch,
                "Architecture",
                vec![
                (
                    "32-bit",
                    "The game's .exe is 32-bit, and 64-bit files would crash it without an error.",
                ),
                (
                    "64-bit",
                    "The game's .exe is 64-bit, and 32-bit files would crash it without an error.",
                ),
            ],
                usize::from(arch == 64),
            )
            .detected(st.as_ref().and_then(|s| s.arch).is_some() || f.arch.is_some()),
        );
        setup.push(Row::new(
            RowKind::Com,
            "COM routing",
            vec![
                ("Off", "Most games load DirectSound straight from its file."),
                (
                    "On",
                    "For a game that asks Windows for DirectSound by name instead of loading the file.",
                ),
            ],
            usize::from(st.as_ref().is_some_and(|s| s.com_routing)),
        )
        .detected(installed));
        setup.push(
            Row::new(
                RowKind::Limits,
                "Max sources",
                vec![
                    (
                        "Default",
                        "Leaves sources and frequency out of alsoft.ini, so OpenAL Soft uses its own defaults.",
                    ),
                    (
                        "256",
                        "Sets sources = 256 and frequency = 48000 in alsoft.ini, so the game can play up to 256 sounds at once.",
                    ),
                ],
                usize::from(st.as_ref().is_some_and(|s| s.advanced_limits)),
            )
            .detected(installed),
        );
        let had_cpu_limit = st.as_ref().is_some_and(|s| s.cpu_limit);
        if f.wants_cpu_limit || had_cpu_limit {
            setup.push(
                Row::new(
                    RowKind::CpuLimit,
                    "CPU thread limit",
                    vec![
                        ("Off", "The game sees all of this PC's CPU threads."),
                        (
                            "On",
                            "The game sees 8 CPU threads. Its profile says it crashes or hangs on more.",
                        ),
                    ],
                    usize::from(if installed { had_cpu_limit } else { f.wants_cpu_limit }),
                )
                .detected(true),
            );
        }
        if f.wants_eax_unified || st.as_ref().is_some_and(|s| s.eax_unified) {
            setup.push(
                Row::new(
                    RowKind::EaxUnified,
                    "EAX Unified",
                    vec![
                        (
                            "Install it",
                            "The game's profile says it needs Creative's EAX Unified.",
                        ),
                        ("Skip", "Leaves it out, so the game may play without EAX."),
                    ],
                    // An installed game opens on what it has.
                    usize::from(installed && !st.as_ref().is_some_and(|s| s.eax_unified)),
                )
                .detected(true),
            );
        }
        // Always listed, as VC++ is: the profile only picks the starting value.
        let has_directmusic = f
            .prefix
            .as_ref()
            .is_some_and(|p| crate::engine::directmusic::installed(p, engine));
        setup.push(if has_directmusic {
            Row::new(
                RowKind::DirectMusic,
                "DirectMusic",
                vec![
                    (
                        "Already there",
                        "The prefix already has Microsoft's DirectMusic.",
                    ),
                    ("Leave it alone", "Doesn't touch DirectMusic."),
                ],
                0,
            )
            .detected(true)
        } else {
            Row::new(
                RowKind::DirectMusic,
                "DirectMusic",
                vec![
                    (
                        "Skip",
                        "Some games play their music through Microsoft's DirectMusic, and are silent without it; most run without it.",
                    ),
                    (
                        "Install it",
                        "Installs Microsoft's DirectMusic into the prefix. It stays there after an uninstall.",
                    ),
                ],
                // The profile asks for it; an installed game opens on what it has.
                usize::from(!installed && f.wants_directmusic),
            )
            .detected(f.wants_directmusic)
        });
        // The script's order: audio engine, runtimes, speakers, tweaks, then
        // the DLL override.
        let mut all: Vec<Row> = sound.into_iter().chain(setup).collect();
        let mut take = |kinds: &[RowKind]| -> Vec<Row> {
            kinds
                .iter()
                .filter_map(|k| {
                    let at = all.iter().position(|r| r.kind == *k)?;
                    Some(all.remove(at))
                })
                .collect()
        };
        let sections = vec![
            Section {
                title: "Audio engine",
                rows: take(&[
                    RowKind::Engine,
                    RowKind::DsoalBuild,
                    RowKind::OpenalBuild,
                    RowKind::Arch,
                    RowKind::Profile,
                ]),
            },
            Section {
                title: "Runtimes",
                rows: take(&[RowKind::Vcrun, RowKind::EaxUnified, RowKind::DirectMusic]),
            },
            Section {
                title: "Speakers",
                rows: take(&[RowKind::Speakers]),
            },
            Section {
                title: "Compatibility tweaks",
                rows: take(&[RowKind::Com, RowKind::Limits, RowKind::CpuLimit]),
            },
            Section {
                title: "DLL override",
                rows: take(&[RowKind::Override]),
            },
        ];
        self.sections = sections
            .into_iter()
            .filter(|s| !s.rows.is_empty())
            .collect();
        self.sound_log_on = f
            .launcher
            .as_ref()
            .is_some_and(|t| changes::log_state(t).on());
        self.sound_log_level = f
            .launcher
            .as_ref()
            .and_then(|t| changes::log_state(t).level());
        self.sound_log_want = self.sound_log_on;
        self.sound_log_level_want = self.sound_log_level.unwrap_or(LogLevel::Basic);
        self.dsoal_row = None;
        self.place_dsoal_row();
        self.survey_settings(true);
    }

    /// The DSOAL and OpenAL Soft versions the game has now, when its install
    /// recorded them.
    pub fn installed_versions(&self) -> (Option<String>, Option<String>) {
        self.installed.as_ref().map_or((None, None), |i| {
            (
                i.state.dsoal_version.clone(),
                i.state.openal_version.clone(),
            )
        })
    }

    /// Whether swapping in the newest builds would change this install. False
    /// for a game with no install.
    pub fn update_wanted(&self, newest: &(Option<String>, Option<String>)) -> bool {
        self.installed.as_ref().is_some_and(|i| {
            crate::build_choice::update_wanted(
                i.state.engine == Engine::Dsoal,
                (
                    i.state.dsoal_version.as_deref(),
                    i.state.openal_version.as_deref(),
                ),
                newest,
            )
        })
    }

    /// Sets a build row's options from what's known now, keeping the one
    /// chosen (`chosen`) and the one it opened on (`original`) by key.
    fn fill_build_row(&self, row: &mut Row, chosen: &str, original: &str) {
        use crate::build_choice::{self as bc, Comp};
        let comp = if row.kind == RowKind::DsoalBuild {
            Comp::Dsoal
        } else {
            Comp::Openal
        };
        let (had_dsoal, had_openal) = self.installed_versions();
        let had = if comp == Comp::Dsoal {
            had_dsoal
        } else {
            had_openal
        };
        let saved = [chosen, original]
            .into_iter()
            .find(|k| ![bc::KEEP, bc::ROLLING, bc::NUMBERED, bc::TESTED].contains(k));
        let mut opts = bc::options(comp, self.build_info.as_ref(), saved);
        if self.installed.is_some() {
            opts.insert(0, bc::keep_option(comp, had.as_deref()));
        }
        let at = |key: &str| opts.iter().position(|o| o.key == key).unwrap_or(0);
        row.chosen = at(chosen);
        row.original = at(original);
        row.keys = opts.iter().map(|o| o.key.clone()).collect();
        row.options = opts
            .into_iter()
            .map(|o| Opt {
                label: o.label,
                help: o.help,
            })
            .collect();
    }

    /// The build lists have arrived: fill both build rows in again, keeping
    /// what's chosen.
    pub fn set_build_info(&mut self, info: crate::build_choice::BuildInfo) {
        self.build_info = Some(info);
        let key = |r: &Row, i: usize| r.keys.get(i).cloned().unwrap_or_default();
        let mut rows: Vec<Row> = Vec::new();
        for kind in [RowKind::DsoalBuild, RowKind::OpenalBuild] {
            if let Some(r) = self.row(kind) {
                rows.push(r.clone());
            }
        }
        if let Some(r) = &self.dsoal_row {
            rows.push(r.clone());
        }
        for mut r in rows {
            let (c, o) = (key(&r, r.chosen), key(&r, r.original));
            self.fill_build_row(&mut r, &c, &o);
            let kind = r.kind;
            if let Some(stash) = self.dsoal_row.as_mut().filter(|s| s.kind == kind) {
                *stash = r;
            } else if let Some(slot) = self
                .sections
                .iter_mut()
                .flat_map(|s| s.rows.iter_mut())
                .find(|x| x.kind == kind)
            {
                *slot = r;
            }
        }
    }

    /// Shows the DSOAL build row only while the audio engine uses DSOAL. It
    /// sits under the engine row, which keeps the focus where it is.
    fn place_dsoal_row(&mut self) {
        let dsoal = self.row(RowKind::Engine).is_none_or(|r| r.chosen == 0);
        let Some(sec) = self
            .sections
            .iter_mut()
            .find(|s| s.rows.iter().any(|r| r.kind == RowKind::Engine))
        else {
            return;
        };
        let at = sec.rows.iter().position(|r| r.kind == RowKind::DsoalBuild);
        match (dsoal, at) {
            (false, Some(i)) => self.dsoal_row = Some(sec.rows.remove(i)),
            (true, None) => {
                if let Some(r) = self.dsoal_row.take() {
                    let engine = sec.rows.iter().position(|r| r.kind == RowKind::Engine);
                    sec.rows.insert(engine.map_or(0, |e| e + 1), r);
                }
            }
            _ => {}
        }
    }

    pub fn speakers(&self) -> Speakers {
        let row = self
            .row(RowKind::Speakers)
            .expect("there's always a speakers row");
        match speaker_choices().get(row.chosen) {
            Some((_, _, s)) => *s,
            None => self
                .installed
                .as_ref()
                .and_then(Installed::speakers)
                .unwrap_or_default(),
        }
    }

    fn survey_settings(&mut self, reset: bool) {
        let Some(g) = &self.game else { return };
        let speakers = Some(self.speakers());
        let (purpose, recorded) = match &self.installed {
            Some(i) => (
                Purpose::Edit,
                i.settings.iter().map(|s| s.title.clone()).collect(),
            ),
            None => (Purpose::Install, HashSet::new()),
        };
        self.fixes = ops::survey(&self.facts, g, speakers, purpose, recorded, self.untested)
            .into_iter()
            .filter(Fix::shown)
            .collect();
        self.fixes
            .sort_by_key(|f| u8::from(f.category != Category::Audio));
        if reset {
            self.ticked = self
                .fixes
                .iter()
                .filter(|f| match f.status {
                    Status::Applied => true,
                    Status::Offer => self.installed.is_none() && f.category == Category::Audio,
                    _ => false,
                })
                .map(|f| f.title.clone())
                .collect();
            self.ticked_before = self.ticked.clone();
        }
    }

    pub fn row(&self, kind: RowKind) -> Option<&Row> {
        self.rows().find(|r| r.kind == kind)
    }

    pub fn rows(&self) -> impl Iterator<Item = &Row> {
        self.sections.iter().flat_map(|s| &s.rows)
    }

    pub fn choice(&self, s: usize, r: usize) -> &Row {
        &self.sections[s].rows[r]
    }

    /// A setting that can be ticked: one there's something to switch.
    pub fn tickable(f: &Fix) -> bool {
        matches!(f.status, Status::Offer | Status::Applied)
    }

    /// Sets a row to an option, and what follows from it: the DSOAL row
    /// comes or goes, and the settings tied to a speaker layout follow it.
    fn apply_choice(&mut self, section: usize, row: usize, sel: usize) {
        let speakers_before = self.speakers();
        if let Some(r) = self
            .sections
            .get_mut(section)
            .and_then(|s| s.rows.get_mut(row))
        {
            r.chosen = sel;
        }
        self.place_dsoal_row();
        if self.speakers() != speakers_before {
            let ticked = self.ticked.clone();
            self.survey_settings(false);
            self.ticked = ticked;
            let titles: HashSet<String> = self.fixes.iter().map(|f| f.title.clone()).collect();
            for f in &self.fixes {
                if self.installed.is_none()
                    && f.category == Category::Audio
                    && f.status == Status::Offer
                {
                    self.ticked.insert(f.title.clone());
                }
            }
            self.ticked.retain(|t| titles.contains(t));
        }
    }

    /// Takes the build lists once their lookup has answered.
    pub fn tick(&mut self) {
        let Some(rx) = &self.builds_rx else { return };
        match rx.try_recv() {
            Ok(info) => {
                self.builds_rx = None;
                self.set_build_info(info);
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.builds_rx = None,
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    /// Picks an option of a row, as choosing it from its list does. False for
    /// a row the page doesn't have now, or an option that isn't there.
    pub fn set_row(&mut self, kind: RowKind, index: usize) -> bool {
        let at = self.sections.iter().enumerate().find_map(|(si, sec)| {
            sec.rows
                .iter()
                .position(|r| r.kind == kind)
                .map(|ri| (si, ri))
        });
        let Some((s, r)) = at else {
            return false;
        };
        if index >= self.choice(s, r).options.len() {
            return false;
        }
        self.apply_choice(s, r, index);
        true
    }

    /// Ticks or unticks a game setting, as its checkbox does. False for one
    /// the page doesn't list, or one there's nothing to switch.
    pub fn set_ticked(&mut self, title: &str, on: bool) -> bool {
        let Some(f) = self.fixes.iter().find(|f| f.title == title) else {
            return false;
        };
        if !Self::tickable(f) {
            return false;
        }
        if on {
            self.ticked.insert(title.to_string());
        } else {
            self.ticked.remove(title);
        }
        true
    }

    /// Stages the sound-log switch. False when the game has no launcher
    /// settings to hold the log; nothing is written until the changes are applied
    /// (or, before the first install, until the install runs).
    pub fn set_sound_log(&mut self, on: bool) -> bool {
        if !self.has_sound_log_target() {
            return false;
        }
        self.sound_log_want = on;
        true
    }

    /// Stages the level the sound log will record at. Like the switch, nothing
    /// is written until the changes are applied or the install runs.
    pub fn set_sound_log_level(&mut self, level: LogLevel) -> bool {
        if !self.has_sound_log_target() {
            return false;
        }
        self.sound_log_level_want = level;
        true
    }

    /// Whether the log has a Basic and a Full level for this game: DSOAL is
    /// (or is about to be) its dsound.dll.
    pub fn sound_log_has_levels(&self) -> bool {
        if self.installed.is_some() {
            self.has_dsoal_log()
        } else {
            self.plan().engine == Engine::Dsoal
        }
    }

    /// The level the log will be set to: the chosen one where there are two,
    /// the basic one where there's only one.
    pub fn sound_log_level_staged(&self) -> LogLevel {
        if self.sound_log_has_levels() {
            self.sound_log_level_want
        } else {
            LogLevel::Basic
        }
    }

    /// How the review words the log's state: "Off", "On", or "On (Full)".
    fn sound_log_words(&self, level: Option<LogLevel>) -> String {
        match level {
            None => "Off".into(),
            Some(l) if self.sound_log_has_levels() => format!(
                "On ({})",
                if l == LogLevel::Full { "Full" } else { "Basic" }
            ),
            Some(_) => "On".into(),
        }
    }

    /// Whether Apply has anything to do for an installed game.
    pub fn has_changes(&self) -> bool {
        let (lines, jobs) = self.changes();
        !lines.is_empty() || !jobs.is_empty()
    }

    /// What an uninstall would take out, with the choices it starts on; None
    /// when nothing was found to take out.
    pub fn uninstall_view(&self) -> Option<UninstallView> {
        let state = crate::library::installed_games_file(&self.home);
        let installed: Vec<PathBuf> = crate::library::live_manifest_dirs(&self.home, &state)
            .into_iter()
            .collect();
        let f = &self.facts;
        let at = Location {
            game_dir: &f.game_dir,
            install_root: &f.install_root,
            prefix: f.prefix.as_deref(),
            extra_dirs: &f.extra_dirs,
            installed_dirs: &installed,
            has_app_id: f.store == Some(crate::engine::identify::Store::Steam),
            launcher: f.launcher.as_ref(),
        };
        match uninstall::survey(&at) {
            Surveyed::Found(s) => Some(UninstallView {
                survey: s,
                put_back_settings: true,
                remove_override: true,
                turn_off_sound_log: true,
                remove_vcrun: false,
            }),
            _ => None,
        }
    }

    /// What Install shows before anything changes, and the job it runs.
    pub fn review_install(&self) -> Review {
        let plan = self.plan();
        let mut lines = plan.summary(&self.home);
        let sound_log = self.sound_log_want && self.has_sound_log_target();
        if sound_log {
            lines.push((
                "Sound log".into(),
                self.sound_log_words(Some(self.sound_log_level_staged())),
            ));
        }
        // The page's own name for the setup, as its Speakers row shows it.
        for (label, value) in &mut lines {
            if label == "Speakers" {
                *value = speakers_label(&plan.speakers);
            }
        }
        let mut heading = format!("Ready to restore EAX in {}:", self.name);
        let caution = self.eax_caution_text();
        if let Some(c) = &caution {
            heading = format!("{c}\n\n{heading}");
        }
        Review {
            title: "Install",
            heading,
            lines,
            caution: caution.is_some(),
            jobs: {
                let mut jobs = vec![Job::Install {
                    plan: Box::new(plan),
                    revert: Vec::new(),
                    audio_done: self.audio_done(),
                }];
                // After the install, which puts DSOAL in place for the log to name.
                if sound_log {
                    jobs.push(Job::SoundLog(Some(self.sound_log_level_staged())));
                }
                jobs
            },
        }
    }

    /// What an install on this PC is missing: a failed copy, a launcher left
    /// open, or files a game update took out. `None` when it's whole.
    pub fn missing(&self) -> Option<&'static str> {
        let i = self.installed.as_ref().filter(|i| !i.only_kept)?;
        let dll = match i.state.engine {
            Engine::Dsoal => "dsound.dll",
            Engine::OpenAlSoft => "OpenAL32.dll",
        };
        let files = !i.game_dir.join(dll).exists();
        let over = crate::engine::installed::override_in_place(
            self.facts.launcher.as_ref(),
            self.facts.prefix.as_deref(),
        )
        .is_none();
        match (files, over) {
            (true, true) => Some("its files and the DLL override"),
            (true, false) => Some("some of its files"),
            (false, true) => Some("the DLL override"),
            (false, false) => None,
        }
    }

    /// Installs again with the choices as they are, to fill in what
    /// [`Panel::missing`] found. An override left to the player is set here.
    pub fn finish_job(&self) -> Job {
        let mut plan = self.plan();
        if plan.over == Override::Manual {
            plan.over = match &self.facts.launcher {
                Some(t) => Override::Launcher(t.clone()),
                None => Override::Registry,
            };
            ops::companion_overrides(&mut plan, &self.home);
        }
        Job::Install {
            plan: Box::new(plan),
            revert: Vec::new(),
            audio_done: self.audio_done(),
        }
    }

    /// What Apply shows for an installed game: a line per change, and the jobs.
    pub fn review_apply(&self) -> Review {
        let (lines, jobs) = self.changes();
        Review {
            title: "Apply changes",
            heading: "Apply these changes?".into(),
            lines,
            caution: false,
            jobs,
        }
    }

    /// The install plan the panel's choices make.
    pub fn plan(&self) -> Plan {
        let mut plan = self.facts.default_plan();
        let pick = |k: RowKind| self.row(k).map_or(0, |r| r.chosen);
        plan.engine = if pick(RowKind::Engine) == 1 {
            Engine::OpenAlSoft
        } else {
            Engine::Dsoal
        };
        // Keeping the installed build reinstalls the same version when
        // something else needs a reinstall, or the newest numbered one if
        // it's unknown.
        let (had_dsoal, had_openal) = self.installed_versions();
        let build = |r: Option<&Row>, comp, had: Option<&str>| {
            let key = r
                .and_then(|r| r.keys.get(r.chosen))
                .map_or(crate::build_choice::NUMBERED, String::as_str);
            crate::build_choice::to_build(comp, key, had)
        };
        plan.dsoal_build = build(
            self.row(RowKind::DsoalBuild).or(self.dsoal_row.as_ref()),
            crate::build_choice::Comp::Dsoal,
            had_dsoal.as_deref(),
        );
        plan.openal_build = build(
            self.row(RowKind::OpenalBuild),
            crate::build_choice::Comp::Openal,
            had_openal.as_deref(),
        );
        plan.speakers = self.speakers();
        plan.alsoft_overrides = match (&self.game, self.row(RowKind::Profile)) {
            (Some(g), Some(r)) if r.chosen == 0 => ops::alsoft_values(g, self.untested),
            _ => Vec::new(),
        };
        let has_launcher = self.facts.launcher.is_some();
        let o = pick(RowKind::Override);
        plan.over = match (has_launcher, o) {
            (true, 0) => Override::Launcher(self.facts.launcher.clone().expect("checked")),
            (true, 1) | (false, 0) => Override::Registry,
            _ => Override::Manual,
        };
        ops::companion_overrides(&mut plan, &self.home);
        let vc = self.row(RowKind::Vcrun).expect("always there");
        plan.vcrun = match (vc.options[0].label.as_str(), vc.chosen) {
            ("Already there", 0) => Vcrun::OverridesOnly,
            ("Skip", 1) => Vcrun::Install,
            _ => Vcrun::Skip,
        };
        plan.arch = if pick(RowKind::Arch) == 1 { 64 } else { 32 };
        plan.com_routing = pick(RowKind::Com) == 1;
        plan.advanced_limits = pick(RowKind::Limits) == 1;
        plan.eax_unified = self.row(RowKind::EaxUnified).is_some_and(|r| r.chosen == 0);
        plan.directmusic = self
            .row(RowKind::DirectMusic)
            .is_some_and(|r| r.value() == "Install it");
        plan.cpu_limit = self.row(RowKind::CpuLimit).is_some_and(|r| r.chosen == 1);
        plan.crash_markers = ops::crash_markers(self.game.as_ref());
        let chosen: HashSet<String> = self.ticked.clone();
        plan.game_settings = ops::chosen_rows(&self.fixes, &chosen).0;
        plan
    }

    /// For Apply on an installed game: a line per change, and the jobs.
    pub fn changes(&self) -> (Vec<(String, String)>, Vec<Job>) {
        let mut lines = Vec::new();
        let mut jobs = Vec::new();
        let reinstall_rows = [
            RowKind::Engine,
            RowKind::DsoalBuild,
            RowKind::OpenalBuild,
            RowKind::Override,
            RowKind::Arch,
            RowKind::Com,
            RowKind::Limits,
            RowKind::CpuLimit,
        ];
        let mut reinstall = false;
        // Adding VC++ or EAX Unified goes into the prefix as it is, as the
        // script's Tools do; taking either out needs the reinstall.
        let (mut add_vcrun, mut add_eax) = (false, false);
        for r in self.rows() {
            if r.changed() {
                lines.push((
                    r.title.to_string(),
                    format!("{} → {}", r.options[r.original].label, r.value()),
                ));
                match r.kind {
                    RowKind::Vcrun if r.value() == "Install it" => add_vcrun = true,
                    RowKind::EaxUnified if r.chosen == 0 => add_eax = true,
                    RowKind::Vcrun | RowKind::EaxUnified => reinstall = true,
                    // Nothing takes DirectMusic out, so only adding it needs the reinstall.
                    RowKind::DirectMusic => reinstall |= r.value() == "Install it",
                    k => reinstall |= reinstall_rows.contains(&k),
                }
            }
        }
        let turn_on: Vec<&Fix> = self
            .fixes
            .iter()
            .filter(|f| self.ticked.contains(&f.title) && !self.ticked_before.contains(&f.title))
            .collect();
        let turn_off: Vec<&Fix> = self
            .fixes
            .iter()
            .filter(|f| !self.ticked.contains(&f.title) && self.ticked_before.contains(&f.title))
            .collect();
        for f in &turn_on {
            lines.push(("Turn on".into(), f.title.clone()));
        }
        for f in &turn_off {
            lines.push(("Put back".into(), f.title.clone()));
        }
        let revert: Vec<RevertGroup> = self
            .installed
            .as_ref()
            .map(|i| {
                i.settings
                    .iter()
                    .filter(|g| turn_off.iter().any(|f| f.title == g.title))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let on_titles: HashSet<String> = turn_on.iter().map(|f| f.title.clone()).collect();
        let (on_rows, _) = ops::chosen_rows(&self.fixes, &on_titles);
        let speakers_changed = self.row(RowKind::Speakers).is_some_and(Row::changed);
        if reinstall {
            lines.push(("Reinstall".into(), "with the choices above".into()));
            jobs.push(Job::Install {
                plan: Box::new(self.plan()),
                revert,
                audio_done: self.audio_done(),
            });
        } else {
            if add_vcrun {
                jobs.push(Job::Vcrun(Box::new(self.plan())));
            }
            if add_eax {
                jobs.push(Job::EaxUnified(Box::new(self.plan())));
            }
            if speakers_changed {
                jobs.push(Job::Speakers(self.speakers()));
            }
            if !revert.is_empty() || !on_rows.is_empty() {
                jobs.push(Job::Settings {
                    revert,
                    plan: on_rows,
                });
            }
        }
        if self.installed.is_some() && self.has_sound_log_target() {
            let now = self
                .sound_log_on
                .then(|| self.sound_log_level.unwrap_or(LogLevel::Basic));
            let want = self.sound_log_want.then(|| self.sound_log_level_staged());
            if now != want {
                lines.push((
                    "Sound log".into(),
                    format!(
                        "{} → {}",
                        self.sound_log_words(now),
                        self.sound_log_words(want)
                    ),
                ));
                jobs.push(Job::SoundLog(want));
            }
        }
        (lines, jobs)
    }

    /// Every audio setting the game has is on (ticked, or already set), as
    /// the script's `game_audio_settings_done`.
    fn audio_done(&self) -> bool {
        let mut audio = self
            .fixes
            .iter()
            .filter(|f| f.category == Category::Audio)
            .peekable();
        audio.peek().is_some()
            && audio.all(|f| self.ticked.contains(&f.title) || f.status == Status::Already)
    }

    /// Starts the jobs on a worker thread, which the caller follows.
    pub fn start_run(&self, jobs: Vec<Job>) -> run::RunView {
        run::start(
            jobs,
            self.facts.clone(),
            self.game.clone(),
            self.installed.clone(),
            self.home.clone(),
            self.untested,
        )
    }

    /// Reads the game again, after a change or a "Check again".
    pub fn reload(&mut self) {
        // The build lists are looked up again only if they never arrived.
        let look_up = self.build_info.is_none() && self.builds_rx.is_some();
        let mut fresh = Panel::open_via(
            &self.name,
            &self.facts.game_dir,
            self.game.clone(),
            &self.home,
            self.prefs.clone(),
            look_up,
            self.facts.via.as_deref(),
        );
        if let Some(info) = self.build_info.take() {
            fresh.set_build_info(info);
        }
        *self = fresh;
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;
    use crate::engine::builds::Build;

    #[test]
    fn an_installed_game_whose_prefix_is_gone_still_opens_its_page() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        touch(&game.join("dsound.dll"), "x");
        touch(
            &game.join(crate::engine::manifest::FILE_NAME),
            &format!(
                "{}\n{}/dsound.dll\n",
                crate::engine::manifest::HEADER,
                game.display()
            ),
        );
        std::fs::remove_dir_all(home.join(".local/share/Steam/steamapps/compatdata/424242"))
            .unwrap();
        let p = Panel::open("Test Game", &game, None, &home);
        assert!(p.installed.is_some());
        assert!(p.facts.prefix.is_none());
        assert_eq!(p.gate, None, "uninstall stays reachable");
    }

    #[test]
    fn apply_on_an_installed_game_reinstalls_only_for_install_choices() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        touch(&game.join("alsoft.ini"), "[general]\nchannels=surround51\n");
        touch(&game.join("dsound.dll"), "x");
        touch(
            &game.join(crate::engine::manifest::FILE_NAME),
            &format!(
                "{}\n{g}/dsound.dll\n{g}/alsoft.ini\n",
                crate::engine::manifest::HEADER,
                g = game.display()
            ),
        );
        let mut p = Panel::open("Test Game", &game, None, &home);
        assert!(p.installed.is_some());
        assert_eq!(p.speakers(), Speakers::surround(Layout::Surround51));
        let (lines, jobs) = p.changes();
        assert!(lines.is_empty() && jobs.is_empty());

        pick(&mut p, RowKind::Speakers, 0);
        let (lines, jobs) = p.changes();
        assert_eq!(lines.len(), 1);
        assert!(matches!(jobs[..], [Job::Speakers(_)]));

        // Adding VC++ goes into the prefix as it is, with no reinstall.
        assert_eq!(p.row(RowKind::Vcrun).unwrap().value(), "Skip");
        pick(&mut p, RowKind::Vcrun, 1);
        let (lines, jobs) = p.changes();
        assert_eq!(lines.len(), 2);
        assert!(matches!(jobs[..], [Job::Vcrun(_), Job::Speakers(_)]));
        pick(&mut p, RowKind::Vcrun, 0);

        // Each build is its own choice: Latest DSOAL (after Keep) leaves
        // OpenAL Soft as it is, which with no version recorded is the newest
        // numbered one.
        pick(&mut p, RowKind::DsoalBuild, 1);
        let (_, jobs) = p.changes();
        assert!(matches!(
            &jobs[..],
            [Job::Install { plan, .. }]
                if plan.dsoal_build == Build::Numbered && plan.openal_build == Build::Numbered
        ));
    }

    #[test]
    fn eax_unified_on_an_installed_game_starts_on_what_it_has_and_adds_in_place() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        touch(&game.join("dsound.dll"), "x");
        let manifest = game.join(crate::engine::manifest::FILE_NAME);
        touch(
            &manifest,
            &format!(
                "{}\n{}/dsound.dll\n",
                crate::engine::manifest::HEADER,
                game.display()
            ),
        );
        let mut p = Panel::open("Test Game", &game, None, &home);
        p.facts.wants_eax_unified = true;
        p.build();
        assert_eq!(p.row(RowKind::EaxUnified).unwrap().value(), "Skip");
        assert!(!p.extras_on().unwrap().eax_unified);
        pick(&mut p, RowKind::EaxUnified, 0);
        let (_, jobs) = p.changes();
        assert!(matches!(jobs[..], [Job::EaxUnified(_)]));

        // Recorded: it starts on Install, and taking it out reinstalls.
        touch(
            &manifest,
            &format!(
                "{}\n{}/dsound.dll\nEAXUNIFIED\n",
                crate::engine::manifest::HEADER,
                game.display()
            ),
        );
        let mut p = Panel::open("Test Game", &game, None, &home);
        p.facts.wants_eax_unified = true;
        p.build();
        assert_eq!(p.row(RowKind::EaxUnified).unwrap().value(), "Install it");
        assert!(p.extras_on().unwrap().eax_unified);
        pick(&mut p, RowKind::EaxUnified, 1);
        let (_, jobs) = p.changes();
        assert!(matches!(jobs[..], [Job::Install { .. }]));
    }

    #[test]
    fn directmusic_is_always_listed_and_the_profile_picks_where_it_starts() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        let mut p = Panel::open("Test Game", &game, None, &home);
        assert_eq!(p.row(RowKind::DirectMusic).unwrap().value(), "Skip");
        assert!(!p.plan().directmusic);
        pick(&mut p, RowKind::DirectMusic, 1);
        assert!(p.plan().directmusic, "any game can opt in");

        p.facts.wants_directmusic = true;
        p.build();
        assert_eq!(p.row(RowKind::DirectMusic).unwrap().value(), "Install it");
        assert!(p.plan().directmusic);
        pick(&mut p, RowKind::DirectMusic, 0);
        assert!(!p.plan().directmusic);

        // Installed without it: opens on Skip, and choosing it reinstalls.
        touch(&game.join("dsound.dll"), "x");
        touch(
            &game.join(crate::engine::manifest::FILE_NAME),
            &format!(
                "{}\n{}/dsound.dll\n",
                crate::engine::manifest::HEADER,
                game.display()
            ),
        );
        let mut p = Panel::open("Test Game", &game, None, &home);
        p.facts.wants_directmusic = true;
        p.build();
        assert_eq!(p.row(RowKind::DirectMusic).unwrap().value(), "Skip");
        pick(&mut p, RowKind::DirectMusic, 1);
        let (_, jobs) = p.changes();
        assert!(matches!(jobs[..], [Job::Install { .. }]));

        // With it in the prefix, nothing needs doing, and leaving it is no change.
        let prefix = p.facts.prefix.clone().expect("the game has a prefix");
        touch(
            &prefix.join("drive_c/windows/syswow64/dmusic.dll"),
            "native",
        );
        p.build();
        assert_eq!(
            p.row(RowKind::DirectMusic).unwrap().value(),
            "Already there"
        );
        assert!(!p.plan().directmusic);
        pick(&mut p, RowKind::DirectMusic, 1);
        assert!(p.changes().1.is_empty(), "no reinstall for leaving it");
    }

    #[test]
    fn the_cpu_limit_row_shows_only_when_the_profile_flags_it_and_starts_on() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        assert!(p.row(RowKind::CpuLimit).is_none());
        assert!(!p.plan().cpu_limit);
        p.facts.wants_cpu_limit = true;
        p.build();
        let row = p.row(RowKind::CpuLimit).expect("the row");
        assert_eq!(row.title, "CPU thread limit");
        assert_eq!(row.chosen, 1, "On for a new install");
        assert!(p.plan().cpu_limit);
        pick(&mut p, RowKind::CpuLimit, 0);
        assert!(!p.plan().cpu_limit);
    }

    #[test]
    fn the_preflight_lists_what_was_found_and_flags_problems() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let mut p = ready(&home);
        let lines = p.status_lines();
        let got: Vec<(&str, &str, Check)> = lines
            .iter()
            .map(|l| (l.label, l.value.as_str(), l.level))
            .collect();
        assert_eq!(
            got,
            [
                ("Exe", "game.exe", Check::Ok),
                (
                    "Location",
                    "~/.local/share/Steam/steamapps/common/Test Game",
                    Check::Ok
                ),
                ("Store", "Steam", Check::Ok),
                ("ID", "424242", Check::Ok),
                ("Audio", "unknown, using DirectSound3D", Check::Unknown),
                ("Arch", "32-bit", Check::Ok),
                (
                    "Prefix",
                    "~/.local/share/Steam/steamapps/compatdata/424242/pfx",
                    Check::Ok
                ),
                ("Wine", "Proton", Check::Ok),
            ]
        );
        assert_eq!(p.preflight_verdict(), "Ready to install.");

        p.facts.prefix = None;
        let prefix = p
            .status_lines()
            .into_iter()
            .find(|l| l.label == "Prefix")
            .unwrap();
        assert_eq!(prefix.level, Check::Fail);
        assert_eq!(prefix.value, "none yet: run the game once");
        assert_eq!(p.preflight_verdict(), "Not ready.");
    }

    #[test]
    fn the_preflight_names_irori_as_the_games_store_launcher() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let mut p = ready(&home);
        p.facts.store = Some(Store::Gog);
        p.facts.id = "100".into();
        p.facts.irori = Some(crate::engine::irori::IroriGame {
            prefix: None,
            source: None,
            gog_app: "100".into(),
            id: "100".into(),
            title: "Test Game".into(),
            root: home.join(".config/irori"),
            library: crate::engine::irori::Library::Gog,
            pinned: false,
        });
        p.facts.launcher = Some(
            crate::engine::launcher::target::Target::irori(
                &home.join(".config/irori"),
                "gog",
                "100",
            )
            .unwrap(),
        );

        let store = p
            .status_lines()
            .into_iter()
            .find(|line| line.label == "Store")
            .unwrap();
        assert_eq!(store.value, "GOG, through Irori");
    }

    #[test]
    fn a_game_on_iroris_global_prefix_warns_that_others_share_it() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let mut p = ready(&home);
        p.facts.prefix = Some(home.join("Prefixes/Global"));
        p.facts.irori = Some(crate::engine::irori::IroriGame {
            prefix: p.facts.prefix.clone(),
            source: Some(crate::engine::irori::PrefixSource::Global),
            gog_app: "100".into(),
            id: "100".into(),
            title: "Test Game".into(),
            root: home.join(".config/irori"),
            library: crate::engine::irori::Library::Gog,
            pinned: false,
        });

        let prefix = p
            .status_lines()
            .into_iter()
            .find(|line| line.label == "Prefix")
            .unwrap();
        assert!(matches!(prefix.level, Check::Warn));
        assert!(prefix.value.ends_with(", Irori's global one"));
    }

    #[test]
    fn install_shows_what_it_will_do_first() {
        let tmp = tempfile::tempdir().unwrap();
        let p = ready(&tmp.path().join("home"));
        assert!(!p.blocked());
        let r = p.review_install();
        assert_eq!(r.title, "Install");
        assert_eq!(r.heading, "Ready to restore EAX in Test Game:");
        assert!(!r.caution);
        assert!(r
            .lines
            .iter()
            .any(|(l, v)| l == "Audio engine" && v == "DSOAL with OpenAL Soft"));
        assert!(matches!(r.jobs[..], [Job::Install { .. }]));
    }

    #[test]
    fn review_apply_lists_the_change_and_its_job() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = installed(&tmp.path().join("home"));
        pick(&mut p, RowKind::Speakers, 0);
        let r = p.review_apply();
        assert_eq!(r.title, "Apply changes");
        assert_eq!(r.lines.len(), 1);
        assert!(matches!(r.jobs[..], [Job::Speakers(_)]));
    }

    #[test]
    fn uninstall_view_is_none_for_a_game_with_nothing_installed() {
        let tmp = tempfile::tempdir().unwrap();
        let p = ready(&tmp.path().join("home"));
        assert!(p.uninstall_view().is_none());
    }

    #[test]
    fn uninstall_view_makes_a_job_that_removes_the_files() {
        let tmp = tempfile::tempdir().unwrap();
        let p = installed(&tmp.path().join("home"));
        let v = p.uninstall_view().expect("something to uninstall");
        let Job::Uninstall { choices, .. } = v.job() else {
            panic!("not an uninstall job");
        };
        assert!(!choices.remove.is_empty());
    }

    #[test]
    fn a_partly_set_up_game_names_what_is_missing_and_finishes_with_an_override() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = installed(&tmp.path().join("home"));
        assert_eq!(p.missing(), Some("the DLL override"));
        let lines = p.status_lines();
        let over = lines.iter().find(|l| l.label == "DLL override").unwrap();
        assert_eq!((over.level, over.value.as_str()), (Check::Warn, "not set"));
        p.set_row(
            RowKind::Override,
            usize::from(p.facts.launcher.is_some()) + 1,
        );
        assert_eq!(p.plan().over, Override::Manual);
        let Job::Install { plan, .. } = p.finish_job() else {
            panic!("not an install job");
        };
        assert_ne!(plan.over, Override::Manual);
        let dir = p.installed.as_ref().unwrap().game_dir.clone();
        std::fs::remove_file(dir.join("dsound.dll")).unwrap();
        assert_eq!(p.missing(), Some("its files and the DLL override"));
    }

    #[test]
    fn set_row_changes_the_plan() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        let before = p.plan().speakers;
        assert!(p.set_row(RowKind::Speakers, 2));
        assert_eq!(p.row(RowKind::Speakers).unwrap().chosen, 2);
        assert_ne!(p.plan().speakers, before);
    }

    #[test]
    fn set_row_ignores_an_index_that_isnt_there() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        let before = p.row(RowKind::Speakers).unwrap().chosen;
        assert!(!p.set_row(RowKind::Speakers, 999));
        assert_eq!(p.row(RowKind::Speakers).unwrap().chosen, before);
    }

    #[test]
    fn set_ticked_ignores_a_setting_that_isnt_there() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        assert!(!p.set_ticked("No such setting", true));
    }

    #[test]
    fn the_dsoal_build_is_only_offered_while_the_engine_uses_dsoal() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        pick(&mut p, RowKind::DsoalBuild, 0);
        pick(&mut p, RowKind::Engine, 1);
        assert!(p.row(RowKind::DsoalBuild).is_none());
        assert!(p.row(RowKind::OpenalBuild).is_some());
        // Back to DSOAL: the row returns under the engine, as it was left.
        pick(&mut p, RowKind::Engine, 0);
        let sound: Vec<RowKind> = p.sections[0].rows.iter().map(|r| r.kind).collect();
        assert_eq!(
            sound[..3],
            [RowKind::Engine, RowKind::DsoalBuild, RowKind::OpenalBuild]
        );
        assert_eq!(p.plan().dsoal_build, Build::Numbered);
    }

    #[test]
    fn a_page_opened_on_the_install_folder_moves_to_the_exes_folder() {
        // BioShock: the library gives the install's top folder, the exe is in
        // Builds/Release and names "openal32.dll" in lower case, and a
        // launcher DLL beside the top folder only mentions DirectSound.
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let top = steam_game(&home);
        std::fs::remove_file(top.join("game.exe")).unwrap();
        touch(&top.join("Redist/dxsetup.dll"), "DirectSound dsound.dll");
        let release = top.join("Builds/Release");
        std::fs::create_dir_all(&release).unwrap();
        let pe = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/pe32.exe");
        let mut exe = std::fs::read(pe).unwrap();
        exe.extend_from_slice(b"openal32.dll\0dsound.dll\0");
        std::fs::write(release.join("Bioshock.exe"), exe).unwrap();
        let game = profile(r#"{"api":"openal","versions":["4.0"]}"#);
        let game = crate::db::Game {
            exe: "Bioshock.exe".into(),
            ..game
        };
        let p = Panel::open("BioShock", &top, Some(game), &home);
        assert_eq!(p.facts.game_dir, release);
        let lines = p.status_lines();
        assert_eq!(lines[0].label, "Exe");
        assert_eq!(lines[0].value, "Bioshock.exe");
        assert!(
            lines[1].value.ends_with("Test Game/Builds/Release"),
            "{}",
            lines[1].value
        );
        // The exe names both, so the files agree with the profile's OpenAL.
        let audio = lines.iter().find(|l| l.label == "Audio").unwrap();
        assert_eq!(
            (audio.level, audio.value.as_str()),
            (Check::Ok, "OpenAL (Bioshock.exe)")
        );
    }

    #[test]
    fn when_the_files_disagree_the_status_says_which_says_what() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        p.facts.profile_api = Some("openal".into());
        p.facts.files_api = Some(crate::engine::detect::ApiEvidence {
            api: crate::engine::detect::Api::DirectSound3d,
            ds_file: "Galaxy.dll".into(),
            openal_file: String::new(),
        });
        let audio = p
            .status_lines()
            .into_iter()
            .find(|l| l.label == "Audio")
            .unwrap();
        assert_eq!(audio.level, Check::Warn);
        assert_eq!(audio.value, "files say DirectSound3D, profile says OpenAL");
    }

    #[test]
    fn when_the_files_dont_say_the_preflight_leans_on_the_profile() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        let audio = |p: &Panel| {
            p.status_lines()
                .into_iter()
                .find(|l| l.label == "Audio")
                .map(|l| (l.level, l.value))
                .unwrap()
        };
        p.facts.profile_api = Some("openal".into());
        p.facts.files_api = None;
        assert_eq!(audio(&p), (Check::Ok, "OpenAL (profile)".to_string()));
        // With no profile either, it's a guess.
        p.facts.profile_api = None;
        assert_eq!(
            audio(&p),
            (Check::Unknown, "unknown, using DirectSound3D".to_string())
        );
    }

    #[test]
    fn a_config_file_the_game_hasnt_made_yet_is_a_warning() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        p.fixes = vec![fix("Enable EAX", Status::Missing, &["s_useEAXReverb"])];
        let config = p
            .status_lines()
            .into_iter()
            .find(|l| l.label == "Config")
            .unwrap();
        assert_eq!(config.level, Check::Warn);
        assert_eq!(config.value, "no Quake4Config.cfg yet: run the game once");
        // A warning isn't a failure: still ready.
        assert_eq!(p.preflight_verdict(), "Ready to install.");
    }

    #[test]
    fn the_build_lists_fill_in_and_keep_whats_chosen() {
        use crate::build_choice::{BuildInfo, NUMBERED};
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        assert_eq!(p.row(RowKind::DsoalBuild).unwrap().keys, [NUMBERED]);
        p.set_build_info(BuildInfo {
            catalog: crate::engine::builds::Catalog {
                dsoal: vec!["r697".into(), "r690".into()],
                openal: Vec::new(),
            },
            ..BuildInfo::default()
        });
        pick(&mut p, RowKind::DsoalBuild, 2);
        let labels: Vec<String> = p
            .row(RowKind::DsoalBuild)
            .unwrap()
            .options
            .iter()
            .map(|o| o.label.clone())
            .collect();
        assert_eq!(labels, ["Latest r697", "r697", "r690"]);
        // An exact build goes to the install as that version.
        assert_eq!(p.plan().dsoal_build, Build::Exact("r690".into()));
        // A newer list keeps r690 chosen, still a change from the default.
        p.set_build_info(BuildInfo {
            catalog: crate::engine::builds::Catalog {
                dsoal: vec!["r698".into(), "r697".into(), "r690".into()],
                openal: Vec::new(),
            },
            ..BuildInfo::default()
        });
        let r = p.row(RowKind::DsoalBuild).unwrap();
        assert_eq!(r.value(), "r690");
        assert!(r.changed());
    }

    #[test]
    fn the_saved_switch_offers_unverified_settings() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let dir = steam_game(&home);
        let game: Game = serde_json::from_value(serde_json::json!({
            "name": "Test Game",
            "game_config": {"files": {"a.ini": {"format": "ini", "locations": ["game:a.ini"]}}, "audio_settings": [
                {"title": "Unproven", "changes": {"a.ini": {"A": {"b": "1"}}}}
            ]},
            "install": {"alsoft_ini": {"general": {"rear": "1"}}}
        }))
        .unwrap();
        for on in [false, true] {
            let prefs = crate::prefs::Prefs {
                unverified_settings: on,
                ..Default::default()
            };
            let mut p =
                Panel::open_with("Test Game", &dir, Some(game.clone()), &home, prefs, false);
            p.facts.prefix = Some(home.join(".local/share/Steam/steamapps/compatdata/424242/pfx"));
            p.build();
            // The variable turns it on whatever the switch says.
            let on = on || ops::untested_from_env();
            assert_eq!(p.fixes.iter().any(|f| f.title == "Unproven"), on);
            assert_eq!(p.row(RowKind::Profile).is_some(), on);
        }
    }

    #[test]
    fn a_reinstall_keeps_the_profile_s_sound_values() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let dir = steam_game(&home);
        let game: Game = serde_json::from_value(serde_json::json!({
            "name": "Test Game",
            "install": {"alsoft_ini": {"general": {"rear": "1"}}, "alsoft_verified": true}
        }))
        .unwrap();
        touch(&dir.join("dsound.dll"), "x");
        touch(
            &dir.join(crate::engine::manifest::FILE_NAME),
            &format!(
                "{}\n{d}/dsound.dll\n{d}/alsoft.ini\n",
                crate::engine::manifest::HEADER,
                d = dir.display()
            ),
        );
        for (ini, kept) in [("[general]\nrear = 1\n", 1), ("[general]\n", 0)] {
            touch(&dir.join("alsoft.ini"), ini);
            let mut p = Panel::open("Test Game", &dir, Some(game.clone()), &home);
            p.build();
            assert!(!p.has_changes(), "{ini:?}");
            assert_eq!(p.plan().alsoft_overrides.len(), kept, "{ini:?}");
            // And the choice can be turned round.
            pick(&mut p, RowKind::Profile, kept);
            assert_eq!(p.plan().alsoft_overrides.len(), 1 - kept);
            assert!(p.has_changes());
        }
    }

    #[test]
    fn a_new_install_starts_on_the_saved_defaults() {
        use crate::prefs::{BuildPref, OverridePref, Prefs, SpeakerPref, VcPref};
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        p.prefs = Prefs {
            dsoal_build: BuildPref("rolling".into()),
            openal_build: BuildPref("1.24.3".into()),
            over: OverridePref::Manual,
            vcrun: VcPref::InstallIfMissing,
            speakers: SpeakerPref::Surround51,
            ..Prefs::default()
        };
        p.build();
        let plan = p.plan();
        // A saved "rolling" from before reads as Latest.
        assert_eq!(plan.dsoal_build, Build::Numbered);
        // A saved version is listed even before the list arrives.
        assert_eq!(plan.openal_build, Build::Exact("1.24.3".into()));
        assert_eq!(plan.over, Override::Manual);
        assert_eq!(plan.vcrun, Vcrun::Install);
        assert_eq!(plan.speakers, Speakers::surround(Layout::Surround51));
        // They're where the page starts, not changes the player made.
        assert!(!p.rows().any(Row::changed));

        // Launch options with no launcher to put them in: the registry.
        p.prefs.over = OverridePref::LaunchOptions;
        p.facts.launcher = None;
        p.build();
        assert_eq!(p.plan().over, Override::Registry);
    }

    #[test]
    fn each_vc_default_picks_its_choice_with_the_runtime_there_or_not() {
        use crate::prefs::VcPref;
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        for (pref, present, want) in [
            (VcPref::UseIfThere, false, Vcrun::Skip),
            (VcPref::UseIfThere, true, Vcrun::OverridesOnly),
            (VcPref::InstallIfMissing, false, Vcrun::Install),
            (VcPref::InstallIfMissing, true, Vcrun::OverridesOnly),
            (VcPref::LeaveAlone, false, Vcrun::Skip),
            (VcPref::LeaveAlone, true, Vcrun::Skip),
        ] {
            p.prefs.vcrun = pref;
            p.facts.vcrun_present = present;
            p.build();
            assert_eq!(p.plan().vcrun, want, "{pref:?}, present: {present}");
        }
    }

    #[test]
    fn a_patch_that_removed_eax_with_a_fix_in_place_still_installs() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        let g = profile(r#"{"status":"removed_by_patch","fix_in_place":true,"fix":"Roll back."}"#);
        let mut p = Panel::open("Test Game", &game, Some(g), &home);
        p.facts.prefix = Some(home.join(".local/share/Steam/steamapps/compatdata/424242/pfx"));
        p.build();
        assert!(p.problem.is_none());
        assert!(!p.blocked());
    }

    #[test]
    fn a_fail_in_the_status_card_stops_a_fresh_install() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        std::fs::remove_file(game.join("game.exe")).unwrap();
        let p = Panel::open("Test Game", &game, None, &home);
        assert!(p.problem.is_none(), "{:?}", p.problem);
        let exe = p
            .status_lines()
            .into_iter()
            .find(|l| l.label == "Exe")
            .unwrap();
        assert_eq!(exe.level, Check::Fail);
        assert!(p.blocked());
        assert_eq!(p.preflight_verdict(), "Not ready.");
    }

    #[test]
    fn a_steam_game_without_protontricks_says_so() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        let mut p = Panel::open("Test Game", &game, None, &home);
        p.facts.runner = None;
        let wine = p
            .status_lines()
            .into_iter()
            .find(|l| l.label == "Wine")
            .unwrap();
        assert_eq!(
            (wine.level, wine.value.as_str()),
            (Check::Fail, "protontricks isn't installed")
        );
        assert!(p.blocked());
    }

    #[test]
    fn a_game_folder_that_cant_be_written_stops_the_install() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        std::fs::set_permissions(&game, std::fs::Permissions::from_mode(0o555)).unwrap();
        // root can write anywhere, so there's nothing to see then.
        if crate::engine::files::writable(&game) {
            std::fs::set_permissions(&game, std::fs::Permissions::from_mode(0o755)).unwrap();
            return;
        }
        let p = Panel::open("Test Game", &game, None, &home);
        std::fs::set_permissions(&game, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(p.facts.unwritable, std::slice::from_ref(&game));
        let why = p.problem.as_deref().unwrap();
        assert!(why.contains("can't be written to"), "{why}");
        assert!(p.blocked());
    }

    #[test]
    fn a_missing_tool_stops_the_install() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        let mut p = Panel::open("Test Game", &game, None, &home);
        p.facts.missing_tools = vec!["curl", "unzip"];
        p.build();
        let tools = p
            .status_lines()
            .into_iter()
            .find(|l| l.label == "Tools")
            .unwrap();
        assert_eq!(tools.level, Check::Fail);
        assert_eq!(tools.value, "curl, unzip missing");
        assert_eq!(
            p.problem.as_deref(),
            Some("curl and unzip aren't installed, and restoring EAX needs them to download and unpack its files.\nInstall them with your distro's package manager, then check again.")
        );
        assert!(p.blocked());
    }

    #[test]
    fn a_game_whose_eax_already_works_asks_before_installing() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        let g = profile(r#"{"status":"built_in"}"#);
        let p = Panel::open("Test Game", &game, Some(g), &home);
        let eax = p
            .status_lines()
            .into_iter()
            .find(|l| l.label == "EAX")
            .unwrap();
        assert_eq!(eax.level, Check::Warn);
        assert!(!p.blocked());
        let r = p.review_install();
        assert!(
            r.heading.contains("already has working EAX"),
            "{}",
            r.heading
        );
        assert!(r.heading.contains("Install anyway?"), "{}", r.heading);
        // The answer starts on No, as the script's question is (y/N).
        assert!(r.caution);
    }

    #[test]
    fn a_linux_version_gives_the_way_to_the_windows_one_for_its_store() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        std::fs::remove_file(game.join("game.exe")).unwrap();
        let elf = game.join("game");
        touch(&elf, "\x7fELF\x01\x01\x01");
        std::fs::set_permissions(&elf, std::fs::Permissions::from_mode(0o755)).unwrap();
        // KOTOR II's case: the database names the beta branch that keeps EAX,
        // which beats forcing Proton.
        let g = crate::db::Database::parse(
            r#"{"games":[{"id":"t","name":"Test Game","stores":{"steam":{"id":424242,"beta_branch":"legacypc"}}}]}"#,
        )
        .unwrap()
        .games
        .remove(0);
        let mut p = Panel::open("Test Game", &game, Some(g), &home);
        assert_eq!(p.gate, Some(Gate::LinuxBuild));
        let lines = p.gate_lines().unwrap();
        assert_eq!(lines.len(), 5);
        // Steam only switches branches once a Proton version is forced.
        assert!(lines[2].contains("Compatibility"), "{}", lines[2]);
        assert!(
            lines[3].contains("Game Versions & Betas") && lines[3].contains("'legacypc'"),
            "{}",
            lines[3]
        );
        assert_eq!(
            lines[4],
            "Launch Test Game once, close it, and check again."
        );

        // With no branch in the database, Steam's way is forcing Proton, a step a line.
        p.game = None;
        let lines = p.gate_lines().unwrap();
        assert_eq!(lines.len(), 5);
        assert!(lines[2].contains("Compatibility") && lines[2].len() < 100);

        // On GOG, Heroic reinstalls it as Windows.
        p.facts.store = Some(Store::Gog);
        assert!(p.gate_lines().unwrap()[1].contains("Heroic"));
        p.facts.irori = Some(crate::engine::irori::IroriGame {
            prefix: None,
            source: None,
            gog_app: "100".into(),
            id: "100".into(),
            title: "Test Game".into(),
            root: home.join(".config/irori"),
            library: crate::engine::irori::Library::Gog,
            pinned: false,
        });
        assert!(p.gate_lines().unwrap()[1].contains("Irori"));
        p.facts.irori = None;

        // Installed anyway: the page stays, so uninstall is still reachable.
        touch(
            &game.join(crate::engine::manifest::FILE_NAME),
            &format!(
                "{}\n{}/dsound.dll\n",
                crate::engine::manifest::HEADER,
                game.display()
            ),
        );
        touch(&game.join("dsound.dll"), "x");
        let p = Panel::open("Test Game", &game, None, &home);
        assert!(p.installed.is_some());
        assert_eq!(p.gate, None);
    }

    /// The page numbers every line after the first, so the database's steps
    /// come one action a line and the version goes in the opening sentence.
    #[test]
    fn rollback_steps_come_a_line_each_with_the_version_up_front() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        let g = crate::db::Database::parse(
            r#"{"games":[{"id":"t","name":"Test Game","stores":{"steam":{"id":424242,"beta_branch":"legacypc",
              "rollback_version":"1.0b · 2019-05-29","rollback_steps":"Open Properties.\nPick Betas.\n"}},
              "eax":{"status":"removed_by_patch","fix_in_place":true}}]}"#,
        )
        .unwrap()
        .games
        .remove(0);
        let p = Panel::open("Test Game", &game, Some(g), &home);
        assert_eq!(
            p.gate_lines().unwrap(),
            [
                "The current build of Test Game has no EAX, because an update removed it. The version to go back to is 1.0b · 2019-05-29.",
                "Open Properties.",
                "Pick Betas.",
                "Then check again.",
            ]
        );
    }

    #[test]
    fn a_patched_out_game_waits_for_its_eax_beta_branch() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        let g = crate::db::Database::parse(
            r#"{"games":[{"id":"t","name":"Test Game","stores":{"steam":{"id":424242,"beta_branch":"legacypc"}},
              "eax":{"status":"removed_by_patch","fix_in_place":true,"fix":"Roll back."}}]}"#,
        )
        .unwrap()
        .games
        .remove(0);
        // On Steam's default branch there's nothing to install until the
        // player switches: the steps are given instead of the choices.
        let p = Panel::open("Test Game", &game, Some(g.clone()), &home);
        assert_eq!(p.facts.eax_caution(&g), Some(EaxCaution::NotRolledBack));
        assert_eq!(p.gate, Some(Gate::NotRolledBack));
        assert_eq!(
            p.gate_lines().unwrap(),
            [
                "The current build of Test Game has no EAX, because an update removed it.",
                "Roll back.",
                "Then check again.",
            ]
        );
        let acf = home.join(".local/share/Steam/steamapps/appmanifest_424242.acf");
        let text = std::fs::read_to_string(&acf).unwrap();
        let text = text.replace(
            "}\n",
            "\t\"MountedConfig\"\n\t{\n\t\t\"BetaKey\"\t\t\"legacypc\"\n\t}\n}\n",
        );
        std::fs::write(&acf, text).unwrap();
        let p = Panel::open("Test Game", &game, Some(g.clone()), &home);
        assert_eq!(p.facts.beta_branch, "legacypc");
        assert_eq!(p.facts.eax_caution(&g), None);
        assert_eq!(p.gate, None);
    }

    #[test]
    fn a_companion_app_with_no_prefix_is_named_in_the_status_card() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        let mut p = Panel::open("Test Game", &game, None, &home);
        p.facts.companions = vec![crate::engine::detect::CompanionApp {
            app_id: "9800".into(),
            name: "Resurrection of Evil".into(),
            prefix: None,
        }];
        let also = p
            .status_lines()
            .into_iter()
            .find(|l| l.label == "Also")
            .unwrap();
        assert_eq!(also.level, Check::Warn);
        assert_eq!(
            also.value,
            "Resurrection of Evil has no prefix yet: run it once"
        );
        assert!(!p.blocked());
    }

    #[test]
    fn directmusic_goes_in_without_the_fix_but_only_once() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        let prefix = tmp.path().join("pfx");
        p.facts.prefix = Some(prefix.clone());
        assert!(p.directmusic_job().is_none(), "no drive_c yet");
        let system = prefix.join("drive_c/windows/syswow64");
        std::fs::create_dir_all(&system).unwrap();
        assert!(matches!(
            p.directmusic_job(),
            Some(Job::DirectMusic(Engine::OpenAlSoft))
        ));
        for dll in ["dmusic.dll", "dsound.dll"] {
            std::fs::write(system.join(dll), b"MZ the real one").unwrap();
        }
        assert!(p.directmusic_job().is_none(), "already there");
    }

    #[test]
    fn sound_log_job_is_none_before_install() {
        let tmp = tempfile::tempdir().unwrap();
        let p = ready(&tmp.path().join("home"));
        assert!(p.sound_log_job().is_none());
    }

    #[test]
    fn sound_log_job_is_none_without_a_launcher() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = installed(&tmp.path().join("home"));
        p.facts.launcher = None;
        assert!(p.sound_log_job().is_none());
    }

    #[test]
    fn sound_log_job_turns_it_on_when_off_and_off_when_on() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = installed(&tmp.path().join("home"));
        use crate::engine::launcher::target::{Launcher, Target};
        // Heroic's settings for the game, which is where the log is switched on.
        p.facts.launcher = Some(Target {
            launcher: Launcher::Heroic,
            file: tmp.path().join("1.json"),
            id: "1".into(),
        });
        p.sound_log_on = false;
        assert!(matches!(
            p.sound_log_job(),
            Some(Job::SoundLog(Some(LogLevel::Basic)))
        ));
        p.sound_log_on = true;
        assert!(matches!(p.sound_log_job(), Some(Job::SoundLog(None))));
    }

    #[test]
    fn the_sound_log_switch_only_stages_a_change_for_apply() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = installed(&tmp.path().join("home"));
        use crate::engine::launcher::target::{Launcher, Target};
        let file = tmp.path().join("1.json");
        std::fs::write(&file, r#"{"1":{}}"#).unwrap();
        p.facts.launcher = Some(Target {
            launcher: Launcher::Heroic,
            file: file.clone(),
            id: "1".into(),
        });
        p.sound_log_on = false;
        p.sound_log_want = false;
        assert!(!p.has_changes(), "nothing changed yet");

        assert!(p.set_sound_log(true));
        assert!(p.has_changes());
        let (lines, jobs) = p.changes();
        assert!(lines.contains(&("Sound log".to_string(), "Off → On".to_string())));
        assert!(matches!(
            jobs.as_slice(),
            [Job::SoundLog(Some(LogLevel::Basic))]
        ));
        // Nothing was written to the launcher by flipping the switch.
        assert_eq!(std::fs::read_to_string(&file).unwrap(), r#"{"1":{}}"#);

        // Flipping it back is no change.
        assert!(p.set_sound_log(false));
        assert!(!p.has_changes());
    }

    #[test]
    fn a_first_install_can_turn_the_sound_log_on() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        use crate::engine::launcher::target::{Launcher, Target};
        p.facts.launcher = Some(Target {
            launcher: Launcher::Heroic,
            file: tmp.path().join("1.json"),
            id: "1".into(),
        });
        assert!(p.set_sound_log(true));
        let r = p.review_install();
        assert!(r
            .lines
            .contains(&("Sound log".to_string(), "On (Basic)".to_string())));
        assert!(matches!(
            r.jobs.as_slice(),
            [Job::Install { .. }, Job::SoundLog(Some(LogLevel::Basic))]
        ));
        p.set_sound_log_level(LogLevel::Full);
        assert!(matches!(
            p.review_install().jobs.as_slice(),
            [Job::Install { .. }, Job::SoundLog(Some(LogLevel::Full))]
        ));
        p.set_sound_log(false);
        assert_eq!(p.review_install().jobs.len(), 1);
    }

    #[test]
    fn the_sound_log_level_is_staged_and_only_where_dsoal_has_two() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = installed(&tmp.path().join("home"));
        use crate::engine::launcher::target::{Launcher, Target};
        p.facts.launcher = Some(Target {
            launcher: Launcher::Heroic,
            file: tmp.path().join("1.json"),
            id: "1".into(),
        });
        p.set_sound_log(true);
        p.set_sound_log_level(LogLevel::Full);
        // No DSOAL in the game folder, so there's only the basic level.
        assert!(!p.sound_log_has_levels());
        assert!(matches!(
            p.changes().1.as_slice(),
            [Job::SoundLog(Some(LogLevel::Basic))]
        ));

        std::fs::create_dir_all(&p.facts.game_dir).unwrap();
        std::fs::write(p.facts.game_dir.join("dsoal-aldrv.dll"), "").unwrap();
        let (lines, jobs) = p.changes();
        assert!(lines.contains(&("Sound log".to_string(), "Off → On (Full)".to_string())));
        assert!(matches!(
            jobs.as_slice(),
            [Job::SoundLog(Some(LogLevel::Full))]
        ));

        // Already on at Basic: choosing Full is a change, choosing Basic isn't.
        p.sound_log_on = true;
        p.sound_log_level = Some(LogLevel::Basic);
        let (lines, _) = p.changes();
        assert!(lines.contains(&(
            "Sound log".to_string(),
            "On (Basic) → On (Full)".to_string()
        )));
        p.set_sound_log_level(LogLevel::Basic);
        assert!(!p.has_changes());
    }

    #[test]
    fn the_sound_log_switch_needs_a_launcher() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = installed(&tmp.path().join("home"));
        p.facts.launcher = None;
        assert!(!p.set_sound_log(true));
    }

    #[test]
    fn sound_log_job_at_sets_the_level_and_leaves_a_game_already_there_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = installed(&tmp.path().join("home"));
        use crate::engine::launcher::target::{Launcher, Target};
        p.facts.launcher = Some(Target {
            launcher: Launcher::Heroic,
            file: tmp.path().join("1.json"),
            id: "1".into(),
        });
        touch(&p.facts.game_dir.join("dsoal-aldrv.dll"), "MZ");
        let (basic, full) = (Some(LogLevel::Basic), Some(LogLevel::Full));

        p.sound_log_on = false;
        assert!(p.sound_log_job_at(None).is_none(), "already off");
        assert!(matches!(p.sound_log_job_at(basic), Some(Job::SoundLog(l)) if l == basic));
        assert!(matches!(p.sound_log_job_at(full), Some(Job::SoundLog(l)) if l == full));

        p.sound_log_on = true;
        p.sound_log_level = basic;
        assert!(p.sound_log_job_at(basic).is_none(), "already basic");
        assert!(matches!(p.sound_log_job_at(full), Some(Job::SoundLog(l)) if l == full));
        assert!(matches!(
            p.sound_log_job_at(None),
            Some(Job::SoundLog(None))
        ));

        p.facts.launcher = None;
        assert!(p.sound_log_job_at(full).is_none(), "no launcher");
    }

    #[test]
    fn without_dsoal_full_is_the_same_as_basic() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = installed(&tmp.path().join("home"));
        use crate::engine::launcher::target::{Launcher, Target};
        p.facts.launcher = Some(Target {
            launcher: Launcher::Heroic,
            file: tmp.path().join("1.json"),
            id: "1".into(),
        });
        assert!(!p.has_dsoal_log());
        p.sound_log_on = true;
        p.sound_log_level = Some(LogLevel::Basic);
        assert!(p.sound_log_job_at(Some(LogLevel::Full)).is_none());
    }

    #[test]
    fn vcrun_goes_into_a_game_with_the_fix_only_while_the_prefix_lacks_it() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let p = ready(&home);
        assert!(p.vcrun_job().is_none(), "no fix yet");
        let mut p = installed(&home);
        p.facts.prefix = None;
        assert!(p.vcrun_job().is_none(), "no prefix");
        p.facts.prefix = Some(home.join(".local/share/Steam/steamapps/compatdata/424242/pfx"));
        p.facts.vcrun_present = false;
        assert!(matches!(p.vcrun_job(), Some(Job::Vcrun(_))));
        p.facts.vcrun_present = true;
        assert!(p.vcrun_job().is_none(), "already there");
    }

    #[test]
    fn updating_builds_swaps_what_the_install_put_in_and_needs_an_install() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        assert!(ready(&home).update_builds_job().is_none(), "no fix yet");
        let p = installed(&home);
        let Some(Job::UpdateBuilds(plan)) = p.update_builds_job() else {
            panic!("an installed game offers it");
        };
        let state = &p.installed.as_ref().unwrap().state;
        assert_eq!(plan.engine, state.engine);
        assert_eq!(plan.dsoal_build, crate::engine::builds::Build::Numbered);
        assert_eq!(plan.openal_build, crate::engine::builds::Build::Numbered);
    }

    #[test]
    fn eax_unified_goes_in_only_where_the_profile_asks_and_the_prefix_lacks_it() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let mut p = installed(&home);
        let prefix = home.join(".local/share/Steam/steamapps/compatdata/424242/pfx");
        p.facts.prefix = Some(prefix.clone());
        assert!(p.eax_unified_job().is_none(), "the profile doesn't ask");
        p.facts.wants_eax_unified = true;
        assert!(matches!(p.eax_unified_job(), Some(Job::EaxUnified(_))));
        touch(
            &prefix.join("drive_c/windows/syswow64/eax.dll"),
            "MZ EAX Unified",
        );
        assert!(p.eax_unified_job().is_none(), "already there");
        let p = ready(&home);
        assert!(p.eax_unified_job().is_none(), "no fix yet");
    }

    #[test]
    fn vcrun_comes_out_only_of_a_game_with_the_fix_and_the_runtime() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let prefix = home.join(".local/share/Steam/steamapps/compatdata/424242/pfx");
        let mut p = installed(&home);
        p.facts.prefix = Some(prefix.clone());
        p.facts.vcrun_present = false;
        assert!(p.vcrun_remove_job().is_none(), "nothing to take out");
        p.facts.vcrun_present = true;
        assert!(matches!(p.vcrun_remove_job(), Some(Job::VcrunRemove(_))));
        p.facts.prefix = None;
        assert!(p.vcrun_remove_job().is_none(), "no prefix");
        let mut q = ready(&tmp.path().join("other-home"));
        q.facts.vcrun_present = true;
        assert!(q.vcrun_remove_job().is_none(), "no fix yet");
    }

    struct Quiet(crate::engine::builds::Curl);
    impl crate::engine::apply::Host for Quiet {
        fn game_running(&mut self) -> bool {
            false
        }
        fn registry_quiet(&mut self) -> bool {
            true
        }
    }
    impl crate::engine::install::InstallHost for Quiet {
        fn launcher_closed(&mut self, _: &crate::engine::launcher::target::Target) -> bool {
            true
        }
        fn net(&mut self) -> &mut dyn crate::engine::builds::Net {
            &mut self.0
        }
    }

    #[test]
    fn taking_the_runtime_out_drops_its_records_from_the_manifest() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let mut p = installed(&home);
        p.facts.prefix = Some(home.join(".local/share/Steam/steamapps/compatdata/424242/pfx"));
        p.facts.vcrun_present = true;
        let m = crate::engine::manifest::path_in(&p.facts.game_dir);
        let before = std::fs::read_to_string(&m).unwrap();
        std::fs::write(&m, format!("{before}VCRUN\nVCRUN:OVERRIDES\nVCRUN\t99\n")).unwrap();

        let Some(Job::VcrunRemove(plan)) = p.vcrun_remove_job() else {
            panic!("a game with the runtime should offer its removal");
        };
        let cache = crate::engine::builds::Cache::new(&home);
        let mut host = Quiet(crate::engine::builds::Curl::default());
        let gone = crate::engine::ops::remove_vcrun(&plan, &p.facts.game_dir, &cache, &mut host);
        assert!(gone.ok && gone.companions_failed.is_empty());
        let after = std::fs::read_to_string(&m).unwrap();
        assert!(!after
            .lines()
            .any(|l| l == "VCRUN" || l == "VCRUN:OVERRIDES"));
        // A companion's own line is left unless that companion is in the plan.
        assert!(after.contains("VCRUN\t99"));
    }
}
