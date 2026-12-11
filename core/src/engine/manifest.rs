//! The install manifest: `.eax-restore-manifest.txt` in the game's exe
//! folder, plain text with one line per change an install made. A deployed
//! file's absolute path, `VCRUN`, `REGISTRY:…`, `EAXUNIFIED`, `LAUNCHER:…`
//! or `CONFIG:…` (tab-separated); a companion app's `VCRUN` / `REGISTRY:…`
//! lines end in a tab and its AppID. New manifests start with [`HEADER`];
//! every reader skips `#` lines. After an uninstall the whole file is the
//! "# EAX Restore: uninstalled …" marker.
//!
//! Uninstall deletes what a manifest lists, and a manifest sits in a folder
//! anyone can write to, so [`read`] is the guard: a file line is only acted
//! on when it is absolute, has no `..`, has one of the deployed names and is
//! inside the game's install or a Wine prefix's C: drive.
//!
//! Lines are bytes, not text: a path isn't always UTF-8.

use super::config::{Format, Value};
use super::files;
use anyhow::{Context, Result};
use std::collections::HashSet;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

pub const FILE_NAME: &str = ".eax-restore-manifest.txt";
pub const HEADER: &str = "# EAX Restore manifest, format 2";
const UNINSTALLED: &[u8] = b"# EAX Restore: uninstalled";

pub fn path_in(game_dir: &Path) -> PathBuf {
    game_dir.join(FILE_NAME)
}

fn lines(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    // As the shell's `read` loop: a last line without a newline still counts.
    data.strip_suffix(b"\n")
        .unwrap_or(data)
        .split(|&b| b == b'\n')
        .filter(move |_| !data.is_empty())
}

/// True when the manifest is the marker an uninstall leaves behind, not a
/// record of what an install changed.
pub fn is_uninstalled(manifest: &Path) -> bool {
    std::fs::read(manifest).is_ok_and(|data| {
        let first = data.split(|&b| b == b'\n').next().unwrap_or(b"");
        first.starts_with(UNINSTALLED)
    })
}

/// True when the game folder holds a record of an install that is still there.
pub fn is_live(manifest: &Path) -> bool {
    std::fs::metadata(manifest).is_ok_and(|m| m.len() > 0) && !is_uninstalled(manifest)
}

/// The marker line; `when` is the UTC time as `2026-11-13T10:00:00Z`.
pub fn uninstalled_marker(when: &str) -> String {
    format!("# EAX Restore: uninstalled on {when}. Nothing left to remove.\n")
}

// ---- CONFIG lines ----------------------------------------------------------

/// One game setting an install changed:
/// `CONFIG:<audio|optional>\t<title>\t<path>\t<format>\t<section>\t<key>\t<old>\t<new>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigRecord {
    pub category: String,
    pub title: String,
    pub path: PathBuf,
    /// As written: a name this build doesn't know came from a newer one, and
    /// an empty one from a damaged line.
    pub format: String,
    pub section: String,
    pub key: String,
    /// The player's original value, `Absent` when the key wasn't there.
    pub old: Value,
    /// The value the install set.
    pub new: Value,
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

impl ConfigRecord {
    /// A missing field reads as empty, as it does in the script.
    pub fn parse(line: &[u8]) -> Option<Self> {
        let body = line.strip_prefix(b"CONFIG:")?;
        let mut f = body.split(|&b| b == b'\t');
        let mut next = || f.next().unwrap_or(b"");
        Some(ConfigRecord {
            category: text(next()),
            title: text(next()),
            path: PathBuf::from(OsStr::from_bytes(next())),
            format: text(next()),
            section: text(next()),
            key: text(next()),
            old: Value::from_bytes(next()),
            new: Value::from_bytes(next()),
        })
    }

    pub fn to_line(&self) -> Vec<u8> {
        let mut out = b"CONFIG:".to_vec();
        let fields: [&[u8]; 8] = [
            self.category.as_bytes(),
            self.title.as_bytes(),
            self.path.as_os_str().as_bytes(),
            self.format.as_bytes(),
            self.section.as_bytes(),
            self.key.as_bytes(),
            self.old.as_bytes(),
            self.new.as_bytes(),
        ];
        out.extend_from_slice(&fields.join(&b'\t'));
        out
    }

    /// The format, when this build can read it.
    pub fn known_format(&self) -> Option<Format> {
        self.format.parse().ok()
    }

    /// A format that is named but not one this build knows: the record can't
    /// be checked or put back, so it is kept in the manifest.
    pub fn format_unreadable(&self) -> bool {
        !self.format.is_empty() && self.known_format().is_none()
    }
}

/// The current name of a format: dev builds from before the formats were
/// renamed wrote the old names into the manifest. Delete this once no dev
/// install from before 0.29 is expected to still be around.
fn upgrade_format_name(name: &[u8]) -> &[u8] {
    match name {
        b"flat_ini" => b"ini",
        b"gas_cfg" => b"ini_braces",
        b"idtech_cfg" => b"set_commands",
        b"dark_cfg" | b"ltx" => b"key_value",
        b"brace_cfg" => b"braced_pairs",
        b"quoted_cfg" => b"quoted_pairs",
        b"byte_cfg" => b"binary_offset",
        b"lenstr_cfg" => b"binary_text",
        b"gadb" => b"binary_switches",
        b"wine_reg" => b"registry",
        other => other,
    }
}

/// A `CONFIG:` line with its format field in the current spelling; any other
/// line as it is. The lines kept and dropped by a revert are compared as
/// text, so both sides go through this.
pub fn upgrade_config_line(line: &[u8]) -> Vec<u8> {
    let mut fields: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
    if !line.starts_with(b"CONFIG:") || fields.len() < 4 {
        return line.to_vec();
    }
    fields[3] = upgrade_format_name(fields[3]);
    fields.join(&b'\t')
}

// ---- reading a manifest for an uninstall -----------------------------------

/// A Steam companion app's own prefix changes (DOOM 3's Resurrection of
/// Evil), recorded on lines tagged with its AppID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Companion {
    pub app_id: String,
    pub vcrun: Option<Vcrun>,
    pub registry_com: bool,
    /// The DLL the registry override names: `dsound` or `openal32`.
    pub registry_override: Option<String>,
}

/// What an install did about the VC++ runtime in a prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vcrun {
    /// Installed it.
    Installed,
    /// Found it there already and only added the DLL overrides.
    OverridesOnly,
}

/// What a manifest says an install changed, sorted for an uninstall.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recorded {
    /// Deployed files that are still there, in the manifest's order.
    pub files: Vec<PathBuf>,
    /// Lines with nothing left to act on (a file already gone, or a line
    /// refused below); dropped from the manifest so they can't keep it from
    /// ever reading as uninstalled.
    pub stale: Vec<Vec<u8>>,
    /// The refused lines among `stale`, for the "Skipped …" warning: not one
    /// of the files an install deploys, or outside the game and its prefix.
    pub refused: Vec<Vec<u8>>,
    /// Config files the install created (a file line some `CONFIG:` line
    /// changed), dealt with once their settings are back.
    pub created: Vec<PathBuf>,
    pub registry_com: bool,
    pub registry_override: Option<String>,
    pub vcrun: bool,
    pub vcrun_overrides: bool,
    pub eax_unified: bool,
    /// `CONFIG:` lines, format names upgraded.
    pub config: Vec<Vec<u8>>,
    pub launcher: Vec<Vec<u8>>,
    /// `LAUNCHERENV:` lines: a variable set beside a Heroic override.
    pub launcher_env: Vec<Vec<u8>>,
    pub companions: Vec<Companion>,
}

fn note_companion(companions: &mut Vec<Companion>, line: &[u8]) {
    let id = line.rsplit(|&b| b == b'\t').next().unwrap_or(b"");
    let what = line.split(|&b| b == b'\t').next().unwrap_or(b"");
    if id.is_empty() || !id.iter().all(u8::is_ascii_digit) {
        return;
    }
    if !matches!(
        what,
        b"VCRUN"
            | b"VCRUN:OVERRIDES"
            | b"REGISTRY:COM"
            | b"REGISTRY:OVERRIDE:dsound"
            | b"REGISTRY:OVERRIDE:openal32"
    ) {
        return;
    }
    let id = text(id);
    let at = companions
        .iter()
        .position(|c| c.app_id == id)
        .unwrap_or_else(|| {
            companions.push(Companion {
                app_id: id,
                vcrun: None,
                registry_com: false,
                registry_override: None,
            });
            companions.len() - 1
        });
    let c = &mut companions[at];
    match what {
        b"VCRUN" => c.vcrun = Some(Vcrun::Installed),
        b"VCRUN:OVERRIDES" => c.vcrun = Some(Vcrun::OverridesOnly),
        b"REGISTRY:COM" => c.registry_com = true,
        other => c.registry_override = Some(text(&other[b"REGISTRY:OVERRIDE:".len()..])),
    }
}

/// Reads a manifest's bytes. `install_root` is the game's install root
/// (`game_install_root`), not just the exe folder: a profile's extra exe
/// folders sit beside it.
pub fn read(data: &[u8], install_root: &Path) -> Recorded {
    let root = install_root.as_os_str().as_bytes();
    let mut r = Recorded::default();
    let mut seen: HashSet<&[u8]> = HashSet::new();
    let configured = config_paths(data);
    for line in lines(data) {
        if line.is_empty() || line.starts_with(b"#") {
            continue;
        }
        let tagged = line.contains(&b'\t');
        if tagged
            && (line.starts_with(b"VCRUN\t")
                || line.starts_with(b"VCRUN:OVERRIDES\t")
                || line.starts_with(b"REGISTRY:"))
        {
            note_companion(&mut r.companions, line);
            continue;
        }
        match line {
            b"REGISTRY:COM" => r.registry_com = true,
            // The bare form is from before the DLL name was appended, when
            // dsound was the only possible override.
            b"REGISTRY:OVERRIDE" | b"REGISTRY:OVERRIDE:dsound" => {
                r.registry_override = Some("dsound".into());
            }
            b"REGISTRY:OVERRIDE:openal32" => r.registry_override = Some("openal32".into()),
            b"VCRUN" => r.vcrun = true,
            b"VCRUN:OVERRIDES" => r.vcrun_overrides = true,
            b"EAXUNIFIED" => r.eax_unified = true,
            _ if line.starts_with(b"CONFIG:") => r.config.push(upgrade_config_line(line)),
            _ if line.starts_with(b"LAUNCHER:") => r.launcher.push(line.to_vec()),
            _ if line.starts_with(b"LAUNCHERENV:") => r.launcher_env.push(line.to_vec()),
            _ => {
                let entry = line.strip_suffix(b"\r").unwrap_or(line);
                let path = Path::new(OsStr::from_bytes(entry));
                // 0.28.x also recorded the folder it copied the HRTF profiles
                // to; it's taken back whole, but only a real folder.
                let legacy_dir = files::is_legacy_hrtf_dir(entry)
                    && !path.is_symlink()
                    && (path.is_dir() || !path.exists());
                let dotdot = [b"/", entry, b"/"].concat();
                let dotdot = dotdot.windows(4).any(|w| w == b"/../");
                if entry.starts_with(b"/")
                    && !dotdot
                    && !files::file_is_ours(path)
                    && files::path_in_scope(entry, root)
                    && configured.contains(entry)
                {
                    r.created.push(path.to_path_buf());
                } else if !entry.starts_with(b"/")
                    || dotdot
                    || !(legacy_dir || files::file_is_ours(path))
                    || !files::path_in_scope(entry, root)
                {
                    r.refused.push(entry.to_vec());
                    r.stale.push(entry.to_vec());
                } else if seen.insert(entry) {
                    if path.symlink_metadata().is_ok() {
                        r.files.push(path.to_path_buf());
                    } else {
                        r.stale.push(entry.to_vec());
                    }
                }
            }
        }
    }
    r
}

/// The files the manifest's `CONFIG:` lines changed. The install lists such
/// a file's own path only when it created it.
pub fn config_paths(data: &[u8]) -> HashSet<&[u8]> {
    lines(data)
        .filter(|l| l.starts_with(b"CONFIG:"))
        .filter_map(|l| l.split(|&b| b == b'\t').nth(2))
        .collect()
}

// ---- writing ---------------------------------------------------------------

fn replace(manifest: &Path, data: &[u8]) -> Result<()> {
    // The same temp name the script uses, so a run cut short by either
    // leaves the same thing behind.
    let mut tmp = manifest.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let done = std::fs::write(&tmp, data).and_then(|()| std::fs::rename(&tmp, manifest));
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done.with_context(|| format!("can't write {}", manifest.display()))
}

fn joined<'a>(kept: impl Iterator<Item = &'a [u8]>) -> Vec<u8> {
    let mut out = Vec::new();
    for line in kept {
        out.extend_from_slice(line);
        out.push(b'\n');
    }
    out
}

fn set_aside_path(manifest: &Path) -> PathBuf {
    let mut name = manifest.as_os_str().to_owned();
    name.push(".prev");
    PathBuf::from(name)
}

/// An install cut short (a closed terminal, a crash) never carried the last
/// manifest's records over: puts them back after what that run wrote, as the
/// script's `finish_run_state` does on its way out. It can't be left to the
/// way out here, so whatever next reads the install calls this first.
pub fn recover_set_aside(manifest: &Path) {
    let prev = set_aside_path(manifest);
    let Ok(mut file) = std::fs::File::open(&prev) else {
        return;
    };
    // Locked: its install is still running, here or in another program.
    if matches!(file.try_lock(), Err(std::fs::TryLockError::WouldBlock)) {
        return;
    }
    let mut old = Vec::new();
    if std::io::Read::read_to_end(&mut file, &mut old).is_err() {
        return;
    }
    let new = std::fs::read(manifest).unwrap_or_default();
    // Nothing to merge into a manifest that says it was uninstalled since.
    if !is_uninstalled(manifest) {
        let mut seen = std::collections::HashSet::new();
        let carried = old
            .split(|&b| b == b'\n')
            .filter(|l| !l.starts_with(b"#") || new.is_empty());
        let merged = joined(
            new.split(|&b| b == b'\n')
                .chain(carried)
                .filter(|l| !l.is_empty() && seen.insert(l.to_vec())),
        );
        // Kept for another go when it can't be written.
        if replace(manifest, &merged).is_err() {
            return;
        }
    }
    let _ = std::fs::remove_file(prev);
}

/// Locks the manifest [`start`] set aside for as long as the result lives,
/// so [`recover_set_aside`] leaves a running install's alone. A program that
/// ends, however it ends, lets go of it. The script takes the same lock.
pub fn hold(set_aside: &Path) -> Option<std::fs::File> {
    let file = std::fs::File::open(set_aside).ok()?;
    file.try_lock().ok()?;
    Some(file)
}

/// Starts a new manifest with the format header. With `keep_previous` the
/// old one is set aside first as `<manifest>.prev` (returned): an install
/// carries its records over only near the end, so a run that is cut short
/// can merge them back instead of losing them.
pub fn start(manifest: &Path, keep_previous: bool) -> Result<Option<PathBuf>> {
    let mut prev = None;
    // One still there is from a run that was cut short: copying over it
    // would lose its records for good.
    recover_set_aside(manifest);
    if keep_previous {
        let path = set_aside_path(manifest);
        // Still there: another install holds it, or it couldn't be merged.
        if path.exists() {
            anyhow::bail!("{} is still in use", path.display());
        }
        if is_live(manifest) {
            if let Err(e) = std::fs::copy(manifest, &path) {
                // A part of it mustn't be merged back by a later run.
                let _ = std::fs::remove_file(&path);
                return Err(e).with_context(|| format!("can't copy {}", manifest.display()));
            }
            prev = Some(path);
        }
    }
    std::fs::write(manifest, format!("{HEADER}\n"))
        .with_context(|| format!("can't write {}", manifest.display()))?;
    Ok(prev)
}

// ---- Build versions ---------------------------------------------------------

const DSOAL_LINE: &str = "# DSOAL: ";
const OPENAL_LINE: &str = "# OpenAL Soft: ";

/// The comment lines that record which builds an install put in. Every reader
/// skips `#` lines, so older versions read these manifests as before.
pub fn version_lines(engine: super::install::Engine, dsoal: &str, openal: &str) -> Vec<String> {
    let mut out = Vec::new();
    let clean = |v: &str| v.replace(['\n', '\r'], " ");
    if engine == super::install::Engine::Dsoal && !dsoal.is_empty() {
        out.push(format!("{DSOAL_LINE}{}", clean(dsoal)));
    }
    if !openal.is_empty() {
        out.push(format!("{OPENAL_LINE}{}", clean(openal)));
    }
    out
}

/// The DSOAL and OpenAL Soft versions a manifest records, if it does.
pub fn recorded_versions(manifest: &Path) -> (Option<String>, Option<String>) {
    let data = std::fs::read(manifest).unwrap_or_default();
    let mut found = (None, None);
    for line in lines(&data) {
        let line = String::from_utf8_lossy(line);
        if let Some(v) = line.strip_prefix(DSOAL_LINE) {
            found.0 = Some(v.trim().to_string()).filter(|v| !v.is_empty());
        } else if let Some(v) = line.strip_prefix(OPENAL_LINE) {
            found.1 = Some(v.trim().to_string()).filter(|v| !v.is_empty());
        }
    }
    found
}

/// Puts new build lines in place of the old ones, or right after the header
/// when there were none, and touches no other line. An update swaps the DLLs
/// without reinstalling, so the records of everything else must stay as they are.
pub fn set_versions(
    manifest: &Path,
    engine: super::install::Engine,
    dsoal: &str,
    openal: &str,
) -> Result<()> {
    let data =
        std::fs::read(manifest).with_context(|| format!("can't read {}", manifest.display()))?;
    let new = version_lines(engine, dsoal, openal);
    let old =
        |l: &[u8]| l.starts_with(DSOAL_LINE.as_bytes()) || l.starts_with(OPENAL_LINE.as_bytes());
    let mut kept = lines(&data).filter(|l| !old(l));
    let mut out: Vec<&[u8]> = kept.next().into_iter().collect();
    out.extend(new.iter().map(|l| l.as_bytes()));
    out.extend(kept);
    std::fs::write(manifest, joined(out.into_iter()))
        .with_context(|| format!("can't write {}", manifest.display()))
}

pub fn append(manifest: &Path, line: &[u8]) -> Result<()> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(manifest)
        .with_context(|| format!("can't write {}", manifest.display()))?;
    file.write_all(&[line, b"\n"].concat())
        .with_context(|| format!("can't write {}", manifest.display()))
}

/// Drops repeated lines, keeping the first of each: a reinstall carries the
/// last install's records over, and some are then written again.
pub fn dedupe(manifest: &Path) -> Result<()> {
    let Ok(data) = std::fs::read(manifest) else {
        return Ok(());
    };
    let mut seen = HashSet::new();
    let out = joined(lines(&data).filter(|l| seen.insert(*l)));
    replace(manifest, &out)
}

/// Takes out what a deleted prefix held, so an uninstall doesn't look for it:
/// the runtime and registry records, and any file or setting that was in there
/// and is now gone. A companion app's tagged lines name its own prefix, so they
/// stay.
pub fn forget_prefix(manifest: &Path, prefix: &Path) -> Result<()> {
    if !is_live(manifest) {
        return Ok(());
    }
    let data =
        std::fs::read(manifest).with_context(|| format!("can't read {}", manifest.display()))?;
    let gone = |bytes: &[u8]| {
        let path = Path::new(OsStr::from_bytes(bytes));
        path.starts_with(prefix) && path.symlink_metadata().is_err()
    };
    let out = joined(lines(&data).filter(|line| {
        if line.starts_with(b"VCRUN") || line.starts_with(b"REGISTRY:") {
            return line.contains(&b'\t');
        }
        if line.starts_with(b"CONFIG:") {
            return !line.split(|&b| b == b'\t').nth(2).is_some_and(gone);
        }
        !(line.starts_with(b"/") && gone(line.strip_suffix(b"\r").unwrap_or(line)))
    }));
    replace(manifest, &out)
}

/// Drops exactly these lines, for what an uninstall has dealt with.
pub fn forget(manifest: &Path, gone: &[Vec<u8>]) -> Result<()> {
    if gone.is_empty() {
        return Ok(());
    }
    let Ok(data) = std::fs::read(manifest) else {
        return Ok(());
    };
    let gone: HashSet<&[u8]> = gone.iter().flat_map(|g| g.split(|&b| b == b'\n')).collect();
    let out = joined(lines(&data).filter(|l| !gone.contains(l)));
    replace(manifest, &out)
}

#[cfg(test)]
mod tests {

    #[test]
    fn forgetting_a_deleted_prefix_keeps_only_what_is_still_there() {
        let tmp = tempfile::tempdir().unwrap();
        let m = tmp.path().join(FILE_NAME);
        let prefix = tmp.path().join("compatdata/7");
        let game = tmp.path().join("game");
        let kept = [
            HEADER.to_string(),
            format!("{}/dsound.dll", game.display()),
            format!(
                "CONFIG:audio\tEAX\t{}/a.ini\tini\ts\tk\t0\t1",
                game.display()
            ),
            "LAUNCHER:steam\t7".to_string(),
            "VCRUN\t9".to_string(),
        ];
        let dropped = [
            "VCRUN".to_string(),
            "VCRUN:OVERRIDES".to_string(),
            "REGISTRY:COM".to_string(),
            format!(
                "{}/pfx/drive_c/windows/syswow64/dsound.dll",
                prefix.display()
            ),
            format!(
                "CONFIG:audio\tEAX\t{}/pfx/user.reg\tregistry\ts\tk\t0\t1",
                prefix.display()
            ),
        ];
        let all: Vec<&str> = kept.iter().chain(&dropped).map(String::as_str).collect();
        std::fs::write(&m, all.join("\n") + "\n").unwrap();
        forget_prefix(&m, &prefix).unwrap();
        assert_eq!(std::fs::read_to_string(&m).unwrap(), kept.join("\n") + "\n");
    }

    #[test]
    fn the_builds_an_install_put_in_are_recorded_as_comments() {
        let tmp = tempfile::tempdir().unwrap();
        let m = tmp.path().join(FILE_NAME);
        use crate::engine::install::Engine;
        start(&m, false).unwrap();
        for l in version_lines(Engine::Dsoal, "r693", "1.25.2") {
            append(&m, l.as_bytes()).unwrap();
        }
        assert_eq!(
            std::fs::read_to_string(&m).unwrap(),
            format!("{HEADER}\n# DSOAL: r693\n# OpenAL Soft: 1.25.2\n")
        );
        assert_eq!(
            recorded_versions(&m),
            (Some("r693".into()), Some("1.25.2".into()))
        );
        // OpenAL Soft on its own records no DSOAL; an old manifest records neither.
        assert_eq!(
            version_lines(Engine::OpenAlSoft, "r693", "1.25.2"),
            ["# OpenAL Soft: 1.25.2"]
        );
        start(&m, false).unwrap();
        assert_eq!(recorded_versions(&m), (None, None));
    }

    #[test]
    fn setting_the_builds_changes_only_their_lines() {
        use crate::engine::install::Engine;
        let tmp = tempfile::tempdir().unwrap();
        let m = tmp.path().join(FILE_NAME);
        let rest = "/g/dsound.dll\nVCRUN\nLAUNCHER:steam\t7\n";
        // Replaced where they were, with everything around them as it was.
        std::fs::write(
            &m,
            format!("{HEADER}\n# DSOAL: r650\n# OpenAL Soft: 1.24.1\n{rest}"),
        )
        .unwrap();
        set_versions(&m, Engine::Dsoal, "r693", "1.25.2").unwrap();
        assert_eq!(
            std::fs::read_to_string(&m).unwrap(),
            format!("{HEADER}\n# DSOAL: r693\n# OpenAL Soft: 1.25.2\n{rest}")
        );
        // An install that never recorded them gets them after the header.
        std::fs::write(&m, format!("{HEADER}\n{rest}")).unwrap();
        set_versions(&m, Engine::Dsoal, "r693", "1.25.2").unwrap();
        assert_eq!(
            std::fs::read_to_string(&m).unwrap(),
            format!("{HEADER}\n# DSOAL: r693\n# OpenAL Soft: 1.25.2\n{rest}")
        );
    }

    use super::*;

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }

    fn s(path: &Path) -> String {
        path.display().to_string()
    }

    #[test]
    fn config_records_round_trip() {
        let line = b"CONFIG:audio\tEnable EAX\t/g/a.ini\tini\tAudio\tUseEAX\t__ABSENT__\t1";
        let r = ConfigRecord::parse(line).unwrap();
        assert_eq!(r.title, "Enable EAX");
        assert_eq!(r.path, Path::new("/g/a.ini"));
        assert_eq!(r.known_format(), Some(Format::Ini));
        assert_eq!(r.old, Value::Absent);
        assert_eq!(r.new, Value::text("1"));
        assert_eq!(r.to_line(), line);
        // An empty value at the end of the line is still a value.
        let r = ConfigRecord::parse(b"CONFIG:audio\tT\t/g/a\tini\t\tk\told\t").unwrap();
        assert_eq!(r.section, "");
        assert_eq!(r.new, Value::text(""));
        assert!(ConfigRecord::parse(b"LAUNCHER:steam").is_none());
    }

    #[test]
    fn a_format_from_a_newer_build_is_unreadable_and_a_missing_one_is_damage() {
        let newer = ConfigRecord::parse(b"CONFIG:a\tT\t/g/a\ttoml\ts\tk\t0\t1").unwrap();
        assert!(newer.format_unreadable());
        let damaged = ConfigRecord::parse(b"CONFIG:a\tT").unwrap();
        assert!(!damaged.format_unreadable());
        assert!(damaged.known_format().is_none());
    }

    #[test]
    fn old_format_names_are_upgraded_in_config_lines_only() {
        assert_eq!(
            upgrade_config_line(b"CONFIG:a\tT\t/g/a\tgadb\t\tk\t0\t1"),
            b"CONFIG:a\tT\t/g/a\tbinary_switches\t\tk\t0\t1"
        );
        let launcher = b"LAUNCHER:a\tb\tc\tgadb\te";
        assert_eq!(upgrade_config_line(launcher), launcher);
        assert_eq!(upgrade_config_line(b"CONFIG:a\tT"), b"CONFIG:a\tT");
    }

    #[test]
    fn read_sorts_every_kind_of_line() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("lib/Game");
        let pfx = tmp.path().join("pfx/drive_c/windows/system32");
        touch(&game.join("dsound.dll"));
        touch(&game.join("alsoft.ini"));
        touch(&pfx.join("OpenAL32.dll"));
        let text = format!(
            "{HEADER}\n{g}/dsound.dll\n{g}/dsound.dll\n{g}/dsoal-aldrv.dll\n{p}/OpenAL32.dll\r\n\n\
             {g}/alsoft.ini\nVCRUN\nVCRUN:OVERRIDES\nEAXUNIFIED\nREGISTRY:COM\nREGISTRY:OVERRIDE:openal32\n\
             VCRUN\t9070\nREGISTRY:COM\t9070\nREGISTRY:OVERRIDE:dsound\t9070\nVCRUN:OVERRIDES\t9071\n\
             REGISTRY:COM\tnot-an-id\nREGISTRY:BOGUS\t9072\n\
             CONFIG:audio\tT\t{g}/a.cfg\tdark_cfg\t\tk\t__ABSENT__\t__TRUE__\nLAUNCHER:steam\tf\t1\ta\tb",
            g = s(&game),
            p = s(&pfx)
        );
        let r = read(text.as_bytes(), &game);
        assert_eq!(
            r.files,
            vec![
                game.join("dsound.dll"),
                pfx.join("OpenAL32.dll"),
                game.join("alsoft.ini")
            ]
        );
        // Already gone: dropped, but nothing to warn about.
        assert_eq!(
            r.stale,
            vec![format!("{}/dsoal-aldrv.dll", s(&game)).into_bytes()]
        );
        assert!(r.refused.is_empty());
        assert!(r.vcrun && r.vcrun_overrides && r.eax_unified && r.registry_com);
        assert_eq!(r.registry_override.as_deref(), Some("openal32"));
        assert_eq!(
            r.companions,
            vec![
                Companion {
                    app_id: "9070".into(),
                    vcrun: Some(Vcrun::Installed),
                    registry_com: true,
                    registry_override: Some("dsound".into()),
                },
                Companion {
                    app_id: "9071".into(),
                    vcrun: Some(Vcrun::OverridesOnly),
                    registry_com: false,
                    registry_override: None,
                },
            ]
        );
        assert_eq!(r.config.len(), 1);
        assert!(r.config[0].windows(9).any(|w| w == b"key_value"));
        assert_eq!(r.launcher, vec![b"LAUNCHER:steam\tf\t1\ta\tb".to_vec()]);
    }

    /// The cases tests/integration/roundtrip.bats forges, and their relatives.
    #[test]
    fn read_refuses_what_an_install_never_deploys() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("lib/Game");
        let other = tmp.path().join("lib/OtherGame");
        let precious = tmp.path().join("precious");
        touch(&game.join("dsound.dll"));
        touch(&game.join("game.exe"));
        touch(&other.join("dsound.dll"));
        touch(&precious.join("note.txt"));
        touch(&tmp.path().join("lib/Game2/dsound.dll"));
        let forged = [
            // A folder of the player's own.
            s(&precious),
            // A script-named file in another game.
            s(&other.join("dsound.dll")),
            // The game's own file.
            s(&game.join("game.exe")),
            // Out of the game folder by way of "..".
            format!("{}/../OtherGame/dsound.dll", s(&game)),
            // A folder whose name only starts like the game's.
            s(&tmp.path().join("lib/Game2/dsound.dll")),
            // Not absolute.
            "dsound.dll".to_string(),
            "REGISTRY:SOMETHING".to_string(),
        ];
        let text = format!("{}\n{}\n", s(&game.join("dsound.dll")), forged.join("\n"));
        let r = read(text.as_bytes(), &game);
        assert_eq!(r.files, vec![game.join("dsound.dll")]);
        let refused: Vec<String> = r.refused.iter().map(|l| text_of(l)).collect();
        assert_eq!(refused, forged);
        assert_eq!(r.stale, r.refused);
    }

    fn text_of(line: &[u8]) -> String {
        String::from_utf8_lossy(line).into_owned()
    }

    #[test]
    fn the_legacy_hrtf_folder_counts_only_as_a_real_folder_in_the_game() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        std::fs::create_dir_all(game.join("OpenAL/HRTF")).unwrap();
        let elsewhere = tmp.path().join("Else/OpenAL");
        std::fs::create_dir_all(&elsewhere).unwrap();
        // A file, and a link, with the folder's name.
        touch(&game.join("sub/OpenAL"));
        std::fs::create_dir_all(game.join("link")).unwrap();
        std::os::unix::fs::symlink(&elsewhere, game.join("link/OpenAL")).unwrap();
        let text = format!(
            "{g}/OpenAL\n{g}/OpenAL/HRTF\n{e}\n{g}/sub/OpenAL\n{g}/link/OpenAL\n{g}/gone/OpenAL\n",
            g = s(&game),
            e = s(&elsewhere)
        );
        let r = read(text.as_bytes(), &game);
        assert_eq!(r.files, vec![game.join("OpenAL"), game.join("OpenAL/HRTF")]);
        assert_eq!(r.refused.len(), 3);
        // Recorded, in scope, and no longer there.
        assert_eq!(r.stale.len(), 4);
    }

    #[test]
    fn start_sets_the_old_manifest_aside_only_when_asked_and_live() {
        let tmp = tempfile::tempdir().unwrap();
        let m = tmp.path().join(FILE_NAME);
        assert_eq!(start(&m, true).unwrap(), None);
        assert_eq!(std::fs::read_to_string(&m).unwrap(), format!("{HEADER}\n"));
        append(&m, b"/g/dsound.dll").unwrap();
        assert!(is_live(&m));
        assert_eq!(start(&m, false).unwrap(), None);
        append(&m, b"VCRUN").unwrap();
        let prev = start(&m, true).unwrap().unwrap();
        assert_eq!(
            std::fs::read_to_string(prev).unwrap(),
            format!("{HEADER}\nVCRUN\n")
        );
        std::fs::write(&m, uninstalled_marker("2026-11-13T00:00:00Z")).unwrap();
        assert!(is_uninstalled(&m) && !is_live(&m));
        assert_eq!(start(&m, true).unwrap(), None);
    }
}

#[cfg(test)]
mod set_aside_tests {
    use super::*;

    #[test]
    fn what_a_cut_short_install_set_aside_is_merged_back() {
        let tmp = tempfile::tempdir().unwrap();
        let m = path_in(tmp.path());
        let prev = tmp.path().join(".eax-restore-manifest.txt.prev");
        // As `start` and the first copy leave it, with the old one beside it.
        std::fs::write(&m, format!("{HEADER}\n/g/dsound.dll\n")).unwrap();
        std::fs::write(
            &prev,
            format!("{HEADER}\n/g/dsound.dll\nLAUNCHER:x\nCONFIG:y\n"),
        )
        .unwrap();
        recover_set_aside(&m);
        assert_eq!(
            std::fs::read_to_string(&m).unwrap(),
            format!("{HEADER}\n/g/dsound.dll\nLAUNCHER:x\nCONFIG:y\n")
        );
        assert!(!prev.exists());
    }

    #[test]
    fn a_running_installs_set_aside_is_left_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let m = path_in(tmp.path());
        std::fs::write(&m, format!("{HEADER}\nCONFIG:old\n")).unwrap();
        let prev = start(&m, true).unwrap().unwrap();
        let running = hold(&prev);
        recover_set_aside(&m);
        assert!(prev.exists());
        assert!(!std::fs::read_to_string(&m).unwrap().contains("CONFIG:old"));
        // Over, however it ended: now it's there to be recovered.
        drop(running);
        recover_set_aside(&m);
        assert!(!prev.exists());
        assert!(std::fs::read_to_string(&m).unwrap().contains("CONFIG:old"));
    }

    #[test]
    fn nothing_set_aside_leaves_the_manifest_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let m = path_in(tmp.path());
        recover_set_aside(&m);
        assert!(!m.exists());
    }

    #[test]
    fn a_next_install_does_not_write_over_what_was_set_aside() {
        let tmp = tempfile::tempdir().unwrap();
        let m = path_in(tmp.path());
        std::fs::write(&m, format!("{HEADER}\nCONFIG:old\n")).unwrap();
        start(&m, true).unwrap();
        // Cut short here, then installed again.
        start(&m, true).unwrap();
        recover_set_aside(&m);
        assert!(std::fs::read_to_string(&m).unwrap().contains("CONFIG:old"));
    }

    #[test]
    fn a_record_that_cannot_be_copied_aside_is_left_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let m = tmp.path().join("manifest");
        std::fs::write(&m, "LAUNCHER:original\n").unwrap();
        // Something in the way of the copy.
        std::fs::create_dir(set_aside_path(&m)).unwrap();
        assert!(start(&m, true).is_err());
        assert_eq!(std::fs::read_to_string(&m).unwrap(), "LAUNCHER:original\n");
    }
}
