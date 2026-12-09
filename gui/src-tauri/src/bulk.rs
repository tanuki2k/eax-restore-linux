//! The Tools page's tables for the tools that act on a game that already has
//! the fix: the VC++ runtime, EAX Unified and the sound log. Each lists the
//! games it applies to, what they have now, and lines up the job for one of
//! them. Like `music.rs` it opens panels with no build lookup, so nothing here
//! goes to the network.

use crate::install::{Pending, Session, Sessions};
use crate::{model, state};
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

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct BulkGame {
    /// The library card's key.
    pub key: String,
    /// "have" (the tool is already in place), "lack" (it can go in) or
    /// "blocked" (something comes first).
    pub state: &'static str,
    /// For a blocked game: "no_prefix" or "no_launcher".
    pub why: Option<&'static str>,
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
    Some(BulkGame { key, state, why })
}

pub fn survey(tool: Tool, home: &Path, own_db: Option<&Path>) -> Result<Vec<BulkGame>, String> {
    Ok(state::entries(home, own_db)?
        .iter()
        .filter_map(|e| panel(e, home, Prefs::default()).and_then(|p| row(tool, key_of(e), &p)))
        .collect())
}

fn job(tool: Tool, action: Action, p: &Panel) -> Option<Job> {
    match (tool, action) {
        (Tool::Vcrun, Action::Add) => p.vcrun_job(),
        (Tool::EaxUnified, Action::Add) => p.eax_unified_job(),
        (Tool::SoundLog, Action::Add) => p.sound_log_job_to(true),
        (Tool::SoundLog, Action::Remove) => p.sound_log_job_to(false),
        // Taking the other two out needs a reinstall, which the game's own page does.
        (Tool::Vcrun | Tool::EaxUnified, Action::Remove) => None,
    }
}

/// Lines up one tool's job for one game. The window follows it with
/// `start_run`.
pub fn queue(
    tool: Tool,
    action: Action,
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
    let job = job(tool, action, &panel).ok_or_else(|| {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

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
            Tool::SoundLog,
            Action::Add,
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
                tool,
                Action::Add,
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
    fn only_the_sound_log_can_be_taken_out_here() {
        let w = world();
        w.mark_installed();
        let err = queue(
            Tool::Vcrun,
            Action::Remove,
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
}
