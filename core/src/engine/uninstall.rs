//! Taking the audio fix out of a game: what an install left (from its
//! manifest, or a scan when there's none), the player's choices, and doing
//! it. A port of `src/uninstall-flow.sh` without its questions: [`survey`]
//! is Phase 1's findings, [`Choices`] its answers, [`execute`] Phase 2.
//!
//! Only files the manifest lists, that pass `manifest::read`'s guard, are
//! ever deleted. The Wine side (registry keys, the VC++ runtime, EAX
//! Unified, a companion app's prefix) and closing a launcher go through an
//! [`UninstallHost`] the caller supplies.

use super::apply::{recorded_settings, Host, RevertGroup};
use super::config::{revert, Reverted};
use super::files;
use super::launcher::changes::{self, LauncherRecord};
use super::launcher::target::{Launcher, Target};
use super::manifest::{self, Companion, ConfigRecord, Recorded};
use std::collections::HashSet;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// The file names an install deploys, for the scan when there's no manifest.
const GAME_FILES: [&str; 6] = [
    "dsound.dll",
    "dsoal-aldrv.dll",
    "OpenAL32.dll",
    "eax.dll",
    "eaxunified.dll",
    "alsoft.ini",
];
const PREFIX_FILES: [&str; 3] = ["dsound.dll", "dsoal-aldrv.dll", "OpenAL32.dll"];

/// One file to take out, and the original to put back in its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removal {
    pub path: PathBuf,
    /// The timestamped backup to put back ([`files::original_backup`]).
    pub backup: Option<PathBuf>,
}

/// Where the game is.
pub struct Location<'a> {
    pub game_dir: &'a Path,
    /// For the manifest's scope check: a profile's extra exe folders sit
    /// beside the exe folder.
    pub install_root: &'a Path,
    pub prefix: Option<&'a Path>,
    /// Extra exe folders that exist, for the scan when there's no manifest.
    pub extra_dirs: &'a [PathBuf],
    /// Every game folder with a live install, to see who else uses the prefix.
    pub installed_dirs: &'a [PathBuf],
    /// A Steam AppID is known for the game.
    pub has_app_id: bool,
    /// The game's launcher settings, when it has them.
    pub launcher: Option<&'a Target>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Survey {
    pub manifest: PathBuf,
    pub manifest_found: bool,
    pub recorded: Recorded,
    pub files: Vec<Removal>,
    /// Recorded files left alone, since something else is in them now.
    pub replaced: Vec<PathBuf>,
    /// Other games installed into the same prefix: the prefix's files and
    /// registry keys stay until the last of them is uninstalled.
    pub shared_with: Vec<PathBuf>,
    /// The VC++ runtime is in the prefix (recorded, or found there).
    pub vcrun_present: bool,
    pub settings: Vec<RevertGroup>,
    /// The launcher the sound log is on in.
    pub sound_log: Option<Target>,
    prefix: Option<PathBuf>,
    has_app_id: bool,
}

pub enum Surveyed {
    /// The manifest is the marker an earlier uninstall left.
    AlreadyUninstalled,
    /// Nothing from the audio fix is there.
    Nothing,
    Found(Box<Survey>),
}

fn has_genuine_vcrun(prefix: &Path) -> bool {
    ["system32", "syswow64"].iter().any(|d| {
        files::is_genuine_dll(
            &prefix
                .join("drive_c/windows")
                .join(d)
                .join("vcruntime140.dll"),
        )
    })
}

/// Phase 1: what the install left, as it is now. Changes nothing but the
/// install record: one with nothing left to act on is marked finished, after
/// first putting back the records of an install that was cut short.
pub fn survey(at: &Location) -> Surveyed {
    let manifest_path = manifest::path_in(at.game_dir);
    manifest::recover_set_aside(&manifest_path);
    let data = std::fs::read(&manifest_path).unwrap_or_default();
    if !data.is_empty() && manifest::is_uninstalled(&manifest_path) {
        return Surveyed::AlreadyUninstalled;
    }
    let manifest_found = !data.is_empty();
    let (recorded, mut paths) = if manifest_found {
        let r = manifest::read(&data, at.install_root);
        let files = r.files.clone();
        (r, files)
    } else {
        // No manifest (an install from before them, or it was deleted): only
        // files whose content is what an install puts there.
        let mut found = Vec::new();
        for dir in std::iter::once(&at.game_dir.to_path_buf()).chain(at.extra_dirs) {
            for name in GAME_FILES {
                let p = dir.join(name);
                if files::looks_like_our_file(&p) {
                    found.push(p);
                }
            }
        }
        if let Some(pfx) = at.prefix.filter(|p| p.join("drive_c/windows").is_dir()) {
            for name in PREFIX_FILES {
                for sub in ["syswow64", "system32"] {
                    let p = pfx.join("drive_c/windows").join(sub).join(name);
                    if files::looks_like_our_file(&p) {
                        found.push(p);
                    }
                }
            }
        }
        (Recorded::default(), found)
    };

    // A game update or the launcher's file check may have put its own file
    // where ours was.
    let (replaced, kept): (Vec<PathBuf>, Vec<PathBuf>) = paths.into_iter().partition(|p| {
        manifest_found
            && !files::is_legacy_hrtf_dir(p.as_os_str().as_bytes())
            && !files::looks_like_our_file(p)
    });
    paths = kept;
    let mut recorded = recorded;
    recorded
        .stale
        .extend(replaced.iter().map(|p| p.as_os_str().as_bytes().to_vec()));

    let vcrun_present =
        recorded.vcrun || recorded.vcrun_overrides || at.prefix.is_some_and(has_genuine_vcrun);

    let mut shared_with = Vec::new();
    if let Some(pfx) = at.prefix {
        let touches_prefix =
            !paths.is_empty() || recorded.registry_com || recorded.registry_override.is_some();
        if touches_prefix {
            shared_with = games_sharing_prefix(pfx, at.game_dir, at.installed_dirs);
            if !shared_with.is_empty() {
                let windows = pfx.join("drive_c/windows");
                paths.retain(|p| !p.starts_with(&windows));
            }
        }
    }

    if manifest_found {
        if let Some(rec) = at
            .launcher
            .and_then(|t| left_over(at, t, &recorded, &paths))
        {
            recorded.launcher.push(rec.to_line().into_bytes());
        }
    }

    let files = paths
        .into_iter()
        .map(|path| Removal {
            backup: files::original_backup(&path),
            path,
        })
        .collect::<Vec<_>>();
    let settings = recorded_settings(&recorded.config.join(&b'\n'));

    let nothing = files.is_empty()
        && !recorded.registry_com
        && recorded.registry_override.is_none()
        && !vcrun_present
        && !recorded.eax_unified
        && recorded.config.is_empty()
        && recorded.launcher.is_empty()
        && recorded.companions.is_empty();
    if nothing {
        // A record listing only files that are gone or replaced is finished
        // with, or the game would show as installed for good. Not while the
        // prefix is shared (its lines are still to do), nor after a refused
        // line, which may mean the record was read against the wrong folder.
        if manifest_found
            && shared_with.is_empty()
            && recorded.refused.is_empty()
            && !recorded.stale.is_empty()
        {
            let _ = std::fs::write(&manifest_path, manifest::uninstalled_marker(&utc_now()));
        }
        return Surveyed::Nothing;
    }
    Surveyed::Found(Box::new(Survey {
        manifest: manifest_path,
        manifest_found,
        recorded,
        files,
        replaced,
        shared_with,
        vcrun_present,
        settings,
        sound_log: at.launcher.filter(|t| changes::log_state(t).on()).cloned(),
        prefix: at.prefix.map(Path::to_path_buf),
        has_app_id: at.has_app_id,
    }))
}

/// The install's override when the launcher still has it and nothing records
/// it. Not after a registry override (the launcher's is the player's own),
/// nor when the game's own DLL of that name goes back, as it may need it.
fn left_over(
    at: &Location,
    t: &Target,
    recorded: &Recorded,
    paths: &[PathBuf],
) -> Option<LauncherRecord> {
    let covered = recorded.launcher.iter().any(|l| {
        LauncherRecord::parse(&String::from_utf8_lossy(l))
            .is_some_and(|r| r.file == t.file && r.id == t.id)
    });
    if covered || recorded.registry_override.is_some() {
        return None;
    }
    let (file, dll) = [("dsound.dll", "dsound"), ("OpenAL32.dll", "openal32")]
        .into_iter()
        .map(|(file, dll)| (at.game_dir.join(file), dll))
        .find(|(file, _)| paths.contains(file))?;
    if files::original_backup(&file).is_some() {
        return None;
    }
    changes::unrecorded_override(t, dll)
}

/// Phase 1's answers.
#[derive(Debug, Clone, Default)]
pub struct Choices {
    /// The files to take out (from [`Survey::files`]).
    pub remove: Vec<PathBuf>,
    /// `LAUNCHER:` lines whose DLL override the player keeps.
    pub keep_launcher: Vec<String>,
    /// Leaves the sound log on ([`Survey::sound_log`]).
    pub keep_sound_log: bool,
    /// With no manifest to say, whether to clear the DLL override and COM
    /// keys from the registry anyway.
    pub registry_without_manifest: bool,
    pub remove_vcrun: bool,
    /// Companion AppIDs whose VC++ runtime goes too.
    pub companion_vcrun: Vec<String>,
    /// The settings to put back (from [`Survey::settings`]).
    pub revert: Vec<RevertGroup>,
}

/// The registry keys to clear: COM routing, and the override for which DLL
/// (`dsound`, `openal32`, or `both` when no manifest says).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryWork {
    pub com: bool,
    pub dll: Option<String>,
}

impl Survey {
    /// What Phase 2 would do to the registry, or `None`.
    pub fn registry_work(&self, c: &Choices) -> Option<RegistryWork> {
        let (com, dll) = if self.manifest_found {
            (
                self.recorded.registry_com,
                self.recorded.registry_override.clone(),
            )
        } else if c.registry_without_manifest {
            (true, Some("both".to_string()))
        } else {
            (false, None)
        };
        let wanted = com || dll.is_some();
        let no_prefix = !self.has_app_id
            && !self
                .prefix
                .as_ref()
                .is_some_and(|p| p.join("drive_c").is_dir());
        (wanted && self.shared_with.is_empty() && !no_prefix).then_some(RegistryWork { com, dll })
    }

    /// The launcher lines whose settings file is still there.
    pub fn launcher_lines(&self) -> Vec<String> {
        self.recorded
            .launcher
            .iter()
            .map(|l| String::from_utf8_lossy(l).into_owned())
            .filter(|l| LauncherRecord::parse(l).is_some_and(|r| r.file.is_file()))
            .collect()
    }

    /// False when the answers change nothing; then nothing is touched, not
    /// even the manifest.
    pub fn has_work(&self, c: &Choices) -> bool {
        let launcher_work = self
            .launcher_lines()
            .iter()
            .any(|l| !c.keep_launcher.contains(l));
        let companion_work = self.recorded.companions.iter().any(|co| {
            co.registry_com
                || co.registry_override.is_some()
                || (co.vcrun.is_some() && c.companion_vcrun.contains(&co.app_id))
        });
        !c.remove.is_empty()
            || launcher_work
            || self.registry_work(c).is_some()
            || (self.vcrun_present && c.remove_vcrun)
            || self.recorded.eax_unified
            || !c.revert.is_empty()
            || (self.sound_log.is_some() && !c.keep_sound_log)
            || companion_work
    }
}

/// The Wine side of an uninstall, and closing a launcher, which the engine
/// leaves to the caller.
pub trait UninstallHost: Host {
    /// Called before a launcher's settings file is changed; false leaves its
    /// DLL override in place (the launcher couldn't be closed).
    fn launcher_closed(&mut self, target: &Target) -> bool;
    fn remove_registry(&mut self, work: &RegistryWork) -> bool;
    fn remove_vcrun(&mut self);
    fn remove_eax_unified(&mut self) -> bool;
    fn clean_companion(&mut self, companion: &Companion, remove_vcrun: bool);
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub removed: Vec<PathBuf>,
    pub not_removed: Vec<PathBuf>,
    pub restored: Vec<PathBuf>,
    /// (target, the backup that couldn't be moved back and is kept).
    pub restore_failed: Vec<(PathBuf, PathBuf)>,
    pub launcher: Vec<(String, changes::Reverted)>,
    pub launcher_left: Vec<String>,
    pub registry_cleaned: Option<bool>,
    pub settings_restored: Vec<String>,
    pub settings_not_restored: Vec<(String, String, Reverted)>,
    /// The manifest now reads as uninstalled.
    pub fully_uninstalled: bool,
    /// The choices left nothing to do, so nothing was touched.
    pub unchanged: bool,
    /// Not fully uninstalled, but only because of what the player chose to
    /// keep: everything else came out. A partial uninstall, not a failure.
    pub partly_uninstalled: bool,
    /// The `LAUNCHER:` lines whose override the player chose to keep.
    pub launcher_kept: Vec<String>,
    /// The titles of the settings the player chose not to put back.
    pub settings_kept: Vec<String>,
}

/// The time now, as the "uninstalled" marker writes it.
pub fn utc_now() -> String {
    crate::host_env::command("date")
        .args(["-u", "+%Y-%m-%dT%H:%M:%SZ"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

const STEP_FILES: &str = "Removing the files and putting the originals back";
const STEP_LAUNCHER: &str = "Removing the DLL override from the launcher";
const STEP_SOUND_LOG: &str = "Turning off sound logging";
const STEP_REGISTRY: &str = "Removing the registry changes";
const STEP_VCRUN: &str = "Removing the MS VC++ 2022 Redistributable";
const STEP_EAX_UNIFIED: &str = "Removing Creative's EAX Unified";
const STEP_SETTINGS: &str = "Putting the game's settings back";

/// The steps [`execute`] will announce, so a screen can show them all from the start.
pub fn planned_steps(s: &Survey, c: &Choices) -> Vec<String> {
    if !s.has_work(c) {
        return Vec::new();
    }
    let override_goes = s
        .launcher_lines()
        .iter()
        .any(|l| !c.keep_launcher.contains(l));
    // The override coming out usually takes the log with it, and a step that may never come is left out.
    let log_goes = !override_goes
        && !c.keep_sound_log
        && s.sound_log
            .as_ref()
            .is_some_and(|t| changes::log_state(t).on());
    [
        (!c.remove.is_empty(), STEP_FILES),
        (override_goes, STEP_LAUNCHER),
        (log_goes, STEP_SOUND_LOG),
        (s.registry_work(c).is_some(), STEP_REGISTRY),
        (s.vcrun_present && c.remove_vcrun, STEP_VCRUN),
        (s.recorded.eax_unified, STEP_EAX_UNIFIED),
        (!c.revert.is_empty(), STEP_SETTINGS),
    ]
    .into_iter()
    .filter(|(wanted, _)| *wanted)
    .map(|(_, title)| title.to_string())
    .collect()
}

/// `when` is the UTC time for the "uninstalled" marker.
pub fn execute(s: &Survey, c: &Choices, host: &mut dyn UninstallHost, when: &str) -> Report {
    let mut r = Report::default();
    if !s.has_work(c) {
        r.unchanged = true;
        return r;
    }

    // Game files, then the originals back in their place.
    if !c.remove.is_empty() {
        host.step(STEP_FILES);
    }
    let chosen: Vec<&Removal> = s
        .files
        .iter()
        .filter(|f| c.remove.contains(&f.path))
        .collect();
    for f in &chosen {
        let p = &f.path;
        let legacy =
            files::is_legacy_hrtf_dir(p.as_os_str().as_bytes()) && p.is_dir() && !p.is_symlink();
        if legacy {
            files::remove_legacy_hrtf_dir(p);
        } else {
            let _ = std::fs::remove_file(p);
        }
        if p.symlink_metadata().is_err() {
            r.removed.push(p.clone());
        } else {
            r.not_removed.push(p.clone());
        }
    }
    for f in &chosen {
        let Some(bak) = &f.backup else { continue };
        if std::fs::rename(bak, &f.path).is_ok() {
            // Only after the original is back: a failed restore must not
            // cost the player their backups.
            files::remove_our_backups(&f.path);
            r.restored.push(f.path.clone());
        } else {
            r.restore_failed.push((f.path.clone(), bak.clone()));
        }
    }
    let name = |p: &Path| {
        p.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    for p in &r.removed {
        if r.restored.contains(p) {
            host.detail(&format!("Put back the original {}", name(p)));
        } else {
            host.detail(&format!("Removed {}", name(p)));
        }
    }
    for p in &r.not_removed {
        host.warning(&format!("Couldn't remove {}.", p.display()));
    }
    for (p, bak) in &r.restore_failed {
        host.warning(&format!(
            "Couldn't put back the original {}, so it's kept as {}.",
            name(p),
            bak.display()
        ));
    }
    let removed_lines: Vec<Vec<u8>> = r
        .removed
        .iter()
        .map(|p| p.as_os_str().as_bytes().to_vec())
        .collect();
    let _ = manifest::forget(&s.manifest, &removed_lines);

    // The settings files of launchers left open: asked about once each.
    let mut left_open: HashSet<PathBuf> = HashSet::new();
    let mut closed = |host: &mut dyn UninstallHost, t: &Target| {
        let closed = !left_open.contains(&t.file) && host.launcher_closed(t);
        if !closed {
            left_open.insert(t.file.clone());
        }
        closed
    };

    // Taking the override out takes the sound log with it, so one the player
    // keeps is noted first and put back.
    let kept_log = s
        .sound_log
        .as_ref()
        .filter(|_| c.keep_sound_log)
        .map(|t| (t, changes::log_state(t)));

    // The launchers' DLL overrides.
    if s.launcher_lines()
        .iter()
        .any(|l| !c.keep_launcher.contains(l))
    {
        host.step(STEP_LAUNCHER);
    }
    for raw in &s.recorded.launcher {
        let line = String::from_utf8_lossy(raw).into_owned();
        let Some(rec) = LauncherRecord::parse(&line) else {
            continue;
        };
        if !rec.file.is_file() {
            continue;
        }
        let launcher = Launcher::from_key(&rec.launcher).unwrap_or(Launcher::Heroic);
        let where_ = crate::engine::install::override_where(launcher);
        if c.keep_launcher.contains(&line) {
            host.detail(&format!("Kept the DLL override in {where_}"));
            r.launcher_kept.push(line.clone());
            r.launcher_left.push(line);
            continue;
        }
        let t = Target {
            launcher,
            file: rec.file.clone(),
            id: rec.id.clone(),
        };
        if !closed(host, &t) {
            host.warning(&format!(
                "{} stayed open, so the DLL override is still in {where_}.",
                launcher.label()
            ));
            r.launcher_left.push(line);
            continue;
        }
        let outcome = changes::revert_override(&line);
        match outcome {
            changes::Reverted::Restored => {
                host.detail(&format!("Removed the DLL override from {where_}"))
            }
            changes::Reverted::ChangedSince => host.detail(&format!(
                "Left the DLL override in {where_}, since it was changed after the install"
            )),
            changes::Reverted::Failed => {
                host.warning(&format!("Couldn't remove the DLL override from {where_}."));
                r.launcher_left.push(line.clone());
            }
            changes::Reverted::NoFile => {}
        }
        r.launcher.push((line, outcome));
    }
    // Variables set beside a Heroic override (the CPU thread limit).
    for raw in &s.recorded.launcher_env {
        let line = String::from_utf8_lossy(raw).into_owned();
        let Some(rec) = changes::LauncherEnvRecord::parse(&line) else {
            continue;
        };
        if !rec.file.is_file() {
            continue;
        }
        let launcher = Launcher::from_key(&rec.launcher).unwrap_or(Launcher::Heroic);
        let where_ = crate::engine::install::override_where(launcher);
        let t = Target {
            launcher,
            file: rec.file.clone(),
            id: rec.id.clone(),
        };
        if !closed(host, &t) {
            r.launcher_left.push(line);
            continue;
        }
        match changes::revert_env(&line) {
            changes::Reverted::Restored => {
                host.detail(&format!("Removed the CPU thread limit from {where_}"))
            }
            changes::Reverted::Failed => r.launcher_left.push(line),
            changes::Reverted::ChangedSince | changes::Reverted::NoFile => {}
        }
    }

    if let Some((t, log)) = &kept_log {
        if !changes::log_state(t).on() && !changes::restore_log(t, log) {
            host.warning(&format!(
                "Removing the DLL override turned off sound logging in {}, and it couldn't be turned back on.",
                t.launcher.label()
            ));
        }
    }
    // Not in the manifest, so it's turned off unless the player keeps it,
    // whatever happens to the override. Read again: putting that back may
    // have done it.
    if let Some(t) = s
        .sound_log
        .as_ref()
        .filter(|t| !c.keep_sound_log && changes::log_state(t).on())
    {
        host.step(STEP_SOUND_LOG);
        let label = t.launcher.label();
        if !closed(host, t) {
            host.warning(&format!(
                "{label} stayed open, so sound logging is still on in {label}."
            ));
        } else if changes::set_sound_log(t, "", false, None) {
            host.detail(&format!("Turned off sound logging in {label}"));
        } else {
            host.warning(&format!(
                "Couldn't turn sound logging off in {label}, so it's still on."
            ));
        }
    }

    let mut registry_cleaned = false;
    if let Some(work) = s.registry_work(c) {
        host.step(STEP_REGISTRY);
        registry_cleaned = host.remove_registry(&work);
        if registry_cleaned {
            host.detail("Removed");
        } else {
            host.warning("Couldn't change the prefix's registry, so its changes are still there.");
        }
        r.registry_cleaned = Some(registry_cleaned);
    }
    let vcrun_removed = s.vcrun_present && c.remove_vcrun;
    if vcrun_removed {
        host.step(STEP_VCRUN);
        host.remove_vcrun();
    }
    if s.recorded.eax_unified {
        host.step(STEP_EAX_UNIFIED);
    }
    let eax_unified_removed = s.recorded.eax_unified && host.remove_eax_unified();
    if s.recorded.eax_unified && !eax_unified_removed {
        host.warning("Creative's EAX Unified couldn't be removed.");
    }
    for co in &s.recorded.companions {
        let vc = co.vcrun.is_some() && c.companion_vcrun.contains(&co.app_id);
        if vc || co.registry_com || co.registry_override.is_some() {
            host.clean_companion(co, vc);
        }
    }

    // Game settings: the chosen ones go back, the rest stay recorded.
    let mut settings_kept: Vec<Vec<u8>> = Vec::new();
    for g in &s.settings {
        if !c
            .revert
            .iter()
            .any(|x| x.category == g.category && x.title == g.title)
        {
            settings_kept.extend(g.lines.iter().cloned());
            r.settings_kept.push(g.title.clone());
        }
    }
    // What stays because the player asked for it, not because it failed.
    let mut by_choice: HashSet<Vec<u8>> = settings_kept.iter().cloned().collect();
    by_choice.extend(r.launcher_kept.iter().map(|l| l.as_bytes().to_vec()));
    let mut registry_quiet: Option<bool> = None;
    if !c.revert.is_empty() {
        host.step(STEP_SETTINGS);
    }
    for g in &c.revert {
        let mut restored = 0;
        for line in &g.lines {
            let Some(rec) = ConfigRecord::parse(line) else {
                continue;
            };
            let outcome = revert(&rec, &mut || {
                *registry_quiet.get_or_insert_with(|| host.registry_quiet())
            });
            if outcome == Reverted::Restored {
                restored += 1;
            } else {
                r.settings_not_restored
                    .push((g.title.clone(), rec.key.clone(), outcome));
            }
            if outcome.keeps_record() {
                settings_kept.push(line.clone());
            }
        }
        if restored > 0 {
            host.detail(&format!("Undid \"{}\"", g.title));
            r.settings_restored.push(g.title.clone());
        }
    }

    // A config file the install created goes once its settings are back and
    // nothing else is in it; one with a setting the player kept stays
    // recorded.
    let mut stale = s.recorded.stale.clone();
    for p in &s.recorded.created {
        let line = p.as_os_str().as_bytes();
        let field = [b"\t".as_slice(), line, b"\t"].concat();
        if settings_kept
            .iter()
            .any(|k| k.windows(field.len()).any(|w| w == field))
        {
            continue;
        }
        if files::config_file_is_bare(p) {
            if std::fs::remove_file(p).is_ok() {
                host.detail(&format!("Removed {}, which the install created", name(p)));
            }
        } else if p.is_file() {
            host.detail(&format!(
                "Left {} in place, because it has other settings in it now",
                name(p)
            ));
        }
        // One that couldn't be removed stays recorded.
        if !p.exists() || !files::config_file_is_bare(p) {
            stale.push(line.to_vec());
        }
    }

    // Last of all, so an uninstall that stops part way still has the
    // manifest to go on: what was done is dropped from it.
    let _ = manifest::forget(&s.manifest, &stale);
    let kept: Vec<Vec<u8>> = settings_kept
        .into_iter()
        .chain(r.launcher_left.iter().map(|l| l.as_bytes().to_vec()))
        .collect();
    if manifest::is_live(&s.manifest) {
        r.fully_uninstalled = rewrite_manifest(
            &s.manifest,
            &kept,
            registry_cleaned,
            vcrun_removed,
            eax_unified_removed,
            when,
        );
        r.partly_uninstalled = !r.fully_uninstalled && only_these_left(&s.manifest, &by_choice);
    } else if !s.manifest_found {
        // No record to rewrite: done unless something couldn't be undone.
        r.fully_uninstalled = r.not_removed.is_empty()
            && r.restore_failed.is_empty()
            && r.launcher_left.is_empty()
            && r.registry_cleaned != Some(false);
    }
    r
}

/// What the player kept, as the finish and the Status card name it: "the
/// DLL override in Steam's launch options", "the game settings (Enable
/// EAX)".
pub fn kept_parts(launcher_lines: &[String], settings: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in launcher_lines {
        if let Some(rec) = LauncherRecord::parse(line) {
            let launcher = Launcher::from_key(&rec.launcher).unwrap_or(Launcher::Heroic);
            let part = format!(
                "the DLL override in {}",
                crate::engine::install::override_where(launcher)
            );
            if !out.contains(&part) {
                out.push(part);
            }
        }
    }
    if !settings.is_empty() {
        out.push(format!("the game settings ({})", settings.join(", ")));
    }
    out
}

/// The manifest lists nothing but `kept`: every other record is gone.
fn only_these_left(manifest: &Path, kept: &HashSet<Vec<u8>>) -> bool {
    let Ok(data) = std::fs::read(manifest) else {
        return false;
    };
    let mut records = data
        .split(|&b| b == b'\n')
        .filter(|l| !l.is_empty() && !l.starts_with(b"#"))
        .peekable();
    records.peek().is_some() && records.all(|l| kept.contains(l))
}

/// What's left to undo stays in the manifest: files, and registry keys that
/// weren't cleaned. The VC++ and companion records only matter while one of
/// those is left. Settings and overrides the player kept stay so a later
/// uninstall can still put them back. With nothing left, the whole file
/// becomes the "uninstalled" marker. True when it did.
fn rewrite_manifest(
    path: &Path,
    kept: &[Vec<u8>],
    registry_cleaned: bool,
    vcrun_removed: bool,
    eax_unified_removed: bool,
    when: &str,
) -> bool {
    let data = std::fs::read(path).unwrap_or_default();
    let mut core: Vec<&[u8]> = Vec::new();
    let mut extra: Vec<&[u8]> = Vec::new();
    let body = data.strip_suffix(b"\n").unwrap_or(&data);
    for line in body.split(|&b| b == b'\n').filter(|_| !data.is_empty()) {
        let tagged = line.contains(&b'\t');
        if line.is_empty() || line.starts_with(b"#") {
            continue;
        }
        if line.starts_with(b"CONFIG:")
            || line.starts_with(b"LAUNCHER:")
            || line.starts_with(b"LAUNCHERENV:")
        {
            continue;
        }
        if tagged
            && (line.starts_with(b"REGISTRY:")
                || line.starts_with(b"VCRUN\t")
                || line.starts_with(b"VCRUN:OVERRIDES\t"))
        {
            extra.push(line);
        } else if line.starts_with(b"REGISTRY:") {
            if !registry_cleaned {
                core.push(line);
            }
        } else if line == b"VCRUN" || line == b"VCRUN:OVERRIDES" {
            if !vcrun_removed {
                extra.push(line);
            }
        } else if line == b"EAXUNIFIED" {
            if !eax_unified_removed {
                core.push(line);
            }
        } else {
            core.push(line);
        }
    }
    let mut left = core.clone();
    if !core.is_empty() {
        left.extend(extra);
    }
    if left.is_empty() && kept.is_empty() {
        let _ = std::fs::write(path, manifest::uninstalled_marker(when));
        return true;
    }
    let mut out = format!("{}\n", manifest::HEADER).into_bytes();
    for line in left.iter().copied().chain(kept.iter().map(Vec::as_slice)) {
        out.extend_from_slice(line);
        out.push(b'\n');
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    if std::fs::write(&tmp, &out)
        .and_then(|()| std::fs::rename(&tmp, path))
        .is_err()
    {
        let _ = std::fs::remove_file(&tmp);
    }
    false
}

/// Every game folder with a live install whose manifest names `prefix`,
/// other than `game_dir`. A game listing nothing but the prefix's
/// `drive_c/windows` doesn't count: that is what's left of one uninstalled
/// while sharing, and counting it would keep the prefix's files for good.
pub fn games_sharing_prefix(prefix: &Path, game_dir: &Path, installed: &[PathBuf]) -> Vec<PathBuf> {
    let needle = [prefix.as_os_str().as_bytes(), b"/"].concat();
    let windows = [needle.as_slice(), b"drive_c/windows/"].concat();
    let mut seen = HashSet::new();
    installed
        .iter()
        .filter(|d| d.as_path() != game_dir && seen.insert(d.as_path()))
        .filter(|d| {
            std::fs::read(manifest::path_in(d)).is_ok_and(|m| {
                m.windows(needle.len()).any(|w| w == needle)
                    && m.split(|&b| b == b'\n')
                        .any(|l| l.starts_with(b"/") && !l.starts_with(&windows))
            })
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn found(s: Surveyed) -> Survey {
        match s {
            Surveyed::Found(s) => *s,
            _ => panic!("expected an install"),
        }
    }

    #[test]
    fn a_shared_prefix_keeps_its_files_and_registry_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("A");
        let other = tmp.path().join("B");
        let pfx = tmp.path().join("pfx");
        let sys = pfx.join("drive_c/windows/syswow64/dsound.dll");
        touch(&game.join("dsound.dll"), "DSOAL");
        touch(&sys, "DSOAL");
        let lines = |dir: &Path| {
            format!(
                "{}\n{}/dsound.dll\n{}\nREGISTRY:COM\n",
                manifest::HEADER,
                dir.display(),
                sys.display()
            )
        };
        touch(&manifest::path_in(&game), &lines(&game));
        touch(&manifest::path_in(&other), &lines(&other));
        let installed = vec![game.clone(), other.clone()];
        let at = Location {
            game_dir: &game,
            install_root: &game,
            prefix: Some(&pfx),
            extra_dirs: &[],
            installed_dirs: &installed,
            has_app_id: true,
            launcher: None,
        };
        let s = found(survey(&at));
        assert_eq!(s.shared_with, vec![other.clone()]);
        let paths: Vec<_> = s.files.iter().map(|f| f.path.clone()).collect();
        assert_eq!(paths, vec![game.join("dsound.dll")]);
        assert_eq!(s.registry_work(&Choices::default()), None);

        // What uninstalling this game leaves: only the prefix's lines. The
        // other game then no longer counts it, so can take them out.
        let left = format!("{}\n{}\nREGISTRY:COM\n", manifest::HEADER, sys.display());
        touch(&manifest::path_in(&game), &left);
        assert_eq!(
            games_sharing_prefix(&pfx, &other, &installed),
            Vec::<PathBuf>::new()
        );
        touch(&manifest::path_in(&game), &lines(&game));

        // Alone in the prefix, both go.
        let alone = vec![game.clone()];
        let s = found(survey(&Location {
            installed_dirs: &alone,
            ..at
        }));
        assert_eq!(s.files.len(), 2);
        assert_eq!(
            s.registry_work(&Choices::default()),
            Some(RegistryWork {
                com: true,
                dll: None
            })
        );
    }

    #[test]
    fn a_replaced_file_is_left_and_a_record_of_only_those_is_finished() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("G");
        let dll = game.join("dsound.dll");
        touch(&dll, "updated by the game");
        let m = manifest::path_in(&game);
        touch(&m, &format!("{}\n{}\n", manifest::HEADER, dll.display()));
        let at = Location {
            game_dir: &game,
            install_root: &game,
            prefix: None,
            extra_dirs: &[],
            installed_dirs: &[],
            has_app_id: false,
            launcher: None,
        };
        assert!(matches!(survey(&at), Surveyed::Nothing));
        assert!(manifest::is_uninstalled(&m));
        assert_eq!(
            std::fs::read_to_string(&dll).unwrap(),
            "updated by the game"
        );
    }

    #[test]
    fn an_uninstalled_or_empty_game_has_nothing_to_do() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("G");
        std::fs::create_dir_all(&game).unwrap();
        let at = Location {
            game_dir: &game,
            install_root: &game,
            prefix: None,
            extra_dirs: &[],
            installed_dirs: &[],
            has_app_id: false,
            launcher: None,
        };
        assert!(matches!(survey(&at), Surveyed::Nothing));
        // A game's own dsound.dll isn't taken for ours.
        touch(&game.join("dsound.dll"), "the game's own");
        assert!(matches!(survey(&at), Surveyed::Nothing));
        touch(
            &manifest::path_in(&game),
            &manifest::uninstalled_marker("x"),
        );
        assert!(matches!(survey(&at), Surveyed::AlreadyUninstalled));
    }

    #[test]
    fn choosing_nothing_changes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("G");
        touch(&game.join("dsound.dll"), "DSOAL");
        let text = format!(
            "{}\n{}/dsound.dll\n{}/gone.dll\n",
            manifest::HEADER,
            game.display(),
            game.display()
        );
        touch(&manifest::path_in(&game), &text);
        let at = Location {
            game_dir: &game,
            install_root: &game,
            prefix: None,
            extra_dirs: &[],
            installed_dirs: &[],
            has_app_id: false,
            launcher: None,
        };
        let s = found(survey(&at));
        assert!(!s.has_work(&Choices::default()));
        struct Never;
        impl Host for Never {
            fn game_running(&mut self) -> bool {
                unreachable!()
            }
            fn registry_quiet(&mut self) -> bool {
                unreachable!()
            }
        }
        impl UninstallHost for Never {
            fn launcher_closed(&mut self, _: &Target) -> bool {
                unreachable!()
            }
            fn remove_registry(&mut self, _: &RegistryWork) -> bool {
                unreachable!()
            }
            fn remove_vcrun(&mut self) {
                unreachable!()
            }
            fn remove_eax_unified(&mut self) -> bool {
                unreachable!()
            }
            fn clean_companion(&mut self, _: &Companion, _: bool) {
                unreachable!()
            }
        }
        let r = execute(&s, &Choices::default(), &mut Never, "now");
        assert_eq!(
            r,
            Report {
                unchanged: true,
                ..Default::default()
            }
        );
        // Not even the stale line is dropped, as in the script.
        assert_eq!(
            std::fs::read_to_string(manifest::path_in(&game)).unwrap(),
            text
        );
    }

    /// A host for an uninstall that only removes files and maybe touches a
    /// launcher: `closed` is whether the launcher could be closed.
    struct Quiet {
        closed: bool,
        /// How often a launcher was asked to be closed.
        asked: u32,
    }
    impl Host for Quiet {
        fn game_running(&mut self) -> bool {
            false
        }
        fn registry_quiet(&mut self) -> bool {
            true
        }
    }
    impl UninstallHost for Quiet {
        fn launcher_closed(&mut self, _: &Target) -> bool {
            self.asked += 1;
            self.closed
        }
        fn remove_registry(&mut self, _: &RegistryWork) -> bool {
            unreachable!()
        }
        fn remove_vcrun(&mut self) {
            unreachable!()
        }
        fn remove_eax_unified(&mut self) -> bool {
            unreachable!()
        }
        fn clean_companion(&mut self, _: &Companion, _: bool) {
            unreachable!()
        }
    }

    /// A game with DSOAL's dsound.dll and Steam's DLL override recorded.
    fn steam_install(root: &Path) -> (PathBuf, String) {
        let game = root.join("G");
        let vdf = root.join("localconfig.vdf");
        touch(&game.join("dsound.dll"), "DSOAL");
        touch(&vdf, "\"UserLocalConfigStore\"\n{\n}\n");
        let launcher = format!(
            "LAUNCHER:steam\t{}\t20530\t__ABSENT__\tWINEDLLOVERRIDES=\"dsound=n,b\" %command%",
            vdf.display()
        );
        touch(
            &manifest::path_in(&game),
            &format!(
                "{}\n{}/dsound.dll\n{launcher}\n",
                manifest::HEADER,
                game.display()
            ),
        );
        (game, launcher)
    }

    fn at(game: &Path) -> Location<'_> {
        Location {
            game_dir: game,
            install_root: game,
            prefix: None,
            extra_dirs: &[],
            installed_dirs: &[],
            has_app_id: false,
            launcher: None,
        }
    }

    #[test]
    fn a_created_config_survives_a_reinstall_s_record_and_goes_with_the_uninstall() {
        use crate::engine::{apply, config::Format, config::Value, game_settings};
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("G");
        std::fs::create_dir_all(&game).unwrap();
        let cfg = game.join("autoexec.cfg");
        let m = manifest::path_in(&game);
        let plan = vec![game_settings::PlanRow {
            category: game_settings::Category::Audio,
            title: "Enable EAX".into(),
            path: cfg.clone(),
            format: Format::SetCommands,
            section: String::new(),
            key: "s_useEAX".into(),
            new: Value::text("1"),
            file: "autoexec.cfg".into(),
            old: Value::Absent,
            create: true,
        }];
        let mut host = Quiet {
            closed: true,
            asked: 0,
        };
        let mut previous: Vec<Vec<u8>> = Vec::new();
        let mut previous_files = HashSet::new();
        // The install, then a reinstall over it.
        for _ in 0..2 {
            std::fs::write(&m, format!("{}\n", manifest::HEADER)).unwrap();
            apply::apply(
                &plan,
                &apply::Settings {
                    manifest: &m,
                    previous: &previous,
                    previous_files: &previous_files,
                    crash_markers: &Default::default(),
                },
                &mut host,
            );
            let data = std::fs::read(&m).unwrap();
            previous = manifest::read(&data, &game).config;
            previous_files = [cfg.as_os_str().as_bytes().to_vec()].into();
        }
        let text = std::fs::read_to_string(&m).unwrap();
        assert!(text.lines().any(|l| Path::new(l) == cfg), "{text}");

        let s = found(survey(&at(&game)));
        assert!(s.recorded.refused.is_empty());
        let choices = Choices {
            revert: s.settings.clone(),
            ..Choices::default()
        };
        let r = execute(&s, &choices, &mut host, "now");
        assert!(!cfg.exists());
        assert!(r.fully_uninstalled);
    }

    /// A Heroic game holding the override and the sound log, with a manifest
    /// that records only the DLL.
    #[test]
    fn the_planned_steps_are_the_ones_an_uninstall_announces() {
        struct Steps(Vec<String>);
        impl Host for Steps {
            fn game_running(&mut self) -> bool {
                false
            }
            fn registry_quiet(&mut self) -> bool {
                true
            }
            fn step(&mut self, what: &str) {
                self.0.push(what.to_string());
            }
        }
        impl UninstallHost for Steps {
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
        for keep_override in [false, true] {
            let tmp = tempfile::tempdir().unwrap();
            let (game, t) = unrecorded_heroic(tmp.path());
            let s = found(survey(&Location {
                launcher: Some(&t),
                ..at(&game)
            }));
            let mut c = remove_all(&s);
            if keep_override {
                c.keep_launcher = s.launcher_lines();
            }
            let planned = planned_steps(&s, &c);
            let mut host = Steps(Vec::new());
            execute(&s, &c, &mut host, "now");
            assert_eq!(planned, host.0, "keep_override {keep_override}");
            assert!(planned.len() > 1);
        }
    }

    fn unrecorded_heroic(root: &Path) -> (PathBuf, Target) {
        let game = root.join("G");
        let file = root.join("1.json");
        touch(&game.join("dsound.dll"), "DSOAL");
        touch(&file, r#"{"1":{"enviromentOptions":[]}}"#);
        let t = Target {
            launcher: Launcher::Heroic,
            file,
            id: "1".into(),
        };
        t.set(Some("d3d9=n;dsound=n,b")).unwrap();
        assert!(changes::set_sound_log(
            &t,
            "/g",
            true,
            Some(changes::LogLevel::Full)
        ));
        touch(
            &manifest::path_in(&game),
            &format!("{}\n{}/dsound.dll\n", manifest::HEADER, game.display()),
        );
        (game, t)
    }

    fn remove_all(s: &Survey) -> Choices {
        Choices {
            remove: s.files.iter().map(|f| f.path.clone()).collect(),
            ..Choices::default()
        }
    }

    #[test]
    fn an_unrecorded_override_and_the_sound_log_go_with_the_uninstall() {
        let tmp = tempfile::tempdir().unwrap();
        let (game, t) = unrecorded_heroic(tmp.path());
        let s = found(survey(&Location {
            launcher: Some(&t),
            ..at(&game)
        }));
        assert_eq!(s.launcher_lines().len(), 1);
        let mut host = Quiet {
            closed: true,
            asked: 0,
        };
        let r = execute(&s, &remove_all(&s), &mut host, "now");
        assert!(!changes::log_state(&t).on());
        assert_eq!(t.get().or_empty(), "d3d9=n");
        assert!(r.fully_uninstalled);
    }

    #[test]
    fn a_kept_override_still_loses_the_sound_log() {
        let tmp = tempfile::tempdir().unwrap();
        let (game, t) = unrecorded_heroic(tmp.path());
        let s = found(survey(&Location {
            launcher: Some(&t),
            ..at(&game)
        }));
        let choices = Choices {
            keep_launcher: s.launcher_lines(),
            ..remove_all(&s)
        };
        let mut host = Quiet {
            closed: true,
            asked: 0,
        };
        execute(&s, &choices, &mut host, "now");
        assert!(!changes::log_state(&t).on());
        assert_eq!(t.get().or_empty(), "d3d9=n;dsound=n,b");
    }

    #[test]
    fn a_kept_sound_log_survives_the_override_coming_out() {
        let tmp = tempfile::tempdir().unwrap();
        let (game, t) = unrecorded_heroic(tmp.path());
        let before = changes::log_state(&t);
        let s = found(survey(&Location {
            launcher: Some(&t),
            ..at(&game)
        }));
        let choices = Choices {
            keep_sound_log: true,
            ..remove_all(&s)
        };
        let mut host = Quiet {
            closed: true,
            asked: 0,
        };
        execute(&s, &choices, &mut host, "now");
        assert_eq!(changes::log_state(&t), before);
        assert_eq!(t.get().or_empty(), "d3d9=n");
    }

    #[test]
    fn the_override_stays_when_the_game_s_own_dll_goes_back() {
        let tmp = tempfile::tempdir().unwrap();
        let (game, t) = unrecorded_heroic(tmp.path());
        touch(
            &game.join("dsound.dll.bak.20200101_000000"),
            "the game's own",
        );
        let s = found(survey(&Location {
            launcher: Some(&t),
            ..at(&game)
        }));
        assert!(s.launcher_lines().is_empty());
    }

    #[test]
    fn a_launcher_left_open_is_not_asked_about_again() {
        let tmp = tempfile::tempdir().unwrap();
        let (game, launcher) = steam_install(tmp.path());
        // A second record in the same launcher file: the CPU thread limit.
        let vdf = tmp.path().join("localconfig.vdf");
        let env = format!(
            "LAUNCHERENV:heroic\t{}\t20530\tVAR\t__ABSENT__\t8",
            vdf.display()
        );
        let m = manifest::path_in(&game);
        let text = std::fs::read_to_string(&m).unwrap();
        touch(&m, &format!("{text}{env}\n"));
        let s = found(survey(&at(&game)));
        let choices = Choices {
            remove: s.files.iter().map(|f| f.path.clone()).collect(),
            ..Choices::default()
        };
        let mut host = Quiet {
            closed: false,
            asked: 0,
        };
        execute(&s, &choices, &mut host, "now");
        assert_eq!(host.asked, 1);
        let left = std::fs::read_to_string(&m).unwrap();
        assert!(left.contains(&launcher) && left.contains(&env), "{left}");
    }

    #[test]
    fn keeping_the_dll_override_is_a_partial_uninstall_not_a_failure() {
        let tmp = tempfile::tempdir().unwrap();
        let (game, launcher) = steam_install(tmp.path());
        let s = found(survey(&at(&game)));
        assert_eq!(s.launcher_lines(), vec![launcher.clone()]);
        let choices = Choices {
            remove: s.files.iter().map(|f| f.path.clone()).collect(),
            keep_launcher: s.launcher_lines(),
            ..Choices::default()
        };
        let r = execute(
            &s,
            &choices,
            &mut Quiet {
                closed: true,
                asked: 0,
            },
            "now",
        );
        assert!(!game.join("dsound.dll").exists());
        assert!(!r.fully_uninstalled);
        assert!(r.partly_uninstalled);
        assert_eq!(r.launcher_kept, vec![launcher.clone()]);
        assert_eq!(
            kept_parts(&r.launcher_kept, &r.settings_kept),
            vec!["the DLL override in Steam's launch options".to_string()]
        );
        // The override stays recorded, so a later uninstall can remove it,
        // and the install reads as only what was kept: DSOAL is gone.
        let text = std::fs::read_to_string(manifest::path_in(&game)).unwrap();
        assert!(text.contains(&launcher));
        assert!(!text.contains("dsound.dll\n"));
        let lines: Vec<&[u8]> = text.as_bytes().split(|&b| b == b'\n').collect();
        assert!(crate::engine::installed::only_kept(&lines));
        assert_eq!(crate::engine::installed::engine_in(&game), None);
    }

    #[test]
    fn an_override_that_couldnt_be_removed_is_still_a_failure() {
        let tmp = tempfile::tempdir().unwrap();
        let (game, _) = steam_install(tmp.path());
        let s = found(survey(&at(&game)));
        let choices = Choices {
            remove: s.files.iter().map(|f| f.path.clone()).collect(),
            ..Choices::default()
        };
        // Steam stayed open, so the override couldn't come out.
        let r = execute(
            &s,
            &choices,
            &mut Quiet {
                closed: false,
                asked: 0,
            },
            "now",
        );
        assert!(!r.fully_uninstalled);
        assert!(!r.partly_uninstalled);
        assert!(r.launcher_kept.is_empty());
    }

    #[test]
    fn an_uninstall_with_no_install_record_that_removes_everything_succeeds() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("G");
        touch(&game.join("dsound.dll"), "DSOAL");
        let s = found(survey(&Location {
            game_dir: &game,
            install_root: &game,
            prefix: None,
            extra_dirs: &[],
            installed_dirs: &[],
            has_app_id: false,
            launcher: None,
        }));
        struct Quiet;
        impl Host for Quiet {
            fn game_running(&mut self) -> bool {
                false
            }
            fn registry_quiet(&mut self) -> bool {
                true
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
        let c = Choices {
            remove: vec![game.join("dsound.dll")],
            ..Default::default()
        };
        assert!(execute(&s, &c, &mut Quiet, "x").fully_uninstalled);
    }
}
