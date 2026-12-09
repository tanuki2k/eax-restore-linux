//! The Tools page's tables for the tools that act on a game that already has
//! the fix: the VC++ runtime, EAX Unified and the sound log. Each lists the
//! games it applies to, what they have now, and lines up the job for one of
//! them. Like `music.rs` it opens panels with no build lookup, so nothing here
//! goes to the network.

use crate::install::{Pending, Session, Sessions};
use crate::{model, state};
use eax_restore::engine::launcher::changes::{self, LogLevel};
use eax_restore::games::Entry;
use eax_restore::panel::{Job, Panel};
use eax_restore::prefs::Prefs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Deserialize, Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    Vcrun,
    EaxUnified,
    SoundLog,
}

/// What a table's button does to a game. Only the sound log can be undone.
#[derive(Deserialize, Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Add,
    Remove,
}

/// How much the sound log records. DSOAL's own log has the two; without
/// DSOAL there's only the basic one.
#[derive(Deserialize, Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Basic,
    Full,
}

impl Level {
    fn of(l: LogLevel) -> Self {
        match l {
            LogLevel::Basic => Self::Basic,
            LogLevel::Full => Self::Full,
        }
    }
    fn engine(self) -> LogLevel {
        match self {
            Self::Basic => LogLevel::Basic,
            Self::Full => LogLevel::Full,
        }
    }
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct BulkGame {
    /// The library card's key.
    pub key: String,
    /// "have" (the tool is already in place), "lack" (it can go in) or
    /// "blocked" (something comes first).
    pub state: &'static str,
    /// For a blocked game: "no_prefix" or "no_launcher".
    pub why: Option<&'static str>,
    /// The sound log's level while it's on.
    pub level: Option<Level>,
    /// The game has DSOAL's log, so the level can be chosen.
    pub levels: bool,
    /// What the sound logs in the game folder take up.
    pub log_bytes: u64,
}

fn key_of(e: &Entry) -> String {
    model::card(e, &BTreeSet::new(), None, None).key
}

/// The panel for a game that has the fix.
fn panel(e: &Entry, home: &Path, prefs: Prefs) -> Option<Panel> {
    let dir = e.path.as_deref().filter(|p| p.is_dir())?;
    let p = Panel::open_with(&e.name, dir, e.game.clone(), home, prefs, false);
    p.installed.is_some().then_some(p)
}

/// Where a game stands for a tool, or None when the tool isn't for it.
fn row(tool: Tool, key: String, p: &Panel) -> Option<BulkGame> {
    let has_prefix = p.facts.prefix.is_some();
    let (job, ready, why, listed) = match tool {
        Tool::Vcrun => (p.vcrun_job().is_some(), has_prefix, "no_prefix", true),
        Tool::EaxUnified => {
            let asked = p.facts.wants_eax_unified
                || p.installed.as_ref().is_some_and(|i| i.state.eax_unified);
            (
                p.eax_unified_job().is_some(),
                has_prefix,
                "no_prefix",
                asked,
            )
        }
        // "Lack" is the log being off, so the table can turn it on.
        Tool::SoundLog => (
            !p.sound_log_on,
            p.facts.launcher.is_some(),
            "no_launcher",
            true,
        ),
    };
    if !listed {
        return None;
    }
    let (state, why) = match (ready, job) {
        (false, _) => ("blocked", Some(why)),
        (true, true) => ("lack", None),
        (true, false) => ("have", None),
    };
    let sound = tool == Tool::SoundLog;
    Some(BulkGame {
        key,
        state,
        why,
        level: (sound && p.sound_log_on)
            .then(|| Level::of(p.sound_log_level.unwrap_or(LogLevel::Basic))),
        levels: sound && p.has_dsoal_log(),
        log_bytes: if sound {
            changes::log_files(&p.facts.game_dir)
                .iter()
                .map(|(_, n)| n)
                .sum()
        } else {
            0
        },
    })
}

pub fn survey(tool: Tool, home: &Path, own_db: Option<&Path>) -> Result<Vec<BulkGame>, String> {
    Ok(state::entries(home, own_db)?
        .iter()
        .filter_map(|e| panel(e, home, Prefs::default()).and_then(|p| row(tool, key_of(e), &p)))
        .collect())
}

fn job(tool: Tool, action: Action, level: Option<Level>, p: &Panel) -> Option<Job> {
    match (tool, action) {
        (Tool::Vcrun, Action::Add) => p.vcrun_job(),
        (Tool::EaxUnified, Action::Add) => p.eax_unified_job(),
        // The basic log unless the player picked the full one.
        (Tool::SoundLog, Action::Add) => {
            p.sound_log_job_at(Some(level.map_or(LogLevel::Basic, Level::engine)))
        }
        (Tool::SoundLog, Action::Remove) => p.sound_log_job_at(None),
        (Tool::Vcrun, Action::Remove) => p.vcrun_remove_job(),
        // Taking EAX Unified out needs a reinstall, which the game's own page does.
        (Tool::EaxUnified, Action::Remove) => None,
    }
}

/// What a table asks of one game.
#[derive(Debug, Clone, Copy)]
pub struct Request {
    pub tool: Tool,
    pub action: Action,
    /// For the sound log being switched on; the basic one when not given.
    pub level: Option<Level>,
}

/// Lines up one tool's job for one game. The window follows it with
/// `start_run`.
pub fn queue(
    ask: Request,
    home: &Path,
    own_db: Option<&Path>,
    prefs: Prefs,
    sessions: &Sessions,
    key: &str,
) -> Result<(), String> {
    let entries = state::entries(home, own_db)?;
    let panel = entries
        .iter()
        .find(|e| key_of(e) == key)
        .and_then(|e| panel(e, home, prefs))
        .ok_or("That game isn't in the list any more. Check the list again.")?;
    let job = job(ask.tool, ask.action, ask.level, &panel).ok_or_else(|| {
        format!(
            "There's nothing to change in {}. Check the list again.",
            panel.name
        )
    })?;
    sessions
        .lock()
        .map_err(|_| "The EAX fix is busy with another task. Try again in a moment.")?
        .insert(
            key.to_string(),
            Session {
                panel,
                pending: Some(Pending::Jobs(vec![job])),
            },
        );
    Ok(())
}

/// What deleting the sound logs of some games did.
#[derive(Serialize, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LogsDeleted {
    pub files: usize,
    pub bytes: u64,
    pub failed: usize,
}

/// Deletes the sound logs in each game's folder. Straight away, with no run:
/// it only removes `dsoal.log` and `openal.log`, which the logging wrote.
pub fn delete_logs(
    home: &Path,
    own_db: Option<&Path>,
    keys: &[String],
) -> Result<LogsDeleted, String> {
    let entries = state::entries(home, own_db)?;
    let mut total = LogsDeleted::default();
    for key in keys {
        let Some(p) = entries
            .iter()
            .find(|e| key_of(e) == *key)
            .and_then(|e| panel(e, home, Prefs::default()))
        else {
            continue;
        };
        let done = changes::remove_log_files(&p.facts.game_dir);
        total.files += done.files;
        total.bytes += done.bytes;
        total.failed += done.failed;
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    impl Request {
        fn new(tool: Tool, action: Action) -> Self {
            Self {
                tool,
                action,
                level: None,
            }
        }
    }

    const ASKS: &str = r#"{"games":[{"id":"test-game","name":"Test Game","released":"2000-01-01",
        "exe":"game.exe","stores":{"steam":{"id":424242}},"eax":{"api":"directsound3d"},
        "install":{"tweaks":["eax_unified"]}}]}"#;

    fn states(tool: Tool, w: &World) -> Vec<(&'static str, Option<&'static str>)> {
        survey(tool, &w.home, Some(&w.db))
            .unwrap()
            .iter()
            .map(|g| (g.state, g.why))
            .collect()
    }

    #[test]
    fn a_game_without_the_fix_is_in_no_table() {
        let w = world_with(ASKS);
        for tool in [Tool::Vcrun, Tool::EaxUnified, Tool::SoundLog] {
            assert!(states(tool, &w).is_empty(), "{tool:?}");
        }
    }

    #[test]
    fn vcrun_lists_a_game_with_the_fix_and_says_what_its_prefix_lacks() {
        let w = world();
        w.mark_installed();
        assert_eq!(states(Tool::Vcrun, &w), [("lack", None)]);
    }

    #[test]
    fn eax_unified_lists_only_a_game_whose_profile_asks() {
        let w = world();
        w.mark_installed();
        assert!(states(Tool::EaxUnified, &w).is_empty());

        let w = world_with(ASKS);
        w.mark_installed();
        assert_eq!(states(Tool::EaxUnified, &w), [("lack", None)]);
        touch(
            &w.prefix().join("pfx/drive_c/windows/syswow64/eax.dll"),
            "MZ EAX Unified",
        );
        assert_eq!(states(Tool::EaxUnified, &w), [("have", None)]);
    }

    #[test]
    fn a_game_with_no_launcher_cant_take_the_sound_log() {
        let w = world();
        w.mark_installed();
        assert_eq!(
            states(Tool::SoundLog, &w),
            [("blocked", Some("no_launcher"))]
        );
        let err = queue(
            Request::new(Tool::SoundLog, Action::Add),
            &w.home,
            Some(&w.db),
            Prefs::default(),
            &sessions(),
            &w.key,
        );
        assert!(err.unwrap_err().contains("nothing to change"));
    }

    #[test]
    fn queueing_lines_up_the_tools_own_job() {
        let w = world_with(ASKS);
        w.mark_installed();
        let ss = sessions();
        for (tool, want) in [(Tool::Vcrun, "vcrun"), (Tool::EaxUnified, "eax_unified")] {
            queue(
                Request::new(tool, Action::Add),
                &w.home,
                Some(&w.db),
                Prefs::default(),
                &ss,
                &w.key,
            )
            .unwrap();
            let guard = ss.lock().unwrap();
            let made = match &guard[&w.key].pending {
                Some(Pending::Jobs(j)) => match j.as_slice() {
                    [Job::Vcrun(_)] => "vcrun",
                    [Job::EaxUnified(_)] => "eax_unified",
                    _ => "other",
                },
                _ => "none",
            };
            assert_eq!(made, want);
        }
    }

    #[test]
    fn eax_unified_cant_be_taken_out_here() {
        let w = world_with(ASKS);
        w.mark_installed();
        let err = queue(
            Request::new(Tool::EaxUnified, Action::Remove),
            &w.home,
            Some(&w.db),
            Prefs::default(),
            &sessions(),
            &w.key,
        );
        assert!(err.is_err());
    }

    #[test]
    fn a_game_with_no_prefix_is_blocked_not_listed_as_lacking() {
        let w = world();
        w.mark_installed();
        std::fs::remove_dir_all(w.prefix()).unwrap();
        assert_eq!(states(Tool::Vcrun, &w), [("blocked", Some("no_prefix"))]);
    }

    #[test]
    fn the_sound_log_table_reports_what_the_logs_take_up_and_deleting_clears_them() {
        let w = world();
        w.mark_installed();
        let dir = w.game_dir();
        let size = |w: &World| survey(Tool::SoundLog, &w.home, Some(&w.db)).unwrap()[0].log_bytes;
        assert_eq!(size(&w), 0);
        touch(&dir.join("dsoal.log"), &"x".repeat(1000));
        touch(&dir.join("openal.log"), &"y".repeat(500));
        touch(&dir.join("notes.log"), "keep");
        assert_eq!(size(&w), 1500);

        let done = delete_logs(&w.home, Some(&w.db), std::slice::from_ref(&w.key)).unwrap();
        assert_eq!(
            done,
            LogsDeleted {
                files: 2,
                bytes: 1500,
                failed: 0
            }
        );
        assert_eq!(size(&w), 0);
        assert!(dir.join("notes.log").exists());
    }

    #[test]
    fn deleting_logs_skips_a_game_that_isnt_in_the_list() {
        let w = world();
        w.mark_installed();
        let done = delete_logs(&w.home, Some(&w.db), &["nope".into()]).unwrap();
        assert_eq!(done, LogsDeleted::default());
    }

    #[test]
    fn only_a_game_with_dsoal_offers_the_level_choice() {
        let w = world();
        w.mark_installed();
        let levels = |w: &World| survey(Tool::SoundLog, &w.home, Some(&w.db)).unwrap()[0].levels;
        assert!(!levels(&w));
        touch(&w.game_dir().join("dsoal-aldrv.dll"), "MZ");
        assert!(levels(&w));
    }

    #[test]
    fn vcrun_cant_be_taken_out_of_a_prefix_that_hasnt_got_it() {
        let w = world();
        w.mark_installed();
        let err = queue(
            Request::new(Tool::Vcrun, Action::Remove),
            &w.home,
            Some(&w.db),
            Prefs::default(),
            &sessions(),
            &w.key,
        );
        assert!(err.unwrap_err().contains("nothing to change"));
    }
}
