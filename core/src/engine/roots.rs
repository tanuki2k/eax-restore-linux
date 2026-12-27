//! Where the launchers keep their files: `xdg_home`, `steam_roots`,
//! `heroic_roots` and `irori_roots` from `src/common.sh` and
//! `src/detection.sh`. Every function takes `home` so tests can use a fake one.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// `$XDG_DATA_HOME` (`data`) or `$XDG_CONFIG_HOME`, else its default under
/// `home`. A relative value is ignored, as the XDG spec says. The variables
/// only count for the real home: a fake one in a test gets the defaults, as
/// the script does there, since its `$HOME` is the fake one too.
pub fn xdg_home(home: &Path, data: bool) -> PathBuf {
    if data {
        xdg_dir(home, "XDG_DATA_HOME", ".local/share")
    } else {
        xdg_dir(home, "XDG_CONFIG_HOME", ".config")
    }
}

/// `$XDG_STATE_HOME`, else `~/.local/state`, on the same terms as `xdg_home`.
pub fn xdg_state(home: &Path) -> PathBuf {
    xdg_dir(home, "XDG_STATE_HOME", ".local/state")
}

/// The AppImage's own folders, laid out as a Flatpak's are, so it and the plain program never touch each other's
/// files. Turned on once, before anything is read.
static OWN_DIRS: AtomicBool = AtomicBool::new(false);

pub fn use_own_dirs() {
    OWN_DIRS.store(true, Ordering::Relaxed);
}

/// What the app keeps, by the folder it would otherwise go in.
#[derive(Clone, Copy, Debug)]
pub enum OwnDir {
    Config,
    Data,
    State,
}

/// The app's own stand-in for `~/.config`, `~/.local/share` or `~/.local/state`, when it has one. Only the app's
/// files go there: launchers are still found through the usual folders, so the `XDG_*` variables aren't touched.
pub fn own_dir(home: &Path, kind: OwnDir) -> Option<PathBuf> {
    OWN_DIRS
        .load(Ordering::Relaxed)
        .then(|| own_dir_at(home, kind))
}

fn own_dir_at(home: &Path, kind: OwnDir) -> PathBuf {
    home.join(".var/app/io.github.tanuki2k.eax-restore")
        .join(match kind {
            OwnDir::Config => "config",
            OwnDir::Data => "data",
            OwnDir::State => ".local/state",
        })
}

/// `~/.local/share`, or the AppImage's own.
pub fn data_base(home: &Path) -> PathBuf {
    own_dir(home, OwnDir::Data).unwrap_or_else(|| home.join(".local/share"))
}

fn xdg_dir(home: &Path, var: &str, default: &str) -> PathBuf {
    let real_home = std::env::var_os("HOME").map(PathBuf::from);
    if real_home.as_deref() == Some(home) {
        if let Some(v) = std::env::var_os(var)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
        {
            let s = v.to_string_lossy();
            return PathBuf::from(s.strip_suffix('/').unwrap_or(&s));
        }
    }
    home.join(default)
}

/// Every Steam install present, each resolved through links: native first,
/// then Flatpak (its current and older data layouts), then Snap.
pub fn steam_roots(home: &Path) -> Vec<PathBuf> {
    let groups: [&[&str]; 3] = [
        &[".local/share/Steam", ".steam/steam"],
        &[
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
            ".var/app/com.valvesoftware.Steam/data/Steam",
        ],
        &[
            "snap/steam/common/.local/share/Steam",
            "snap/steam/common/.steam/steam",
        ],
    ];
    groups
        .iter()
        .filter_map(|g| {
            g.iter()
                .map(|d| home.join(d))
                .find(|d| d.join("steamapps").is_dir())
        })
        .map(|d| std::fs::canonicalize(&d).unwrap_or(d))
        .collect()
}

/// Heroic's config folders, native then Flatpak, whether or not they exist.
pub fn heroic_dirs(home: &Path) -> [PathBuf; 2] {
    [
        xdg_home(home, false).join("heroic"),
        home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic"),
    ]
}

/// `$IRORI_HOME` when it relocates Irori for the real home, else None. Irori
/// reads it for any home, but the engine only does for the real one, so a fake
/// home in a test gets the default folders, as [`xdg_dir`] does. Irori puts
/// config, data and cache under the root, so its config folder is
/// `<root>/config` and its cache `<root>/cache`, each with no "irori" folder
/// of their own. A relative value is ignored, as the XDG ones are.
fn irori_home(home: &Path) -> Option<PathBuf> {
    let real_home = std::env::var_os("HOME").map(PathBuf::from);
    if real_home.as_deref() != Some(home) {
        return None;
    }
    std::env::var_os("IRORI_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// Irori's config folders: a relocated `IRORI_HOME` first — Irori gives it
/// precedence over the default folders — then native, then Flatpak. More than
/// one can exist side by side, each with its own libraries and per-game
/// settings, so every lookup walks them all. Irori's other portable layouts
/// aren't covered: only these are known.
pub fn irori_dirs(home: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(root) = irori_home(home) {
        dirs.push(root.join("config"));
    }
    dirs.push(xdg_home(home, false).join("irori"));
    dirs.push(home.join(".var/app/app.irori.Irori/config/irori"));
    dirs
}

/// Irori's cache folders, a relocated `IRORI_HOME` first and then native and
/// Flatpak, on the same terms as [`irori_dirs`]. The cache holds the store API
/// caches Irori shows a game's title from (its `store_cache_dir`), the way the
/// config folder holds its libraries. `XDG_CACHE_HOME` moves the native one.
pub fn irori_cache_dirs(home: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(root) = irori_home(home) {
        dirs.push(root.join("cache"));
    }
    dirs.push(xdg_cache(home).join("irori"));
    dirs.push(home.join(".var/app/app.irori.Irori/cache/irori"));
    dirs
}

/// `$XDG_CACHE_HOME`, else `~/.cache`, on the same terms as [`xdg_home`]:
/// the variable only counts for the real home, so a fake one in a test gets
/// the default.
fn xdg_cache(home: &Path) -> PathBuf {
    xdg_dir(home, "XDG_CACHE_HOME", ".cache")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snap_steam_is_found_after_the_others() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path();
        for d in [
            ".local/share/Steam/steamapps",
            "snap/steam/common/.local/share/Steam/steamapps",
        ] {
            std::fs::create_dir_all(home.join(d)).unwrap();
        }
        let home = std::fs::canonicalize(home).unwrap();
        assert_eq!(
            steam_roots(&home),
            [
                home.join(".local/share/Steam"),
                home.join("snap/steam/common/.local/share/Steam")
            ]
        );
    }

    #[test]
    fn the_appimages_folders_sit_under_var_app() {
        let home = Path::new("/h");
        let root = home.join(".var/app/io.github.tanuki2k.eax-restore");
        assert_eq!(own_dir_at(home, OwnDir::Config), root.join("config"));
        assert_eq!(own_dir_at(home, OwnDir::Data), root.join("data"));
        assert_eq!(own_dir_at(home, OwnDir::State), root.join(".local/state"));
        assert_eq!(data_base(home), home.join(".local/share"));
    }

    #[test]
    fn a_fake_home_gets_the_default_folders() {
        let home = Path::new("/nowhere/home");
        assert_eq!(xdg_home(home, true), home.join(".local/share"));
        assert_eq!(heroic_dirs(home)[0], home.join(".config/heroic"));
        assert_eq!(irori_dirs(home)[0], home.join(".config/irori"));
        assert_eq!(
            irori_dirs(home)[1],
            home.join(".var/app/app.irori.Irori/config/irori")
        );
        assert_eq!(irori_cache_dirs(home)[0], home.join(".cache/irori"));
        assert_eq!(
            irori_cache_dirs(home)[1],
            home.join(".var/app/app.irori.Irori/cache/irori")
        );
    }
}

/// Moves what an earlier version kept under its old name to the new one, when
/// the new one isn't there yet. A failed move is left alone: the app then
/// starts afresh under the new name, and the old file stays where it was.
pub fn move_old(old: &Path, new: &Path) {
    if !new.exists() && old.exists() {
        let _ = std::fs::rename(old, new);
    }
}

#[cfg(test)]
mod move_old_tests {
    use super::*;

    #[test]
    fn an_old_name_moves_across_and_an_existing_new_one_is_never_replaced() {
        let tmp = tempfile::tempdir().unwrap();
        let (old, new) = (tmp.path().join("tui.json"), tmp.path().join("gui.json"));
        std::fs::write(&old, "{}").unwrap();
        move_old(&old, &new);
        assert!(new.is_file() && !old.exists());
        std::fs::write(&old, "older").unwrap();
        move_old(&old, &new);
        assert_eq!(std::fs::read_to_string(&new).unwrap(), "{}");
        assert!(old.exists());
    }
}
