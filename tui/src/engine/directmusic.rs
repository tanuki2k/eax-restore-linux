//! Microsoft's DirectMusic in the prefix, for a game whose profile lists the
//! `directmusic` tweak (its menu and level music play through it, and Wine's
//! own DirectMusic doesn't). The parts come from winetricks and stay put on
//! an uninstall, as winetricks has no way to take them out.
//!
//! The list leaves out winetricks' own `dsound`: that is Microsoft's
//! DirectSound, which the audio fix replaces, so installing it would only
//! be undone (or undo the fix, if it went in second).

use super::files::is_genuine_dll;
use super::wine::Prefix;
use std::path::Path;

pub const PARTS: [&str; 10] = [
    "dmband", "dmcompos", "dmime", "dmloader", "dmscript", "dmstyle", "dmsynth", "dmusic",
    "dmusic32", "dswave",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Installed,
    AlreadyThere,
    Failed,
}

/// A real dmusic.dll is in the prefix: Wine's own is a stub, with its mark in it.
pub fn installed(prefix: &Path) -> bool {
    ["syswow64", "system32"]
        .iter()
        .any(|d| is_genuine_dll(&prefix.join("drive_c/windows").join(d).join("dmusic.dll")))
}

pub fn install(p: &Prefix) -> Outcome {
    if installed(&p.path) {
        return Outcome::AlreadyThere;
    }
    match p.winetricks(&PARTS) {
        Some(0) if installed(&p.path) => Outcome::Installed,
        _ => Outcome::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dll(prefix: &Path, dir: &str, content: &[u8]) {
        let d = prefix.join("drive_c/windows").join(dir);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("dmusic.dll"), content).unwrap();
    }

    #[test]
    fn only_a_real_dmusic_counts() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(!installed(tmp.path()));
        dll(tmp.path(), "syswow64", b"MZ Wine builtin DLL");
        assert!(!installed(tmp.path()), "Wine's stub");
        dll(tmp.path(), "system32", b"MZ the real one");
        assert!(installed(tmp.path()));
    }

    #[test]
    fn dsound_is_not_one_of_the_parts() {
        assert!(!PARTS.contains(&"dsound") && !PARTS.contains(&"directmusic"));
    }
}
