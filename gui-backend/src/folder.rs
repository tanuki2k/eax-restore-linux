//! Opening a game's folder in the file manager.

use crate::{model, state};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// The folder of the game a card's key names.
pub fn folder_of(home: &Path, own_db: Option<&Path>, key: &str) -> Result<PathBuf, String> {
    let entries = state::entries(home, own_db)?;
    let entry = entries
        .iter()
        .find(|e| model::card(e, &BTreeSet::new(), None, None).key == key)
        .ok_or(
            "That game isn't in your library any more. Go back to the library and pick another.",
        )?;
    let path = entry.path.clone().ok_or_else(|| {
        format!(
            "{} isn't on this PC, so it has no folder to open.",
            entry.name
        )
    })?;
    if !path.is_dir() {
        return Err(format!("{}'s folder isn't there any more.", entry.name));
    }
    Ok(path)
}

/// Asks the desktop to open `path`, without waiting for the file manager.
pub fn open(path: &Path) -> Result<(), String> {
    open_target(path.as_os_str())
        .map_err(|_| "Couldn't open the folder. Is a file manager installed?".to_string())
}

/// Asks the desktop to open a path or an address.
pub fn open_target(target: &std::ffi::OsStr) -> std::io::Result<()> {
    eax_restore::host_env::command("xdg-open")
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

/// Returns once `running` has been true and then false again; false if it was never true within
/// `tries` looks. `pause` runs between looks.
pub fn ran_and_closed(
    tries: u32,
    mut running: impl FnMut() -> bool,
    mut pause: impl FnMut(),
) -> bool {
    for _ in 0..tries {
        if running() {
            while running() {
                pause();
            }
            return true;
        }
        pause();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use std::fs;

    #[test]
    fn a_game_counts_once_it_has_started_and_closed() {
        let looks = |seen: &[bool]| {
            let mut seen = seen.iter().copied();
            ran_and_closed(3, || seen.next().unwrap_or(false), || {})
        };
        assert!(looks(&[false, true, true, false]));
        assert!(!looks(&[false, false, false, true]));
    }

    #[test]
    fn folder_of_finds_the_games_folder() {
        let w = world();
        let got = folder_of(&w.home, Some(&w.db), &w.key).unwrap();
        assert_eq!(got, w.game_dir());
    }

    #[test]
    fn folder_of_a_vanished_folder_names_the_game() {
        let w = world();
        let key = w.key.clone();
        fs::remove_dir_all(w.game_dir()).unwrap();
        // The scan no longer finds a game with no folder, so the key is gone too.
        let err = folder_of(&w.home, Some(&w.db), &key).unwrap_err();
        assert!(err.contains("isn't in your library any more"), "{err}");
    }

    #[test]
    fn folder_of_an_unknown_key_is_the_library_sentence() {
        let w = world();
        let err = folder_of(&w.home, Some(&w.db), "no-such-game").unwrap_err();
        assert_eq!(
            err,
            "That game isn't in your library any more. Go back to the library and pick another."
        );
    }

    #[test]
    fn a_game_with_no_folder_on_this_pc_says_so() {
        // Listed in the database but not on this PC: the library keeps it, with no folder.
        let w = world_with(
            r#"{"games":[{"id":"a","name":"Elsewhere","exe":"a.exe","stores":{"steam":{"id":999}},"eax":{"api":"directsound3d"}}]}"#,
        );
        let lib =
            crate::state::library(&w.home, Some(&w.db), &w.tmp.path().join("p.json")).unwrap();
        let card = lib
            .games
            .iter()
            .find(|g| g.name == "Elsewhere")
            .expect("listed");
        let err = folder_of(&w.home, Some(&w.db), &card.key).unwrap_err();
        assert_eq!(
            err,
            "Elsewhere isn't on this PC, so it has no folder to open."
        );
    }
}
