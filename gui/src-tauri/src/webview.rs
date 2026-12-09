//! Settings the web view has to have before it starts.
//!
//! On a PC with Nvidia's driver, WebKitGTK's DMABUF renderer makes the window
//! flicker, most of all the game grid and its posters (seen on a laptop with the
//! AppImage; switching the renderer off fixed it). Other GPUs draw fine, so the
//! renderer stays on for them.

use std::ffi::OsString;
use std::path::Path;

const DMABUF: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";

/// Nvidia's driver, proprietary or open, lists itself here once it's loaded.
fn nvidia_driver_loaded(proc_root: &Path) -> bool {
    proc_root.join("driver/nvidia/version").is_file()
}

/// Whether to switch the renderer off. A value the player already set, even
/// `0`, is theirs to keep.
fn should_disable_dmabuf(proc_root: &Path, already: Option<OsString>) -> bool {
    already.is_none() && nvidia_driver_loaded(proc_root)
}

/// Call before anything starts a thread or the web view.
pub fn prepare() {
    if should_disable_dmabuf(Path::new("/proc"), std::env::var_os(DMABUF)) {
        std::env::set_var(DMABUF, "1");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc_with_nvidia(yes: bool) -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        if yes {
            let dir = tmp.path().join("driver/nvidia");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(
                dir.join("version"),
                "NVRM version: NVIDIA UNIX x86_64 Kernel Module\n",
            )
            .unwrap();
        }
        tmp
    }

    #[test]
    fn the_renderer_goes_off_only_with_nvidias_driver() {
        assert!(should_disable_dmabuf(proc_with_nvidia(true).path(), None));
        assert!(!should_disable_dmabuf(proc_with_nvidia(false).path(), None));
    }

    #[test]
    fn a_choice_the_player_already_made_is_left_alone() {
        let nvidia = proc_with_nvidia(true);
        assert!(!should_disable_dmabuf(nvidia.path(), Some("0".into())));
        assert!(!should_disable_dmabuf(nvidia.path(), Some("1".into())));
    }
}
