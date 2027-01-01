//! Installing the audio fix: Phase 4 of `src/install-flow.sh`, run from a
//! finished [`Plan`] (every choice already made, by a panel or by the
//! detection stage), with no questions. Each step runs in the script's
//! order and the manifest comes out the same, so an uninstall by either
//! the script or the engine can take it back.
//!
//! A reinstall carries the last install's records over: its registry, VC++
//! and companion lines, its files that are still ours, its launcher line for
//! an override that's still set, and its game settings' original values.

use super::alsoft_template as tpl;
use super::apply::{self, Host};
use super::builds::{dsoal_source_dir, openal_source_dll, Build, Cache, Net};
use super::config::{self, Format, Value};
use super::deploy::{deploy_copy, handle_conflict, timestamp, Cleared};
use super::directmusic;
use super::eax_unified::{self, Installer};
use super::files;
use super::game_settings::PlanRow;
use super::launcher::changes::{self, Written};
use super::launcher::options;
use super::launcher::target::{Launcher, Target};
use super::manifest;
use super::prefix::{self, RegStatus};
use super::speakers::Speakers;
use super::vcrun;
use super::wine::Prefix;
use std::collections::{HashMap, HashSet};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Which DLLs the game gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    /// DSOAL's dsound.dll, with OpenAL Soft as dsoal-aldrv.dll beside it.
    Dsoal,
    /// OpenAL Soft alone, as OpenAL32.dll, for a game that uses OpenAL.
    OpenAlSoft,
}

impl Engine {
    /// The DLL Wine is told to load from the game folder.
    pub fn primary_dll(self) -> &'static str {
        match self {
            Engine::Dsoal => "dsound",
            Engine::OpenAlSoft => "openal32",
        }
    }
}

/// Where the DLL override goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Override {
    /// Steam's launch options or Heroic's environment variables.
    Launcher(Target),
    /// The prefix's registry.
    Registry,
    /// The player sets it by hand.
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vcrun {
    Skip,
    Install,
    /// It's in the prefix already: only the DLL overrides are set.
    OverridesOnly,
}

/// A Steam companion app (DOOM 3's Resurrection of Evil): it runs the
/// game's exe from its folder but has its own prefix and launch options.
#[derive(Debug, Clone)]
pub struct Companion {
    pub app_id: String,
    pub name: String,
    pub prefix: Prefix,
    pub vcrun: Vcrun,
    pub over: Override,
}

/// Every choice an install needs.
#[derive(Debug, Clone)]
pub struct Plan {
    /// The folder with the game's exe; the manifest goes here.
    pub game_dir: PathBuf,
    /// Further exe folders from the profile, which get the same files.
    pub extra_dirs: Vec<PathBuf>,
    pub prefix: Option<Prefix>,
    /// 32 or 64.
    pub arch: u8,
    pub engine: Engine,
    pub dsoal_build: Build,
    pub openal_build: Build,
    /// The versions those builds stand for (`r693`, `1.25.2`), recorded in
    /// the manifest as comments; empty when not known.
    pub dsoal_version: String,
    pub openal_version: String,
    pub speakers: Speakers,
    /// The profile's alsoft.ini values the player accepted: (section, key, value).
    pub alsoft_overrides: Vec<(String, String, String)>,
    /// More sources and a fixed frequency in alsoft.ini.
    pub advanced_limits: bool,
    /// DirectSound's COM objects routed to dsound.dll in the registry.
    pub com_routing: bool,
    /// DLLs the profile has Wine load from the game folder, beside the engine's.
    pub dll_overrides: Vec<String>,
    pub over: Override,
    pub vcrun: Vcrun,
    pub eax_unified: bool,
    /// Microsoft's DirectMusic in the prefix, for a game whose music needs it.
    pub directmusic: bool,
    /// WINE_CPU_TOPOLOGY in the launcher, for a game that breaks on more
    /// than 8 CPU threads.
    pub cpu_limit: bool,
    pub game_settings: Vec<PlanRow>,
    /// Crash markers by config file name, from the profile.
    pub crash_markers: HashMap<String, String>,
    pub companions: Vec<Companion>,
}

/// What an install needs from outside: the [`Host`] checks, closing a
/// launcher (asking the player), and the network.
pub trait InstallHost: Host {
    fn launcher_closed(&mut self, target: &Target) -> bool;
    fn net(&mut self) -> &mut dyn Net;
}

#[derive(Debug, Default)]
pub struct Report {
    /// The deploy steps that failed (files, registry, settings files).
    pub failures: Vec<String>,
    pub openal_runtime: Option<i32>,
    pub vcrun: Option<vcrun::InstallReport>,
    pub eax_unified: Option<eax_unified::Outcome>,
    pub directmusic: Option<directmusic::Outcome>,
    pub backed_up: Vec<PathBuf>,
    pub copied: Vec<PathBuf>,
    pub registry: Option<RegStatus>,
    /// Where the override ended up: a launcher, the registry, or by hand.
    pub over: Option<Override>,
    pub launcher: Option<Written>,
    pub settings: Option<apply::Report>,
    /// Missing builds stopped the install before anything changed.
    pub no_sources: bool,
    /// The launcher couldn't be closed, so its overrides are left to the player.
    pub launcher_left_open: bool,
    /// The CPU thread limit went in the launcher.
    pub cpu_limit_set: bool,
}

/// What to copy into the game and prefix: (source, name), the primary DLL
/// first.
fn sources(plan: &Plan, cache: &Cache) -> Option<Vec<(PathBuf, String)>> {
    let arch = if plan.arch == 64 { "Win64" } else { "Win32" };
    let list = match plan.engine {
        Engine::OpenAlSoft => vec![(
            openal_source_dll(cache, &plan.openal_build, arch),
            "OpenAL32.dll".to_string(),
        )],
        Engine::Dsoal => {
            let dsound = dsoal_source_dir(cache, &plan.dsoal_build, arch)
                .map(|d| d.join("dsound.dll"))
                .unwrap_or_else(|| PathBuf::from("/dsound.dll"));
            vec![
                (dsound, "dsound.dll".to_string()),
                (
                    openal_source_dll(cache, &plan.openal_build, arch),
                    "dsoal-aldrv.dll".to_string(),
                ),
            ]
        }
    };
    list.iter().all(|(s, _)| s.is_file()).then_some(list)
}

/// The alsoft.ini text for the speaker setup.
pub fn alsoft_ini(speakers: &Speakers, advanced: bool) -> String {
    let v = speakers.alsoft_values();
    let header = if advanced {
        "# Auto-generated by EAX Restore Script for Linux (Advanced Tweaks)"
    } else {
        "# Auto-generated by EAX Restore Script for Linux"
    };
    let mut out = tpl::MAIN
        .replace("{HEADER}", header)
        .replace("{CHANNELS}", v.channels)
        .replace("{STEREO_MODE}", v.stereo_mode)
        .replace("{STEREO_ENCODING}", v.stereo_encoding)
        .replace("{HRTF_PREFIX}", if v.hrtf_on { "" } else { "# " })
        .replace("{HRTF_MODE}", "full");
    out.push('\n');
    if advanced {
        out.push_str(tpl::ADVANCED);
        out.push('\n');
    }
    if v.hq_decoder {
        out.push_str(tpl::DECODER);
        out.push('\n');
    }
    out.push_str(tpl::TAIL);
    out.push('\n');
    out
}

/// What the last install recorded, read before its manifest is replaced.
struct Previous {
    files: HashSet<Vec<u8>>,
    file_lines: Vec<Vec<u8>>,
    state: Vec<Vec<u8>>,
    config: Vec<Vec<u8>>,
    launcher: Vec<String>,
}

fn read_previous(manifest_path: &Path) -> Previous {
    let mut p = Previous {
        files: HashSet::new(),
        file_lines: Vec::new(),
        state: Vec::new(),
        config: Vec::new(),
        launcher: Vec::new(),
    };
    let data = std::fs::read(manifest_path).unwrap_or_default();
    if data.is_empty() {
        return p;
    }
    let body = data.strip_suffix(b"\n").unwrap_or(&data);
    for line in body.split(|&b| b == b'\n') {
        if line.starts_with(b"/") {
            p.files.insert(line.to_vec());
            p.file_lines.push(line.to_vec());
        }
        if line.starts_with(b"REGISTRY:")
            || line == b"VCRUN"
            || line.starts_with(b"VCRUN:")
            || line.starts_with(b"VCRUN\t")
            || line == b"EAXUNIFIED"
        {
            p.state.push(line.to_vec());
        }
        if line.starts_with(b"CONFIG:") {
            p.config.push(manifest::upgrade_config_line(line));
        }
        if line.starts_with(b"LAUNCHER:") || line.starts_with(b"LAUNCHERENV:") {
            p.launcher.push(String::from_utf8_lossy(line).into_owned());
        }
    }
    p
}

fn append(m: &Path, line: &[u8]) {
    let _ = manifest::append(m, line);
}

fn path_line(p: &Path) -> &[u8] {
    p.as_os_str().as_bytes()
}

/// Copies the files into one folder, backing up what's there.
fn deploy_into(
    dir: &Path,
    list: &[(PathBuf, String)],
    prev: &Previous,
    stamp: &str,
    m: &Path,
    r: &mut Report,
) {
    for (src, name) in list {
        let dest = dir.join(name);
        match handle_conflict(&dest, &prev.files, stamp) {
            Cleared::Failed => {
                r.failures.push(dest.display().to_string());
                continue;
            }
            Cleared::BackedUp(b) => r.backed_up.push(b),
            _ => {}
        }
        if deploy_copy(src, &dest, m) {
            r.copied.push(dest);
        } else {
            r.failures.push(dest.display().to_string());
        }
    }
}

/// The DLL override in a launcher, once it's closed. Drops to manual when
/// it can't be written.
fn launcher_override(
    t: &Target,
    plan: &Plan,
    prev: &Previous,
    m: &Path,
    host: &mut dyn InstallHost,
    r: &mut Report,
) -> Override {
    if !host.launcher_closed(t) {
        r.launcher_left_open = true;
        return Override::Manual;
    }
    let game_dir = plan.game_dir.display().to_string();
    let w = changes::write_override(
        t,
        &plan.override_dlls(),
        cpu_env(plan),
        &prev.launcher,
        &game_dir,
    );
    let over = match &w {
        Written::Set(line) => {
            append(m, line.as_bytes());
            Override::Launcher(t.clone())
        }
        Written::Already(line) => {
            if let Some(l) = line {
                append(m, l.as_bytes());
            }
            Override::Launcher(t.clone())
        }
        Written::Failed => {
            r.failures.push(t.file.display().to_string());
            Override::Manual
        }
        Written::NoApp | Written::Unrecordable => Override::Manual,
    };
    r.launcher = Some(w);
    if plan.cpu_limit && matches!(over, Override::Launcher(_)) {
        r.cpu_limit_set = match t.launcher {
            // Went in with the override.
            Launcher::Steam => true,
            Launcher::Heroic | Launcher::Faugus | Launcher::Lutris | Launcher::Irori => {
                match changes::write_env(
                    t,
                    options::CPU_LIMIT_VAR,
                    options::CPU_LIMIT_VALUE,
                    &prev.launcher,
                ) {
                    Written::Set(line) | Written::Already(Some(line)) => {
                        append(m, line.as_bytes());
                        true
                    }
                    Written::Already(None) => true,
                    _ => false,
                }
            }
        };
    }
    over
}

/// The CPU thread limit, when the plan has it, for Steam's launch options.
fn cpu_env(plan: &Plan) -> Option<(&'static str, &'static str)> {
    plan.cpu_limit
        .then_some((options::CPU_LIMIT_VAR, options::CPU_LIMIT_VALUE))
}

/// Runs the install. `eax_unified` names the installer and its checksums.
impl Plan {
    /// The DLLs the install overrides, comma-separated: its own first.
    pub fn override_dlls(&self) -> String {
        std::iter::once(self.engine.primary_dll())
            .chain(self.dll_overrides.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(",")
    }

    /// Points the plan's prefixes at the run log, so what Wine, winetricks
    /// and protontricks print goes in it.
    pub fn log_to(&mut self, log: Option<&Path>) {
        if let Some(p) = self.prefix.as_mut() {
            p.log = log.map(Path::to_path_buf);
        }
        for c in &mut self.companions {
            c.prefix.log = log.map(Path::to_path_buf);
        }
    }

    /// What the install is about to do, one (label, value) row each, for the
    /// page's confirm screen and `eax-restore install`. A row with an empty
    /// label carries on the one above.
    pub fn summary(&self, home: &Path) -> Vec<(String, String)> {
        let tilde = |p: &Path| crate::library::tilde(p, home);
        let mut out = vec![("Folder".to_string(), tilde(&self.game_dir))];
        out.extend(self.extra_dirs.iter().map(|d| (String::new(), tilde(d))));
        out.push((
            "Prefix".into(),
            self.prefix
                .as_ref()
                .map_or("not found".to_string(), |p| tilde(&p.path)),
        ));
        out.push(("Architecture".into(), format!("{}-bit", self.arch)));
        out.push((
            "Audio engine".into(),
            match self.engine {
                Engine::Dsoal => "DSOAL with OpenAL Soft",
                Engine::OpenAlSoft => "OpenAL Soft",
            }
            .into(),
        ));
        out.push(("Speakers".into(), self.speakers.label()));
        out.push((
            "DLL override".into(),
            match &self.over {
                Override::Launcher(t) => override_where(t.launcher).to_string(),
                Override::Registry => "the prefix's registry".into(),
                Override::Manual => "you set it yourself".into(),
            },
        ));
        out.push((
            "VC++ runtime".into(),
            match self.vcrun {
                Vcrun::Install => "install it",
                Vcrun::OverridesOnly => "already there",
                Vcrun::Skip => "skip",
            }
            .into(),
        ));
        for c in &self.companions {
            out.push((
                "Also".into(),
                format!(
                    "{}, which runs from the same folder with a prefix of its own",
                    c.name
                ),
            ));
        }
        if self.eax_unified {
            out.push(("EAX Unified".into(), "install it".into()));
        }
        if self.directmusic {
            out.push(("DirectMusic".into(), "install it".into()));
        }
        let mut titles: Vec<&str> = self
            .game_settings
            .iter()
            .map(|r| r.title.as_str())
            .collect();
        titles.dedup();
        for t in titles {
            out.push(("Game settings".into(), t.to_string()));
        }
        out
    }
}

/// The line a player adds by hand when the override couldn't be written: a
/// Steam launch option, or a Heroic environment variable.
pub fn manual_override_line(dlls: &str, by: ByHand) -> String {
    let rules = options::merge_dll_override("", dlls);
    match by {
        ByHand::Steam => {
            format!("Steam launch options: WINEDLLOVERRIDES=\"{rules}\" %command%")
        }
        ByHand::Heroic => format!("Heroic environment variable: WINEDLLOVERRIDES = {rules}"),
        ByHand::Irori => {
            format!("Irori's DLL overrides (under Compatibility layer): {dlls}, mode n,b")
        }
    }
}

/// Where the player types a setting in themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByHand {
    Steam,
    Heroic,
    Irori,
}

/// What to paste, field by field, as (what it is, text): the override when
/// it's left to the player, and the CPU limit when it couldn't be written.
pub fn copy_rows(dlls: &str, by: ByHand, over: bool, cpu_limit: bool) -> Vec<(String, String)> {
    let mut out: Vec<(&str, String)> = Vec::new();
    let rules = options::merge_dll_override("", dlls);
    if over {
        match by {
            ByHand::Steam => out.push((
                "Launch options",
                format!("WINEDLLOVERRIDES=\"{rules}\" %command%"),
            )),
            ByHand::Heroic => out.extend([
                ("Variable name", "WINEDLLOVERRIDES".to_string()),
                ("Variable value", rules),
            ]),
            ByHand::Irori => out.extend(dlls.split(',').map(|d| ("DLL name", d.to_string()))),
        }
    }
    if cpu_limit {
        let (name, value) = (options::CPU_LIMIT_VAR, options::CPU_LIMIT_VALUE);
        match by {
            ByHand::Steam => out.push(("CPU limit", format!("{name}={value}"))),
            _ => out.extend([
                ("CPU limit name", name.to_string()),
                ("CPU limit value", value.to_string()),
            ]),
        }
    }
    out.into_iter().map(|(l, v)| (l.to_string(), v)).collect()
}

/// What the player does next, as the script's "Final Steps to activate EAX":
/// launch the game (or first add the override), the companion apps, then
/// switch EAX on in the game unless its audio settings already did.
pub fn next_steps(
    plan: &Plan,
    over: &Override,
    name: &str,
    by: ByHand,
    audio_done: bool,
) -> Vec<String> {
    let mut out = Vec::new();
    match over {
        Override::Launcher(t) => out.push(format!(
            "Launch {name}. The DLL override is in {}, so just hit Play.",
            override_where(t.launcher)
        )),
        Override::Registry => out.push(format!(
            "Launch {name}. The DLL override is in its prefix's registry, so just hit Play."
        )),
        Override::Manual => {
            out.push(format!(
                "Add the DLL override, then launch {name}.\n{}",
                manual_override_line(&plan.override_dlls(), by)
            ));
        }
    }
    for c in &plan.companions {
        out.push(match &c.over {
            Override::Launcher(_) => format!(
                "{}: the DLL override is in its own Steam launch options too.",
                c.name
            ),
            Override::Registry => format!(
                "{}: the DLL override is in its own prefix's registry too.",
                c.name
            ),
            Override::Manual => format!(
                "{}: add the same launch option to it.\n{}",
                c.name,
                manual_override_line(plan.engine.primary_dll(), ByHand::Steam)
            ),
        });
    }
    if !audio_done {
        out.push(format!(
            "In {name}'s audio settings, turn on EAX, 3D Sound or Hardware Acceleration."
        ));
    }
    out
}

/// Where a copied file went, as the player reads it: "game folder", another
/// exe folder by its name, or the prefix's system folder.
fn place(plan: &Plan, path: &Path) -> String {
    let dir = path.parent().unwrap_or(path);
    if dir == plan.game_dir {
        return "the game folder".into();
    }
    let text = dir.to_string_lossy();
    if let Some(at) = text.find("/drive_c/windows/") {
        return format!("the prefix's {}", &text[at + "/drive_c/windows/".len()..]);
    }
    dir.file_name().map_or_else(
        || text.into_owned(),
        |n| format!("the {} folder", n.to_string_lossy()),
    )
}

/// Where a launcher keeps the override, as the player knows it.
pub fn override_where(l: Launcher) -> &'static str {
    match l {
        Launcher::Steam => "Steam's launch options",
        Launcher::Heroic => "Heroic's environment variables",
        Launcher::Faugus => "Faugus's launch arguments",
        Launcher::Lutris => "Lutris's runner options",
        Launcher::Irori => "Irori's DLL overrides",
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// How far each of the report's lists had got, so a step reports only what
/// it added.
#[derive(Clone, Copy)]
struct Marks {
    copied: usize,
    backed_up: usize,
    failures: usize,
}

impl Marks {
    fn of(r: &Report) -> Self {
        Marks {
            copied: r.copied.len(),
            backed_up: r.backed_up.len(),
            failures: r.failures.len(),
        }
    }
}

/// Tells the host what a step added to the report: backups, copies, then
/// anything that couldn't be written.
fn report_since(m: Marks, r: &Report, plan: &Plan, host: &mut dyn InstallHost) {
    for b in &r.backed_up[m.backed_up..] {
        let name = file_name(b);
        let original = name.split(".bak.").next().unwrap_or(&name);
        host.detail(&format!("Backed up the original {original}"));
    }
    for c in &r.copied[m.copied..] {
        host.detail(&format!("Copied {} to {}", file_name(c), place(plan, c)));
    }
    for f in &r.failures[m.failures..] {
        host.warning(&format!("Couldn't write {f}."));
    }
}

const STEP_OPENAL: &str = "Installing Creative's OpenAL runtime into the prefix";
const STEP_VCRUN: &str = "Installing the MS VC++ 2022 Redistributable";
const STEP_VCRUN_OVERRIDES: &str = "Setting up the VC++ runtime that's already in the prefix";
const STEP_EAX_UNIFIED: &str = "Installing Creative's EAX Unified into the prefix";
const STEP_DIRECTMUSIC: &str = "Installing DirectMusic into the prefix";
const STEP_COPY_GAME: &str = "Copying the files into the game's folder";
const STEP_COPY_PREFIX: &str = "Copying the files into the prefix";
const STEP_ALSOFT: &str = "Writing alsoft.ini";
const STEP_REGISTRY: &str = "Changing the prefix's registry";
const STEP_SETTINGS: &str = "Changing the game's settings";

fn companion_step(name: &str) -> String {
    format!("Setting up {name}'s Proton prefix")
}

fn launcher_step(launcher: Launcher) -> String {
    format!("Setting the DLL override in {}", launcher.label())
}

/// The prefix, when it exists on disk to copy into.
fn ready_prefix(plan: &Plan) -> Option<&Prefix> {
    plan.prefix
        .as_ref()
        .filter(|p| !p.path.as_os_str().is_empty() && p.path.join("drive_c/windows").is_dir())
}

/// The steps `execute` will announce, in order, for the run screen to list
/// before they happen. A test runs `execute` and holds the two together.
pub fn planned_steps(plan: &Plan) -> Vec<String> {
    let mut out = Vec::new();
    let has_prefix = plan.prefix.is_some();
    if has_prefix {
        out.push(STEP_OPENAL.to_string());
    }
    match (&plan.vcrun, has_prefix) {
        (Vcrun::Install, true) => out.push(STEP_VCRUN.to_string()),
        (Vcrun::OverridesOnly, true) => out.push(STEP_VCRUN_OVERRIDES.to_string()),
        _ => {}
    }
    if plan.eax_unified && has_prefix {
        out.push(STEP_EAX_UNIFIED.to_string());
    }
    if plan.directmusic && has_prefix {
        out.push(STEP_DIRECTMUSIC.to_string());
    }
    out.push(STEP_COPY_GAME.to_string());
    if ready_prefix(plan).is_some() {
        out.push(STEP_COPY_PREFIX.to_string());
    }
    out.push(STEP_ALSOFT.to_string());
    if plan.com_routing || plan.over == Override::Registry {
        out.push(STEP_REGISTRY.to_string());
    }
    out.extend(plan.companions.iter().map(|c| companion_step(&c.name)));
    if let Override::Launcher(t) = &plan.over {
        out.push(launcher_step(t.launcher));
    }
    if !plan.game_settings.is_empty() {
        out.push(STEP_SETTINGS.to_string());
    }
    out
}

pub fn execute(plan: &Plan, cache: &Cache, eax: &Installer, host: &mut dyn InstallHost) -> Report {
    let mut r = Report::default();
    // Checked before anything changes, so a missing build never leaves the
    // prefix half set up.
    let Some(list) = sources(plan, cache) else {
        r.no_sources = true;
        return r;
    };
    let game_dir = &plan.game_dir;
    let m = manifest::path_in(game_dir);
    let stamp = timestamp();
    let primary = plan.engine.primary_dll();
    let prefix_ready = ready_prefix(plan);

    // Before the runtimes, so a stop here has changed nothing and a run cut
    // short during one still has the last record.
    manifest::recover_set_aside(&m);
    let prev = read_previous(&m);
    let prev_manifest = match manifest::start(&m, true) {
        Ok(prev) => prev,
        Err(_) => {
            host.warning(
                "Couldn't save a copy of what the last install changed, so nothing was changed. Check that the drive has free space and that no other install of this game is still running.",
            );
            r.failures.push(m.display().to_string());
            return r;
        }
    };
    // Held to the end of the install.
    let _running = prev_manifest.as_deref().and_then(manifest::hold);
    for line in manifest::version_lines(plan.engine, &plan.dsoal_version, &plan.openal_version) {
        append(&m, line.as_bytes());
    }
    for line in &prev.state {
        append(&m, line);
    }
    if let Some(p) = &plan.prefix {
        host.step(STEP_OPENAL);
        r.openal_runtime = p.install_openal_runtime();
        match r.openal_runtime {
            Some(0) => host.detail("Installed"),
            Some(code) => host.warning(&format!(
                "Creative's OpenAL runtime didn't install (exit code {code})."
            )),
            None => host.warning(
                "Creative's OpenAL runtime wasn't installed, since nothing could run its installer.",
            ),
        }
    }
    let mut vcrun_record: Option<&[u8]> = None;
    match (&plan.vcrun, &plan.prefix) {
        (Vcrun::Install, Some(p)) => {
            host.step(STEP_VCRUN);
            let rep = vcrun::install(
                p,
                game_dir,
                plan.arch,
                &cache.root.join("vcrun2022"),
                host.net(),
            );
            if rep.ok() {
                vcrun_record = Some(b"VCRUN");
                host.detail("Installed");
            } else {
                host.warning("The MS VC++ 2022 Redistributable didn't install.");
            }
            r.vcrun = Some(rep);
        }
        (Vcrun::OverridesOnly, Some(p)) => {
            // Recorded even if setting them failed, so uninstall still tries
            // to clear any that did get written.
            host.step(STEP_VCRUN_OVERRIDES);
            vcrun::set_overrides(p, game_dir, true);
            vcrun_record = Some(b"VCRUN:OVERRIDES");
            host.detail("Wine now uses the prefix's own VC++ files");
        }
        _ => {}
    }
    let mut eax_recorded = false;
    if let (true, Some(p)) = (plan.eax_unified, &plan.prefix) {
        host.step(STEP_EAX_UNIFIED);
        let o = eax_unified::install(
            p,
            &cache.root.join("eax-unified"),
            eax,
            host.net(),
            Duration::from_secs(1),
        );
        eax_recorded = o == eax_unified::Outcome::Installed;
        match o {
            eax_unified::Outcome::Installed => host.detail("Installed"),
            eax_unified::Outcome::AlreadyThere => host.detail("Already in the prefix"),
            eax_unified::Outcome::NoInstaller => host
                .warning("Creative's EAX Unified couldn't be downloaded, so it wasn't installed."),
            eax_unified::Outcome::Failed => host.warning("Creative's EAX Unified didn't install."),
        }
        r.eax_unified = Some(o);
    }

    // Not recorded: winetricks can't take it out again, so uninstall leaves it.
    if let (true, Some(p)) = (plan.directmusic, &plan.prefix) {
        host.step(STEP_DIRECTMUSIC);
        let o = directmusic::install(p, plan.engine);
        match o {
            directmusic::Outcome::Installed => host.detail("Installed"),
            directmusic::Outcome::AlreadyThere => host.detail("Already in the prefix"),
            directmusic::Outcome::Failed => {
                host.warning("DirectMusic didn't install, so the game's music may be missing.")
            }
        }
        r.directmusic = Some(o);
    }

    if let Some(line) = vcrun_record {
        append(&m, line);
    }
    if eax_recorded {
        append(&m, b"EAXUNIFIED");
    }

    host.step(STEP_COPY_GAME);
    let marks = Marks::of(&r);
    for dir in std::iter::once(game_dir).chain(&plan.extra_dirs) {
        deploy_into(dir, &list, &prev, &stamp, &m, &mut r);
    }
    report_since(marks, &r, plan, host);
    if prefix_ready.is_some() {
        host.step(STEP_COPY_PREFIX);
    }
    if let Some(p) = prefix_ready {
        let marks = Marks::of(&r);
        let (copied, failed) =
            prefix::deploy_prefix_dlls(&p.path, plan.arch, &list, &prev.files, &stamp, &m);
        r.copied.extend(copied);
        r.failures
            .extend(failed.iter().map(|f| f.display().to_string()));
        report_since(marks, &r, plan, host);
    }

    // alsoft.ini, written fresh, then the profile's values on top, then the
    // same file into every extra exe folder.
    host.step(STEP_ALSOFT);
    let marks = Marks::of(&r);
    let ini = game_dir.join("alsoft.ini");
    match handle_conflict(&ini, &prev.files, &stamp) {
        Cleared::Failed => r.failures.push(ini.display().to_string()),
        cleared => {
            if let Cleared::BackedUp(b) = cleared {
                r.backed_up.push(b);
            }
            let text = alsoft_ini(&plan.speakers, plan.advanced_limits);
            if std::fs::write(&ini, text).is_ok()
                && std::fs::metadata(&ini).is_ok_and(|x| x.len() > 0)
            {
                append(&m, path_line(&ini));
                for (sec, key, val) in &plan.alsoft_overrides {
                    if config::set_file(&ini, Format::Ini, sec, key, &Value::text(val)).is_err() {
                        r.failures.push(ini.display().to_string());
                    }
                }
                for dir in &plan.extra_dirs {
                    let dest = dir.join("alsoft.ini");
                    match handle_conflict(&dest, &prev.files, &stamp) {
                        Cleared::Failed => r.failures.push(dest.display().to_string()),
                        _ => {
                            if !deploy_copy(&ini, &dest, &m) {
                                r.failures.push(dest.display().to_string());
                            }
                        }
                    }
                }
            } else {
                r.failures.push(ini.display().to_string());
            }
        }
    }
    report_since(marks, &r, plan, host);
    if !r.failures[marks.failures..]
        .iter()
        .any(|f| f == &ini.display().to_string())
    {
        host.detail("Wrote alsoft.ini in the game folder");
        if !plan.alsoft_overrides.is_empty() {
            host.detail("Added the sound values from the game's profile to alsoft.ini");
        }
    }

    let mut over = plan.over.clone();
    if plan.com_routing || over == Override::Registry {
        host.step(STEP_REGISTRY);
        let registry_override = (over == Override::Registry).then_some(primary);
        for line in prefix::registry_lines(plan.com_routing, registry_override, "") {
            append(&m, line.as_bytes());
        }
        let status = match &plan.prefix {
            Some(p) => {
                let all = plan.override_dlls();
                let all = registry_override.map(|_| all.as_str());
                prefix::apply_registry(p, game_dir, plan.com_routing, all)
            }
            None => RegStatus::Failed,
        };
        if status != RegStatus::Ok {
            r.failures.push("registry".into());
            host.warning("Couldn't change the prefix's registry.");
            if registry_override.is_some() {
                over = Override::Manual;
            }
        } else {
            if registry_override.is_some() {
                host.detail("DLL override set in the prefix's registry");
            }
            if plan.com_routing {
                host.detail("COM routing set in the prefix's registry");
            }
        }
        r.registry = Some(status);
    }

    // Companion apps: the same prefix steps in each one's own prefix.
    let mut companion_launchers = Vec::new();
    for c in &plan.companions {
        host.step(&companion_step(&c.name));
        let tag = format!("\t{}", c.app_id);
        let p = &c.prefix;
        if c.vcrun == Vcrun::Install
            && vcrun::install(
                p,
                game_dir,
                plan.arch,
                &cache.root.join("vcrun2022"),
                host.net(),
            )
            .ok()
        {
            append(&m, format!("VCRUN{tag}").as_bytes());
        }
        if c.vcrun == Vcrun::OverridesOnly {
            vcrun::set_overrides(p, game_dir, true);
            append(&m, format!("VCRUN:OVERRIDES{tag}").as_bytes());
        }
        p.install_openal_runtime();
        let (_, failed) =
            prefix::deploy_prefix_dlls(&p.path, plan.arch, &list, &prev.files, &stamp, &m);
        r.failures
            .extend(failed.iter().map(|f| f.display().to_string()));
        let reg_override = (c.over == Override::Registry).then_some(primary);
        if plan.com_routing || reg_override.is_some() {
            for line in prefix::registry_lines(plan.com_routing, reg_override, &tag) {
                append(&m, line.as_bytes());
            }
            if prefix::apply_registry(p, game_dir, plan.com_routing, reg_override) != RegStatus::Ok
            {
                r.failures.push(format!("registry for {}", c.name));
            }
        }
        if let Override::Launcher(t) = &c.over {
            companion_launchers.push(t.clone());
        }
    }

    // The launcher last of the deploy steps, so it's closed only once.
    if let Override::Launcher(t) = &over {
        host.step(&launcher_step(t.launcher));
        let marks = Marks::of(&r);
        let launcher = t.launcher;
        let written = launcher_override(t, plan, &prev, &m, host, &mut r);
        let where_ = override_where(launcher);
        match &r.launcher {
            Some(Written::Set(_)) => host.detail(&format!("DLL override added to {where_}")),
            Some(Written::Already(_)) => {
                host.detail(&format!("DLL override was already in {where_}"))
            }
            _ if r.launcher_left_open => host.warning(&format!(
                "{} stayed open, so the DLL override wasn't added to it.",
                launcher.label()
            )),
            _ => {}
        }
        report_since(marks, &r, plan, host);
        over = written;
        // As in the script: the companions' launch options are written once
        // the launcher is closed, even when the game's own didn't save.
        if !r.launcher_left_open {
            for ct in &companion_launchers {
                let w = changes::write_override(
                    ct,
                    primary,
                    cpu_env(plan),
                    &prev.launcher,
                    &game_dir.display().to_string(),
                );
                match w {
                    Written::Set(line) | Written::Already(Some(line)) => {
                        append(&m, line.as_bytes())
                    }
                    _ => {}
                }
            }
        }
    }
    if plan.cpu_limit && r.cpu_limit_set {
        host.detail("CPU thread limit added beside it");
    } else if plan.cpu_limit {
        host.warning(&format!(
            "Couldn't add the CPU thread limit, so set it yourself: {}={}",
            options::CPU_LIMIT_VAR,
            options::CPU_LIMIT_VALUE
        ));
    }
    r.over = Some(over);

    let now = std::fs::read(&m).unwrap_or_default();
    for line in changes::carried_over(&prev.launcher, &now) {
        append(&m, line.as_bytes());
    }

    // Files from the last install that this one didn't write again are still
    // ours and still in the folder, so they stay recorded.
    let now = std::fs::read(&m).unwrap_or_default();
    let have: HashSet<&[u8]> = now.split(|&b| b == b'\n').collect();
    for line in &prev.file_lines {
        if have.contains(line.as_slice()) {
            continue;
        }
        let p = Path::new(std::ffi::OsStr::from_bytes(line));
        if files::file_is_ours(p) && files::looks_like_our_file(p) {
            append(&m, line);
        }
    }
    let _ = manifest::dedupe(&m);

    // Always, even with nothing new: it also carries the last install's
    // settings that are still in effect into the new manifest.
    if !plan.game_settings.is_empty() {
        host.step(STEP_SETTINGS);
    }
    let settings = apply::apply(
        &plan.game_settings,
        &apply::Settings {
            manifest: &m,
            previous: &prev.config,
            previous_files: &prev.files,
            crash_markers: &plan.crash_markers,
        },
        host,
    );
    for t in &settings.applied {
        host.detail(&format!("Turned on \"{t}\""));
    }
    for f in &settings.failed {
        host.warning(&format!("Couldn't write {}.", f.display()));
    }
    r.failures
        .extend(settings.failed.iter().map(|f| f.display().to_string()));
    r.settings = Some(settings);
    if let Some(p) = prev_manifest {
        let _ = std::fs::remove_file(p);
    }
    r
}

/// Swaps the DSOAL and OpenAL Soft files of a game this app installed for the
/// plan's builds, and nothing else: no alsoft.ini, override, runtime, setting
/// or launcher line. Only the two build comments in the manifest change.
pub fn update_builds(plan: &Plan, cache: &Cache, host: &mut dyn InstallHost) -> Report {
    let mut r = Report::default();
    let m = manifest::path_in(&plan.game_dir);
    manifest::recover_set_aside(&m);
    let prev = read_previous(&m);
    // No record of files means this app didn't install it, so the files in
    // the folder may be the player's own.
    if prev.files.is_empty() {
        host.warning("There's no record of an install here, so nothing was changed.");
        r.failures.push(m.display().to_string());
        return r;
    }
    if host.game_running() {
        host.warning("The game is running. Close it, then try again.");
        r.failures.push(m.display().to_string());
        return r;
    }
    // Checked before anything changes, so a missing build never leaves a
    // folder with half the files swapped.
    let Some(list) = sources(plan, cache) else {
        r.no_sources = true;
        return r;
    };
    let stamp = timestamp();
    host.step("Copying the files into the game's folder");
    let marks = Marks::of(&r);
    for dir in std::iter::once(&plan.game_dir).chain(&plan.extra_dirs) {
        deploy_into(dir, &list, &prev, &stamp, &m, &mut r);
    }
    report_since(marks, &r, plan, host);
    // Only a prefix that exists: a game never launched has no files there to swap.
    let prefixes = plan
        .prefix
        .iter()
        .chain(plan.companions.iter().map(|c| &c.prefix))
        .filter(|p| !p.path.as_os_str().is_empty() && p.path.join("drive_c/windows").is_dir());
    for p in prefixes {
        host.step("Copying the files into the prefix");
        let marks = Marks::of(&r);
        let (copied, failed) =
            prefix::deploy_prefix_dlls(&p.path, plan.arch, &list, &prev.files, &stamp, &m);
        r.copied.extend(copied);
        r.failures
            .extend(failed.iter().map(|f| f.display().to_string()));
        report_since(marks, &r, plan, host);
    }
    // Each copy appended its own line again; the install's record has them already.
    let _ = manifest::dedupe(&m);
    if r.failures.is_empty()
        && manifest::set_versions(&m, plan.engine, &plan.dsoal_version, &plan.openal_version)
            .is_err()
    {
        host.warning("The files were swapped, but the new builds couldn't be recorded.");
        r.failures.push(m.display().to_string());
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> (tempfile::TempDir, Plan) {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        std::fs::create_dir_all(&game).unwrap();
        let plan = super::super::prepare::gather(&game, None, tmp.path(), &[]).default_plan();
        (tmp, plan)
    }

    struct Quiet {
        said: Vec<String>,
        running: bool,
    }
    impl Host for Quiet {
        fn game_running(&mut self) -> bool {
            self.running
        }
        fn registry_quiet(&mut self) -> bool {
            true
        }
        fn warning(&mut self, what: &str) {
            self.said.push(what.to_string());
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
        fn download(&mut self, _: &str, _: &Path) -> bool {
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

    /// An installed DSOAL game on 1.24.1 / r650, with the newer builds in the cache.
    fn installed() -> (tempfile::TempDir, Plan, Cache) {
        let (tmp, mut plan) = plan();
        let cache = Cache::new(tmp.path());
        let put = |p: PathBuf, text: &str| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        put(
            cache.dsoal_build("r693").join("DSOAL/Win32/dsound.dll"),
            "DSOAL new",
        );
        put(
            cache.openal_build("1.25.2").join("bin/Win32/soft_oal.dll"),
            "OpenAL Soft new",
        );
        let game = plan.game_dir.clone();
        put(game.join("dsound.dll"), "DSOAL old");
        put(game.join("dsoal-aldrv.dll"), "OpenAL Soft old");
        put(game.join("alsoft.ini"), "[general]\nmine");
        let d = |n: &str| game.join(n).display().to_string();
        let text = format!(
            "{}\n# DSOAL: r650\n# OpenAL Soft: 1.24.1\n{}\n{}\nVCRUN\nLAUNCHER:steam\t7\n",
            manifest::HEADER,
            d("dsound.dll"),
            d("dsoal-aldrv.dll")
        );
        std::fs::write(manifest::path_in(&game), text).unwrap();
        plan.engine = Engine::Dsoal;
        plan.arch = 32;
        plan.prefix = None;
        plan.dsoal_build = Build::Exact("r693".into());
        plan.openal_build = Build::Exact("1.25.2".into());
        plan.dsoal_version = "r693".into();
        plan.openal_version = "1.25.2".into();
        (tmp, plan, cache)
    }

    #[test]
    fn updating_swaps_the_dlls_and_the_two_build_lines_only() {
        let (_tmp, plan, cache) = installed();
        let m = manifest::path_in(&plan.game_dir);
        let before = std::fs::read_to_string(&m).unwrap();
        let mut host = Quiet {
            said: vec![],
            running: false,
        };
        let r = update_builds(&plan, &cache, &mut host);
        assert!(r.failures.is_empty(), "{:?} {:?}", r.failures, host.said);
        let game = &plan.game_dir;
        assert_eq!(
            std::fs::read_to_string(game.join("dsound.dll")).unwrap(),
            "DSOAL new"
        );
        assert_eq!(
            std::fs::read_to_string(game.join("dsoal-aldrv.dll")).unwrap(),
            "OpenAL Soft new"
        );
        // Ours from before, so replaced with no backup left behind, and alsoft.ini untouched.
        assert!(std::fs::read_dir(game).unwrap().all(|e| !e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .contains(".bak.")));
        assert_eq!(
            std::fs::read_to_string(game.join("alsoft.ini")).unwrap(),
            "[general]\nmine"
        );
        let after = std::fs::read_to_string(&m).unwrap();
        assert_eq!(
            after,
            before.replace("r650", "r693").replace("1.24.1", "1.25.2")
        );
    }

    #[test]
    fn a_missing_build_changes_nothing() {
        let (_tmp, mut plan, cache) = installed();
        plan.dsoal_build = Build::Exact("r999".into());
        let m = manifest::path_in(&plan.game_dir);
        let before = std::fs::read_to_string(&m).unwrap();
        let mut host = Quiet {
            said: vec![],
            running: false,
        };
        let r = update_builds(&plan, &cache, &mut host);
        assert!(r.no_sources);
        assert_eq!(std::fs::read_to_string(&m).unwrap(), before);
        assert_eq!(
            std::fs::read_to_string(plan.game_dir.join("dsound.dll")).unwrap(),
            "DSOAL old"
        );
    }

    #[test]
    fn a_running_game_or_an_unrecorded_folder_is_left_alone() {
        let (_tmp, plan, cache) = installed();
        let mut host = Quiet {
            said: vec![],
            running: true,
        };
        assert!(!update_builds(&plan, &cache, &mut host).failures.is_empty());
        assert_eq!(
            std::fs::read_to_string(plan.game_dir.join("dsound.dll")).unwrap(),
            "DSOAL old"
        );
        std::fs::remove_file(manifest::path_in(&plan.game_dir)).unwrap();
        let mut host = Quiet {
            said: vec![],
            running: false,
        };
        assert!(!update_builds(&plan, &cache, &mut host).failures.is_empty());
        assert_eq!(
            std::fs::read_to_string(plan.game_dir.join("dsound.dll")).unwrap(),
            "DSOAL old"
        );
    }

    #[test]
    fn hrtf_paths_keeps_the_built_in_hrtf() {
        // Without the trailing comma OpenAL Soft skips its built-in HRTF.
        let ini = alsoft_ini(&Speakers::default(), false);
        let line = ini
            .lines()
            .find(|l| l.starts_with("hrtf-paths"))
            .expect("hrtf-paths line");
        assert!(line.ends_with(','), "{line}");
    }

    #[test]
    fn with_the_override_written_it_says_just_hit_play() {
        let (_tmp, p) = plan();
        let steam = Override::Launcher(Target {
            launcher: Launcher::Steam,
            file: PathBuf::from("/x/localconfig.vdf"),
            id: "10".into(),
        });
        let steps = next_steps(&p, &steam, "Thief Gold", ByHand::Steam, false);
        assert_eq!(
            steps[0],
            "Launch Thief Gold. The DLL override is in Steam's launch options, so just hit Play."
        );
        assert!(steps
            .last()
            .unwrap()
            .starts_with("In Thief Gold's audio settings"));
        let steps = next_steps(&p, &Override::Registry, "Thief Gold", ByHand::Steam, true);
        assert_eq!(steps.len(), 1, "EAX already on: no in-game step");
        assert!(steps[0].contains("prefix's registry"));
    }

    #[test]
    fn without_it_the_exact_line_to_add_comes_first() {
        let (_tmp, p) = plan();
        let steps = next_steps(&p, &Override::Manual, "Thief Gold", ByHand::Steam, true);
        assert_eq!(
            steps,
            ["Add the DLL override, then launch Thief Gold.\nSteam launch options: WINEDLLOVERRIDES=\"dsound=n,b\" %command%"]
        );
        let steps = next_steps(&p, &Override::Manual, "Thief Gold", ByHand::Heroic, true);
        assert!(steps[0].ends_with("Heroic environment variable: WINEDLLOVERRIDES = dsound=n,b"));
    }

    #[test]
    fn copy_rows_give_each_field_to_paste() {
        let rows = copy_rows("dsound", ByHand::Heroic, true, false);
        let values: Vec<&str> = rows.iter().map(|r| r.1.as_str()).collect();
        assert_eq!(values, ["WINEDLLOVERRIDES", "dsound=n,b"]);
        assert_eq!(
            copy_rows("dsound", ByHand::Steam, true, false)[0].1,
            "WINEDLLOVERRIDES=\"dsound=n,b\" %command%"
        );
        assert!(copy_rows("dsound", ByHand::Steam, false, false).is_empty());
    }

    #[test]
    fn the_summary_lists_the_choices() {
        let (tmp, p) = plan();
        let rows = p.summary(tmp.path());
        let labels: Vec<&str> = rows.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Folder",
                "Prefix",
                "Architecture",
                "Audio engine",
                "Speakers",
                "DLL override",
                "VC++ runtime"
            ]
        );
        assert_eq!(rows[0].1, "~/Game");
        assert_eq!(rows[3].1, "DSOAL with OpenAL Soft");
    }
}
