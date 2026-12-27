//! What the engine may touch on disk, and how it replaces a file: the name
//! and content checks that stand between a manifest and a delete, the
//! backups an install leaves, and the temp-file swap every write goes
//! through. Ports of the helpers in `src/common.sh`, checked against them by
//! `tests/manifest_oracle.rs`.

use anyhow::{bail, Context, Result};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// What follows the last `/`, as the script's `${1##*/}`: nothing for a
/// path that ends in one.
fn file_name(path: &Path) -> &[u8] {
    let bytes = path.as_os_str().as_bytes();
    bytes.rsplit(|&b| b == b'/').next().unwrap_or(bytes)
}

/// Wine puts a placeholder with the real DLL's name in system32/syswow64 for
/// each of its own builtin implementations, so apps that check "does this
/// file exist" still start. They are real PE files with no code, and Wine
/// marks every one with "Wine builtin DLL" or "Wine placeholder DLL". True
/// only for a file that exists, isn't empty and doesn't carry that mark.
pub fn is_genuine_dll(path: &Path) -> bool {
    match std::fs::read(path) {
        Ok(data) => {
            !data.is_empty()
                && !contains(&data, b"Wine builtin DLL")
                && !contains(&data, b"Wine placeholder DLL")
        }
        Err(_) => false,
    }
}

/// Tells kcat's OpenAL Soft from Creative's OpenAL32.dll by content, since
/// the file name is the same: OpenAL Soft carries its own name and its
/// `ALSOFT_` environment variable prefix; Creative's router names neither.
pub fn is_openal_soft_dll(path: &Path) -> bool {
    std::fs::read(path).is_ok_and(|data| {
        !data.is_empty() && (contains(&data, b"OpenAL Soft") || contains(&data, b"ALSOFT_"))
    })
}

/// True when the file's name is one the install deploys. Uninstall only
/// deletes manifest entries that pass, whatever else a manifest says.
pub fn file_is_ours(path: &Path) -> bool {
    let name = file_name(path);
    [
        b"dsound.dll".as_slice(),
        b"dsound.vxd",
        b"dsoal-aldrv.dll",
        b"openal32.dll",
        b"eax.dll",
        b"eaxunified.dll",
    ]
    .iter()
    .any(|n| name.eq_ignore_ascii_case(n))
        // The one the script writes itself, always in this spelling.
        || name == b"alsoft.ini"
}

/// True when the manifest line names the folder 0.28.x copied the HRTF
/// profiles into (`<game>/OpenAL`, or `<game>/OpenAL/HRTF` when OpenAL was
/// already there). Only the name: the caller still checks the path is inside
/// the game's install and is a real folder.
pub fn is_legacy_hrtf_dir(path: &[u8]) -> bool {
    path.ends_with(b"/OpenAL") || path.ends_with(b"/OpenAL/HRTF")
}

fn only_hrtf_data(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().all(|entry| {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            return false;
        };
        if kind.is_dir() {
            return only_hrtf_data(&path);
        }
        let name = entry.file_name().as_bytes().to_ascii_lowercase();
        kind.is_file()
            && [b".mhr".as_slice(), b".txt", b".json", b".ini"]
                .iter()
                .any(|e| name.ends_with(e))
    })
}

/// Removes the 0.28.x HRTF folder only when it holds nothing but what the
/// install put in it: HRTF data sets (.mhr) and the small .txt/.json/.ini
/// files that come with them. Anything else (a mod's own file, a symlink)
/// leaves the folder as it is. True when the folder is gone.
pub fn remove_legacy_hrtf_dir(dir: &Path) -> bool {
    if dir.is_symlink() || !dir.is_dir() || !only_hrtf_data(dir) {
        return false;
    }
    let _ = std::fs::remove_dir_all(dir);
    dir.symlink_metadata().is_err()
}

/// True when the path is inside the game's install or inside a Wine prefix's
/// C: drive, the only places an install deploys to. A name check alone would
/// let a copied or edited manifest point at another game's dsound.dll.
pub fn path_in_scope(path: &[u8], install_root: &[u8]) -> bool {
    path.strip_prefix(install_root)
        .is_some_and(|rest| rest.starts_with(b"/"))
        || contains(path, b"/drive_c/")
}

/// True when a regular file with one of the deployed names has the content
/// of what the install puts there: DSOAL's dsound.dll, OpenAL Soft's DLLs,
/// the empty eax dummies, the alsoft.ini it generates. The scan used when
/// there's no manifest relies on this, so a game's own file of the same name
/// is left alone.
pub fn looks_like_our_file(path: &Path) -> bool {
    looks_like_our_file_as(path, file_name(path))
}

/// [`looks_like_our_file`] judged by another name: a backup by the name it
/// was made from.
fn looks_like_our_file_as(path: &Path, name: &[u8]) -> bool {
    let Ok(meta) = path.symlink_metadata() else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    let name = name.to_ascii_lowercase();
    let has = |needle: &[u8]| std::fs::read(path).is_ok_and(|d| contains(&d, needle));
    match name.as_slice() {
        b"dsound.dll" => has(b"DSOAL"),
        b"dsoal-aldrv.dll" | b"openal32.dll" => is_openal_soft_dll(path),
        // Empty dummies; older releases made dsound.vxd the same way.
        b"eax.dll" | b"eaxunified.dll" | b"dsound.vxd" => meta.len() == 0,
        b"alsoft.ini" => has(b"Auto-generated by EAX Restore Script"),
        _ => false,
    }
}

/// `<digit>…_<digit>…`: the tail of a `.bak.YYYYmmdd_HHMMSS` backup name.
fn is_stamp(tail: &[u8]) -> bool {
    tail.first().is_some_and(u8::is_ascii_digit)
        && tail[1..]
            .windows(2)
            .any(|w| w[0] == b'_' && w[1].is_ascii_digit())
}

/// The timestamped backups an install made of `path`
/// (`<path>.bak.YYYYmmdd_HHMMSS`), oldest first by the timestamp in the name:
/// file dates don't say which came first, and other files that merely start
/// with ".bak" aren't ours.
pub fn backups(path: &Path) -> Vec<PathBuf> {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return Vec::new();
    };
    let prefix = [name.as_bytes(), b".bak."].concat();
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            e.file_name()
                .as_bytes()
                .strip_prefix(prefix.as_slice())
                .is_some_and(is_stamp)
        })
        .map(|e| e.path())
        // A link to nothing isn't a backup of anything.
        .filter(|p| p.exists())
        .collect();
    found.sort();
    found
}

/// The backup to put back: the newest of [`backups`] that isn't the
/// install's own output, so a game update a reinstall backed up wins over
/// the older file. When all look like ours, the oldest.
pub fn original_backup(target: &Path) -> Option<PathBuf> {
    let found = backups(target);
    let name = file_name(target);
    found
        .iter()
        .rev()
        .find(|b| !looks_like_our_file_as(b, name))
        .or(found.first())
        .cloned()
}

/// Removes the backups of `target` that hold the install's own output.
pub fn remove_our_backups(target: &Path) {
    for b in backups(target) {
        if looks_like_our_file_as(&b, file_name(target)) {
            let _ = std::fs::remove_file(b);
        }
    }
}

/// True when nothing is left in a config file but blank lines, [section]
/// headers and braces.
pub fn config_file_is_bare(path: &Path) -> bool {
    if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return false;
    }
    std::fs::read(path).is_ok_and(|data| {
        String::from_utf8_lossy(&data).lines().all(|l| {
            let l = l.trim();
            matches!(l, "" | "{" | "}")
                || l.strip_prefix('[')
                    .and_then(|r| r.strip_suffix(']'))
                    .is_some_and(|name| !name.contains(']'))
        })
    })
}

/// The path if it exists, otherwise a same-named file in that folder that
/// differs only by case (DSOUND.DLL for dsound.dll). Linux filesystems are
/// case-sensitive, so an exact-name check alone would put a second
/// dsound.dll beside a game's own DSOUND.DLL instead of backing it up.
pub fn find_existing_variant(path: &Path) -> Option<PathBuf> {
    if path.symlink_metadata().is_ok() {
        return Some(path.to_path_buf());
    }
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    let dir = path.parent()?;
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .find(|e| e.file_name().to_string_lossy().to_lowercase() == name)
        .map(|e| e.path())
}

static TEMP_COUNTER: AtomicU32 = AtomicU32::new(0);

/// A new, empty file beside `target`, so the rename that swaps it in stays
/// on one filesystem.
pub fn temp_beside(target: &Path) -> Result<(PathBuf, std::fs::File)> {
    let dir = target
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    for _ in 0..16 {
        let name = format!(
            ".eax-restore-cfg.{}-{nanos}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let path = dir.join(name);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => return Ok((path, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e).with_context(|| format!("can't write in {}", dir.display())),
        }
    }
    bail!("can't make a temporary file in {}", dir.display())
}

/// Replaces the target with the temp file written next to it, keeping the
/// target's permissions. A target that is a symlink (a dotfile-managed
/// config, say) is written through, so the link stays a link.
pub fn swap_in(temp: &Path, target: &Path) -> Result<()> {
    let target = if target.is_symlink() {
        std::fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf())
    } else {
        target.to_path_buf()
    };
    if let Ok(meta) = std::fs::metadata(&target) {
        if meta.is_file() {
            let _ = std::fs::set_permissions(temp, meta.permissions());
        }
    }
    std::fs::rename(temp, &target).with_context(|| format!("can't replace {}", target.display()))
}

/// Writes `data` to `target` through a temp file beside it, so a failure
/// never leaves a half-written file (and leaves no temp file either).
pub fn write_through_temp(target: &Path, data: &[u8]) -> Result<()> {
    let (temp, mut file) = temp_beside(target)?;
    let written = std::io::Write::write_all(&mut file, data)
        .with_context(|| format!("can't write {}", temp.display()))
        .and_then(|()| {
            drop(file);
            swap_in(&temp, target)
        });
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

/// The drive a folder is on, as `/proc/self/mounts` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mount {
    /// The filesystem: ext4, btrfs, ntfs3, or ntfs for ntfs-3g.
    pub fs: String,
    pub read_only: bool,
}

impl Mount {
    pub fn is_ntfs(&self) -> bool {
        self.fs.starts_with("ntfs")
    }
}

/// `target_fs_type` and the mount's options: the mount that holds `dir`.
pub fn mount_of(dir: &Path) -> Option<Mount> {
    let text = std::fs::read_to_string("/proc/self/mounts").ok()?;
    let dir = dir.canonicalize().ok()?;
    let mut m = mount_in(&text, &dir)?;
    // ntfs-3g (and exFAT through FUSE) shows up as plain fuseblk, so the
    // block device says what it really is.
    if m.fs == "fuseblk" {
        let source = text
            .lines()
            .find(|l| l.split(' ').nth(1).map(unescape).as_deref() == Some(&m.mount_point))
            .and_then(|l| l.split(' ').next())
            .unwrap_or_default()
            .to_string();
        let out = crate::host_env::command("lsblk")
            .args(["-no", "FSTYPE", &source])
            .stderr(std::process::Stdio::null())
            .output();
        if let Some(fs) = out.ok().and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .next()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
        }) {
            m.fs = fs;
        }
    }
    Some(Mount {
        fs: m.fs,
        read_only: m.read_only,
    })
}

struct Found {
    fs: String,
    read_only: bool,
    mount_point: String,
}

/// The longest mount point `dir` is under, from mounts-file text.
fn mount_in(text: &str, dir: &Path) -> Option<Found> {
    let mut best: Option<Found> = None;
    for line in text.lines() {
        let mut f = line.split(' ');
        let (Some(_), Some(at), Some(fs), Some(opts)) = (f.next(), f.next(), f.next(), f.next())
        else {
            continue;
        };
        let at = unescape(at);
        if !dir.starts_with(&at) {
            continue;
        }
        if best
            .as_ref()
            .is_some_and(|b| b.mount_point.len() > at.len())
        {
            continue;
        }
        best = Some(Found {
            fs: fs.to_string(),
            read_only: opts.split(',').any(|o| o == "ro"),
            mount_point: at,
        });
    }
    best
}

/// A mounts-file field, with its octal escapes (`\040` for a space) undone.
fn unescape(field: &str) -> String {
    let b = field.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\'
            && i + 3 < b.len()
            && b[i + 1..i + 4].iter().all(|c| (b'0'..=b'7').contains(c))
        {
            out.push((b[i + 1] - b'0') * 64 + (b[i + 2] - b'0') * 8 + (b[i + 3] - b'0'));
            i += 4;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `check_target_writable`'s probe: a file can be made and removed in `dir`.
pub fn writable(dir: &Path) -> bool {
    // Numbered too: checks run on several threads, and two sharing a name delete each other's file,
    // which then reads as a folder that can't be written.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let probe = dir.join(format!(
        ".eax-restore-write-test.{}.{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::File::create(&probe).is_ok() && std::fs::remove_file(&probe).is_ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_folder_s_mount_is_the_longest_one_it_is_under() {
        let text = "/dev/a / ext4 rw,relatime 0 0\n/dev/b /mnt/Win\\040Games ntfs3 ro,noatime 0 0\n/dev/c /mnt btrfs rw 0 0\n";
        let m = super::mount_in(text, std::path::Path::new("/mnt/Win Games/Steam")).unwrap();
        assert_eq!((m.fs.as_str(), m.read_only), ("ntfs3", true));
        let m = super::mount_in(text, std::path::Path::new("/mnt/other")).unwrap();
        assert_eq!((m.fs.as_str(), m.read_only), ("btrfs", false));
        let m = super::mount_in(text, std::path::Path::new("/home/me")).unwrap();
        assert_eq!(m.fs, "ext4");
    }

    #[test]
    fn checks_running_at_once_agree_a_folder_is_writable() {
        let tmp = tempfile::tempdir().unwrap();
        std::thread::scope(|s| {
            let threads: Vec<_> = (0..4)
                .map(|_| s.spawn(|| (0..500).all(|_| super::writable(tmp.path()))))
                .collect();
            assert!(threads.into_iter().all(|t| t.join().unwrap()));
        });
    }

    #[test]
    fn a_read_only_folder_is_not_writable() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        assert!(super::writable(tmp.path()));
        std::fs::set_permissions(tmp.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
        // root writes anywhere, so there's nothing to check then.
        if !super::writable(tmp.path()) {
            assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0);
        }
        std::fs::set_permissions(tmp.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    use super::*;

    #[test]
    fn the_backup_to_restore_is_the_newest_that_is_not_ours() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("dsound.dll");
        let put = |stamp: &str, text: &str| {
            let p = tmp.path().join(format!("dsound.dll.bak.{stamp}"));
            std::fs::write(&p, text).unwrap();
            p
        };
        let v1 = put("20230101_000000", "v1");
        let ours = put("20240101_000000", "DSOAL");
        assert_eq!(original_backup(&target), Some(v1.clone()));
        let v2 = put("20250101_000000", "v2");
        assert_eq!(original_backup(&target), Some(v2.clone()));
        remove_our_backups(&target);
        assert!(v1.exists() && v2.exists() && !ours.exists());
    }

    #[test]
    fn a_config_file_with_only_headers_is_bare() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("a.ini");
        std::fs::write(&f, "[Audio]\r\n\r\n{\n}\n").unwrap();
        assert!(config_file_is_bare(&f));
        std::fs::write(&f, "[Audio]\nUseEAX=1\n").unwrap();
        assert!(!config_file_is_bare(&f));
    }

    #[test]
    fn stamps() {
        assert!(is_stamp(b"20230101_000000"));
        assert!(is_stamp(b"1_2"));
        assert!(!is_stamp(b"old"));
        assert!(!is_stamp(b"2023"));
        assert!(!is_stamp(b"2023_x"));
        assert!(!is_stamp(b""));
    }

    #[test]
    fn scope_is_the_install_or_a_prefix_drive() {
        assert!(path_in_scope(b"/g/Game/sub/dsound.dll", b"/g/Game"));
        assert!(path_in_scope(b"/h/pfx/drive_c/windows/x.dll", b"/g/Game"));
        assert!(!path_in_scope(b"/g/Game2/dsound.dll", b"/g/Game"));
        assert!(!path_in_scope(b"/g/Game", b"/g/Game"));
    }

    #[test]
    fn a_failed_write_leaves_nothing_behind() {
        let tmp = tempfile::tempdir().unwrap();
        // A folder can't be replaced by a file.
        let target = tmp.path().join("dir");
        std::fs::create_dir(&target).unwrap();
        std::fs::write(target.join("keep"), b"x").unwrap();
        assert!(write_through_temp(&target, b"new").is_err());
        let left: Vec<_> = std::fs::read_dir(tmp.path()).unwrap().flatten().collect();
        assert_eq!(left.len(), 1);
    }
}
