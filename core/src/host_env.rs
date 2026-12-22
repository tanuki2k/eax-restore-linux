//! Starting other programs from inside an AppImage. The AppImage points
//! `PATH`, `LD_LIBRARY_PATH`, `PYTHONHOME` and more into its own folder, which
//! the window needs and nothing else can use: protontricks won't even start,
//! and a reopened Steam would hand it all on to every game. So each child gets
//! the player's environment back. Every program the app starts goes through
//! [`command`].

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;

/// Set by the AppImage without naming its folder.
const ALSO_ITS_OWN: [&str; 6] = [
    "APPDIR",
    "APPIMAGE",
    "ARGV0",
    "OWD",
    "GTK_THEME",
    "PYTHONDONTWRITEBYTECODE",
];

/// [`Command::new`], without the AppImage's changes when there is one.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    let Some(appdir) = std::env::var_os("APPDIR") else {
        return command;
    };
    for (name, value) in changes(std::env::vars_os(), Path::new(&appdir)) {
        match value {
            Some(v) => command.env(name, v),
            None => command.env_remove(name),
        };
    }
    command
}

/// What to change in `vars` to undo the AppImage in `appdir`: each variable's
/// new value, or none to remove it.
fn changes(
    vars: impl Iterator<Item = (OsString, OsString)>,
    appdir: &Path,
) -> Vec<(OsString, Option<OsString>)> {
    // A folder this short would match the player's own paths.
    if appdir.components().count() < 2 {
        return Vec::new();
    }
    vars.filter_map(|(name, value)| {
        if ALSO_ITS_OWN.iter().any(|n| name == *n) {
            return Some((name, None));
        }
        let entries: Vec<_> = std::env::split_paths(&value).collect();
        if !entries.iter().any(|e| e.starts_with(appdir)) {
            return None;
        }
        // The empty entries go too: the AppImage leaves one where the player
        // had nothing, and in a search path it means the current folder.
        let kept: Vec<_> = entries
            .into_iter()
            .filter(|e| !e.as_os_str().is_empty() && !e.starts_with(appdir))
            .collect();
        let kept = std::env::join_paths(kept).ok().filter(|v| !v.is_empty());
        Some((name, kept))
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(vars: &[(&str, &str)], appdir: &str) -> Vec<(String, Option<String>)> {
        let vars = vars.iter().map(|(n, v)| (n.into(), v.into()));
        changes(vars, Path::new(appdir))
            .into_iter()
            .map(|(n, v)| {
                (
                    n.into_string().unwrap(),
                    v.map(|v| v.into_string().unwrap()),
                )
            })
            .collect()
    }

    #[test]
    fn the_appimages_entries_go_and_the_players_stay() {
        let got = after(
            &[
                ("PATH", "/tmp/.mount_x/usr/bin/:/usr/bin:/bin"),
                ("PYTHONHOME", "/tmp/.mount_x/usr/"),
                (
                    "LD_LIBRARY_PATH",
                    "/tmp/.mount_x/usr/lib/:/tmp/.mount_x/lib/:",
                ),
                ("XDG_DATA_DIRS", "/tmp/.mount_x//usr/share:/usr/share"),
                ("GTK_THEME", "Adwaita:dark"),
                ("HOME", "/home/someone"),
                ("OTHER", "/tmp/.mount_xy/bin"),
            ],
            "/tmp/.mount_x",
        );
        let want = [
            ("PATH", Some("/usr/bin:/bin")),
            ("PYTHONHOME", None),
            ("LD_LIBRARY_PATH", None),
            ("XDG_DATA_DIRS", Some("/usr/share")),
            ("GTK_THEME", None),
        ];
        let want: Vec<_> = want
            .iter()
            .map(|(n, v)| (n.to_string(), v.map(str::to_string)))
            .collect();
        assert_eq!(got, want);
    }

    #[test]
    fn an_unlikely_appdir_changes_nothing() {
        assert!(after(&[("PATH", "/usr/bin")], "/").is_empty());
        assert!(after(&[("PATH", "/usr/bin")], "").is_empty());
    }

    /// A program started any other way would get the AppImage's environment.
    #[test]
    fn nothing_starts_a_program_without_it() {
        fn look(dir: &Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    look(&path, found);
                    continue;
                }
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                if !name.ends_with(".rs") || name == "host_env.rs" || name == "testing.rs" {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                let shipped = text.split("#[cfg(test)]\nmod ").next().unwrap();
                if shipped.contains("Command::new(") {
                    found.push(path.display().to_string());
                }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut found = Vec::new();
        look(&root.join("core/src"), &mut found);
        look(&root.join("gui/src-tauri/src"), &mut found);
        // Where the window's own work lives now, so the check still covers it.
        look(&root.join("gui-backend/src"), &mut found);
        assert!(found.is_empty(), "use host_env::command in {found:?}");
    }
}
