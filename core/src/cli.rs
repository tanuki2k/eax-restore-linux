//! The headless commands: install, uninstall and change a game's settings
//! from the command line with the Rust engine, without the TUI or the Bash
//! script. Every choice has the script's default, a flag changes it, and
//! nothing is changed until the player agrees (or passes `--yes`).

use crate::db::{Database, Game};
use crate::engine::apply::{self, RevertGroup};
use crate::engine::builds::{self, Build, Cache, Curl, Got, Pins};
use crate::engine::config;
use crate::engine::detect;
use crate::engine::eax_unified::Installer;
use crate::engine::game_settings::{self, Category, Fix, Purpose, Status};
use crate::engine::host::{Event, SystemHost};
use crate::engine::identify::Store;
use crate::engine::install::{self, Engine, Override, Vcrun};
use crate::engine::installed::Installed;
use crate::engine::launcher::changes::{self, LogLevel};
use crate::engine::launcher::control::{self, Control};
use crate::engine::launcher::target::{Launcher, Target};
use crate::engine::ops;
use crate::engine::prepare::{self, Facts};
use crate::engine::speakers::{Layout, Listening, Speakers};
use crate::engine::uninstall::{self, Choices, Location, Surveyed};
use crate::engine::wine::{self, Prefix};
use crate::runlog::{self, RunLog};
use crate::{fetch, library};
use anyhow::{bail, Context, Result};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

pub const COMMANDS: [&str; 8] = [
    "status",
    "install",
    "uninstall",
    "speakers",
    "settings",
    "sound-log",
    "vcrun",
    "eax-unified",
];

const HELP: &str = "\
Usage: eax-restore <command> GAME_FOLDER [options]

Commands:
  status      Show what's found about the game and what's installed
  install     Install the EAX fix
  uninstall   Remove the EAX fix and put back what it changed
  speakers    Change the speaker setup:  speakers GAME_FOLDER SETUP
              (stereo, speakers, headphones, matrix, quad, 5.1, 6.1, 7.1)
  settings    Turn the game's own settings on or off:
              settings GAME_FOLDER --on TITLE --off TITLE
              (with neither, lists them)
  sound-log   Turn the sound log on or off:  sound-log GAME_FOLDER full|basic|off
  vcrun       Install the MS VC++ 2022 runtime into the game's prefix
  eax-unified Install Creative's EAX Unified into the game's prefix

Options for every command:
  --yes                Don't ask before making the changes
  --close-launcher     Close Steam or Heroic when they're running, and reopen them after
  --database FILE      Use this game database instead of downloading it
  --unverified         Include settings nobody has checked on a real install yet

Install options (the defaults are the script's):
  --engine dsoal|openal-soft   --arch 32|64
  --builds stable|latest       --dsoal-build BUILD   --openal-build BUILD
               (BUILD is stable, latest, rolling, numbered, tested, or a version such as r690 or 1.24.3)
  --speakers SETUP             --hrtf on|off
  --override launcher|registry|manual
  --vcrun install|skip         --com   --advanced-limits
  --setting TITLE              (an optional setting to turn on; repeat for more)
  --no-audio-settings          --no-alsoft-values
  --allow-unverified           (install a build GitHub publishes no checksum for)

Uninstall options:
  --keep-settings   --keep-launcher   --keep-sound-log   --remove-vcrun
";

/// Options that take a value, and switches.
const VALUED: [&str; 13] = [
    "--database",
    "--engine",
    "--arch",
    "--builds",
    "--dsoal-build",
    "--openal-build",
    "--speakers",
    "--hrtf",
    "--override",
    "--vcrun",
    "--setting",
    "--on",
    "--off",
];
const SWITCHES: [&str; 14] = [
    "--yes",
    "--close-launcher",
    "--unverified",
    "--untested",
    "--com",
    "--advanced-limits",
    "--no-audio-settings",
    "--no-alsoft-values",
    "--allow-unverified",
    "--keep-settings",
    "--keep-launcher",
    "--keep-sound-log",
    "--remove-vcrun",
    "--help",
];

struct Args {
    positional: Vec<String>,
    values: HashMap<String, Vec<String>>,
    switches: HashSet<String>,
}

impl Args {
    fn parse(raw: &[String]) -> Result<Self> {
        let mut a = Args {
            positional: Vec::new(),
            values: HashMap::new(),
            switches: HashSet::new(),
        };
        let mut it = raw.iter();
        while let Some(x) = it.next() {
            if VALUED.contains(&x.as_str()) {
                let v = it.next().with_context(|| format!("{x} needs a value."))?;
                a.values.entry(x.clone()).or_default().push(v.clone());
            } else if SWITCHES.contains(&x.as_str()) {
                a.switches.insert(x.clone());
            } else if x.starts_with("--") {
                bail!("There's no option called {x}. Run eax-restore --help to see them.");
            } else {
                a.positional.push(x.clone());
            }
        }
        Ok(a)
    }
    fn get(&self, k: &str) -> Option<&str> {
        self.values
            .get(k)
            .and_then(|v| v.last())
            .map(String::as_str)
    }
    fn all(&self, k: &str) -> Vec<String> {
        self.values.get(k).cloned().unwrap_or_default()
    }
    fn on(&self, k: &str) -> bool {
        self.switches.contains(k)
    }
}

/// This command's run log: everything `say` prints and every answer goes
/// into it too. A command that only reads (`status`) has none.
static LOG: Mutex<Option<RunLog>> = Mutex::new(None);
/// The last step started, for the log's summary: where a failed run stopped.
static LAST_STEP: Mutex<Option<String>> = Mutex::new(None);

fn with_log(f: impl FnOnce(&RunLog)) {
    if let Ok(l) = LOG.lock() {
        if let Some(log) = l.as_ref() {
            f(log);
        }
    }
}

fn log_path() -> Option<PathBuf> {
    LOG.lock()
        .ok()
        .and_then(|l| l.as_ref().map(|l| l.path().to_path_buf()))
}

fn say(s: impl AsRef<str>) {
    println!("{}", s.as_ref());
    with_log(|l| l.line(s.as_ref()));
}

fn home() -> Result<PathBuf> {
    Ok(PathBuf::from(
        std::env::var_os("HOME").context("HOME is not set.")?,
    ))
}

/// How to run protontricks: the program on PATH, or the Flatpak; empty when
/// neither is installed. Unit tests get the test stub, whatever this PC has.
pub fn protontricks() -> Vec<String> {
    if cfg!(any(test, feature = "testing")) {
        let stub = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/bin/protontricks");
        return vec![stub.display().to_string()];
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    protontricks_in(
        std::env::var_os("PATH"),
        &home,
        Path::new("/var/lib/flatpak"),
    )
}

const PROTONTRICKS_FLATPAK: &str = "com.github.Matoking.protontricks";

/// What the script says before its "Install anyway? (y/N)" for a game whose
/// EAX already works, or that a patch took EAX out of.
pub fn eax_caution_text(facts: &Facts, game: &Game, name: &str) -> Option<String> {
    Some(match facts.eax_caution(game)? {
        prepare::EaxCaution::BuiltIn => format!("{name} already has working EAX reverb through its own OpenAL Soft, so installing is optional: it swaps in a newer OpenAL Soft and adds speaker and headphone settings."),
        prepare::EaxCaution::RemovedByPatch | prepare::EaxCaution::NotRolledBack => {
            let fix = match game.fix(facts.store.map(Store::key)) {
                "" => String::new(),
                f => format!(" {f}"),
            };
            format!("An update removed EAX from the current build of {name}, but you can get it back.{fix}")
        }
    })
}

/// Why the install waits for a rollback, a paragraph per line: the store says
/// the game is on a build an update took EAX out of. `again` ends it: "check
/// again" on the page, "try again" here.
pub fn not_rolled_back_lines(
    facts: &Facts,
    game: &Game,
    name: &str,
    again: &str,
) -> Option<Vec<String>> {
    if facts.eax_caution(game)? != prepare::EaxCaution::NotRolledBack {
        return None;
    }
    let mut lines = vec![format!(
        "The current build of {name} has no EAX, because an update removed it."
    )];
    let steps = game.fix(facts.store.map(Store::key));
    if !steps.is_empty() {
        lines.push(steps.to_string());
    }
    lines.push(format!("Then {again}."));
    Some(lines)
}

/// Why a game with nothing to restore gets no install, a paragraph per line,
/// as the TUI's pop-up says it: the database's own problem text and this
/// store's fix.
pub fn no_eax_lines(game: &Game, store: Option<&str>) -> Option<Vec<String>> {
    if !game.none_to_restore(store) {
        return None;
    }
    let mut lines = vec![format!(
        "{} has no EAX, so there's nothing to install.",
        game.name
    )];
    lines.extend(
        [game.problem(store), game.fix(store)]
            .into_iter()
            .filter(|t| !t.is_empty())
            .map(str::to_string),
    );
    Some(lines)
}

/// `no_eax_lines` as one paragraph, for the headless commands.
pub fn no_eax_text(game: &Game, store: Option<&str>) -> Option<String> {
    no_eax_lines(game, store).map(|l| l.join(" "))
}

/// A folder the install writes to can't be written, and why, as the
/// script's `check_target_writable` says it. `again` ends the advice: "check
/// again" on the page, "try again" here.
pub fn unwritable_problem(facts: &Facts, home: &Path, again: &str) -> Option<String> {
    let dir = facts.unwritable.first()?;
    let why = match crate::engine::files::mount_of(dir) {
        Some(m) if m.is_ntfs() && m.read_only => {
            "Windows didn't fully shut down (Fast Startup or hibernation), so Linux mounted this drive read-only.".to_string()
        }
        Some(m) if m.is_ntfs() => {
            "This NTFS drive is mounted without write access for your user.".to_string()
        }
        Some(m) if m.read_only => {
            format!("This drive is mounted read-only. Remount it read-write, then {again}.")
        }
        _ => format!("Your user doesn't have permission to write there. Fix the folder's permissions, then {again}."),
    };
    Some(format!(
        "{} can't be written to, so the EAX fix can't be installed. {why}",
        library::tilde(dir, home)
    ))
}

/// The programs the EAX fix needs that aren't installed, and what for, as
/// the script's preflight says it. `again` ends the advice, as for
/// `unwritable_problem`.
pub fn tools_problem(facts: &Facts, name: &str, again: &str) -> Option<String> {
    let missing = &facts.missing_tools;
    if missing.is_empty() {
        return None;
    }
    let has = |t: &str| missing.contains(&t);
    let join = |items: &[String]| match items {
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
        [] => String::new(),
    };
    let mut uses = Vec::new();
    match (has("curl"), has("unzip")) {
        (true, true) => uses.push("download and unpack its files".to_string()),
        (true, false) => uses.push("download its files".to_string()),
        (false, true) => uses.push("unpack its files".to_string()),
        (false, false) => {}
    }
    if has("winetricks") {
        uses.push(format!("make changes in {name}'s Wine prefix"));
    }
    let names: Vec<String> = missing.iter().map(|t| t.to_string()).collect();
    let (verb, it) = if missing.len() == 1 {
        ("isn't", "it")
    } else {
        ("aren't", "them")
    };
    Some(format!(
        "{} {verb} installed, and the EAX fix needs {it} to {}. Install {it} with your distro's package manager, then {again}.",
        join(&names),
        join(&uses)
    ))
}

/// Why a Steam game's install can't start: protontricks isn't installed, or
/// it can't see the game's prefix, which the page finds without it. Checked
/// when the install starts, before anything is downloaded or changed, as the
/// script checks it before it changes anything.
pub fn protontricks_problem(facts: &Facts, name: &str) -> Option<String> {
    if facts.store != Some(Store::Steam) {
        return None;
    }
    let Some(wine::Runner::Protontricks { cmd, app_id }) = &facts.runner else {
        return Some(format!("protontricks isn't installed, so nothing was installed. {name} needs it to make changes in its Proton prefix, so install protontricks and try again."));
    };
    let prefix = facts.prefix.as_deref()?;
    if wine::protontricks_sees(cmd, app_id, prefix) {
        return None;
    }
    let mut text =
        format!("protontricks can't find {name}'s Proton prefix, so nothing was installed.");
    if cmd.first().is_some_and(|c| c == "flatpak") {
        let game = facts.game_dir.to_string_lossy();
        let library = game.split("/steamapps/common/").next().unwrap_or(&game);
        text.push_str(&format!(" Flatpak protontricks can only see folders it has been given access to, so allow it to read {library} by running the command below, then try again:\n\n  flatpak override --user --filesystem=\"{library}\" {PROTONTRICKS_FLATPAK}"));
    }
    Some(text)
}

/// `protontricks` for a PATH, a home folder and the system Flatpak folder.
/// The Flatpak is looked for in its install folders, as `flatpak info` would
/// find it, without starting flatpak for every game page.
fn protontricks_in(
    path: Option<std::ffi::OsString>,
    home: &Path,
    system_flatpak: &Path,
) -> Vec<String> {
    let on_path = path.is_some_and(|p| {
        std::env::split_paths(&p).any(|d| wine::is_executable(&d.join("protontricks")))
    });
    let flatpak = [
        home.join(".local/share/flatpak"),
        system_flatpak.to_path_buf(),
    ]
    .iter()
    .any(|d| d.join("app").join(PROTONTRICKS_FLATPAK).is_dir());
    if on_path {
        vec!["protontricks".into()]
    } else if flatpak {
        ["flatpak", "run", PROTONTRICKS_FLATPAK]
            .map(String::from)
            .to_vec()
    } else {
        Vec::new()
    }
}

fn load_database(args: &Args) -> Result<Database> {
    let path = match args
        .get("--database")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("EAX_RESTORE_GAME_DATABASE_FILE").map(PathBuf::from))
    {
        Some(p) => p,
        None => fetch::ensure_database()?,
    };
    Database::load(&path)
}

fn find_game<'a>(db: &'a Database, store: Option<Store>, id: &str) -> Option<&'a Game> {
    game_by_store(&db.games, store, id)
}

/// The game a store knows by `id`, among `games`.
pub fn game_by_store<'a>(
    games: impl IntoIterator<Item = &'a Game>,
    store: Option<Store>,
    id: &str,
) -> Option<&'a Game> {
    let id: u64 = id.parse().ok()?;
    games.into_iter().find(|g| match store {
        Some(Store::Steam) => g.stores.steam.as_ref().is_some_and(|s| s.id == id),
        Some(Store::Gog) => g.stores.gog.as_ref().is_some_and(|s| s.id == id),
        None => false,
    })
}

/// The game folder as given, or the exe folder found under it (an install's
/// top folder), said when it moves.
fn exe_folder(dir: &Path, exe_hint: &str, home: &Path) -> Result<PathBuf> {
    std::fs::read_dir(dir)?;
    let launcher_exe = crate::engine::wine_launchers::launcher_exe_for_root(home, dir);
    let (d, exe) = detect::exe_folder_with(dir, exe_hint, launcher_exe.as_deref());
    if d != dir {
        say(format!(
            "Using {}, the folder {} is in.",
            library::tilde(&d, home),
            exe.unwrap_or_default()
        ));
    }
    Ok(d)
}

/// The facts, looked at twice: once to find the game, then with its profile.
fn facts_for(dir: &Path, db: &Database, home: &Path) -> (Facts, Option<Game>) {
    let pt = protontricks();
    let first = prepare::gather(dir, None, home, &pt);
    match find_game(db, first.store, &first.id).cloned() {
        Some(g) => (prepare::gather(dir, Some(&g), home, &pt), Some(g)),
        None => (first, None),
    }
}

fn game_name(facts: &Facts, game: Option<&Game>) -> String {
    game.map(|g| g.name.clone())
        .or_else(|| {
            facts
                .identified
                .as_ref()
                .map(|i| i.name.clone())
                .filter(|n| !n.is_empty())
        })
        .or_else(|| {
            facts
                .heroic
                .as_ref()
                .map(|h| h.title.clone())
                .filter(|t| !t.is_empty())
        })
        // The install's own folder, not the exe folder ("System", "bin").
        .unwrap_or_else(|| {
            facts
                .install_root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        })
}

/// One line from the terminal, trimmed; `None` with no terminal to ask on.
fn ask(question: &str) -> Result<Option<String>> {
    if !std::io::stdin().is_terminal() {
        return Ok(None);
    }
    print!("\n{question}\n> ");
    std::io::stdout().flush()?;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    with_log(|l| l.line(&format!("{question}\n> {}", line.trim())));
    Ok(Some(line.trim().to_string()))
}

fn confirm(question: &str, args: &Args) -> Result<bool> {
    yes_no(question, args, true)
}

/// A (Y/n) question, or (y/N) when `yes` is false and Enter means no.
fn yes_no(question: &str, args: &Args, yes: bool) -> Result<bool> {
    if args.on("--yes") {
        with_log(|l| l.line(&format!("{question} Yes (--yes)")));
        return Ok(true);
    }
    if !std::io::stdin().is_terminal() {
        bail!("There's no terminal to ask you on, so nothing was changed. Add --yes to make these changes without being asked.");
    }
    print!("\n{question} {} ", if yes { "(Y/n)" } else { "(y/N)" });
    std::io::stdout().flush()?;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    let answer = match line.trim().to_lowercase().as_str() {
        "" => yes,
        a => matches!(a, "y" | "yes"),
    };
    with_log(|l| l.question("", question, answer));
    Ok(answer)
}

/// Closes a running launcher before its settings file is changed, when
/// `--close-launcher` allows it, and remembers how to start it again.
struct Launchers {
    close: bool,
    home: PathBuf,
    /// The game's name, for saying whose settings were left alone.
    game: String,
    reopen: Vec<(String, Vec<String>)>,
}

impl Launchers {
    fn closed(&mut self, t: &Target) -> bool {
        let c = Control::for_target(t, &self.home);
        if !c.running() {
            return true;
        }
        let label = t.launcher.label();
        if c.game_running() {
            say(format!("A game is running from {label}, so {label} can't be closed and its settings were left alone."));
            return false;
        }
        if !self.close {
            let what = match t.launcher {
                Launcher::Steam => "launch options",
                Launcher::Heroic => "environment variables",
            };
            say(format!(
                "{label} is running, so {}'s {what} were left alone. Close {label}, or add --close-launcher to have it closed and reopened for you.",
                self.game
            ));
            return false;
        }
        let Some(cmd) = c.launch_command() else {
            say(format!("{label} is running, and eax-restore doesn't know how to start it again afterwards, so its settings were left alone."));
            return false;
        };
        if c.close_and_wait(Duration::from_secs(30)) {
            say(format!("Closed {label}."));
            if !self.reopen.iter().any(|(l, _)| l == label) {
                self.reopen.push((label.to_string(), cmd));
            }
            true
        } else {
            say(format!(
                "{label} didn't close in time, so its settings were left alone."
            ));
            false
        }
    }

    fn reopen(&mut self) {
        for (label, cmd) in std::mem::take(&mut self.reopen) {
            if control::reopen(&cmd) {
                say(format!("Reopened {label}."));
            } else {
                say(format!(
                    "Couldn't reopen {label}, so you'll need to start it yourself."
                ));
            }
        }
    }
}

pub fn eax_installer() -> Installer {
    Installer::for_branch(if fetch::CHANNEL == "dev" {
        "dev"
    } else {
        "main"
    })
}

fn speakers_from(name: &str, hrtf: bool) -> Result<Speakers> {
    Ok(match name {
        "stereo" | "auto" => Speakers::stereo(Listening::Auto, hrtf),
        "speakers" => Speakers::stereo(Listening::Speakers, false),
        "headphones" => Speakers::stereo(Listening::Headphones, hrtf),
        "matrix" => Speakers::matrix(),
        "quad" | "4.0" => Speakers::surround(Layout::Quad),
        "5.1" | "surround51" => Speakers::surround(Layout::Surround51),
        "6.1" | "surround61" => Speakers::surround(Layout::Surround61),
        "7.1" | "surround71" => Speakers::surround(Layout::Surround71),
        other => bail!("\"{other}\" isn't a speaker setup — use stereo, speakers, headphones, matrix, quad, 5.1, 6.1 or 7.1."),
    })
}

/// Why a build couldn't be had.
fn why_text(what: &str, why: &builds::Why) -> String {
    match why {
        builds::Why::Offline => format!("{what} couldn't be downloaded because there's no internet connection, so nothing was installed."),
        builds::Why::Download => format!("{what} couldn't be downloaded, so nothing was installed."),
        builds::Why::Checksum(_) => format!("The {what} download didn't match its published checksum, so nothing was installed."),
        builds::Why::Unpack => format!("The {what} download couldn't be unpacked, so nothing was installed."),
        builds::Why::NotPublished => format!("GitHub has no download of {what} right now, so nothing was installed."),
    }
}

/// "Steam", "Heroic", "Lutris", "Bottles" or "Faugus", for a game whose
/// launcher has no settings yet.
fn launcher_label(facts: &Facts) -> &'static str {
    if let Some(w) = &facts.wine_launcher {
        w.launcher
    } else if facts.store == Some(Store::Steam)
        || facts
            .game_dir
            .to_string_lossy()
            .contains("/steamapps/common/")
    {
        "Steam"
    } else {
        "Heroic"
    }
}

/// Why a recorded setting wasn't put back, in a few words.
fn kept_text(why: config::Reverted) -> &'static str {
    match why {
        config::Reverted::ChangedSince => "it's been changed since the EAX fix set it",
        config::Reverted::Unreadable => "a newer version of eax-restore changed it",
        config::Reverted::RegistryBusy => "the game is running, so its registry can't be changed",
        config::Reverted::Failed => "the file couldn't be written",
        config::Reverted::Nothing | config::Reverted::Restored => "the file is gone",
    }
}

/// `--dsoal-build` / `--openal-build`: `stable` and `latest` as the script
/// means them, `rolling` (latest), `numbered` (the newest numbered build when
/// it installs), `tested`, or one version.
fn build_from(v: &str, openal: bool) -> Result<Build> {
    let version = if openal {
        v.split('.').count() >= 2
            && v.split('.')
                .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
    } else {
        v.strip_prefix('r')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    match v {
        "stable" => Ok(Build::Stable),
        "latest" | "rolling" => Ok(Build::Latest),
        "numbered" => Ok(Build::Numbered),
        "tested" if openal => Ok(Build::Exact(builds::Pins::default().openal_tag)),
        "tested" => Ok(Build::Stable),
        _ if version => Ok(Build::Exact(v.to_string())),
        other => bail!(
            "\"{other}\" isn't a build — use stable, latest, rolling, numbered, tested or a version like {}.",
            if openal { "1.24.3" } else { "r690" }
        ),
    }
}

fn include_untested(args: &Args) -> bool {
    // --untested is the name --unverified had before.
    args.on("--unverified") || args.on("--untested") || ops::untested_from_env()
}

fn survey(
    facts: &Facts,
    game: &Game,
    speakers: Option<Speakers>,
    purpose: Purpose,
    recorded: HashSet<String>,
    args: &Args,
) -> Vec<Fix> {
    ops::survey(
        facts,
        game,
        speakers,
        purpose,
        recorded,
        include_untested(args),
    )
}

/// A setting's state in a few words, with the game's own names.
fn status_word(f: &Fix, name: &str) -> String {
    match f.status {
        Status::Offer => "off".into(),
        Status::Already => "already on".into(),
        Status::Applied => "on".into(),
        Status::Missing => format!(
            "{name} hasn't created {} yet",
            f.missing_file.clone().unwrap_or_default()
        ),
        Status::Absent => format!(
            "{name} has no {} in this folder",
            f.absent_files.join(" or ")
        ),
        Status::Skip | Status::Invalid => String::new(),
    }
}

fn print_step(e: Event, what: &str) {
    match e {
        Event::Step => {
            if let Ok(mut l) = LAST_STEP.lock() {
                *l = Some(what.to_string());
            }
            say(format!("{what}..."));
        }
        Event::Detail => say(format!("    {what}")),
        Event::Warning => say(format!("    Warning: {what}")),
    }
}

fn host<'a>(
    facts: &Facts,
    game: Option<&Game>,
    net: &'a mut Curl,
    close: &'a mut dyn FnMut(&Target) -> bool,
    on_step: &'a mut dyn FnMut(Event, &str),
    home: &Path,
) -> SystemHost<'a> {
    SystemHost {
        prefix: Prefix {
            path: facts.prefix.clone().unwrap_or_default(),
            runner: facts.runner.clone(),
            log: log_path(),
        },
        game_dir: facts.game_dir.clone(),
        game_exe: game.map(|g| g.exe.clone()).unwrap_or_default(),
        protontricks: protontricks(),
        net,
        cache: Cache::new(home).root,
        eax_unified: eax_installer(),
        close_launcher: close,
        on_step,
    }
}

/// Runs a headless command. `raw` is everything after the program's name.
pub fn run(raw: &[String]) -> Result<()> {
    let args = Args::parse(&raw[1..])?;
    if args.on("--help") {
        print!("{HELP}");
        return Ok(());
    }
    let cmd = raw[0].as_str();
    let Some(dir) = args.positional.first() else {
        bail!("Which game? Give its folder, like eax-restore {cmd} GAME_FOLDER.");
    };
    let home = home()?;
    let db = load_database(&args)?;
    let dir = std::fs::canonicalize(dir).with_context(|| format!("There's no folder at {dir}."))?;
    // The game is looked up first, so its profile's exe picks the exe
    // folder when the folder given is the install's top folder.
    let hint = {
        let first = prepare::gather(&dir, None, &home, &protontricks());
        find_game(&db, first.store, &first.id)
            .map(|g| g.exe.clone())
            .unwrap_or_default()
    };
    let dir = exe_folder(&dir, &hint, &home)?;
    let (facts, game) = facts_for(&dir, &db, &home);
    let mut launchers = Launchers {
        close: args.on("--close-launcher"),
        home: home.clone(),
        game: String::new(),
        reopen: Vec::new(),
    };
    launchers.game = game_name(&facts, game.as_ref());
    if cmd != "status" {
        if let Ok(mut l) = LOG.lock() {
            *l = RunLog::start(&home, &format!("{cmd} {}", launchers.game));
        }
    }
    let result = match cmd {
        "status" => status(&facts, game.as_ref(), &args, &home),
        "install" => install(&facts, game.as_ref(), &args, &home, &mut launchers),
        "uninstall" => uninstall(&facts, game.as_ref(), &args, &home, &mut launchers),
        "speakers" => speakers(&facts, game.as_ref(), &args, &home),
        "settings" => settings(&facts, game.as_ref(), &args, &home),
        "sound-log" => sound_log(&facts, game.as_ref(), &args, &mut launchers),
        "vcrun" => vcrun(&facts, game.as_ref(), &args, &home),
        "eax-unified" => eax_unified(&facts, game.as_ref(), &args, &home),
        _ => unreachable!("only the commands in COMMANDS get here"),
    };
    launchers.reopen();
    finish_log(&result, &facts, &launchers.game, &home);
    result
}

/// Closes the run log with its summary and says where it is, with the bug
/// report page when the command failed.
fn finish_log(result: &Result<()>, facts: &Facts, game: &str, home: &Path) {
    let Some(log) = LOG.lock().ok().and_then(|mut l| l.take()) else {
        return;
    };
    let closing: Vec<String> = match result {
        Ok(()) => Vec::new(),
        Err(e) => format!("{e:#}").lines().map(String::from).collect(),
    };
    log.summary(
        &runlog::Summary {
            ok: result.is_ok(),
            title: if result.is_ok() { "Finished" } else { "Failed" },
            game,
            facts: Some(facts),
            last_step: LAST_STEP.lock().ok().and_then(|l| l.clone()).as_deref(),
        },
        &closing,
    );
    let path = runlog::tilde_text(&log.path().display().to_string(), home);
    println!("\nThe log is saved at {path}");
    if result.is_err() {
        println!(
            "Something wrong? Attach this log to a bug report: {}",
            runlog::BUG_REPORT_PAGE
        );
    }
}

/// What `vcrun` and `eax-unified` check first: the game is Windows and has
/// a prefix, and what they run is there.
fn prefix_job_problem(facts: &Facts, name: &str) -> Result<()> {
    if facts.linux_build {
        bail!("{name} is the Linux version, which the EAX fix can't work with. Switch the game to its Windows version in its launcher first.");
    }
    if facts.prefix.is_none() {
        bail!("{name}'s Wine prefix wasn't found. If you just installed {name}, its launcher creates it the first time it runs: launch the game once, close it, and try again.");
    }
    if let Some(why) = tools_problem(facts, name, "try again") {
        bail!("{why}");
    }
    if let Some(why) = protontricks_problem(facts, name) {
        bail!("{why}");
    }
    Ok(())
}

/// The MS VC++ 2022 runtime on its own, as the script's Tools → VC++ install.
fn vcrun(facts: &Facts, game: Option<&Game>, args: &Args, home: &Path) -> Result<()> {
    let name = game_name(facts, game);
    prefix_job_problem(facts, &name)?;
    if facts.vcrun_present {
        say(format!("The MS VC++ 2022 Redistributable is already in {name}'s prefix, so there's nothing to install."));
        return Ok(());
    }
    let mut plan = facts.default_plan();
    plan.log_to(log_path().as_deref());
    if let Some(p) = &plan.prefix {
        say(format!(
            "{name}'s prefix is {}",
            library::tilde(&p.path, home)
        ));
    }
    for c in &plan.companions {
        say(format!(
            "{}'s prefix is {}",
            c.name,
            library::tilde(&c.prefix.path, home)
        ));
    }
    if !confirm(
        &format!("Install the MS VC++ 2022 Redistributable into {name}'s prefix?"),
        args,
    )? {
        say("Nothing was changed.");
        return Ok(());
    }
    let cache = Cache::new(home);
    let mut net = Curl::default();
    let mut never = |_: &Target| true;
    let mut steps = print_step;
    let mut h = host(facts, game, &mut net, &mut never, &mut steps, home);
    let added = ops::add_vcrun(&plan, &facts.game_dir, &cache, &mut h);
    if !added.ok {
        bail!("The MS VC++ 2022 Redistributable isn't installed in {name}'s prefix.");
    }
    if !added.companions_failed.is_empty() {
        bail!(
            "The MS VC++ 2022 Redistributable is installed in {name}'s prefix, but not in {}'s.",
            added.companions_failed.join(" or ")
        );
    }
    say(format!(
        "The MS VC++ 2022 Redistributable is installed in {name}'s prefix."
    ));
    Ok(())
}

/// Creative's EAX Unified on its own, as the script's Tools → EAX Unified.
fn eax_unified(facts: &Facts, game: Option<&Game>, args: &Args, home: &Path) -> Result<()> {
    let name = game_name(facts, game);
    prefix_job_problem(facts, &name)?;
    let prefix = facts.prefix.clone().unwrap_or_default();
    if crate::engine::eax_unified::installed_dll(&prefix).is_some() {
        say(format!(
            "EAX Unified is already in {name}'s prefix, so there's nothing to install."
        ));
        return Ok(());
    }
    if crate::engine::eax_unified::game_ships_eax_dll(&facts.game_dir) {
        say(format!(
            "{name} has its own eax.dll in its game folder, so it may not need EAX Unified."
        ));
    }
    say(format!(
        "{name}'s prefix is {}",
        library::tilde(&prefix, home)
    ));
    if !confirm(
        &format!("Install Creative's EAX Unified into {name}'s prefix?"),
        args,
    )? {
        say("Nothing was changed.");
        return Ok(());
    }
    let mut plan = facts.default_plan();
    plan.log_to(log_path().as_deref());
    let cache = Cache::new(home);
    let mut net = Curl::default();
    let mut never = |_: &Target| true;
    let mut steps = print_step;
    let mut h = host(facts, game, &mut net, &mut never, &mut steps, home);
    let added = ops::add_eax_unified(&plan, &facts.game_dir, &cache, &eax_installer(), &mut h);
    if !added.ok {
        bail!("Creative's EAX Unified isn't installed in {name}'s prefix.");
    }
    say(format!(
        "Creative's EAX Unified is installed in {name}'s prefix."
    ));
    Ok(())
}

fn status(facts: &Facts, game: Option<&Game>, args: &Args, home: &Path) -> Result<()> {
    let name = game_name(facts, game);
    say(&name);
    say(format!(
        "  Folder:        {}",
        library::tilde(&facts.game_dir, home)
    ));
    for (ok, label, value) in facts.summary(home) {
        let mark = if ok { "" } else { "(!) " };
        say(format!("  {:<15}{mark}{value}", format!("{label}:")));
    }
    say(format!(
        "  Profile:       {}",
        if game.is_some() {
            "in the game database"
        } else {
            "not in the game database"
        }
    ));
    for c in &facts.companions {
        let prefix = if c.prefix.is_some() {
            "has its own prefix"
        } else {
            "has no prefix yet"
        };
        say(format!("  Also:          {} ({prefix})", c.name));
    }
    if facts.linux_build {
        say(format!(
            "  {name} is the Linux version, which the EAX fix can't work with."
        ));
    }
    match Installed::read(&facts.game_dir, home) {
        None => say("  EAX fix:       not installed"),
        Some(i) => {
            say("  EAX fix:       installed");
            if let Some(s) = i.speakers() {
                say(format!("  Speakers:      {}", s.label()));
            }
        }
    }
    if let Some(g) = game {
        let recorded: HashSet<String> = Installed::read(&facts.game_dir, home)
            .map(|i| i.settings.iter().map(|s| s.title.clone()).collect())
            .unwrap_or_default();
        let fixes: Vec<Fix> = survey(facts, g, None, Purpose::Edit, recorded, args)
            .into_iter()
            .filter(Fix::shown)
            .collect();
        if !fixes.is_empty() {
            say("  Game settings:");
            for f in fixes {
                say(format!("    {} — {}", f.title, status_word(&f, &name)));
            }
        }
    }
    Ok(())
}

fn install(
    facts: &Facts,
    game: Option<&Game>,
    args: &Args,
    home: &Path,
    launchers: &mut Launchers,
) -> Result<()> {
    let name = game_name(facts, game);
    if facts.linux_build {
        bail!("{name} is the Linux version, which the EAX fix can't work with. Switch the game to its Windows version in its launcher first.");
    }
    if let Some(why) = game.and_then(|g| no_eax_text(g, facts.store.map(Store::key))) {
        bail!("{why}");
    }
    if let Some(lines) = game.and_then(|g| not_rolled_back_lines(facts, g, &name, "try again")) {
        bail!("{}", lines.join(" "));
    }
    if let Some(why) = unwritable_problem(facts, home, "try again") {
        bail!("{why}");
    }
    if let Some(why) = tools_problem(facts, &name, "try again") {
        bail!("{why}");
    }
    if facts.prefix.is_none() {
        bail!("{name}'s Wine prefix wasn't found. If you just installed {name}, its launcher creates it the first time it runs: launch the game once, close it, and try again.");
    }
    let mut plan = facts.default_plan();
    if let Some(e) = args.get("--engine") {
        plan.engine = match e {
            "dsoal" => Engine::Dsoal,
            "openal-soft" => Engine::OpenAlSoft,
            other => bail!("\"{other}\" isn't an audio engine — use dsoal or openal-soft."),
        };
    }
    if let Some(a) = args.get("--arch") {
        plan.arch = match a {
            "32" => 32,
            "64" => 64,
            other => bail!("\"{other}\" isn't an architecture — use 32 or 64."),
        };
    }
    if let Some(b) = args.get("--builds") {
        plan.dsoal_build = build_from(b, false)?;
        plan.openal_build = build_from(b, true)?;
    }
    if let Some(b) = args.get("--dsoal-build") {
        plan.dsoal_build = build_from(b, false)?;
    }
    if let Some(b) = args.get("--openal-build") {
        plan.openal_build = build_from(b, true)?;
    }
    let hrtf = match args.get("--hrtf") {
        None | Some("on") => true,
        Some("off") => false,
        Some(other) => bail!("\"{other}\" isn't a choice for --hrtf — use on or off."),
    };
    plan.speakers = speakers_from(args.get("--speakers").unwrap_or("stereo"), hrtf)?;
    if let Some(o) = args.get("--override") {
        plan.over = match o {
            "launcher" => Override::Launcher(facts.launcher.clone().with_context(|| {
                format!("{} has no settings saved for {name} yet. If you just installed {name}, launch it once, close it, and try again.", launcher_label(facts))
            })?),
            "registry" => Override::Registry,
            "manual" => Override::Manual,
            other => bail!("\"{other}\" isn't a place for the DLL override — use launcher, registry or manual."),
        };
    }
    ops::companion_overrides(&mut plan, home);
    if let Some(v) = args.get("--vcrun") {
        plan.vcrun = match v {
            "install" if facts.vcrun_present => Vcrun::OverridesOnly,
            "install" => Vcrun::Install,
            "skip" => Vcrun::Skip,
            other => bail!("\"{other}\" isn't a choice for --vcrun — use install or skip."),
        };
    }
    plan.com_routing = args.on("--com");
    plan.advanced_limits = args.on("--advanced-limits");
    plan.crash_markers = ops::crash_markers(game);

    // The game's own settings: every audio one, and the optional ones asked for.
    let wanted: Vec<String> = args.all("--setting");
    let mut waiting = Vec::new();
    if let Some(g) = game {
        let fixes = survey(
            facts,
            g,
            Some(plan.speakers),
            Purpose::Install,
            HashSet::new(),
            args,
        );
        for w in &wanted {
            if !fixes
                .iter()
                .any(|f| f.shown() && f.title.eq_ignore_ascii_case(w))
            {
                bail!("{name} has no setting called \"{w}\". Run eax-restore status to see them.");
            }
        }
        for f in fixes {
            let audio = f.category == Category::Audio && !args.on("--no-audio-settings");
            let asked = wanted.iter().any(|w| w.eq_ignore_ascii_case(&f.title));
            if (audio || asked) && f.status == Status::Offer {
                plan.game_settings.extend(f.plan);
            } else if (audio || asked) && f.status == Status::Missing {
                waiting.push((f.title, f.missing_file.unwrap_or_default()));
            }
        }
        // The profile's alsoft.ini values, when they're verified.
        if !args.on("--no-alsoft-values") {
            plan.alsoft_overrides = ops::alsoft_values(g, include_untested(args));
        }
    }

    say(format!("Ready to install the EAX fix for {name}:"));
    for (label, value) in plan.summary(home) {
        let label = if label.is_empty() {
            String::new()
        } else {
            format!("{label}:")
        };
        say(format!("  {label:<15}{value}"));
    }
    for (t, file) in &waiting {
        say(format!(
            "  Left out:      {t} ({name} hasn't created {file} yet)"
        ));
    }
    let caution = game.and_then(|g| eax_caution_text(facts, g, &name));
    if let Some(c) = &caution {
        say(c.clone());
    }
    let go = if caution.is_some() {
        yes_no("Install anyway?", args, false)?
    } else {
        confirm("Install it?", args)?
    };
    if !go {
        say("Nothing was changed.");
        return Ok(());
    }

    if let Some(why) = protontricks_problem(facts, &name) {
        bail!("{why}");
    }

    // The builds, downloaded when missing or out of date.
    let cache = Cache::new(home);
    let mut net = Curl::default();
    let pins = Pins::default();
    let github = builds::Net::reachable(&mut net);
    let mut versions = builds::lookup(&cache, &mut net, github, &pins);
    let allow = args.on("--allow-unverified");
    let mut confirm_unverified = |label: &str| {
        if !allow {
            say(format!("GitHub publishes no checksum for {}, so it wasn't installed. Add --allow-unverified to install it anyway.", label.replace(" [", " (").replace(']', ")").replacen("kcat ", "kcat's ", 1)));
        }
        allow
    };
    // "The newest numbered build" becomes the one that is newest now.
    plan.dsoal_build = builds::resolve_dsoal(plan.dsoal_build, &cache, &mut net, &versions);
    plan.openal_build = builds::resolve_openal(plan.openal_build);
    if plan.engine == Engine::Dsoal {
        let got = builds::ensure_dsoal(
            &cache,
            &mut net,
            &mut versions,
            plan.dsoal_build.clone(),
            &pins,
            &mut confirm_unverified,
        );
        if let Got::Failed(why) = got {
            bail!("{}", why_text("DSOAL", &why));
        }
    }
    if let Got::Failed(why) = builds::ensure_openal(
        &cache,
        &mut net,
        &versions,
        plan.openal_build.clone(),
        &mut confirm_unverified,
    ) {
        bail!("{}", why_text("OpenAL Soft", &why));
    }
    plan.dsoal_version = builds::dsoal_version(&plan.dsoal_build, &versions, &pins);
    plan.openal_version = builds::openal_version(&plan.openal_build, &versions);

    plan.log_to(log_path().as_deref());
    let mut close = |t: &Target| launchers.closed(t);
    let mut steps = print_step;
    let mut h = host(facts, game, &mut net, &mut close, &mut steps, home);
    let r = install::execute(&plan, &cache, &eax_installer(), &mut h);
    if r.no_sources {
        bail!(
            "The downloaded builds don't have {}-bit files, so nothing was installed.",
            plan.arch
        );
    }
    for b in &r.backed_up {
        say(format!(
            "Backed up the original {} to {}",
            b.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .split(".bak.")
                .next()
                .unwrap_or(""),
            library::tilde(b, home)
        ));
    }
    say(format!("Copied {} files.", r.copied.len()));
    if let Some(s) = &r.settings {
        for t in &s.applied {
            say(format!("Turned on \"{t}\"."));
        }
    }
    match &r.over {
        Some(Override::Launcher(_)) | Some(Override::Registry) => {}
        _ => {
            let value = format!("{}=n,b", plan.engine.primary_dll());
            say("Set the DLL override yourself:");
            if facts.store == Some(Store::Steam) {
                say(format!(
                    "  Steam launch options: WINEDLLOVERRIDES=\"{value}\" %command%"
                ));
            } else {
                say(format!(
                    "  Heroic environment variable: WINEDLLOVERRIDES = {value}"
                ));
            }
        }
    }
    if !r.failures.is_empty() {
        for f in &r.failures {
            say(format!("Couldn't write {f}."));
        }
        bail!("The EAX fix isn't fully installed, so {name} may run without it.");
    }
    say(format!("The EAX fix is installed. Launch {name} and turn on EAX in its sound options if it has one."));
    Ok(())
}

fn uninstall(
    facts: &Facts,
    game: Option<&Game>,
    args: &Args,
    home: &Path,
    launchers: &mut Launchers,
) -> Result<()> {
    let name = game_name(facts, game);
    let state = library::installed_games_file(home);
    let installed: Vec<PathBuf> = library::live_manifest_dirs(home, &state)
        .into_iter()
        .collect();
    let at = Location {
        game_dir: &facts.game_dir,
        install_root: &facts.install_root,
        prefix: facts.prefix.as_deref(),
        extra_dirs: &facts.extra_dirs,
        installed_dirs: &installed,
        has_app_id: facts.store == Some(Store::Steam),
        launcher: facts.launcher.as_ref(),
    };
    let s = match uninstall::survey(&at) {
        Surveyed::AlreadyUninstalled => {
            say(format!("The EAX fix was already removed from {name}."));
            return Ok(());
        }
        Surveyed::Nothing => {
            say(format!(
                "Nothing from the EAX fix was found in {name}'s folder or prefix."
            ));
            return Ok(());
        }
        Surveyed::Found(s) => s,
    };
    let choices = Choices {
        remove: s.files.iter().map(|f| f.path.clone()).collect(),
        keep_launcher: if args.on("--keep-launcher") {
            s.launcher_lines()
        } else {
            Vec::new()
        },
        keep_sound_log: args.on("--keep-sound-log"),
        registry_without_manifest: false,
        remove_vcrun: args.on("--remove-vcrun"),
        companion_vcrun: if args.on("--remove-vcrun") {
            s.recorded
                .companions
                .iter()
                .map(|c| c.app_id.clone())
                .collect()
        } else {
            Vec::new()
        },
        revert: if args.on("--keep-settings") {
            Vec::new()
        } else {
            s.settings.clone()
        },
    };
    say(format!("Ready to remove the EAX fix from {name}:"));
    for f in &s.files {
        let back = if f.backup.is_some() {
            " (the original is put back)"
        } else {
            ""
        };
        say(format!(
            "  Remove:        {}{back}",
            library::tilde(&f.path, home)
        ));
    }
    for p in &s.replaced {
        say(format!(
            "  Kept:          {} (no longer the file the install added)",
            library::tilde(p, home)
        ));
    }
    if !s.shared_with.is_empty() {
        say("  Kept:          the prefix's files and registry keys, since another game uses the prefix");
    }
    for l in s.launcher_lines() {
        if !choices.keep_launcher.contains(&l) {
            say("  Remove:        the DLL override from the launcher");
        }
    }
    if let Some(t) = s.sound_log.as_ref().filter(|_| !choices.keep_sound_log) {
        say(format!(
            "  Turn off:      sound logging in {}",
            t.launcher.label()
        ));
    }
    if s.registry_work(&choices).is_some() {
        say("  Remove:        the registry changes");
    }
    for g in &choices.revert {
        say(format!("  Put back:      {}", g.title));
    }
    if choices.remove_vcrun && s.vcrun_present {
        say("  Remove:        the VC++ runtime");
    }
    if !s.has_work(&choices) {
        say("There's nothing to change.");
        return Ok(());
    }
    if !confirm("Remove it?", args)? {
        say("Nothing was changed.");
        return Ok(());
    }
    let mut net = Curl::default();
    let mut close = |t: &Target| launchers.closed(t);
    let mut steps = print_step;
    let mut h = host(facts, game, &mut net, &mut close, &mut steps, home);
    let when = uninstall::utc_now();
    let r = uninstall::execute(&s, &choices, &mut h, &when);
    for p in &r.restored {
        say(format!(
            "Put back the original {}.",
            p.file_name().unwrap_or_default().to_string_lossy()
        ));
    }
    for t in &r.settings_restored {
        say(format!("Put back \"{t}\"."));
    }
    for (t, _key, why) in &r.settings_not_restored {
        say(format!("Kept \"{t}\" as it is, since {}.", kept_text(*why)));
    }
    for p in &r.not_removed {
        say(format!(
            "Couldn't remove {}, so it's still listed as part of the EAX fix.",
            library::tilde(p, home)
        ));
    }
    if r.fully_uninstalled {
        say(format!("The EAX fix is removed from {name}."));
    } else if r.partly_uninstalled {
        let kept = uninstall::kept_parts(&r.launcher_kept, &r.settings_kept);
        say(format!(
            "The EAX fix is removed from {name}, apart from {}, which you chose to keep.",
            kept.join(" and ")
        ));
    } else {
        say(format!("Some of the EAX fix is still in {name}, listed above. Uninstall again to try those once more."));
    }
    Ok(())
}

/// Puts back recorded settings and turns on new ones, as the Tools do.
fn change_settings(
    facts: &Facts,
    game: Option<&Game>,
    revert: &[RevertGroup],
    plan: &[game_settings::PlanRow],
    home: &Path,
) -> Result<apply::UpdateReport> {
    let mut net = Curl::default();
    let mut never = |_: &Target| true;
    let mut steps = print_step;
    let mut h = host(facts, game, &mut net, &mut never, &mut steps, home);
    ops::change_settings(facts, game, revert, plan, &mut h)
}

fn report_change(r: &apply::UpdateReport) {
    for t in &r.restored {
        say(format!("Put back \"{t}\"."));
    }
    for t in &r.applied.applied {
        say(format!("Turned on \"{t}\"."));
    }
    for f in &r.applied.failed {
        say(format!("Couldn't write {}.", f.display()));
    }
}

fn speakers(facts: &Facts, game: Option<&Game>, args: &Args, home: &Path) -> Result<()> {
    let name = game_name(facts, game);
    let hrtf = !matches!(args.get("--hrtf"), Some("off"));
    let new = match args.positional.get(1) {
        Some(setup) => speakers_from(setup, hrtf)?,
        None => match pick_speakers()? {
            Some(s) => s,
            None => bail!("There's no terminal to ask which speaker setup to use, so give it on the command line, like eax-restore speakers GAME_FOLDER 5.1 (stereo, speakers, headphones, matrix, quad, 5.1, 6.1 or 7.1)."),
        },
    };
    let Some(inst) = Installed::read(&facts.game_dir, home).filter(|i| !i.alsoft_files.is_empty())
    else {
        bail!(
            "The EAX fix isn't installed in {}. Install it first.",
            library::tilde(&facts.game_dir, home)
        );
    };
    let old = inst.speakers();
    let (revert, plan) = match game {
        Some(g) => (
            inst.settings_for_other_speakers(g, &new, include_untested(args)),
            survey(
                facts,
                g,
                Some(new),
                Purpose::SpeakersOnly,
                HashSet::new(),
                args,
            )
            .into_iter()
            .filter(|f| f.status == Status::Offer)
            .flat_map(|f| f.plan)
            .collect::<Vec<_>>(),
        ),
        None => (Vec::new(), Vec::new()),
    };
    if old == Some(new) && revert.is_empty() && plan.is_empty() {
        say(format!("{name} is already set up for {}.", new.label()));
        return Ok(());
    }
    say(format!(
        "Ready to change {name}'s speakers: {} → {}",
        old.map_or("unknown".to_string(), |s| s.label()),
        new.label()
    ));
    for g in &revert {
        say(format!("  Put back:      {}", g.title));
    }
    let mut titles: Vec<&str> = plan.iter().map(|r| r.title.as_str()).collect();
    titles.dedup();
    for t in titles {
        say(format!("  Turn on:       {t}"));
    }
    if !confirm("Change them?", args)? {
        say("Nothing was changed.");
        return Ok(());
    }
    let mut ok = true;
    for f in &inst.alsoft_files {
        if new.write_alsoft(f).is_err() {
            say(format!("Couldn't write {}.", library::tilde(f, home)));
            ok = false;
        }
    }
    if !revert.is_empty() || !plan.is_empty() {
        report_change(&change_settings(facts, game, &revert, &plan, home)?);
    }
    if ok {
        say(format!("{name} is now set up for {}.", new.label()));
    }
    Ok(())
}

/// "1", "1 or 2", "1, 2 or 3": the numbers a player can type.
fn numbers_text(n: usize) -> String {
    match n {
        0 | 1 => "1".into(),
        _ => {
            let head: Vec<String> = (1..n).map(|i| i.to_string()).collect();
            format!("{} or {n}", head.join(", "))
        }
    }
}

/// The speaker setup, asked on the terminal; `None` with no terminal.
fn pick_speakers() -> Result<Option<Speakers>> {
    let choices: [(&str, Speakers); 8] = [
        (
            "Headphones, with 3D positioning",
            Speakers::stereo(Listening::Headphones, true),
        ),
        (
            "Headphones, without 3D positioning",
            Speakers::stereo(Listening::Headphones, false),
        ),
        ("Two speakers", Speakers::stereo(Listening::Speakers, false)),
        (
            "Stereo, picking headphones or speakers automatically",
            Speakers::stereo(Listening::Auto, true),
        ),
        (
            "Pro Logic surround sound, for a receiver or soundbar",
            Speakers::matrix(),
        ),
        ("4.0 surround sound", Speakers::surround(Layout::Quad)),
        ("5.1 surround sound", Speakers::surround(Layout::Surround51)),
        ("7.1 surround sound", Speakers::surround(Layout::Surround71)),
    ];
    if !std::io::stdin().is_terminal() {
        return Ok(None);
    }
    say("\nWhat are you listening on?");
    for (i, (label, _)) in choices.iter().enumerate() {
        say(format!("  {}) {label}", i + 1));
    }
    loop {
        let Some(answer) = ask(&format!("Type a number from 1 to {}:", choices.len()))? else {
            return Ok(None);
        };
        match answer.parse::<usize>() {
            Ok(n) if (1..=choices.len()).contains(&n) => return Ok(Some(choices[n - 1].1)),
            _ => say(format!(
                "That's not a valid option — please type a number from 1 to {}.",
                choices.len()
            )),
        }
    }
}

fn settings(facts: &Facts, game: Option<&Game>, args: &Args, home: &Path) -> Result<()> {
    let name = game_name(facts, game);
    let Some(g) = game else {
        bail!("{name} has no profile in the game database, so it has no game settings to change.");
    };
    let Some(inst) = Installed::read(&facts.game_dir, home) else {
        bail!(
            "The EAX fix isn't installed in {}. Install it first.",
            library::tilde(&facts.game_dir, home)
        );
    };
    let recorded: HashSet<String> = inst.settings.iter().map(|s| s.title.clone()).collect();
    let fixes: Vec<Fix> = survey(facts, g, inst.speakers(), Purpose::Edit, recorded, args)
        .into_iter()
        .filter(Fix::shown)
        .collect();
    let (mut on, mut off) = (args.all("--on"), args.all("--off"));
    let pickable: Vec<&Fix> = fixes
        .iter()
        .filter(|f| matches!(f.status, Status::Offer | Status::Applied))
        .collect();
    if on.is_empty() && off.is_empty() && !pickable.is_empty() && std::io::stdin().is_terminal() {
        say(format!("\nGame settings for {name}:"));
        for f in &fixes {
            let n = pickable.iter().position(|p| std::ptr::eq(*p, f));
            let number = n.map_or("   ".to_string(), |n| format!("{:>2})", n + 1));
            say(format!(
                "  {number} {} — {}",
                f.title,
                status_word(f, &name)
            ));
        }
        loop {
            let answer = ask("Type the numbers of the settings to switch on or off (e.g. \"1 2\"), or press Enter to leave them as they are:")?
                .unwrap_or_default();
            let picks: Option<Vec<usize>> = answer
                .split([' ', ','])
                .filter(|w| !w.is_empty())
                .map(|w| {
                    w.parse::<usize>()
                        .ok()
                        .filter(|n| (1..=pickable.len()).contains(n))
                })
                .collect();
            match picks {
                Some(p) => {
                    for n in p {
                        let f = pickable[n - 1];
                        if f.status == Status::Applied {
                            off.push(f.title.clone());
                        } else {
                            on.push(f.title.clone());
                        }
                    }
                    break;
                }
                None => say(format!(
                    "That's not a valid option — please type {}.",
                    numbers_text(pickable.len())
                )),
            }
        }
        if on.is_empty() && off.is_empty() {
            say("Nothing was changed.");
            return Ok(());
        }
    }
    if on.is_empty() && off.is_empty() {
        if fixes.is_empty() {
            say(format!("{name} has no game settings to change."));
        }
        for f in &fixes {
            say(format!("{} — {}", f.title, status_word(f, &name)));
        }
        return Ok(());
    }
    let find = |t: &str| fixes.iter().find(|f| f.title.eq_ignore_ascii_case(t));
    let mut plan = Vec::new();
    let mut revert = Vec::new();
    for t in &on {
        let f = find(t).with_context(|| format!("{name} has no setting called \"{t}\"."))?;
        match f.status {
            Status::Offer => plan.extend(f.plan.clone()),
            Status::Missing => say(format!(
                "{name} hasn't created {} yet, so \"{}\" was left out. If you just installed {name}, it creates it the first time it runs.",
                f.missing_file.clone().unwrap_or_default(),
                f.title
            )),
            _ => say(format!("\"{}\" is already on.", f.title)),
        }
    }
    for t in &off {
        let f = find(t).with_context(|| format!("{name} has no setting called \"{t}\"."))?;
        match inst.settings.iter().find(|g| g.title == f.title) {
            Some(group) => revert.push(group.clone()),
            None => say(format!(
                "\"{}\" wasn't turned on by the EAX fix, so there's nothing to put back.",
                f.title
            )),
        }
    }
    if plan.is_empty() && revert.is_empty() {
        return Ok(());
    }
    if !confirm(&format!("Change {name}'s settings?"), args)? {
        say("Nothing was changed.");
        return Ok(());
    }
    report_change(&change_settings(facts, game, &revert, &plan, home)?);
    Ok(())
}

fn sound_log(
    facts: &Facts,
    game: Option<&Game>,
    args: &Args,
    launchers: &mut Launchers,
) -> Result<()> {
    let name = game_name(facts, game);
    let Some(t) = facts.launcher.clone() else {
        bail!("{} has no settings saved for {name} yet. If you just installed {name}, launch it once, close it, and try again.", launcher_label(facts));
    };
    let state = changes::log_state(&t);
    let level = match args.positional.get(1).map(String::as_str) {
        Some("full") | Some("on") => Some(LogLevel::Full),
        Some("basic") => Some(LogLevel::Basic),
        Some("off") => None,
        // From the TUI: switch it the other way.
        None if std::io::stdin().is_terminal() => (!state.on()).then_some(LogLevel::Full),
        _ => bail!("There's no terminal to ask whether the sound log should be full, basic or off, so give it on the command line, like eax-restore sound-log GAME_FOLDER full."),
    };
    if level.is_none() && !state.on() {
        say(format!("The sound log is already off for {name}."));
        return Ok(());
    }
    if !confirm(
        &format!(
            "Turn the sound log {} for {name}?",
            if level.is_some() { "on" } else { "off" }
        ),
        args,
    )? {
        say("Nothing was changed.");
        return Ok(());
    }
    if !launchers.closed(&t) {
        bail!("Nothing was changed.");
    }
    let game_dir = facts.game_dir.display().to_string();
    let has_dsoal = facts.game_dir.join("dsoal-aldrv.dll").exists();
    if !changes::set_sound_log(&t, &game_dir, has_dsoal, level) {
        bail!(
            "Couldn't save the change to {}'s settings for {name}.",
            t.launcher.label()
        );
    }
    if level.is_some() {
        say(format!(
            "The sound log is on. Start {name} and the log will be written to:"
        ));
        let (dsoal, alsoft) = changes::LogState::default().paths(&game_dir);
        if has_dsoal {
            say(format!("  {}", library::tilde(Path::new(&dsoal), &home()?)));
        }
        say(format!(
            "  {}",
            library::tilde(Path::new(&alsoft), &home()?)
        ));
    } else {
        say(format!("The sound log is off for {name}."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn missing_tools_say_what_each_is_for() {
        let tmp = tempfile::tempdir().unwrap();
        let mut f = prepare::gather(tmp.path(), None, tmp.path(), &[]);
        f.missing_tools = Vec::new();
        assert_eq!(tools_problem(&f, "Thief", "try again"), None);
        f.missing_tools = vec!["unzip"];
        assert_eq!(
            tools_problem(&f, "Thief", "try again").unwrap(),
            "unzip isn't installed, and the EAX fix needs it to unpack its files. Install it with your distro's package manager, then try again."
        );
        f.missing_tools = vec!["curl", "unzip", "winetricks"];
        assert_eq!(
            tools_problem(&f, "Thief", "try again").unwrap(),
            "curl, unzip and winetricks aren't installed, and the EAX fix needs them to download and unpack its files and make changes in Thief's Wine prefix. Install them with your distro's package manager, then try again."
        );
    }

    #[test]
    fn tools_are_looked_for_on_path() {
        assert!(prepare::on_path("sh"));
        assert!(!prepare::on_path("no-such-program-eax-restore"));
        let wine = wine::Runner::Wine {
            wine: "/usr/bin/wine".into(),
            wineserver: None,
        };
        assert_eq!(prepare::needed_tools(None), ["curl", "unzip"]);
        assert_eq!(
            prepare::needed_tools(Some(&wine)),
            ["curl", "unzip", "winetricks"]
        );
    }

    fn script(path: &Path, body: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn protontricks_is_the_program_the_flatpak_or_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let (bin, home, system) = (
            tmp.path().join("bin"),
            tmp.path().join("home"),
            tmp.path().join("system"),
        );
        std::fs::create_dir_all(&bin).unwrap();
        let path = || Some(bin.clone().into_os_string());
        assert!(protontricks_in(path(), &home, &system).is_empty());
        std::fs::create_dir_all(system.join("app").join(PROTONTRICKS_FLATPAK)).unwrap();
        assert_eq!(
            protontricks_in(path(), &home, &system)[..2],
            ["flatpak", "run"]
        );
        script(&bin.join("protontricks"), "exit 0");
        assert_eq!(protontricks_in(path(), &home, &system), ["protontricks"]);
    }

    /// A Steam game whose prefix is in compatdata.
    fn steam_facts(home: &Path) -> Facts {
        let steam = home.join("Steam/steamapps");
        let game = steam.join("common/Test Game");
        std::fs::create_dir_all(steam.join("compatdata/424242/pfx/drive_c")).unwrap();
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(
            steam.join("appmanifest_424242.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"424242\"\n\t\"installdir\"\t\t\"Test Game\"\n}\n",
        )
        .unwrap();
        let pt = home.join("pt");
        script(&pt, "exit 0");
        let f = prepare::gather(&game, None, home, &[pt.display().to_string()]);
        assert_eq!(f.store, Some(Store::Steam));
        f
    }

    #[test]
    fn an_install_needs_protontricks_to_see_the_prefix() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let mut f = steam_facts(home);
        let pfx = f.prefix.clone().unwrap();
        // A protontricks that can't see the library prints no prefix.
        let why = protontricks_problem(&f, "Test Game").unwrap();
        assert!(
            why.starts_with("protontricks can't find Test Game's Proton prefix"),
            "{why}"
        );
        // One that can, can.
        script(&home.join("pt"), &format!("echo '{}'", pfx.display()));
        assert_eq!(protontricks_problem(&f, "Test Game"), None);
        // The Flatpak's way out is the override for this library.
        if let Some(wine::Runner::Protontricks { cmd, .. }) = &mut f.runner {
            *cmd = vec!["flatpak".into(), "--no-such-option".into()];
        }
        let why = protontricks_problem(&f, "Test Game").unwrap();
        let library = home.join("Steam");
        assert!(
            why.contains(&format!("--filesystem=\"{}\"", library.display())),
            "{why}"
        );
        f.runner = None;
        let why = protontricks_problem(&f, "Test Game").unwrap();
        assert!(why.starts_with("protontricks isn't installed"), "{why}");
    }

    #[test]
    fn a_game_with_no_eax_gets_no_install() {
        let db = Database::parse(
            r#"{"games":[{"id":"a","name":"Never Had It","stores":{"steam":{"id":1}},
                 "eax":{"status":"not_implemented","problem":"It never had EAX."}},
               {"id":"b","name":"Fine","stores":{"gog":{"id":2}},"eax":{"status":"supported"}}]}"#,
        )
        .unwrap();
        let none = find_game(&db, Some(Store::Steam), "1").unwrap();
        assert_eq!(
            no_eax_text(none, Some("steam")).as_deref(),
            Some("Never Had It has no EAX, so there's nothing to install. It never had EAX.")
        );
        let fine = game_by_store(&db.games, Some(Store::Gog), "2").unwrap();
        assert_eq!(no_eax_text(fine, Some("gog")), None);
        assert!(game_by_store(&db.games, Some(Store::Steam), "2").is_none());
    }

    /// A store's own fix replaces the game's for that store only; a copy
    /// from no store (a retail disc) keeps the game's.
    #[test]
    fn a_stores_own_fix_wins_for_that_store() {
        let db = Database::parse(
            r#"{"games":[{"id":"k","name":"Patched Game",
                 "stores":{"steam":{"id":1,"rollback_steps":"Switch to the legacypc branch."},"gog":{"id":2}},
                 "eax":{"status":"removed_by_patch","problem":"A patch took EAX out.","fix":"Use a retail copy."}}]}"#,
        )
        .unwrap();
        let g = &db.games[0];
        assert_eq!(g.fix(Some("steam")), "Switch to the legacypc branch.");
        assert_eq!(
            g.fix(Some("gog")),
            "Use a retail copy.",
            "an empty fix falls back"
        );
        assert_eq!(g.fix(None), "Use a retail copy.");
        assert_eq!(
            no_eax_text(g, Some("steam")).as_deref(),
            Some("Patched Game has no EAX, so there's nothing to install. A patch took EAX out. Switch to the legacypc branch.")
        );
        assert!(no_eax_text(g, Some("gog"))
            .unwrap()
            .ends_with("Use a retail copy."));
    }
}
