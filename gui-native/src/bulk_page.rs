//! The Tools tables that act on many games at once (VC++ runtime, EAX Unified, Update builds): their words, which
//! games a button would act on, and how the list is filtered and sorted. Ports `components/BulkTable.svelte` and the
//! `*Table` strings in `lib/strings.ts`; the drawing is in `ui/tools.slint` and the runs in `main.rs`.

use eax_restore_gui_backend::bulk::{Action, Level, Tool};

/// How a table lets the player choose: a switch per game and an Apply button, a plain Install button per game, or
/// ticks and one button for the ticked games.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Switches,
    AddOnly,
    Ticks,
}

pub struct Text {
    /// None for DirectMusic, which has its own survey and job.
    pub tool: Option<Tool>,
    pub mode: Mode,
    pub lead: &'static str,
    /// The first column's heading.
    pub game: &'static str,
    pub none: &'static str,
    pub have: &'static str,
    pub lack: &'static str,
    pub will_do: &'static str,
    pub working: &'static str,
    pub add_one: &'static str,
    pub switch_all: &'static str,
    pub will_on: &'static str,
    pub will_off: &'static str,
    /// Sound logging only: the log level picker and the log files' size and delete links.
    pub logs: bool,
    pub cards: &'static [(&'static str, &'static [&'static str])],
}

pub const LOADING: &str = "Checking your games…";
pub const WAITING: &str = "Waiting";
pub const FAILED: &str = "Didn't finish";
pub const NO_MATCH: &str = "No games match.";
pub const NO_PREFIX: &str = "No prefix yet";
pub const NO_LAUNCHER: &str = "No launcher settings";
pub const NO_PREFIX_HINT: &str = "Launch it once, close it, and check again.";
pub const NO_LAUNCHER_HINT: &str = "There's nowhere to put the log for this game.";

pub fn games(n: usize) -> String {
    if n == 1 {
        "1 game".into()
    } else {
        format!("{n} games")
    }
}

pub const VCRUN: Text = Text {
    tool: Some(Tool::Vcrun),
    mode: Mode::Switches,
    game: "Game",
    lead: "The latest DSOAL builds need Microsoft's VC++ runtime, and Proton 9 and older don't include it. This installs it in, or removes it from, the Wine prefix of each game that has EAX restored.",
    none: "None of your games have EAX restored yet.",
    have: "Installed",
    lack: "Not installed",
    will_do: "Will install",
    working: "Working…",
    add_one: "",
    switch_all: "Switch on all that need it",
    will_on: "Will install",
    will_off: "Will remove",
    logs: false,
    cards: &[(
        "Good to know",
        &[
            "Games on Proton 10 or newer shouldn't need this.",
            "The first install downloads Microsoft's installer, so you need to be online.",
            "Removing it also removes any copy the prefix had before this app installed one.",
            "Installing or removing the runtime here doesn't change a game's other settings.",
        ],
    )],
};

pub const EAX_UNIFIED: Text = Text {
    tool: Some(Tool::EaxUnified),
    mode: Mode::AddOnly,
    game: "Game",
    lead: "Some games look for Creative's eax.dll, which Wine doesn't provide. This puts Creative's EAX Unified in the Wine prefix of each game that asks for it and has EAX restored.",
    none: "None of your games with EAX restored ask for EAX Unified.",
    have: "Installed",
    lack: "Not installed",
    will_do: "Will install",
    working: "Installing…",
    add_one: "Install",
    switch_all: "",
    will_on: "",
    will_off: "",
    logs: false,
    cards: &[(
        "Good to know",
        &[
            "A game that comes with its own eax.dll isn't listed.",
            "The first install downloads Creative's installer, so you need to be online.",
            "Installing EAX Unified here doesn't change a game's other settings.",
        ],
    )],
};

pub const UPDATE_BUILDS: Text = Text {
    tool: Some(Tool::UpdateBuilds),
    mode: Mode::Ticks,
    game: "Game",
    lead: "This swaps the DSOAL and OpenAL Soft files in each game that has EAX restored for the newest builds. Nothing else about the game's setup changes.",
    none: "None of your games have EAX restored yet.",
    have: "Up to date",
    lack: "Update available",
    will_do: "Will update",
    working: "Updating…",
    add_one: "",
    switch_all: "",
    will_on: "",
    will_off: "",
    logs: false,
    cards: &[(
        "Good to know",
        &[
            "Only the DSOAL and OpenAL Soft files are replaced. Settings, speakers and the launcher stay as they are.",
            "The first update downloads the new builds, so you need to be online.",
            "A game whose builds weren't recorded is always offered an update.",
            "A game that's running can't be updated, so close it first.",
        ],
    )],
};

pub const SOUND_LOG: Text = Text {
    tool: Some(Tool::SoundLog),
    mode: Mode::Switches,
    game: "Game",
    lead: "The sound log records how a game's sound is handled while it runs, which mainly helps when reporting a bug. Turn it on or off for each game below, choose how much it records, then apply.",
    none: "None of your games have EAX restored yet.",
    have: "On",
    lack: "Off",
    will_do: "Will turn on",
    working: "Working…",
    add_one: "",
    switch_all: "",
    will_on: "Will turn on",
    will_off: "Will turn off",
    logs: true,
    cards: &[
        (
            "Before you apply",
            &[
                "Steam, Heroic, Irori or Faugus has to be closed while the changes are applied. If one of them is open, the app will ask you to close it, then reopen it afterwards. Lutris can stay open.",
                "A game that's running has to be closed too.",
                "Start each game again from its launcher for the change to take effect.",
            ],
        ),
        (
            "Log levels",
            &[
                "Basic records startup, and which EAX versions the game asks for.",
                "Full records every EAX call the game makes. The log grows fast, and the game may stutter.",
                "A game without a Basic/Full picker only has the Basic log.",
            ],
        ),
    ],
};

pub const DIRECT_MUSIC: Text = Text {
    tool: None,
    mode: Mode::AddOnly,
    game: "Games that need it",
    lead: "Some games play their menu and level music through Microsoft's DirectMusic, which Wine doesn't fully provide, so the music is silent. This adds it to a game's Wine prefix. You don't need to restore EAX first.",
    none: "None of the games on this PC need DirectMusic.",
    have: "Installed",
    lack: "Not installed",
    will_do: "",
    working: "Installing…",
    add_one: "Add",
    switch_all: "",
    will_on: "",
    will_off: "",
    logs: false,
    cards: &[],
};

pub fn text_of(tool: i32) -> Option<&'static Text> {
    match tool {
        0 => Some(&SOUND_LOG),
        1 => Some(&VCRUN),
        2 => Some(&EAX_UNIFIED),
        3 => Some(&DIRECT_MUSIC),
        4 => Some(&UPDATE_BUILDS),
        _ => None,
    }
}

impl Text {
    /// The bottom button's words for this many games.
    pub fn apply(&self, n: usize) -> String {
        match (self.tool, n) {
            (Some(Tool::Vcrun | Tool::SoundLog), 0) => "Apply".into(),
            (Some(Tool::Vcrun | Tool::SoundLog), n) => format!("Apply to {}", games(n)),
            (Some(Tool::EaxUnified), 0) => "Install EAX Unified".into(),
            (Some(Tool::EaxUnified), n) => format!("Install EAX Unified in {}", games(n)),
            (None, 0) => "Add DirectMusic".into(),
            (None, n) => format!("Add DirectMusic to {}", games(n)),
            (_, 0) => "Update builds".into(),
            (_, n) => format!("Update {}", games(n)),
        }
    }

    /// The bar's summary: what pressing the button would do.
    pub fn changes(&self, n: usize) -> String {
        match (self.mode, n) {
            (Mode::AddOnly, 0) if self.tool.is_none() => "Nothing to add".into(),
            (Mode::AddOnly, n) if self.tool.is_none() => format!("{} to add", games(n)),
            (Mode::AddOnly, 0) => "Nothing to install".into(),
            (Mode::AddOnly, n) => format!("{} to install", games(n)),
            (Mode::Switches, 0) => "No changes".into(),
            (Mode::Switches, 1) => "1 change".into(),
            (Mode::Switches, n) => format!("{n} changes"),
            (Mode::Ticks, n) => format!("{} selected", games(n)),
        }
    }
}

/// A game's state in the table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Have,
    Lack,
    Blocked,
}

impl State {
    pub fn of(s: &str) -> Self {
        match s {
            "have" => Self::Have,
            "blocked" => Self::Blocked,
            _ => Self::Lack,
        }
    }
    /// Games that need the tool come first when sorting by status.
    fn rank(self) -> u8 {
        match self {
            Self::Lack => 0,
            Self::Blocked => 1,
            Self::Have => 2,
        }
    }
}

/// The part of a row the lists and the work are worked out from.
pub struct Line {
    pub key: String,
    pub name: String,
    pub state: State,
    /// The sound log's level while it's on.
    pub level: Option<Level>,
    /// The game has DSOAL's log, so the level can be chosen.
    pub has_levels: bool,
}

/// The level a game's log would have: the one picked, else the one it has, else the basic one.
pub fn level_of(l: &Line, picks: &std::collections::HashMap<String, Level>) -> Level {
    picks
        .get(&l.key)
        .copied()
        .or(l.level)
        .unwrap_or(Level::Basic)
}

/// Whether a game that has the log on is being moved to another level.
pub fn level_changed(l: &Line, on: bool, picks: &std::collections::HashMap<String, Level>) -> bool {
    l.state == State::Have
        && on
        && l.has_levels
        && level_of(l, picks) != l.level.unwrap_or(Level::Basic)
}

/// Which lines show: the search, the filter (0 all, 1 needs it, 2 has it), and the sort (by game or by status).
pub fn shown(
    lines: &[Line],
    query: &str,
    filter: i32,
    by_state: bool,
    descending: bool,
) -> Vec<usize> {
    let q = query.to_lowercase();
    let mut out: Vec<usize> = (0..lines.len())
        .filter(|&i| {
            let l = &lines[i];
            (q.is_empty() || l.name.to_lowercase().contains(&q))
                && match filter {
                    1 => l.state != State::Have,
                    2 => l.state == State::Have,
                    _ => true,
                }
        })
        .collect();
    let by_name = |a: &usize, b: &usize| {
        lines[*a]
            .name
            .to_lowercase()
            .cmp(&lines[*b].name.to_lowercase())
    };
    out.sort_by(|a, b| {
        if by_state {
            let o = lines[*a].state.rank().cmp(&lines[*b].state.rank());
            (if descending { o.reverse() } else { o }).then_with(|| by_name(a, b))
        } else {
            let o = by_name(a, b);
            if descending {
                o.reverse()
            } else {
                o
            }
        }
    });
    out
}

/// The games the bottom button acts on, and what it does to each. In switch mode that's the games whose switch has
/// been flipped; add-only, every shown game that lacks the tool; with ticks, the ticked games that lack it.
pub fn work(
    mode: Mode,
    lines: &[Line],
    shown: &[usize],
    ticked: &std::collections::HashSet<String>,
    want: &std::collections::HashMap<String, bool>,
    picks: &std::collections::HashMap<String, Level>,
) -> Vec<(String, Action, Option<Level>)> {
    shown
        .iter()
        .map(|&i| &lines[i])
        .filter_map(|l| match mode {
            Mode::Switches => {
                let now = l.state == State::Have;
                // A game whose switch hasn't been touched can still have a new level picked.
                let on = want.get(&l.key).copied().unwrap_or(now);
                let changed =
                    l.state != State::Blocked && (on != now || level_changed(l, on, picks));
                changed.then(|| {
                    (
                        l.key.clone(),
                        if on { Action::Add } else { Action::Remove },
                        on.then(|| level_of(l, picks)),
                    )
                })
            }
            Mode::AddOnly => (l.state == State::Lack).then(|| (l.key.clone(), Action::Add, None)),
            Mode::Ticks => (l.state == State::Lack && ticked.contains(&l.key))
                .then(|| (l.key.clone(), Action::Add, None)),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    fn line(key: &str, name: &str, state: State) -> Line {
        Line {
            key: key.into(),
            name: name.into(),
            state,
            level: None,
            has_levels: false,
        }
    }
    fn sample() -> Vec<Line> {
        vec![
            line("b", "Bioshock", State::Have),
            line("a", "Alpha Prime", State::Lack),
            line("c", "Crysis", State::Blocked),
            line("d", "Doom 3", State::Lack),
        ]
    }

    #[test]
    fn sorts_by_name_then_by_status_with_needing_first() {
        let l = sample();
        assert_eq!(shown(&l, "", 0, false, false), [1, 0, 2, 3]);
        assert_eq!(shown(&l, "", 0, false, true), [3, 2, 0, 1]);
        // Lack, blocked, have; ties by name.
        assert_eq!(shown(&l, "", 0, true, false), [1, 3, 2, 0]);
        assert_eq!(shown(&l, "", 0, true, true), [0, 2, 1, 3]);
    }

    #[test]
    fn search_and_filter_narrow_the_list() {
        let l = sample();
        assert_eq!(shown(&l, "DOOM", 0, false, false), [3]);
        // "Needs it" includes a blocked game, as the web's filter does.
        assert_eq!(shown(&l, "", 1, false, false), [1, 2, 3]);
        assert_eq!(shown(&l, "", 2, false, false), [0]);
    }

    #[test]
    fn switches_act_only_on_flipped_games() {
        let l = sample();
        let all = shown(&l, "", 0, false, false);
        let want: HashMap<String, bool> = [("a", true), ("b", false), ("c", true), ("d", false)]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        let w = work(
            Mode::Switches,
            &l,
            &all,
            &HashSet::new(),
            &want,
            &HashMap::new(),
        );
        // a on (was off), b off (was on); c is blocked; d stays off.
        assert_eq!(
            w,
            [
                ("a".to_string(), Action::Add, Some(Level::Basic)),
                ("b".to_string(), Action::Remove, None)
            ]
        );
    }

    #[test]
    fn add_only_and_ticks_take_games_that_lack_the_tool() {
        let l = sample();
        let all = shown(&l, "", 0, false, false);
        let none = HashSet::new();
        let w = work(
            Mode::AddOnly,
            &l,
            &all,
            &none,
            &HashMap::new(),
            &HashMap::new(),
        );
        assert_eq!(
            w.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
            ["a", "d"]
        );
        let ticked: HashSet<String> = ["d", "b", "c"].map(String::from).into();
        let w = work(
            Mode::Ticks,
            &l,
            &all,
            &ticked,
            &HashMap::new(),
            &HashMap::new(),
        );
        assert_eq!(w, [("d".to_string(), Action::Add, None)]);
        // A game the search hides isn't acted on.
        let some = shown(&l, "alpha", 0, false, false);
        assert_eq!(
            work(
                Mode::AddOnly,
                &l,
                &some,
                &none,
                &HashMap::new(),
                &HashMap::new()
            )
            .len(),
            1
        );
    }

    #[test]
    fn a_new_level_alone_is_a_change_only_for_a_game_with_the_log_on() {
        let mut l = sample();
        l[0].level = Some(Level::Basic);
        l[0].has_levels = true;
        l[1].has_levels = true;
        let all = shown(&l, "", 0, false, false);
        let picks: HashMap<String, Level> = [("b", Level::Full), ("a", Level::Full)]
            .map(|(k, v)| (k.to_string(), v))
            .into();
        let w = work(
            Mode::Switches,
            &l,
            &all,
            &HashSet::new(),
            &HashMap::new(),
            &picks,
        );
        // b has the log on at basic, so full is a change; a has it off, so a picked level alone does nothing.
        assert_eq!(w, [("b".to_string(), Action::Add, Some(Level::Full))]);
    }

    #[test]
    fn button_words_follow_the_count() {
        assert_eq!(VCRUN.apply(0), "Apply");
        assert_eq!(VCRUN.apply(2), "Apply to 2 games");
        assert_eq!(EAX_UNIFIED.apply(1), "Install EAX Unified in 1 game");
        assert_eq!(UPDATE_BUILDS.apply(3), "Update 3 games");
        assert_eq!(UPDATE_BUILDS.changes(1), "1 game selected");
        assert_eq!(VCRUN.changes(0), "No changes");
        assert_eq!(DIRECT_MUSIC.apply(2), "Add DirectMusic to 2 games");
        assert_eq!(DIRECT_MUSIC.changes(1), "1 game to add");
    }
}
