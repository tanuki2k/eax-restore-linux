//! Changing a game's launcher settings: the DLL override an install adds
//! and an uninstall takes out, and the sound-log variables Tools → DSOAL
//! logging turns on and off. Ports of `_write_launcher_override`,
//! `revert_launcher_overrides` and the change half of
//! `src/dsoal-log-flow.sh`. The launcher must be closed first (it keeps
//! these files in memory and writes them back); that is the caller's,
//! through [`super::control`].

use super::options;
use super::target::{Held, Launcher, Target};
use std::path::{Path, PathBuf};

fn backup_once(file: &Path) {
    let mut bak = file.as_os_str().to_owned();
    bak.push(".eax-restore.bak");
    let bak = PathBuf::from(bak);
    if !bak.exists() {
        let _ = std::fs::copy(file, &bak).and_then(|_| {
            let meta = std::fs::metadata(file)?;
            std::fs::File::options()
                .write(true)
                .open(&bak)?
                .set_modified(meta.modified()?)
        });
    }
}

/// What writing the override came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Written {
    /// The launcher no longer has settings for the game.
    NoApp,
    /// The setting holds a tab or line break, which a manifest line can't
    /// record, so it was left alone.
    Unrecordable,
    /// Set by an earlier install: its manifest line, when one was found, is
    /// carried over (with the value from before that install).
    Already(Option<String>),
    /// Set now; the manifest line to record.
    Set(String),
    /// Couldn't be saved.
    Failed,
}

/// A manifest `LAUNCHER:` line's fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherRecord {
    pub launcher: String,
    pub file: PathBuf,
    pub id: String,
    pub old: String,
    pub new: String,
}

impl LauncherRecord {
    pub fn parse(line: &str) -> Option<Self> {
        let body = line.strip_prefix("LAUNCHER:")?;
        let mut f = body.split('\t');
        let mut next = || f.next().unwrap_or("").to_string();
        Some(LauncherRecord {
            launcher: next(),
            file: PathBuf::from(next()),
            id: next(),
            old: next(),
            new: next(),
        })
    }

    pub fn to_line(&self) -> String {
        format!(
            "LAUNCHER:{}\t{}\t{}\t{}\t{}",
            self.launcher,
            self.file.display(),
            self.id,
            self.old,
            self.new
        )
    }
}

/// A record for an override the launcher holds but no manifest line covers:
/// an install that found it already set records nothing, so a record lost
/// once would leave it behind for good.
pub fn unrecorded_override(t: &Target, dll: &str) -> Option<LauncherRecord> {
    if t.get() == Held::NoApp {
        return None;
    }
    let new = current_override(t);
    let old = options::without_override(&new, dll, t.launcher == Launcher::Steam)?;
    Some(LauncherRecord {
        launcher: t.launcher.key().into(),
        file: t.file.clone(),
        id: t.id.clone(),
        old,
        new,
    })
}

/// The last install's launcher lines that none of this one's replaced and
/// whose setting is still in place: after another override method, a launcher
/// left open or a failed save, they're what lets uninstall put it back. The
/// script's `carry_launcher_lines`.
pub fn carried_over(previous: &[String], manifest: &[u8]) -> Vec<String> {
    let written = String::from_utf8_lossy(manifest);
    previous
        .iter()
        .filter(|line| {
            let Some(key) = record_key(line) else {
                return false;
            };
            !written.lines().any(|l| record_key(l) == Some(key)) && still_in_place(line)
        })
        .cloned()
        .collect()
}

/// What a launcher line is about: everything before its old and new values.
fn record_key(line: &str) -> Option<&str> {
    if !line.starts_with("LAUNCHER:") && !line.starts_with("LAUNCHERENV:") {
        return None;
    }
    let before_new = line.rsplit_once('\t')?.0;
    Some(before_new.rsplit_once('\t')?.0)
}

fn still_in_place(line: &str) -> bool {
    let target = |launcher: &str, file: &Path, id: &str| Target {
        launcher: Launcher::from_key(launcher).unwrap_or(Launcher::Heroic),
        file: file.to_path_buf(),
        id: id.to_string(),
    };
    if let Some(r) = LauncherRecord::parse(line) {
        let t = target(&r.launcher, &r.file, &r.id);
        r.file.is_file() && current_override(&t) == r.new
    } else if let Some(r) = LauncherEnvRecord::parse(line) {
        let t = target(&r.launcher, &r.file, &r.id);
        r.file.is_file() && t.env(&r.var) == Held::Set(r.new)
    } else {
        false
    }
}

/// The override as a record compares it: Steam's without the sound logs.
fn current_override(t: &Target) -> String {
    let current = t.get().manifest_text();
    match t.launcher {
        Launcher::Steam => options::without_log(&current),
        Launcher::Heroic | Launcher::Faugus | Launcher::Lutris | Launcher::Irori => current,
    }
}

/// Adds `<dll>=n,b` to the game's WINEDLLOVERRIDES in the launcher. Steam's
/// sound-log variables are set aside while the override is merged and put
/// back after it, since they aren't part of what the manifest records.
/// `previous` is the last install's `LAUNCHER:` lines; `game_dir` is where
/// a log with no file of its own goes. `env` is a variable that goes in
/// Steam's launch options with the override (the CPU thread limit), part of
/// the recorded value so uninstall puts the old options back; Heroic keeps
/// each variable apart, through [`write_env`].
pub fn write_override(
    t: &Target,
    dll: &str,
    env: Option<(&str, &str)>,
    previous: &[String],
    game_dir: &str,
) -> Written {
    let old_held = t.get();
    if old_held == Held::NoApp {
        return Written::NoApp;
    }
    let mut old = old_held.manifest_text();
    let mut logs = None;
    let new = match t.launcher {
        Launcher::Steam => {
            let v = |engine, kind| options::log_value(&old, engine, kind);
            let (dl, df, al, af) = (
                v("DSOAL", "LEVEL"),
                v("DSOAL", "FILE"),
                v("ALSOFT", "LEVEL"),
                v("ALSOFT", "FILE"),
            );
            if !dl.is_empty() || !al.is_empty() {
                old = options::without_log(&old);
                logs = Some((dl, df, al, af));
            }
            let base = if old == "__ABSENT__" {
                ""
            } else {
                old.as_str()
            };
            let new = options::with_override(base, dll);
            match env {
                Some((var, value)) => options::with_env(&new, var, value),
                None => new,
            }
        }
        Launcher::Heroic | Launcher::Irori | Launcher::Faugus | Launcher::Lutris => {
            let base = if old == "__ABSENT__" {
                ""
            } else {
                old.as_str()
            };
            options::merge_dll_override(base, dll)
        }
    };
    // A one-time copy before the first change; Heroic's file is
    // re-serialised, so it gets one too.
    backup_once(&t.file);

    if format!("{old}{new}").contains(['\t', '\n', '\r']) {
        return Written::Unrecordable;
    }
    if old == new {
        let carried = previous.iter().find(|line| {
            LauncherRecord::parse(line).is_some_and(|r| {
                r.launcher == t.launcher.key() && r.file == t.file && r.id == t.id && r.new == new
            })
        });
        return Written::Already(carried.cloned());
    }
    let written = match logs {
        Some((dl, df, al, af)) => {
            let al = if al.is_empty() { "3".to_string() } else { al };
            let af = if af.is_empty() {
                options::alsoft_log_path_for_wine(game_dir)
            } else {
                af
            };
            options::with_sound_log(&new, &dl, &df, &al, &af)
        }
        None => new.clone(),
    };
    if t.set(Some(&written)).is_err() || t.get() != Held::Set(written.clone()) {
        return Written::Failed;
    }
    // On top of the last install's value, what was there before that one is
    // the original; recording ours would have uninstall "put it back".
    let first = previous
        .iter()
        .filter_map(|l| LauncherRecord::parse(l))
        .find(|r| {
            r.launcher == t.launcher.key() && r.file == t.file && r.id == t.id && r.new == old
        });
    if let Some(first) = first {
        old = first.old;
    }
    Written::Set(
        LauncherRecord {
            launcher: t.launcher.key().into(),
            file: t.file.clone(),
            id: t.id.clone(),
            old,
            new,
        }
        .to_line(),
    )
}

/// A manifest `LAUNCHERENV:` line's fields: a variable set beside a Heroic
/// override.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherEnvRecord {
    pub launcher: String,
    pub file: PathBuf,
    pub id: String,
    pub var: String,
    pub old: String,
    pub new: String,
}

impl LauncherEnvRecord {
    pub fn parse(line: &str) -> Option<Self> {
        let body = line.strip_prefix("LAUNCHERENV:")?;
        let mut f = body.split('\t');
        let mut next = || f.next().unwrap_or("").to_string();
        Some(LauncherEnvRecord {
            launcher: next(),
            file: PathBuf::from(next()),
            id: next(),
            var: next(),
            old: next(),
            new: next(),
        })
    }

    pub fn to_line(&self) -> String {
        format!(
            "LAUNCHERENV:{}\t{}\t{}\t{}\t{}\t{}",
            self.launcher,
            self.file.display(),
            self.id,
            self.var,
            self.old,
            self.new
        )
    }
}

/// Heroic only: sets `var` beside the override (the script's
/// `_write_launcher_env`). `previous` is the last install's launcher lines.
pub fn write_env(t: &Target, var: &str, value: &str, previous: &[String]) -> Written {
    let old = t.env(var);
    if old == Held::NoApp {
        return Written::NoApp;
    }
    let old = old.manifest_text();
    if old == value {
        let carried = previous.iter().find(|line| {
            LauncherEnvRecord::parse(line).is_some_and(|r| {
                r.launcher == t.launcher.key() && r.file == t.file && r.id == t.id && r.var == var
            })
        });
        return Written::Already(carried.cloned());
    }
    if old.contains(['\t', '\n', '\r']) {
        return Written::Unrecordable;
    }
    if t.set_env(var, Some(value)).is_err() || t.env(var) != Held::Set(value.to_string()) {
        return Written::Failed;
    }
    let old = previous
        .iter()
        .filter_map(|l| LauncherEnvRecord::parse(l))
        .find(|r| {
            r.launcher == t.launcher.key()
                && r.file == t.file
                && r.id == t.id
                && r.var == var
                && r.new == old
        })
        .map_or(old, |r| r.old);
    Written::Set(
        LauncherEnvRecord {
            launcher: t.launcher.key().into(),
            file: t.file.clone(),
            id: t.id.clone(),
            var: var.into(),
            old,
            new: value.into(),
        }
        .to_line(),
    )
}

/// Puts a recorded variable back, only where it still holds what the
/// install set.
pub fn revert_env(line: &str) -> Reverted {
    let Some(r) = LauncherEnvRecord::parse(line) else {
        return Reverted::NoFile;
    };
    if !r.file.is_file() {
        return Reverted::NoFile;
    }
    let t = Target {
        launcher: Launcher::from_key(&r.launcher).unwrap_or(Launcher::Heroic),
        file: r.file.clone(),
        id: r.id.clone(),
    };
    if t.env(&r.var) != Held::Set(r.new.clone()) {
        return Reverted::ChangedSince;
    }
    let target = (r.old != "__ABSENT__").then_some(r.old.as_str());
    if t.set_env(&r.var, target).is_err() {
        return Reverted::Failed;
    }
    Reverted::Restored
}

/// What putting one `LAUNCHER:` line back came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reverted {
    /// The launcher's file is gone; nothing to do.
    NoFile,
    /// The player changed the setting since; it is left alone.
    ChangedSince,
    /// Removed, or put back to what it was.
    Restored,
    /// Couldn't be written; the record stays.
    Failed,
}

const LOG_VARS: [&str; 4] = [
    "DSOAL_LOGLEVEL",
    "DSOAL_LOGFILE",
    "ALSOFT_LOGLEVEL",
    "ALSOFT_LOGFILE",
];

/// Puts a recorded override back, only where it still holds what the
/// install set. The sound-log variables don't count as a change since: with
/// the audio fix gone they're pointless, so they go too.
pub fn revert_override(line: &str) -> Reverted {
    let Some(r) = LauncherRecord::parse(line) else {
        return Reverted::NoFile;
    };
    if !r.file.is_file() {
        return Reverted::NoFile;
    }
    // An unknown launcher reads like Heroic, as in the script.
    let launcher = Launcher::from_key(&r.launcher).unwrap_or(Launcher::Heroic);
    let t = Target {
        launcher,
        file: r.file.clone(),
        id: r.id.clone(),
    };
    if current_override(&t) != r.new {
        return Reverted::ChangedSince;
    }
    if launcher != Launcher::Steam {
        for var in LOG_VARS {
            if let Held::Set(_) = t.env(var) {
                let _ = t.set_env(var, None);
            }
        }
    }
    let target = (r.old != "__ABSENT__").then_some(r.old.as_str());
    if t.set(target).is_err() {
        return Reverted::Failed;
    }
    // The one-time copy has served its purpose; left behind it would hold an
    // old launcher config for good.
    let mut bak = r.file.as_os_str().to_owned();
    bak.push(".eax-restore.bak");
    let _ = std::fs::remove_file(PathBuf::from(bak));
    Reverted::Restored
}

/// The sound logs as the launcher has them for the game.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LogState {
    pub dsoal_level: String,
    pub dsoal_file: String,
    pub alsoft_level: String,
    pub alsoft_file: String,
}

impl LogState {
    pub fn on(&self) -> bool {
        !self.dsoal_level.is_empty() || !self.alsoft_level.is_empty()
    }

    /// The level the logs are at: DSOAL's own when it is set, else OpenAL
    /// Soft's, which is always the basic one. None when both are off.
    pub fn level(&self) -> Option<LogLevel> {
        match self.dsoal_level.as_str() {
            "4" => Some(LogLevel::Full),
            "" if self.alsoft_level.is_empty() => None,
            _ => Some(LogLevel::Basic),
        }
    }

    /// Where the logs are written on this machine; a missing file name is
    /// the default one in the game folder.
    pub fn paths(&self, game_dir: &str) -> (String, String) {
        let or = |v: &str, d: &str| {
            if v.is_empty() {
                d.to_string()
            } else {
                v.to_string()
            }
        };
        (
            options::log_path_for_linux(&or(&self.dsoal_file, "dsoal.log"), game_dir),
            options::log_path_for_linux(&or(&self.alsoft_file, "openal.log"), game_dir),
        )
    }
}

pub fn log_state(t: &Target) -> LogState {
    match t.launcher {
        Launcher::Steam => {
            let opts = t.get().or_empty();
            let v = |e, k| options::log_value(&opts, e, k);
            LogState {
                dsoal_level: v("DSOAL", "LEVEL"),
                dsoal_file: v("DSOAL", "FILE"),
                alsoft_level: v("ALSOFT", "LEVEL"),
                alsoft_file: v("ALSOFT", "FILE"),
            }
        }
        Launcher::Heroic | Launcher::Faugus | Launcher::Lutris | Launcher::Irori => {
            let v = |var| t.env(var).or_empty();
            LogState {
                dsoal_level: v("DSOAL_LOGLEVEL"),
                dsoal_file: v("DSOAL_LOGFILE"),
                alsoft_level: v("ALSOFT_LOGLEVEL"),
                alsoft_file: v("ALSOFT_LOGFILE"),
            }
        }
    }
}

/// Puts back a sound log read with [`log_state`], after something else took
/// it out. False when it didn't save.
pub fn restore_log(t: &Target, log: &LogState) -> bool {
    let values = [
        &log.dsoal_level,
        &log.dsoal_file,
        &log.alsoft_level,
        &log.alsoft_file,
    ];
    let saved = match t.launcher {
        Launcher::Steam => {
            let opts = t.get().or_empty();
            let new = if log.alsoft_level.is_empty() {
                options::with_dsoal_log(&opts, &log.dsoal_level, &log.dsoal_file)
            } else {
                options::with_sound_log(
                    &opts,
                    &log.dsoal_level,
                    &log.dsoal_file,
                    &log.alsoft_level,
                    &log.alsoft_file,
                )
            };
            t.set(Some(&new)).is_ok()
        }
        Launcher::Heroic | Launcher::Faugus | Launcher::Lutris | Launcher::Irori => LOG_VARS
            .iter()
            .zip(values)
            .filter(|(_, v)| !v.is_empty())
            .all(|(var, v)| t.set_env(var, Some(v)).is_ok()),
    };
    saved && log_state(t) == *log
}

/// The log files an install's launcher settings write into the game folder.
pub const LOG_FILES: [&str; 2] = ["dsoal.log", "openal.log"];

/// The sound logs sitting in the game folder, with their sizes. Only the two
/// default names count: a log the player pointed elsewhere isn't ours to delete.
pub fn log_files(game_dir: &Path) -> Vec<(PathBuf, u64)> {
    LOG_FILES
        .iter()
        .filter_map(|name| {
            let path = game_dir.join(name);
            let meta = std::fs::symlink_metadata(&path).ok()?;
            meta.is_file().then_some((path, meta.len()))
        })
        .collect()
}

/// What deleting the sound logs did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LogsRemoved {
    pub files: usize,
    pub bytes: u64,
    pub failed: usize,
}

/// Deletes the sound logs in the game folder. Safe while a game runs: the
/// game keeps writing to the unlinked file until it closes.
pub fn remove_log_files(game_dir: &Path) -> LogsRemoved {
    let mut out = LogsRemoved::default();
    for (path, bytes) in log_files(game_dir) {
        if std::fs::remove_file(&path).is_ok() {
            out.files += 1;
            out.bytes += bytes;
        } else {
            out.failed += 1;
        }
    }
    out
}

/// How much DSOAL logs: 3 traces startup and the API calls, 4 adds every
/// EAX property call, which shows which EAX version a game uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Basic,
    Full,
}

impl LogLevel {
    pub fn dsoal_value(self) -> &'static str {
        match self {
            LogLevel::Basic => "3",
            LogLevel::Full => "4",
        }
    }
}

/// Turns the sound logs on (`Some`) or off (`None`). OpenAL Soft's log is
/// always set; DSOAL's only when `has_dsoal` (DSOAL is the game's dsound.dll).
/// Returns false when the change didn't save. Not recorded in the manifest,
/// so an uninstall looks in the launcher for the variables.
pub fn set_sound_log(t: &Target, game_dir: &str, has_dsoal: bool, level: Option<LogLevel>) -> bool {
    let dsoal_wine = options::dsoal_log_path_for_wine(game_dir);
    let alsoft_wine = options::alsoft_log_path_for_wine(game_dir);
    match t.launcher {
        Launcher::Steam => {
            // Read now, as the launcher may have saved changes as it quit.
            let opts = t.get().or_empty();
            let mut new = match level {
                Some(l) => options::with_sound_log(
                    &opts,
                    if has_dsoal { l.dsoal_value() } else { "" },
                    &dsoal_wine,
                    "3",
                    &alsoft_wine,
                ),
                None => options::without_log(&opts),
            };
            backup_once(&t.file);
            let mut expect = Held::Set(new.clone());
            // Empty options, or a bare %command% left over, mean none.
            let squeezed: String = new.chars().filter(|c| !c.is_whitespace()).collect();
            let delete = squeezed.is_empty() || squeezed == "%command%";
            if delete {
                new.clear();
                expect = Held::Absent;
            }
            t.set((!delete).then_some(new.as_str())).is_ok() && t.get() == expect
        }
        Launcher::Heroic | Launcher::Faugus | Launcher::Lutris | Launcher::Irori => match level {
            Some(l) => {
                let dsoal_ok = !has_dsoal
                    || (t.set_env("DSOAL_LOGLEVEL", Some(l.dsoal_value())).is_ok()
                        && t.set_env("DSOAL_LOGFILE", Some(&dsoal_wine)).is_ok());
                dsoal_ok
                    && t.set_env("ALSOFT_LOGLEVEL", Some("3")).is_ok()
                    && t.set_env("ALSOFT_LOGFILE", Some(&alsoft_wine)).is_ok()
                    && t.env("ALSOFT_LOGLEVEL") == Held::Set("3".into())
            }
            None => {
                let mut ok = true;
                for var in LOG_VARS {
                    if let Held::Set(_) = t.env(var) {
                        ok &= t.set_env(var, None).is_ok();
                    }
                }
                ok
            }
        },
    }
}

#[cfg(test)]
mod carry_tests {
    use super::*;

    /// A Heroic game whose override an earlier install set from nothing.
    fn after_an_install(value: &str) -> (tempfile::TempDir, Target, String) {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("1.json");
        std::fs::write(
            &file,
            format!(r#"{{"1":{{"enviromentOptions":[{{"key":"WINEDLLOVERRIDES","value":"{value}"}}]}}}}"#),
        )
        .unwrap();
        let t = Target {
            launcher: Launcher::Heroic,
            file,
            id: "1".into(),
        };
        let line = format!(
            "LAUNCHER:heroic\t{}\t1\t__ABSENT__\tdsound=n,b",
            t.file.display()
        );
        (tmp, t, line)
    }

    #[test]
    fn an_override_changed_on_top_of_the_last_one_records_the_first_original() {
        let (_tmp, t, last) = after_an_install("dsound=n,b");
        let Written::Set(line) = write_override(&t, "openal32", None, &[last], "/g") else {
            panic!("not written");
        };
        let r = LauncherRecord::parse(&line).unwrap();
        assert_eq!(
            (r.old.as_str(), r.new.as_str()),
            ("__ABSENT__", "dsound=n,b;openal32=n,b")
        );
    }

    #[test]
    fn a_record_still_in_the_launcher_is_carried_over_unless_written_again() {
        let (_tmp, _t, last) = after_an_install("dsound=n,b");
        let previous = [last.clone()];
        assert_eq!(carried_over(&previous, b"# header\n"), previous);
        let newer = format!("{last};openal32=n,b\n");
        assert!(carried_over(&previous, newer.as_bytes()).is_empty());
    }

    #[test]
    fn a_record_the_player_has_since_changed_is_dropped() {
        let (_tmp, _t, last) = after_an_install("mine=n");
        assert!(carried_over(&[last], b"").is_empty());
    }

    #[test]
    fn an_irori_override_creates_a_missing_game_settings_file() {
        let tmp = tempfile::tempdir().unwrap();
        let t = Target::irori(tmp.path(), "gog", "100").unwrap();

        let Written::Set(line) = write_override(&t, "dsound", None, &[], "/games/Test") else {
            panic!("override was not written");
        };
        assert_eq!(t.get(), Held::Set("dsound=n,b".into()));
        assert_eq!(
            std::fs::read_to_string(&t.file).unwrap(),
            "{\n  \"iroriDllOverrides\": [\n    {\n      \"dll\": \"dsound\",\n      \"mode\": \"n,b\"\n    }\n  ]\n}"
        );
        assert_eq!(LauncherRecord::parse(&line).unwrap().old, "__ABSENT__");
    }
}

#[cfg(test)]
mod log_tests {
    use super::*;

    fn state(dsoal: &str, alsoft: &str) -> LogState {
        LogState {
            dsoal_level: dsoal.into(),
            alsoft_level: alsoft.into(),
            ..LogState::default()
        }
    }

    #[test]
    fn the_level_is_dsoals_when_it_is_set_and_basic_for_openal_soft_alone() {
        assert_eq!(state("4", "3").level(), Some(LogLevel::Full));
        assert_eq!(state("3", "3").level(), Some(LogLevel::Basic));
        assert_eq!(state("", "3").level(), Some(LogLevel::Basic));
        assert_eq!(state("", "").level(), None);
    }

    #[test]
    fn only_the_two_default_logs_in_the_game_folder_are_found_and_deleted() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        assert!(log_files(dir).is_empty());
        std::fs::write(dir.join("dsoal.log"), vec![0u8; 100]).unwrap();
        std::fs::write(dir.join("openal.log"), vec![0u8; 50]).unwrap();
        std::fs::write(dir.join("savegame.log"), "keep").unwrap();
        let sizes: Vec<u64> = log_files(dir).iter().map(|(_, n)| *n).collect();
        assert_eq!(sizes, [100, 50]);

        let done = remove_log_files(dir);
        assert_eq!(
            done,
            LogsRemoved {
                files: 2,
                bytes: 150,
                failed: 0
            }
        );
        assert!(dir.join("savegame.log").exists());
        assert!(log_files(dir).is_empty());
        assert_eq!(remove_log_files(dir), LogsRemoved::default());
    }

    #[test]
    fn a_link_named_like_a_log_is_left_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let real = tmp.path().join("real.txt");
        std::fs::write(&real, "precious").unwrap();
        std::os::unix::fs::symlink(&real, tmp.path().join("dsoal.log")).unwrap();
        assert!(log_files(tmp.path()).is_empty());
        assert_eq!(remove_log_files(tmp.path()), LogsRemoved::default());
        assert!(real.exists());
    }
}

#[cfg(test)]
mod faugus_lutris_tests {
    use super::*;

    /// Installs, then uninstalls through the manifest line, and the file is
    /// back as it was.
    fn round_trip(t: &Target, first: &str, expect_held: &str) {
        let before = std::fs::read_to_string(&t.file).unwrap();
        let Written::Set(line) = write_override(t, "dsound", None, &[], "/g") else {
            panic!("the override wasn't written");
        };
        assert_eq!(t.get(), Held::Set(expect_held.into()));
        assert!(line.starts_with(&format!("LAUNCHER:{first}\t")));
        assert_eq!(revert_override(&line), Reverted::Restored);
        assert_eq!(std::fs::read_to_string(&t.file).unwrap(), before);
    }

    #[test]
    fn faugus_keeps_the_players_lines_through_install_and_uninstall() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("games.json");
        std::fs::write(
            &f,
            "[\n    {\n        \"gameid\": \"a\",\n        \"launch_arguments\": \"WINE_X=1\"\n    }\n]",
        )
        .unwrap();
        let t = Target::faugus(&f, "a").unwrap();
        round_trip(&t, "faugus", "dsound=n,b");
    }

    #[test]
    fn lutris_adds_to_the_players_table_and_takes_only_ours_out() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("g-1.yml");
        std::fs::write(
            &f,
            "game:\n  exe: x\nwine:\n  overrides:\n    d3d9: n\n  version: v\n",
        )
        .unwrap();
        let t = Target::lutris(&f).unwrap();
        round_trip(&t, "lutris", "d3d9=n;dsound=n,b");
    }
}
