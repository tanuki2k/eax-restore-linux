//! Microsoft's DirectMusic in the prefix, for a game whose profile lists the
//! `directmusic` tweak (its menu and level music play through it, and Wine's
//! own DirectMusic doesn't). The parts come from winetricks and stay put on
//! an uninstall, as winetricks has no way to take them out.
//!
//! The list leaves out winetricks' own `dsound`, which is Microsoft's
//! DirectSound, when the audio fix is DSOAL: DSOAL's `dsound.dll` replaces it, so
//! installing it would only be undone (or undo the fix, if it went in second). A
//! game on OpenAL Soft alone has no DSOAL to take its place, and DirectMusic
//! still needs a real DirectSound under it, so that one gets `dsound` too.

use super::files::is_genuine_dll;
use super::install::Engine;
use super::wine::Prefix;
use std::path::Path;

const PARTS: [&str; 10] = [
    "dmband", "dmcompos", "dmime", "dmloader", "dmscript", "dmstyle", "dmsynth", "dmusic",
    "dmusic32", "dswave",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Installed,
    AlreadyThere,
    Failed,
}

/// The winetricks verbs for an install with this engine.
pub fn parts(engine: Engine) -> Vec<&'static str> {
    let mut v = PARTS.to_vec();
    if engine == Engine::OpenAlSoft {
        v.push("dsound");
    }
    v
}

fn genuine(prefix: &Path, dll: &str) -> bool {
    ["syswow64", "system32"]
        .iter()
        .any(|d| is_genuine_dll(&prefix.join("drive_c/windows").join(d).join(dll)))
}

/// A real dmusic.dll is in the prefix (Wine's own is a stub, with its mark in
/// it), and for an OpenAL Soft install a real dsound.dll beside it.
pub fn installed(prefix: &Path, engine: Engine) -> bool {
    genuine(prefix, "dmusic.dll") && (engine == Engine::Dsoal || genuine(prefix, "dsound.dll"))
}

pub fn install(p: &Prefix, engine: Engine) -> Outcome {
    if installed(&p.path, engine) {
        return Outcome::AlreadyThere;
    }
    match p.winetricks(&parts(engine)) {
        Some(0) if installed(&p.path, engine) => Outcome::Installed,
        _ => Outcome::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dll(prefix: &Path, dir: &str, name: &str, content: &[u8]) {
        let d = prefix.join("drive_c/windows").join(dir);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(name), content).unwrap();
    }

    #[test]
    fn only_a_real_dmusic_counts() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(!installed(tmp.path(), Engine::Dsoal));
        dll(tmp.path(), "syswow64", "dmusic.dll", b"MZ Wine builtin DLL");
        assert!(!installed(tmp.path(), Engine::Dsoal), "Wine's stub");
        dll(tmp.path(), "system32", "dmusic.dll", b"MZ the real one");
        assert!(installed(tmp.path(), Engine::Dsoal));
    }

    #[test]
    fn dsound_is_a_part_only_without_dsoal() {
        assert!(!parts(Engine::Dsoal).contains(&"dsound"));
        assert_eq!(parts(Engine::OpenAlSoft).last(), Some(&"dsound"));
        assert_eq!(parts(Engine::OpenAlSoft).len(), PARTS.len() + 1);
        assert!(!parts(Engine::Dsoal).contains(&"directmusic"));
    }

    #[test]
    fn an_openal_soft_install_needs_a_real_dsound_too() {
        let tmp = tempfile::tempdir().unwrap();
        dll(tmp.path(), "syswow64", "dmusic.dll", b"MZ the real one");
        dll(tmp.path(), "syswow64", "dsound.dll", b"MZ Wine builtin DLL");
        assert!(installed(tmp.path(), Engine::Dsoal));
        assert!(!installed(tmp.path(), Engine::OpenAlSoft));
        dll(tmp.path(), "syswow64", "dsound.dll", b"MZ Microsoft's");
        assert!(installed(tmp.path(), Engine::OpenAlSoft));
    }
}
