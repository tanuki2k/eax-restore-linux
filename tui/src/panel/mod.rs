//! The game panel: everything for one game on one screen. Its status, every
//! choice an install takes, its own settings, then one action, which runs
//! inside the TUI (`run`). State and keys only; `view` draws it.

pub mod run;
pub mod view;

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
use ratatui::crossterm::event::{KeyCode, KeyEvent};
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
    /// Shown as detected: it came from the PC or profile and wasn't changed.
    pub fn shows_detected(&self) -> bool {
        self.detected && !self.changed()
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
            "Headphones, without 3D positioning",
            "Plain stereo for headphones.",
            Speakers::stereo(Listening::Headphones, false),
        ),
        (
            "Two speakers",
            "Two speakers in front of you.",
            Speakers::stereo(Listening::Speakers, false),
        ),
        (
            "Stereo, detects headphones or speakers",
            "Leaves it to the sound engine to work out what you're listening on.",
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

/// What has focus: a row, a game setting, or a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    /// (section, row) in [`Panel::sections`].
    Choice(usize, usize),
    Setting(usize),
    Button(Button),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Install,
    Apply,
    Uninstall,
    SoundLog,
    CheckAgain,
    // On the confirm and uninstall screens.
    Confirm,
    Back,
    KeepSettings,
    KeepOverride,
    SoundLogOff,
    RemoveVcrun,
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
    /// The VC++ runtime on its own, on a game that has the fix.
    Vcrun(Box<Plan>),
    /// EAX Unified on its own, on a game that has the fix.
    EaxUnified(Box<Plan>),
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
    pub keep_override: bool,
    pub turn_off_sound_log: bool,
    pub remove_vcrun: bool,
}

impl UninstallView {
    /// The job Uninstall runs for these choices.
    pub fn job(&self) -> Job {
        let u = self;
        let choices = Choices {
            remove: u.survey.files.iter().map(|f| f.path.clone()).collect(),
            keep_launcher: if u.keep_override {
                u.survey.launcher_lines()
            } else {
                Vec::new()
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

pub enum Screen {
    Main,
    /// What Install or Apply will do, and the jobs that do it.
    Confirm {
        /// The box's title: "Install" or "Apply changes".
        title: &'static str,
        /// The line above the list.
        heading: String,
        lines: Vec<(String, String)>,
        jobs: Vec<Job>,
    },
    Uninstall(UninstallView),
    Run(run::RunView),
}

/// How long the question about closing a launcher waits before it answers
/// Yes, as the script's does.
pub const COUNTDOWN: std::time::Duration = std::time::Duration::from_secs(25);

/// What a pop-up over the panel takes for an answer.
pub enum Ask {
    YesNo,
    /// Yes or No, and Yes by itself at this time unless a key is pressed.
    Countdown(std::time::Instant),
    /// Only Skip: the work carries on once a launcher is closed.
    Waiting,
}

/// A question asked over the panel.
pub struct Question {
    pub text: String,
    pub ask: String,
    /// Yes is the highlighted button, rather than No.
    pub yes: bool,
    pub kind: Ask,
    /// Where the answer goes: the worker, or the panel itself.
    pub to: Asker,
}

pub enum Asker {
    Worker,
    /// Leaving with choices not applied.
    Leave,
}

/// Why the page gives way to a pop-up: the game hasn't made its Wine prefix
/// yet, or it's installed as its Linux version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    NoPrefix,
    LinuxBuild,
    /// On a build an update took EAX out of, which the store says isn't the
    /// rolled-back one.
    NotRolledBack,
}

pub struct Panel {
    pub name: String,
    pub facts: Facts,
    pub game: Option<Game>,
    pub installed: Option<Installed>,
    /// An uninstall took the EAX fix out but the player kept part of it (the
    /// DLL override, or game settings): shown as not installed, with
    /// Uninstall still there to take the rest out.
    pub kept: Option<Installed>,
    /// A Linux build or a missing prefix: there's nothing to choose yet.
    pub problem: Option<String>,
    /// The page has nothing to choose yet, so the list shows a short pop-up
    /// instead of it.
    pub gate: Option<Gate>,
    pub sections: Vec<Section>,
    /// Audio settings first, then optional ones, as the page lists them.
    pub fixes: Vec<Fix>,
    pub ticked: HashSet<String>,
    pub ticked_before: HashSet<String>,
    pub focus: usize,
    /// The open list of the focused row's values, and its highlight.
    pub list: Option<usize>,
    /// The first line of that list that shows, when it's too long to fit.
    pub list_top: std::cell::Cell<usize>,
    pub screen: Screen,
    pub question: Option<Question>,
    pub sound_log_on: bool,
    /// The panel asked to close; the app drops it.
    pub closed: bool,
    /// Something was changed on disk, so the game list needs reading again.
    pub changed_disk: bool,
    /// How far a finished run's log is scrolled.
    pub info_scroll: u16,
    pub(crate) home: PathBuf,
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

impl Check {
    pub fn badge(self) -> &'static str {
        match self {
            Check::Ok => "[ OK ]",
            Check::Warn => "[WARN]",
            Check::Fail => "[FAIL]",
            Check::Unknown => "[ -- ]",
        }
    }
}

impl Panel {
    /// Looks at the game folder and everything around it, as the headless
    /// commands do.
    pub fn open(name: &str, dir: &Path, game: Option<Game>, home: &Path) -> Self {
        // Tests start from the shipped defaults, whatever this PC saved, and
        // fill the build lists in themselves rather than ask GitHub.
        let prefs = if cfg!(test) {
            crate::prefs::Prefs::default()
        } else {
            crate::prefs::Prefs::load()
        };
        Self::open_with(name, dir, game, home, prefs, !cfg!(test))
    }

    /// [`Panel::open`] with the player's defaults handed in, and whether to
    /// look the build lists up from GitHub (a front end that has them already
    /// hands them over with `set_build_info`).
    pub fn open_with(
        name: &str,
        dir: &Path,
        game: Option<Game>,
        home: &Path,
        prefs: crate::prefs::Prefs,
        look_up_builds: bool,
    ) -> Self {
        let pt = crate::cli::protontricks();
        // A library hands over the install's top folder; the game's files
        // go next to its exe, which can be folders below it.
        let launcher_exe = crate::engine::wine_launchers::launcher_exe_for_root(home, dir);
        let (dir, _) = crate::engine::detect::exe_folder_with(
            dir,
            game.as_ref().map_or("", |g| g.exe.as_str()),
            launcher_exe.as_deref(),
        );
        let facts = prepare::gather(&dir, game.as_ref(), home, &pt);
        let (installed, kept) = match Installed::read(&facts.game_dir, home) {
            Some(i) if i.only_kept => (None, Some(i)),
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
            problem: None,
            gate: None,
            sections: Vec::new(),
            fixes: Vec::new(),
            ticked: HashSet::new(),
            ticked_before: HashSet::new(),
            focus: 0,
            list: None,
            list_top: std::cell::Cell::new(0),
            screen: Screen::Main,
            question: None,
            sound_log_on: false,
            closed: false,
            changed_disk: false,
            info_scroll: 0,
            home: home.to_path_buf(),
            untested: ops::untested_from_env(),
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

        match (f.store, &f.heroic) {
            (Some(Store::Steam), _) => {
                out.push(line(Check::Ok, "Store", "Steam".into()));
                out.push(line(Check::Ok, "ID", f.id.clone()));
            }
            _ if f.wine_launcher.is_some() => {
                let via = f.wine_launcher.as_ref().map_or("", |w| w.launcher);
                let store = match f.store {
                    Some(Store::Gog) => format!("GOG, through {via}"),
                    _ => via.to_string(),
                };
                out.push(line(Check::Ok, "Store", store));
                if !f.id.is_empty() {
                    out.push(line(Check::Ok, "ID", f.id.clone()));
                }
            }
            (Some(Store::Gog), _) | (_, Some(_)) => {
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

        let shared = f
            .heroic
            .as_ref()
            .is_some_and(|h| h.source == Some(crate::engine::detect::PrefixSource::Shared));
        out.push(match &f.prefix {
            // Other games run in it too, and get the same DLLs in system32.
            Some(p) if shared => line(
                Check::Warn,
                "Prefix",
                format!("{}, Heroic's shared one", tilde(p)),
            ),
            Some(p) => line(Check::Ok, "Prefix", tilde(p)),
            None => line(Check::Fail, "Prefix", "none yet: run the game once".into()),
        });
        if f.prefix.is_some() {
            out.push(match &f.runner {
                Some(crate::engine::wine::Runner::Protontricks { .. }) => {
                    line(Check::Ok, "Wine", "Proton".into())
                }
                Some(crate::engine::wine::Runner::Wine { .. }) => {
                    line(Check::Ok, "Wine", "plain Wine".into())
                }
                None if f.store == Some(Store::Steam) => {
                    line(Check::Fail, "Wine", "protontricks isn't installed".into())
                }
                None => line(Check::Fail, "Wine", "none found".into()),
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
    fn eax_caution_text(&self) -> Option<String> {
        let g = self.game.as_ref()?;
        crate::cli::eax_caution_text(&self.facts, g, &self.name)
            .map(|t| format!("{t} Install anyway?"))
    }

    fn has_fail(&self) -> bool {
        self.status_lines().iter().any(|l| l.level == Check::Fail)
    }

    /// The job the sound-log button runs: switches the log on when it's off
    /// and off when it's on. None when the game has no fix yet, or no
    /// launcher settings to add the log to.
    pub fn sound_log_job(&self) -> Option<Job> {
        (self.installed.is_some() && self.facts.launcher.is_some())
            .then(|| Job::SoundLog((!self.sound_log_on).then_some(LogLevel::Full)))
    }

    /// The console's last preflight line: what happens next.
    pub fn preflight_verdict(&self) -> &'static str {
        if self.problem.is_some() || self.has_fail() {
            "Not ready."
        } else if self.installed.is_some() {
            "Already installed."
        } else {
            "Ready to install."
        }
    }

    /// What the pop-up says in place of the page, a paragraph per line.
    pub fn gate_lines(&self) -> Option<Vec<String>> {
        let name = &self.name;
        Some(match self.gate? {
            Gate::NoPrefix => vec![format!(
                "{name} doesn't have a Wine prefix yet. Please launch the game at least once, close it, and check again."
            )],
            Gate::NotRolledBack => {
                let g = self.game.as_ref()?;
                crate::cli::not_rolled_back_lines(&self.facts, g, name, "check again")?
            }
            Gate::LinuxBuild => vec![
                format!("{name} is installed as its Linux version, and the EAX fix only works on the Windows version."),
                self.windows_steps(),
                // The Windows build has never run, so it has no prefix yet either.
                format!("Then launch {name} once, close it, and check again."),
            ],
        })
    }

    /// The way from a Linux install to the Windows one (`print_linux_build_note`);
    /// for Psychonauts on Steam, forcing Proton is all it takes.
    /// A database beta branch wins on Steam: it's the build with EAX, where
    /// forcing Proton would fetch the current one without it.
    fn windows_steps(&self) -> String {
        let name = &self.name;
        let branch = self
            .game
            .as_ref()
            .and_then(|g| g.stores.steam.as_ref())
            .map_or("", |s| s.beta_branch.as_str());
        match self.facts.store {
            Some(Store::Steam) if !branch.is_empty() => format!(
                "To get the Windows version, right-click {name} in Steam, open Properties → Betas, pick the '{branch}' branch and let Steam download it."
            ),
            Some(Store::Steam) => format!(
                "To get the Windows version, right-click {name} in Steam, open Properties → Compatibility, tick \"Force the use of a specific Steam Play compatibility tool\", pick a Proton version and let Steam download it."
            ),
            Some(Store::Gog) => format!(
                "To get the Windows version, uninstall {name} in Heroic and install it again with Windows as the platform."
            ),
            None => format!("Switch {name} to the Windows version in its launcher."),
        }
    }

    /// Something on the page moves by itself: the work's progress, or the
    /// build lists still on their way.
    pub fn animating(&self) -> bool {
        self.running() || self.builds_rx.is_some()
    }

    fn build(&mut self) {
        let f = &self.facts;
        let name = &self.name;
        self.gate = None;
        self.problem = if f.linux_build && self.installed.is_none() {
            self.gate = Some(Gate::LinuxBuild);
            Some(format!("{name} is installed as its Linux version, which the EAX fix can't work with. Switch it to the Windows version in its launcher, then check again."))
        } else if let Some(why) = crate::cli::unwritable_problem(f, &self.home, "check again")
            .filter(|_| self.installed.is_none())
        {
            Some(why)
        } else if let Some(why) =
            crate::cli::tools_problem(f, name, "check again").filter(|_| self.installed.is_none())
        {
            Some(why)
        } else if let Some(lines) = self
            .game
            .as_ref()
            .and_then(|g| crate::cli::not_rolled_back_lines(f, g, name, "check again"))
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
            if !values.is_empty() && self.installed.is_none() {
                let list: Vec<String> = values
                    .iter()
                    .map(|(s, k, v)| format!("{s} {k} = {v}"))
                    .collect();
                let help = format!("The game's profile sets {} in alsoft.ini.", list.join(", "));
                let mut r = Row::new(
                    RowKind::Profile,
                    "Profile's sound values",
                    vec![("Use them", ""), ("Leave them out", "")],
                    0,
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
        self.dsoal_row = None;
        self.place_dsoal_row();
        self.survey_settings(true);
        self.focus = 0;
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

    pub fn buttons(&self) -> Vec<Button> {
        match &self.screen {
            Screen::Confirm { .. } => vec![Button::Confirm, Button::Back],
            Screen::Uninstall(_) => vec![Button::Confirm, Button::Back],
            Screen::Run(_) => vec![Button::Back],
            Screen::Main if self.problem.is_some() => vec![Button::CheckAgain],
            // A FAIL in the Status card is something the install can't get
            // past, as the script stops there before it changes anything.
            Screen::Main if self.installed.is_none() && self.has_fail() => {
                vec![Button::CheckAgain]
            }
            Screen::Main if self.installed.is_some() => {
                let mut b = vec![Button::Apply, Button::Uninstall];
                if self.facts.launcher.is_some() {
                    b.push(Button::SoundLog);
                }
                b
            }
            Screen::Main if self.kept.is_some() => vec![Button::Install, Button::Uninstall],
            Screen::Main => vec![Button::Install],
        }
    }

    /// Everything that can have focus, top to bottom.
    pub fn items(&self) -> Vec<Item> {
        let mut out = Vec::new();
        match &self.screen {
            Screen::Main if self.problem.is_none() => {
                for (si, sec) in self.sections.iter().enumerate() {
                    out.extend((0..sec.rows.len()).map(|ri| Item::Choice(si, ri)));
                }
                out.extend((0..self.fixes.len()).map(Item::Setting));
            }
            Screen::Uninstall(u) => {
                if !u.survey.settings.is_empty() {
                    out.push(Item::Button(Button::KeepSettings));
                }
                if !u.survey.launcher_lines().is_empty() {
                    out.push(Item::Button(Button::KeepOverride));
                }
                if u.survey.sound_log.is_some() {
                    out.push(Item::Button(Button::SoundLogOff));
                }
                if u.survey.vcrun_present {
                    out.push(Item::Button(Button::RemoveVcrun));
                }
            }
            _ => {}
        }
        out.extend(self.buttons().into_iter().map(Item::Button));
        out
    }

    pub fn focused(&self) -> Option<Item> {
        self.items().get(self.focus).copied()
    }

    fn rows_mut(&mut self, item: Item) -> Option<&mut Row> {
        match item {
            Item::Choice(s, r) => self.sections.get_mut(s)?.rows.get_mut(r),
            _ => None,
        }
    }

    /// The panel's choices differ from what it opened with.
    pub fn dirty(&self) -> bool {
        self.rows().any(Row::changed) || self.ticked != self.ticked_before
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if self.question.is_some() {
            return self.answer_key(key);
        }
        if let Some(sel) = self.list {
            return self.list_key(key, sel);
        }
        if let Screen::Run(r) = &self.screen {
            if !r.finished() {
                return;
            }
        }
        let n = self.items().len();
        match key.code {
            KeyCode::Up => self.focus = self.focus.saturating_sub(1),
            KeyCode::Down => self.focus = (self.focus + 1).min(n.saturating_sub(1)),
            KeyCode::Left | KeyCode::Right if matches!(self.focused(), Some(Item::Button(_))) => {
                let items = self.items();
                let step: isize = if key.code == KeyCode::Left { -1 } else { 1 };
                let next = self.focus as isize + step;
                if next >= 0
                    && (next as usize) < n
                    && matches!(items[next as usize], Item::Button(_))
                {
                    self.focus = next as usize;
                }
            }
            KeyCode::Tab => self.next_section(),
            KeyCode::PageUp => self.info_scroll = self.info_scroll.saturating_sub(5),
            KeyCode::PageDown => self.info_scroll = self.info_scroll.saturating_add(5),
            KeyCode::Char(' ') => match self.focused() {
                Some(Item::Setting(i)) => self.toggle(i),
                Some(Item::Button(
                    b @ (Button::KeepSettings
                    | Button::KeepOverride
                    | Button::SoundLogOff
                    | Button::RemoveVcrun),
                )) => self.button(b),
                _ => {}
            },
            KeyCode::Enter => self.press(),
            KeyCode::Esc => self.escape(),
            _ => {}
        }
    }

    fn next_section(&mut self) {
        let items = self.items();
        let kind = |i: &Item| match i {
            Item::Choice(s, _) => *s,
            Item::Setting(f) => 100 + usize::from(self.fixes[*f].category != Category::Audio),
            Item::Button(_) => 1000,
        };
        let here = items.get(self.focus).map_or(0, kind);
        self.focus = items.iter().position(|i| kind(i) > here).unwrap_or(0);
    }

    fn toggle(&mut self, i: usize) {
        let Some(f) = self.fixes.get(i) else { return };
        if !Self::tickable(f) {
            return;
        }
        if !self.ticked.remove(&f.title) {
            self.ticked.insert(f.title.clone());
        }
    }

    fn escape(&mut self) {
        match &self.screen {
            Screen::Main => {
                if self.dirty() {
                    self.question = Some(Question {
                        text: "Your changes for this game haven't been applied.".into(),
                        ask: "Leave without applying them?".into(),
                        yes: true,
                        kind: Ask::YesNo,
                        to: Asker::Leave,
                    });
                } else {
                    self.closed = true;
                }
            }
            Screen::Run(_) => self.reload(),
            _ => {
                self.screen = Screen::Main;
                self.focus = 0;
            }
        }
    }

    /// Sets a row to an option, and what follows from it: the DSOAL row
    /// comes or goes, and the settings tied to a speaker layout follow it.
    fn apply_choice(&mut self, item: Item, sel: usize) {
        let speakers_before = self.speakers();
        if let Some(r) = self.rows_mut(item) {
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

    /// Picks an option of a row, as choosing it from its list does. False for
    /// a row the page doesn't have now, or an option that isn't there.
    pub fn set_row(&mut self, kind: RowKind, index: usize) -> bool {
        let at = self.sections.iter().enumerate().find_map(|(si, sec)| {
            sec.rows
                .iter()
                .position(|r| r.kind == kind)
                .map(|ri| Item::Choice(si, ri))
        });
        let Some(item @ Item::Choice(s, r)) = at else {
            return false;
        };
        if index >= self.choice(s, r).options.len() {
            return false;
        }
        self.apply_choice(item, index);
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

    fn list_key(&mut self, key: KeyEvent, sel: usize) {
        let Some(item) = self.focused() else { return };
        let len = match item {
            Item::Choice(s, r) => self.choice(s, r).options.len(),
            _ => 0,
        };
        match key.code {
            KeyCode::Up => self.list = Some(sel.saturating_sub(1)),
            KeyCode::Down => self.list = Some((sel + 1).min(len.saturating_sub(1))),
            KeyCode::PageUp => self.list = Some(sel.saturating_sub(5)),
            KeyCode::PageDown => self.list = Some((sel + 5).min(len.saturating_sub(1))),
            KeyCode::Home => self.list = Some(0),
            KeyCode::End => self.list = Some(len.saturating_sub(1)),
            KeyCode::Esc => self.list = None,
            KeyCode::Enter => {
                self.apply_choice(item, sel);
                self.list = None;
            }
            _ => {}
        }
    }

    fn answer_key(&mut self, key: KeyEvent) {
        let Some(q) = self.question.as_mut() else {
            return;
        };
        let answer = if matches!(q.kind, Ask::Waiting) {
            matches!(
                key.code,
                KeyCode::Enter | KeyCode::Esc | KeyCode::Char('s' | 'S')
            )
            .then_some(false)
        } else {
            // Any key stops the countdown: someone is there to answer.
            q.kind = Ask::YesNo;
            view::question_key(key.code, &mut q.yes)
        };
        let Some(answer) = answer else {
            return;
        };
        let Some(q) = self.question.take() else {
            return;
        };
        match q.to {
            Asker::Leave => {
                if answer {
                    self.closed = true;
                }
            }
            Asker::Worker => {
                if let Screen::Run(r) = &mut self.screen {
                    r.answer(if answer {
                        run::Answer::Yes
                    } else {
                        run::Answer::No
                    });
                }
            }
        }
    }

    fn press(&mut self) {
        let Some(item) = self.focused() else { return };
        match item {
            Item::Choice(s, r) => {
                self.list_top.set(0);
                self.list = Some(self.choice(s, r).chosen);
            }
            Item::Setting(i) => self.toggle(i),
            Item::Button(b) => self.button(b),
        }
    }

    fn button(&mut self, b: Button) {
        match b {
            Button::Install => {
                let r = self.review_install();
                self.screen = Screen::Confirm {
                    title: r.title,
                    heading: r.heading,
                    lines: r.lines,
                    jobs: r.jobs,
                };
                // Back first after a caution, as the script's question is (y/N).
                self.focus = usize::from(r.caution);
            }
            Button::Apply => {
                let r = self.review_apply();
                self.screen = Screen::Confirm {
                    title: r.title,
                    heading: r.heading,
                    lines: r.lines,
                    jobs: r.jobs,
                };
                self.focus = 0;
            }
            Button::Uninstall => self.open_uninstall(),
            Button::SoundLog => {
                if let Some(job) = self.sound_log_job() {
                    self.start(vec![job]);
                }
            }
            Button::CheckAgain => self.reload(),
            Button::Back => {
                if matches!(self.screen, Screen::Run(_)) {
                    self.reload();
                } else {
                    self.screen = Screen::Main;
                    self.focus = 0;
                }
            }
            Button::Confirm => match std::mem::replace(&mut self.screen, Screen::Main) {
                Screen::Confirm { jobs, .. } if !jobs.is_empty() => self.start(jobs),
                Screen::Uninstall(u) => self.start(vec![u.job()]),
                _ => self.focus = 0,
            },
            Button::KeepSettings
            | Button::KeepOverride
            | Button::SoundLogOff
            | Button::RemoveVcrun => {
                if let Screen::Uninstall(u) = &mut self.screen {
                    match b {
                        Button::KeepSettings => u.put_back_settings = !u.put_back_settings,
                        Button::KeepOverride => u.keep_override = !u.keep_override,
                        Button::SoundLogOff => u.turn_off_sound_log = !u.turn_off_sound_log,
                        _ => u.remove_vcrun = !u.remove_vcrun,
                    }
                }
            }
        }
    }

    fn open_uninstall(&mut self) {
        if let Some(view) = self.uninstall_view() {
            self.screen = Screen::Uninstall(view);
            self.focus = 0;
        }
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
                keep_override: false,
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
        // The page's own name for the setup, as its Speakers row shows it.
        for (label, value) in &mut lines {
            if label == "Speakers" {
                *value = speakers_label(&plan.speakers);
            }
        }
        let mut heading = format!("Ready to install the EAX fix for {}:", self.name);
        let caution = self.eax_caution_text();
        if let Some(c) = &caution {
            heading = format!("{c}\n\n{heading}");
        }
        Review {
            title: "Install",
            heading,
            lines,
            caution: caution.is_some(),
            jobs: vec![Job::Install {
                plan: Box::new(plan),
                revert: Vec::new(),
                audio_done: self.audio_done(),
            }],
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

    /// The database marks this game as not yet checked on a real install.
    pub fn untested(&self) -> bool {
        self.untested
    }

    fn start(&mut self, jobs: Vec<Job>) {
        let view = self.start_run(jobs);
        self.screen = Screen::Run(view);
        self.focus = 0;
        self.changed_disk = true;
    }

    /// Reads the game again, after a change or a "Check again".
    pub fn reload(&mut self) {
        // The build lists are looked up again only if they never arrived.
        let look_up = self.build_info.is_none() && self.builds_rx.is_some();
        let mut fresh = Panel::open_with(
            &self.name,
            &self.facts.game_dir,
            self.game.clone(),
            &self.home,
            self.prefs.clone(),
            look_up,
        );
        if let Some(info) = self.build_info.take() {
            fresh.set_build_info(info);
        }
        let changed = self.changed_disk;
        *self = fresh;
        self.changed_disk = changed;
    }

    /// Called often while work runs: takes the worker's messages, and opens
    /// its questions.
    pub fn tick(&mut self) {
        if let Some(rx) = &self.builds_rx {
            match rx.try_recv() {
                Ok(info) => {
                    self.builds_rx = None;
                    self.set_build_info(info);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.builds_rx = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Screen::Run(r) = &mut self.screen {
            let (text, ask, kind) = match r.poll() {
                Some(run::Msg::Question(text, ask, timed)) => {
                    let kind = if timed {
                        Ask::Countdown(std::time::Instant::now() + COUNTDOWN)
                    } else {
                        Ask::YesNo
                    };
                    (text, ask, kind)
                }
                Some(run::Msg::Waiting(text, ask)) => (text, ask, Ask::Waiting),
                Some(run::Msg::WaitOver) => {
                    if matches!(&self.question, Some(q) if matches!(q.kind, Ask::Waiting)) {
                        self.question = None;
                    }
                    return;
                }
                _ => return self.end_countdown(),
            };
            self.question = Some(Question {
                text,
                ask,
                yes: true,
                kind,
                to: Asker::Worker,
            });
        }
    }

    /// Answers the question whose countdown has run out.
    fn end_countdown(&mut self) {
        let over = matches!(&self.question, Some(Question { kind: Ask::Countdown(at), .. }) if std::time::Instant::now() >= *at);
        if !over {
            return;
        }
        self.question = None;
        if let Screen::Run(r) = &mut self.screen {
            r.answer(run::Answer::TimedOut);
        }
    }

    pub fn running(&self) -> bool {
        matches!(&self.screen, Screen::Run(r) if !r.finished())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::builds::Build;
    use crate::theme;
    use ratatui::crossterm::event::KeyModifiers;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn touch(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// A Steam game with a prefix, as the integration tests' fake world has.
    fn steam_game(home: &Path) -> PathBuf {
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
        std::fs::create_dir_all(steam.join("compatdata/424242/pfx/drive_c/windows/syswow64"))
            .unwrap();
        let game = steam.join("common/Test Game");
        let exe = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/pe32.exe");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::copy(exe, game.join("game.exe")).unwrap();
        game
    }

    fn pick(p: &mut Panel, kind: RowKind, option: usize) {
        p.focus = p
            .items()
            .iter()
            .position(|i| match i {
                Item::Choice(si, ri) => p.choice(*si, *ri).kind == kind,
                _ => false,
            })
            .unwrap();
        p.handle_key(key(KeyCode::Enter));
        let at = p.list.unwrap();
        for _ in 0..at {
            p.handle_key(key(KeyCode::Up));
        }
        for _ in 0..option {
            p.handle_key(key(KeyCode::Down));
        }
        p.handle_key(key(KeyCode::Enter));
    }

    #[test]
    fn a_fresh_game_installs_with_the_choices_made() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        // Before the game's first run Proton hasn't made its prefix.
        let pfx = home.join(".local/share/Steam/steamapps/compatdata/424242/pfx");
        let away = pfx.with_extension("away");
        std::fs::rename(&pfx, &away).unwrap();
        let p = Panel::open("Test Game", &game, None, &home);
        assert!(p.problem.is_some());
        assert_eq!(p.gate, Some(Gate::NoPrefix));
        assert_eq!(p.buttons(), [Button::CheckAgain]);
        // Once it has, it's found in compatdata, with no protontricks needed.
        std::fs::rename(&away, &pfx).unwrap();
        let mut p = Panel::open("Test Game", &game, None, &home);
        assert_eq!(p.facts.prefix.as_deref(), Some(pfx.as_path()));
        p.build();
        assert!(p.problem.is_none(), "{:?}", p.problem);
        assert_eq!(p.gate, None);
        assert_eq!(p.buttons(), [Button::Install]);
        let default = p.facts.default_plan();
        assert_eq!(p.plan().speakers, default.speakers);
        assert!(!p.dirty());

        pick(&mut p, RowKind::Speakers, 6);
        pick(&mut p, RowKind::Arch, 1);
        let plan = p.plan();
        assert_eq!(plan.speakers, Speakers::surround(Layout::Surround51));
        assert_eq!(plan.arch, 64);
        assert!(p.dirty());

        // Leaving with choices made asks first, with Yes and No buttons;
        // "no" stays.
        p.handle_key(key(KeyCode::Esc));
        assert!(p.question.is_some());
        let rows = screen(&p, 160, 50);
        assert!(
            rows.iter().any(|r| r.contains("[ Yes ]  [ No ]")),
            "{}",
            rows.join("\n")
        );
        p.handle_key(key(KeyCode::Char('n')));
        assert!(!p.closed);
        // The arrows move to No, and Enter presses it.
        p.handle_key(key(KeyCode::Esc));
        p.handle_key(key(KeyCode::Right));
        assert!(p.question.as_ref().is_some_and(|q| !q.yes));
        p.handle_key(key(KeyCode::Enter));
        assert!(p.question.is_none() && !p.closed);
        // Enter on Yes, highlighted to start with, leaves.
        p.handle_key(key(KeyCode::Esc));
        p.handle_key(key(KeyCode::Enter));
        assert!(p.closed);
        // y still answers straight away.
        p.closed = false;
        p.handle_key(key(KeyCode::Esc));
        p.handle_key(key(KeyCode::Char('y')));
        assert!(p.closed);
    }

    /// A page in the middle of a run, with both ends of the worker's channels.
    fn running_page() -> (
        tempfile::TempDir,
        Panel,
        std::sync::mpsc::Sender<run::Msg>,
        Receiver<run::Answer>,
    ) {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        let mut p = Panel::open("Test Game", &game, None, &home);
        let (view, tx, answers) = run::RunView::fake();
        p.screen = Screen::Run(view);
        (tmp, p, tx, answers)
    }

    #[test]
    fn the_close_question_answers_yes_by_itself_unless_a_key_stops_it() {
        let (_tmp, mut p, tx, answers) = running_page();
        let ask = || run::Msg::Question("Steam is running.".into(), "Close it?".into(), true);
        tx.send(ask()).unwrap();
        p.tick();
        let shown = screen(&p, 160, 50);
        assert!(shown.iter().any(|r| r.contains("Yes in 25s")), "{shown:#?}");
        p.question.as_mut().unwrap().kind = Ask::Countdown(std::time::Instant::now());
        p.tick();
        assert!(p.question.is_none());
        assert_eq!(answers.try_recv(), Ok(run::Answer::TimedOut));
        // Moving between the buttons stops the countdown.
        tx.send(ask()).unwrap();
        p.tick();
        p.handle_key(key(KeyCode::Right));
        assert!(matches!(p.question.as_ref().unwrap().kind, Ask::YesNo));
        p.handle_key(key(KeyCode::Enter));
        assert_eq!(answers.try_recv(), Ok(run::Answer::No));
        // A question with no countdown shows none.
        tx.send(run::Msg::Question(
            "No checksum.".into(),
            "Install?".into(),
            false,
        ))
        .unwrap();
        p.tick();
        assert!(!screen(&p, 160, 50).iter().any(|r| r.contains("Yes in")));
    }

    #[test]
    fn the_wait_pop_up_offers_only_skip_and_goes_once_the_launcher_closes() {
        let (_tmp, mut p, tx, answers) = running_page();
        let waiting = || run::Msg::Waiting("A game is running.".into(), "Close Heroic.".into());
        tx.send(waiting()).unwrap();
        p.tick();
        let shown = screen(&p, 160, 50);
        assert!(shown.iter().any(|r| r.contains("[ Skip ]")), "{shown:#?}");
        assert!(!shown.iter().any(|r| r.contains("[ Yes ]")));
        // y and n are no answer to it.
        p.handle_key(key(KeyCode::Char('y')));
        p.handle_key(key(KeyCode::Char('n')));
        assert!(p.question.is_some() && answers.try_recv().is_err());
        tx.send(run::Msg::WaitOver).unwrap();
        p.tick();
        assert!(p.question.is_none() && answers.try_recv().is_err());
        for code in [KeyCode::Enter, KeyCode::Esc, KeyCode::Char('s')] {
            tx.send(waiting()).unwrap();
            p.tick();
            p.handle_key(key(code));
            assert!(p.question.is_none());
            assert_eq!(answers.try_recv(), Ok(run::Answer::No));
        }
    }

    #[test]
    fn an_installed_game_names_its_builds_and_keeps_them() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        touch(&game.join("dsound.dll"), "x");
        touch(
            &game.join(crate::engine::manifest::FILE_NAME),
            &format!(
                "{}\n# DSOAL: r690\n# OpenAL Soft: 1.24.3\n{g}/dsound.dll\n",
                crate::engine::manifest::HEADER,
                g = game.display()
            ),
        );
        let mut p = Panel::open("Test Game", &game, None, &home);
        let banner: String = view::banner_lines(&p)[0]
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert_eq!(banner, " ● DSOAL r690 and OpenAL Soft 1.24.3 are installed");
        let keep = p.row(RowKind::DsoalBuild).unwrap();
        assert_eq!(keep.value(), "Keep the installed one");
        assert_eq!(
            keep.options[0].help,
            "Keeps DSOAL r690, which is in the game now."
        );
        // A reinstall for another reason puts the same versions back.
        pick(&mut p, RowKind::Arch, 1);
        let plan = p.plan();
        assert_eq!(plan.dsoal_build, Build::Exact("r690".into()));
        assert_eq!(plan.openal_build, Build::Exact("1.24.3".into()));
    }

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
        assert_eq!(p.buttons()[..2], [Button::Apply, Button::Uninstall]);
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

    fn screen(p: &Panel, w: u16, h: u16) -> Vec<String> {
        use ratatui::backend::TestBackend;
        let mut t = ratatui::Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| view::draw(f, p, f.area())).unwrap();
        let buf = t.backend().buffer().clone();
        (0..h)
            .map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect())
            .collect()
    }

    /// The fake Steam game with its prefix found, ready to install.
    fn ready(home: &Path) -> Panel {
        let game = steam_game(home);
        let mut p = Panel::open("Test Game", &game, None, home);
        p.facts.prefix = Some(home.join(".local/share/Steam/steamapps/compatdata/424242/pfx"));
        p.build();
        p
    }

    #[test]
    fn a_game_with_only_its_kept_override_left_is_partly_uninstalled() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        let vdf = home.join("localconfig.vdf");
        touch(&vdf, "x");
        touch(
            &game.join(crate::engine::manifest::FILE_NAME),
            &format!(
                "{}\nLAUNCHER:steam\t{}\t424242\t__ABSENT__\tWINEDLLOVERRIDES=\"dsound=n,b\" %command%\n",
                crate::engine::manifest::HEADER,
                vdf.display()
            ),
        );
        let mut p = Panel::open("Test Game", &game, None, &home);
        p.facts.prefix = Some(home.join(".local/share/Steam/steamapps/compatdata/424242/pfx"));
        p.build();
        // DSOAL and OpenAL Soft are gone, so it isn't shown as installed...
        assert!(p.installed.is_none());
        assert!(p.kept.is_some());
        // ...but Uninstall is still there to take the override out.
        assert_eq!(p.buttons(), vec![Button::Install, Button::Uninstall]);
        let banner: String = view::banner_lines(&p)
            .iter()
            .map(|l| l.to_string())
            .collect();
        assert!(
            banner.contains(
                "Partly uninstalled, as the DLL override in Steam's launch options is still there"
            ),
            "{banner}"
        );
    }

    #[test]
    fn every_choice_shows_in_full_at_the_pop_ups_fixed_width() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        p.facts.wants_cpu_limit = true;
        p.build();
        let inner = usize::from(view::LEFT_W - 2);
        let (_, field_w) = view::field_geometry(&p, inner);
        for r in p.rows() {
            for o in &r.options {
                assert!(
                    o.label.chars().count() <= field_w,
                    "\"{}\" in {} is cut at {field_w} columns",
                    o.label,
                    r.title
                );
            }
        }
        // The widest title column any game can have ("Profile's sound
        // values", shown only with a profile) still leaves room for them.
        let longest = p
            .rows()
            .flat_map(|r| r.options.iter().map(|o| o.label.chars().count()))
            .max()
            .unwrap();
        let widest_title = "Profile's sound values".chars().count() + 2;
        assert!(inner >= 2 + 2 + widest_title + 6 + 11 + longest);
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

    fn col_of(row: &str, s: &str) -> usize {
        row[..row.find(s).unwrap()].chars().count()
    }

    #[test]
    fn the_boxes_follow_the_scripts_steps() {
        let tmp = tempfile::tempdir().unwrap();
        let p = ready(&tmp.path().join("home"));
        let titles: Vec<&str> = p.sections.iter().map(|s| s.title).collect();
        assert_eq!(
            titles,
            [
                "Audio engine",
                "Runtimes",
                "Speakers",
                "Compatibility tweaks",
                "DLL override"
            ]
        );
        // One column (a narrow window), so the boxes read top to bottom.
        let rows = screen(&p, 100, 60);
        let order: Vec<usize> = [
            "1. Audio engine",
            "2. Runtimes",
            "3. Speakers",
            "4. Compatibility tweaks",
            "5. DLL override",
            "6. Game settings",
        ]
        .iter()
        .map(|t| row_of(&rows, t))
        .collect();
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{}", rows.join("\n"));
    }

    #[test]
    fn a_pop_up_on_a_narrow_window_with_only_the_checks_that_need_a_look() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));

        let rows = screen(&p, 100, 50);
        let title = row_of(&rows, "Test Game ─ Steam");
        let left = (100 - usize::from(view::LEFT_W)) / 2;
        let corner: Vec<char> = rows[title].chars().collect();
        assert_eq!(corner[left], '╭', "{}", rows.join("\n"));
        assert_eq!(corner[left + usize::from(view::LEFT_W) - 1], '╮');
        assert!(!rows.iter().any(|r| r.contains("Console")));
        assert!(rows.iter().any(|r| r.contains("[ Install ]")));
        // Every check came out fine, so the Status box has only its one line.
        assert!(!rows.iter().any(|r| r.contains("[ OK ]")));
        assert!(!rows
            .iter()
            .any(|r| r.contains("[WARN]") || r.contains("[FAIL]")));

        // A problem shows in the Status box, above the choices.
        p.facts.store = None;
        p.build();
        let rows = screen(&p, 160, 50);
        let warn = row_of(&rows, "[WARN] Store");
        assert!(
            warn < row_of(&rows, "1. Audio engine"),
            "{}",
            rows.join("\n")
        );
        assert!(!rows.iter().any(|r| r.contains("[ OK ]")));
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
    fn detected_values_say_so_until_changed() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        // The test game's .exe is 32-bit, so the architecture was detected;
        // the builds are a default.
        assert!(p.row(RowKind::Arch).unwrap().shows_detected());
        assert!(!p.row(RowKind::DsoalBuild).unwrap().shows_detected());
        assert!(!p.row(RowKind::OpenalBuild).unwrap().shows_detected());
        let rows = screen(&p, 160, 50);
        let arch = &rows[row_of(&rows, "Architecture")];
        assert!(
            arch.contains("[ 32-bit") && arch.contains("▾ ] (detected)"),
            "{arch}"
        );
        assert!(!rows[row_of(&rows, "DSOAL build")].contains("(detected)"));

        // Where the override goes is the page's choice, never "detected".
        assert!(!p.row(RowKind::Override).unwrap().shows_detected());
        assert!(!rows[row_of(&rows, "DLL override  ")].contains("(detected)"));

        pick(&mut p, RowKind::Arch, 1);
        let rows = screen(&p, 160, 50);
        assert!(!rows[row_of(&rows, "Architecture")].contains("(detected)"));
        pick(&mut p, RowKind::Arch, 0);
        assert!(p.row(RowKind::Arch).unwrap().shows_detected());
    }

    #[test]
    fn the_page_uses_the_lists_colours() {
        use ratatui::backend::TestBackend;
        let tmp = tempfile::tempdir().unwrap();
        let p = ready(&tmp.path().join("home"));
        let mut t = ratatui::Terminal::new(TestBackend::new(160, 50)).unwrap();
        t.draw(|f| view::draw(f, &p, f.area())).unwrap();
        let buf = t.backend().buffer().clone();
        let rows = screen(&p, 160, 50);
        let cell = |row: usize, s: &str| {
            let x = col_of(&rows[row], s) as u16;
            buf[(x, row as u16)].clone()
        };
        // The focused first row: list selection colours.
        let engine = row_of(&rows, "Audio engine  ");
        let c = cell(engine, "Audio engine  ");
        assert_eq!(c.fg, theme::SELECT_TEXT);
        assert_eq!(c.bg, theme::SELECT_BG);
        // Another row's name: the filters' colour; a detected value: green.
        let arch = row_of(&rows, "Architecture");
        assert_eq!(cell(arch, "Architecture").fg, theme::FILTER_LABEL);
        assert_eq!(cell(arch, "32-bit").fg, ratatui::style::Color::Green);
    }

    #[test]
    fn install_shows_what_it_will_do_first() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        p.focus = p.items().len() - 1;
        assert_eq!(p.focused(), Some(Item::Button(Button::Install)));
        p.handle_key(key(KeyCode::Enter));
        let Screen::Confirm {
            title,
            heading,
            lines,
            jobs,
        } = &p.screen
        else {
            panic!("no confirm screen");
        };
        assert_eq!(*title, "Install");
        assert_eq!(heading, "Ready to install the EAX fix for Test Game:");
        assert!(lines
            .iter()
            .any(|(l, v)| l == "Audio engine" && v == "DSOAL with OpenAL Soft"));
        assert!(matches!(jobs[..], [Job::Install { .. }]));
        assert_eq!(p.buttons(), [Button::Confirm, Button::Back]);
        p.handle_key(key(KeyCode::Esc));
        assert!(matches!(p.screen, Screen::Main));
    }

    /// A game that has the fix, as the Apply tests set one up.
    fn installed(home: &Path) -> Panel {
        let game = steam_game(home);
        touch(&game.join("alsoft.ini"), "[general]\nchannels=surround51\n");
        // DSOAL's dll has its name inside, which is how an uninstall knows it.
        touch(&game.join("dsound.dll"), "DSOAL");
        touch(
            &game.join(crate::engine::manifest::FILE_NAME),
            &format!(
                "{}\n{g}/dsound.dll\n{g}/alsoft.ini\n",
                crate::engine::manifest::HEADER,
                g = game.display()
            ),
        );
        Panel::open("Test Game", &game, None, home)
    }

    #[test]
    fn review_install_gives_what_the_install_button_shows() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        let r = p.review_install();
        p.button(Button::Install);
        let Screen::Confirm {
            title,
            heading,
            lines,
            jobs,
        } = &p.screen
        else {
            panic!("no confirm screen");
        };
        assert_eq!(r.title, *title);
        assert_eq!(&r.heading, heading);
        assert_eq!(&r.lines, lines);
        assert!(!r.caution);
        assert!(
            matches!(r.jobs[..], [Job::Install { .. }])
                && matches!(jobs[..], [Job::Install { .. }])
        );
    }

    #[test]
    fn review_apply_matches_the_apply_button() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = installed(&tmp.path().join("home"));
        pick(&mut p, RowKind::Speakers, 0);
        let r = p.review_apply();
        p.button(Button::Apply);
        let Screen::Confirm {
            title, lines, jobs, ..
        } = &p.screen
        else {
            panic!("no confirm screen");
        };
        assert_eq!(r.title, *title);
        assert_eq!(&r.lines, lines);
        assert_eq!(r.jobs.len(), jobs.len());
    }

    #[test]
    fn uninstall_view_is_none_for_a_game_with_nothing_installed() {
        let tmp = tempfile::tempdir().unwrap();
        let p = ready(&tmp.path().join("home"));
        assert!(p.uninstall_view().is_none());
    }

    #[test]
    fn uninstall_view_makes_the_job_the_confirm_button_makes() {
        let tmp = tempfile::tempdir().unwrap();
        let p = installed(&tmp.path().join("home"));
        let v = p.uninstall_view().expect("something to uninstall");
        let Job::Uninstall { choices, .. } = v.job() else {
            panic!("not an uninstall job");
        };
        assert!(!choices.remove.is_empty());
    }

    #[test]
    fn set_row_does_what_picking_it_with_keys_does() {
        let tmp = tempfile::tempdir().unwrap();
        let mut by_keys = ready(&tmp.path().join("home"));
        let mut by_call = ready(&tmp.path().join("home"));
        pick(&mut by_keys, RowKind::Speakers, 2);
        assert!(by_call.set_row(RowKind::Speakers, 2));
        assert_eq!(by_keys.plan().speakers, by_call.plan().speakers);
        let chosen = |p: &Panel| p.rows().map(|r| r.chosen).collect::<Vec<_>>();
        assert_eq!(chosen(&by_keys), chosen(&by_call));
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

    fn fix(title: &str, status: Status, keys: &[&str]) -> Fix {
        use crate::engine::config::Value;
        use crate::engine::game_settings::ViewRow;
        Fix {
            category: Category::Optional,
            index: 0,
            title: title.into(),
            reason: String::new(),
            follow_up: String::new(),
            untested: false,
            status,
            plan: Vec::new(),
            view: keys
                .iter()
                .map(|k| ViewRow {
                    path: PathBuf::from("/g/autoexec.cfg"),
                    section: String::new(),
                    key: k.to_string(),
                    old: None,
                    new: Value::text("1"),
                })
                .collect(),
            missing_file: Some("Quake4Config.cfg".into()),
            absent_files: Vec::new(),
            files: Vec::new(),
        }
    }

    #[test]
    fn settings_read_like_the_settings_pane() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        let many = [
            "com_videoRam",
            "r_renderer",
            "r_shadows",
            "image_anisotropy",
        ];
        p.fixes = vec![
            fix("Fix low image quality", Status::Offer, &many),
            fix("Fix blurry text", Status::Offer, &["gui_smallFontLimit"]),
            fix("Fix low-res textures", Status::Missing, &[]),
        ];
        let rows = screen(&p, 160, 60);
        // Each title with its tag at the right; an unfocused big setting says
        // how many keys, a small one lists them.
        let big = row_of(&rows, "Fix low image quality");
        assert!(rows[big].contains("(verified)"));
        assert!(
            rows[big + 1].contains("4 changes in autoexec.cfg"),
            "{}",
            rows.join("\n")
        );
        let small = row_of(&rows, "Fix blurry text");
        assert!(rows[small + 1].contains("autoexec.cfg"));
        assert!(rows[small + 2].contains("gui_smallFontLimit  (not set) → 1"));
        let waits = row_of(&rows, "Fix low-res textures");
        assert!(rows[waits + 1].contains("Needs Quake4Config.cfg, which Test Game creates"));

        // Focused, the big one lists every key, the arrows in one column.
        p.focus = p
            .items()
            .iter()
            .position(|i| *i == Item::Setting(0))
            .unwrap();
        let rows = screen(&p, 160, 60);
        let big = row_of(&rows, "Fix low image quality");
        let arrows: Vec<usize> = (0..many.len())
            .map(|k| col_of(&rows[big + 2 + k], "→"))
            .collect();
        assert!(rows[big + 2].contains("com_videoRam"));
        assert!(
            arrows.windows(2).all(|w| w[0] == w[1]),
            "{}",
            rows.join("\n")
        );
    }

    #[test]
    fn the_banner_says_whether_its_installed() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        let text = |p: &Panel| -> Vec<String> {
            view::banner_lines(p)
                .iter()
                .map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect())
                .collect()
        };
        assert_eq!(text(&p), [" ● Not installed"]);
        p.facts.prefix = None;
        p.build();
        assert_eq!(
            text(&p)[0],
            " ● Can't install yet, because Test Game has no Wine prefix"
        );
        // The Status card is the left column's first box; no Game profile.
        let rows = screen(&p, 160, 50);
        let status = row_of(&rows, " Status ");
        assert_eq!(
            status,
            row_of(&rows, "Test Game ─ Steam") + 1,
            "{}",
            rows.join("\n")
        );
        assert!(!rows.iter().any(|r| r.contains("Game profile")));
        assert!(!rows.iter().any(|r| r.contains("ompatib")));
    }

    #[test]
    fn choices_are_dropdowns_that_open_in_the_middle() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        let rows = screen(&p, 160, 50);
        let chevrons: Vec<usize> = [
            "Audio engine  ",
            "DSOAL build",
            "OpenAL Soft build",
            "Architecture",
            "COM routing",
        ]
        .iter()
        .map(|name| {
            let r = &rows[row_of(&rows, name)];
            assert!(r.contains("[ "), "{r}");
            col_of(r, "▾")
        })
        .collect();
        assert!(
            chevrons.windows(2).all(|w| w[0] == w[1]),
            "{}",
            rows.join("\n")
        );

        // Enter on a build: its list opens in the middle of the screen,
        // not under the field.
        pick_focus(&mut p, RowKind::OpenalBuild);
        p.handle_key(key(KeyCode::Enter));
        let rows = screen(&p, 160, 50);
        let top = row_of(&rows, " OpenAL Soft build ─");
        let list = open_list(&p, "OpenAL Soft build");
        let height = list.len() + 1;
        assert_eq!(top, (50 - height) / 2, "{}", rows.join("\n"));
        let title = rows[top].find(" OpenAL Soft build ").unwrap();
        let left = rows[top][..title]
            .rfind('╭')
            .map(|b| rows[top][..b].chars().count());
        assert_eq!(
            left,
            Some((160 - usize::from(view::LIST_W)) / 2),
            "{}",
            rows.join("\n")
        );
    }

    #[test]
    fn the_dsoal_build_is_only_offered_while_the_engine_uses_dsoal() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        pick(&mut p, RowKind::DsoalBuild, 0);
        pick_focus(&mut p, RowKind::Engine);
        p.list = Some(1);
        p.handle_key(key(KeyCode::Enter));
        assert!(p.row(RowKind::DsoalBuild).is_none());
        assert!(p.row(RowKind::OpenalBuild).is_some());
        // Back to DSOAL: the row returns under the engine, as it was left.
        p.list = Some(0);
        p.handle_key(key(KeyCode::Enter));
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
    fn a_long_list_scrolls_to_keep_the_highlight_on_screen() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        let revs: Vec<String> = (660..=697).rev().map(|n| format!("r{n}")).collect();
        p.set_build_info(crate::build_choice::BuildInfo {
            catalog: crate::engine::builds::Catalog {
                dsoal: revs
                    .iter()
                    .map(|r| crate::engine::builds::Release {
                        tag: r.clone(),
                        date: "2026-01-01".into(),
                    })
                    .collect(),
                openal: Vec::new(),
            },
            ..crate::build_choice::BuildInfo::default()
        });
        pick_focus(&mut p, RowKind::DsoalBuild);
        p.handle_key(key(KeyCode::Enter));
        let list = open_list(&p, "DSOAL build");
        let rows = screen(&p, 160, 50);
        // No taller than the screen, with a scroll bar inside its right edge.
        assert!(list.len() < 50, "{}", rows.join("\n"));
        assert!(list.iter().any(|r| r.contains("Latest")));
        assert!(
            list.iter().any(|r| r.ends_with("││")),
            "{}",
            list.join("\n")
        );

        // End: the last build in full, the first options scrolled away.
        p.handle_key(key(KeyCode::End));
        let list = open_list(&p, "DSOAL build");
        // The last build in full: its name, then when it came out.
        let at = list
            .iter()
            .position(|r| r.contains("DSOAL r660"))
            .unwrap_or_else(|| panic!("{}", list.join("\n")));
        assert!(
            list[at + 1].contains("Released on 2026-01-01."),
            "{}",
            list.join("\n")
        );
        assert!(!list.iter().any(|r| r.contains("Latest")));
        // PgUp moves five builds up and the window follows.
        p.handle_key(key(KeyCode::PageUp));
        let list = open_list(&p, "DSOAL build");
        assert!(
            list.iter().any(|r| r.contains("r665")),
            "{}",
            list.join("\n")
        );
        p.handle_key(key(KeyCode::Enter));
        assert_eq!(p.plan().dsoal_build, Build::Exact("r665".into()));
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
    fn a_run_takes_the_choices_place() {
        use super::run::{Finish, RunView};
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        p.screen = Screen::Run(RunView::finished_with(
            vec![(
                "Copying the files into the game's folder".into(),
                Vec::new(),
            )],
            Vec::new(),
            Finish {
                ok: true,
                title: "Installed".into(),
                next: Vec::new(),
                settings: Vec::new(),
                lines: Vec::new(),
                log: None,
            },
        ));
        let rows = screen(&p, 160, 50);
        let status = row_of(&rows, " Status ");
        let done = row_of(&rows, " Installed ");
        let step = row_of(&rows, "Copying the files");
        assert!(status < done && done < step, "{}", rows.join("\n"));
        assert!(!rows.iter().any(|r| r.contains("1. Audio engine")));
        assert!(rows.iter().any(|r| r.contains("[ Back to the game ]")));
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
        assert_eq!(labels, ["Latest r697", "DSOAL r697", "DSOAL r690"]);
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
        assert_eq!(r.value(), "DSOAL r690");
        assert!(r.changed());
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

    /// The open pop-up's rows, from its top border to its bottom one, cut to
    /// its own columns.
    fn open_list(p: &Panel, title: &str) -> Vec<String> {
        let rows = screen(p, 160, 50);
        let top = rows
            .iter()
            .position(|r| {
                r.contains(&format!("╭─ {title} ")) || r.contains(&format!("─ {title} ─"))
            })
            .unwrap_or_else(|| panic!("{}", rows.join("\n")));
        // The list's own corner: the last one before its title, since a
        // full-height list shares its top row with the page's border.
        let chars: Vec<char> = rows[top].chars().collect();
        let at = chars
            .iter()
            .collect::<String>()
            .find(&format!(" {title} "))
            .map(|b| rows[top][..b].chars().count())
            .unwrap();
        let left = chars[..at].iter().rposition(|&c| c == '╭').unwrap();
        let width = chars[left..].iter().position(|&c| c == '╮').unwrap() + 1;
        rows[top..]
            .iter()
            .map(|r| r.chars().skip(left).take(width).collect::<String>())
            .take_while(|r| !r.starts_with('╰'))
            .collect()
    }

    #[test]
    fn setting_pop_ups_are_one_width_with_room_around_their_text() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        let mut widths = Vec::new();
        for (kind, title) in [
            (RowKind::Speakers, "Speakers"),
            (RowKind::Arch, "Architecture"),
        ] {
            pick_focus(&mut p, kind);
            p.handle_key(key(KeyCode::Enter));
            let list = open_list(&p, title);
            widths.push(list[0].chars().count());
            // A blank margin row under the top border, and nothing in the two
            // columns inside the side borders.
            assert_eq!(list[1].trim_matches('│').trim(), "", "{}", list.join("\n"));
            for r in &list[1..] {
                let inside: Vec<char> = r.chars().collect();
                assert_eq!(&inside[1..3], [' ', ' '], "{}", list.join("\n"));
            }
            p.handle_key(key(KeyCode::Esc));
        }
        assert_eq!(widths, [usize::from(view::LIST_W); 2]);

        // Options sit apart: a blank row before each label after the first, and
        // a description too long for one row wraps instead of widening the box.
        pick_focus(&mut p, RowKind::Speakers);
        p.handle_key(key(KeyCode::Enter));
        let list = open_list(&p, "Speakers");
        let second = list
            .iter()
            .position(|r| r.contains("Headphones, without 3D"))
            .unwrap();
        assert_eq!(list[second - 1].trim_matches('│').trim(), "");
        let mut row = p.row(RowKind::Speakers).unwrap().clone();
        row.options[0].help = "word ".repeat(40);
        let lines = view::list_lines(&row.options, row.chosen, 0, 40);
        assert!(lines.iter().take_while(|l| !l.spans.is_empty()).count() > 3);
    }

    fn profile(eax: &str) -> crate::db::Game {
        crate::db::Database::parse(&format!(
            r#"{{"games":[{{"id":"t","name":"Test Game EE","stores":{{"steam":{{"id":424242}}}},
              "eax":{eax}}}]}}"#
        ))
        .unwrap()
        .games
        .remove(0)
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
        assert_eq!(p.buttons(), [Button::Install]);
    }

    fn pick_focus(p: &mut Panel, kind: RowKind) {
        p.focus = p
            .items()
            .iter()
            .position(|i| matches!(i, Item::Choice(si, ri) if p.choice(*si, *ri).kind == kind))
            .unwrap();
    }

    fn row_of(rows: &[String], s: &str) -> usize {
        rows.iter().position(|r| r.contains(s)).unwrap()
    }

    #[test]
    fn the_page_is_a_pop_up_even_on_a_wide_window_with_its_settings_after_the_choices() {
        let tmp = tempfile::tempdir().unwrap();
        let p = ready(&tmp.path().join("home"));
        let rows = screen(&p, 160, 50);
        let title = row_of(&rows, "Test Game ─ Steam");
        let left = (160 - usize::from(view::LEFT_W)) / 2;
        assert_eq!(
            rows[title].chars().nth(left),
            Some('╭'),
            "{}",
            rows.join("\n")
        );
        // One column: the game settings box comes after the DLL override.
        assert!(row_of(&rows, "5. DLL override") < row_of(&rows, "6. Game settings"));
        assert!(rows
            .iter()
            .any(|r| r.contains("There's no profile for this game")));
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
        assert_eq!(p.buttons(), [Button::CheckAgain]);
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
        assert_eq!(p.buttons(), [Button::CheckAgain]);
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
        assert_eq!(p.buttons(), [Button::CheckAgain]);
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
            Some("curl and unzip aren't installed, and the EAX fix needs them to download and unpack its files. Install them with your distro's package manager, then check again.")
        );
        assert_eq!(p.buttons(), [Button::CheckAgain]);
    }

    #[test]
    fn a_game_whose_eax_already_works_asks_before_installing() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        let g = profile(r#"{"status":"built_in"}"#);
        let mut p = Panel::open("Test Game", &game, Some(g), &home);
        let eax = p
            .status_lines()
            .into_iter()
            .find(|l| l.label == "EAX")
            .unwrap();
        assert_eq!(eax.level, Check::Warn);
        assert_eq!(p.buttons(), [Button::Install]);
        p.button(Button::Install);
        let Screen::Confirm { heading, .. } = &p.screen else {
            panic!("no confirm screen")
        };
        assert!(heading.contains("already has working EAX"), "{heading}");
        assert!(heading.contains("Install anyway?"), "{heading}");
        // Back is first, as the script's question is (y/N).
        assert_eq!(p.items()[p.focus], Item::Button(Button::Back));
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
        assert_eq!(lines.len(), 3);
        assert!(
            lines[1].contains("Betas") && lines[1].contains("'legacypc'"),
            "{}",
            lines[1]
        );
        assert!(!lines[1].contains("Compatibility"), "{}", lines[1]);
        assert_eq!(
            lines[2],
            "Then launch Test Game once, close it, and check again."
        );

        // With no branch in the database, Steam's way is forcing Proton.
        p.game = None;
        assert!(p.gate_lines().unwrap()[1].contains("Compatibility"));

        // On GOG, Heroic reinstalls it as Windows.
        p.facts.store = Some(Store::Gog);
        assert!(p.gate_lines().unwrap()[1].contains("Heroic"));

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
        // player switches: a pop-up with the steps instead of the page.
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
        assert_eq!(p.buttons(), [Button::Install]);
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
        assert!(!p.buttons().contains(&Button::SoundLog));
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
            Some(Job::SoundLog(Some(LogLevel::Full)))
        ));
        p.sound_log_on = true;
        assert!(matches!(p.sound_log_job(), Some(Job::SoundLog(None))));
    }
}
