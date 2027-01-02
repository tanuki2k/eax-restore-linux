//! The Tools page's DirectMusic table: every game on this PC, what its prefix
//! has now, whether its profile asks for DirectMusic, and the job that adds it. Like `status.rs`
//! it opens a panel with no build lookup, so nothing here goes to the network.

use crate::install::{Pending, Session, Sessions};
use crate::model;
#[cfg(test)]
use crate::state;
use eax_restore::engine::directmusic;
use eax_restore::engine::install::Engine;
use eax_restore::games::Entry;
use eax_restore::panel::Panel;
use eax_restore::prefs::Prefs;
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct MusicGame {
    /// The library card's key.
    pub key: String,
    /// The audio fix the game takes: "DSOAL" or "OpenAL Soft".
    pub engine: &'static str,
    /// "installed", "missing" or "no_prefix".
    pub state: &'static str,
    /// How many parts would go in; 0 when there's nothing to do.
    pub parts: usize,
    /// Microsoft's DirectSound is one of them.
    pub dsound: bool,
    /// Its profile says the music is silent without DirectMusic.
    pub needed: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct MusicDto {
    pub games: Vec<MusicGame>,
    /// Every part that can go in, `dsound` last.
    pub parts: Vec<&'static str>,
}

fn key_of(e: &Entry) -> String {
    model::card(e, &BTreeSet::new(), None, None).key
}

/// The panel for a game on this PC that runs through Wine.
fn panel(e: &Entry, home: &Path, prefs: Prefs) -> Option<Panel> {
    let dir = e.path.as_deref().filter(|p| p.is_dir())?;
    let p = Panel::open_via(&e.name, dir, e.game.clone(), home, prefs, false, e.via);
    // A Linux build has no prefix to add it to.
    (!p.facts.linux_build).then_some(p)
}

fn row(key: String, p: &Panel) -> MusicGame {
    let engine = match p.facts.engine() {
        Engine::Dsoal => "DSOAL",
        Engine::OpenAlSoft => "OpenAL Soft",
    };
    let prefix = p
        .facts
        .prefix
        .as_deref()
        .filter(|d| d.join("drive_c").is_dir());
    let (state, adds) = match prefix {
        None => ("no_prefix", Vec::new()),
        Some(d) => {
            let with = directmusic::standalone_engine(&p.facts.game_dir, d);
            if directmusic::installed(d, with) {
                ("installed", Vec::new())
            } else {
                ("missing", directmusic::parts(with))
            }
        }
    };
    MusicGame {
        key,
        engine,
        state,
        parts: adds.len(),
        dsound: adds.contains(&"dsound"),
        needed: p
            .game
            .as_ref()
            .is_some_and(|g| g.install.tweaks.iter().any(|t| t == "directmusic")),
    }
}

#[cfg(test)]
pub fn survey(home: &Path, own_db: Option<&Path>) -> Result<MusicDto, String> {
    Ok(survey_in(&state::entries(home, own_db)?, home))
}

/// The list, from the games already scanned.
pub fn survey_in(entries: &[Entry], home: &Path) -> MusicDto {
    let games = entries
        .iter()
        .filter_map(|e| panel(e, home, Prefs::default()).map(|p| row(key_of(e), &p)))
        .collect();
    MusicDto {
        games,
        parts: directmusic::parts(Engine::OpenAlSoft),
    }
}

/// Lines up the DirectMusic job for one game. The window follows it with
/// `start_run`.
#[cfg(test)]
pub fn queue(
    home: &Path,
    own_db: Option<&Path>,
    prefs: Prefs,
    sessions: &Sessions,
    key: &str,
) -> Result<(), String> {
    queue_in(&state::entries(home, own_db)?, home, prefs, sessions, key)
}

pub fn queue_in(
    entries: &[Entry],
    home: &Path,
    prefs: Prefs,
    sessions: &Sessions,
    key: &str,
) -> Result<(), String> {
    let panel = entries
        .iter()
        .find(|e| key_of(e) == key)
        .and_then(|e| panel(e, home, prefs))
        .ok_or("That game isn't in the DirectMusic list any more. Check the list again.")?;
    let job = panel.directmusic_job().ok_or_else(|| {
        format!(
            "There's nothing to add to {}. Check the list again.",
            panel.name
        )
    })?;
    sessions
        .lock()
        .map_err(|_| "Another task is still running. Try again in a moment.")?
        .insert(
            key.to_string(),
            Session {
                panel,
                pending: Some(Pending::Jobs(vec![job])),
                last: Vec::new(),
            },
        );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use eax_restore::panel::Job;

    const MUSIC: &str = r#"{"games":[{"id":"test-game","name":"Test Game","released":"2000-01-01",
        "exe":"game.exe","stores":{"steam":{"id":424242}},"eax":{"api":"directsound3d"},
        "install":{"tweaks":["directmusic"]}}]}"#;

    #[test]
    fn every_game_is_listed_and_one_whose_profile_asks_is_marked() {
        let w = world();
        let other = survey(&w.home, Some(&w.db)).unwrap().games;
        assert_eq!((other.len(), other[0].needed), (1, false));
        queue(&w.home, Some(&w.db), Prefs::default(), &sessions(), &w.key).unwrap();

        let w = world_with(MUSIC);
        let found = survey(&w.home, Some(&w.db)).unwrap();
        assert_eq!(found.parts.len(), 11);
        assert_eq!(
            found.games,
            [MusicGame {
                key: w.key.clone(),
                engine: "DSOAL",
                state: "missing",
                // No DSOAL in the game yet, so DirectSound comes too.
                parts: 11,
                dsound: true,
                needed: true,
            }]
        );
    }

    #[test]
    fn a_game_with_dsoal_and_a_real_dmusic_has_nothing_to_add() {
        let w = world_with(MUSIC);
        touch(&w.game_dir().join("dsoal-aldrv.dll"), "MZ");
        let found = survey(&w.home, Some(&w.db)).unwrap().games;
        assert_eq!((found[0].parts, found[0].dsound), (10, false));

        let system = w.prefix().join("pfx/drive_c/windows/syswow64");
        touch(&system.join("dmusic.dll"), "MZ the real one");
        let found = survey(&w.home, Some(&w.db)).unwrap().games;
        assert_eq!((found[0].state, found[0].parts), ("installed", 0));
        let err = queue(&w.home, Some(&w.db), Prefs::default(), &sessions(), &w.key);
        assert!(err.unwrap_err().contains("nothing to add"));
    }

    #[test]
    fn queueing_lines_up_just_the_directmusic_job() {
        let w = world_with(MUSIC);
        let ss = sessions();
        queue(&w.home, Some(&w.db), Prefs::default(), &ss, &w.key).unwrap();
        let guard = ss.lock().unwrap();
        assert!(matches!(
            &guard[&w.key].pending,
            Some(Pending::Jobs(j)) if matches!(j.as_slice(), [Job::DirectMusic(_)])
        ));
    }
}
