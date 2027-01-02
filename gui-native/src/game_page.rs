//! The Game page's lists, worked out from what has been read: the tabs, the Checks tab's rows and the link
//! to it.

use crate::backend::detail::{GameDetail, SettingInfo};
use crate::backend::install::{ExtrasOn, SetupDto};
use crate::backend::status::StatusDto;

/// One line of the Checks tab. `level` is 0 ok, 1 warn, 2 fail, 3 not checked; `link` is 1 when the value
/// opens the game's folder and 2 when it opens its Wine prefix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckLine {
    pub level: i32,
    pub label: String,
    pub value: String,
    pub link: i32,
}

pub const OPEN_GAME_FOLDER: i32 = 1;
pub const OPEN_PREFIX: i32 = 2;

fn level(l: &str) -> i32 {
    match l {
        "ok" => 0,
        "warn" => 1,
        "fail" => 2,
        _ => 3,
    }
}

/// The checks as the tab lists them: the files a retail copy was recognised by come first, as passed checks.
pub fn check_lines(s: &StatusDto) -> Vec<CheckLine> {
    let found = s.identified.iter().flat_map(|i| {
        let label = if i.by == "markers" {
            "Game file"
        } else {
            "Program"
        };
        i.files.iter().map(move |f| CheckLine {
            level: 0,
            label: label.into(),
            value: f.clone(),
            link: 0,
        })
    });
    let checks = s.checks.iter().map(|c| CheckLine {
        level: level(c.level),
        // Written out here only: the engine's labels are short for the script's columns.
        label: match c.label.as_str() {
            "Exe" => "Executable",
            "Arch" => "Architecture",
            "Config" => "Configuration",
            other => other,
        }
        .into(),
        value: c.value.clone(),
        link: match c.label.as_str() {
            "Location" => OPEN_GAME_FOLDER,
            "Prefix" if s.prefix.is_some() => OPEN_PREFIX,
            _ => 0,
        },
    });
    found.chain(checks).collect()
}

/// The link under the status box: how many checks passed, and how many need a look.
pub fn checks_link(s: &StatusDto) -> String {
    let passed = s.checks.iter().filter(|c| c.level == "ok").count();
    let review = s.checks.len() - passed;
    format!(
        "{}{passed} {} passed",
        if review > 0 {
            format!("{review} to review, ")
        } else {
            String::new()
        },
        if passed == 1 { "check" } else { "checks" }
    )
}

/// One choice on the Restore EAX tab: a row with a dropdown. `hint` is the chosen option's own help and
/// `hint_longest` the longest of them, so the row keeps its height whichever is chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub kind: String,
    pub title: String,
    pub hint: String,
    pub hint_longest: String,
    pub about: String,
    pub widest: String,
    pub options: Vec<String>,
    pub selected: usize,
}

/// A "Latest" build choice names no version, in the setup's dropdowns as in Settings.
pub fn latest_only(label: &str) -> &str {
    if label.starts_with("Latest") {
        "Latest"
    } else {
        label
    }
}

/// The tab's cards: each section's title and its choices.
pub fn choice_sections(s: &SetupDto) -> Vec<(String, Vec<Choice>)> {
    s.sections
        .iter()
        .map(|sec| {
            let rows = sec
                .rows
                .iter()
                .map(|r| {
                    let helps = || r.options.iter().map(|o| o.help.as_str());
                    Choice {
                        kind: r.kind.clone(),
                        title: if r.detected {
                            format!("{} · Detected", r.title)
                        } else {
                            r.title.clone()
                        },
                        hint: r
                            .options
                            .get(r.chosen)
                            .map(|o| o.help.clone())
                            .unwrap_or_default(),
                        hint_longest: helps().max_by_key(|h| h.len()).unwrap_or("").to_string(),
                        about: String::new(),
                        widest: r
                            .options
                            .iter()
                            .map(|o| latest_only(&o.label))
                            .max_by_key(|l| l.len())
                            .unwrap_or("")
                            .to_string(),
                        options: r
                            .options
                            .iter()
                            .map(|o| latest_only(&o.label).into())
                            .collect(),
                        selected: r.chosen,
                    }
                })
                .collect();
            (sec.title.clone(), rows)
        })
        .collect()
}

/// One row of the rail: what the install will use for a choice, and whether that differs from what's in now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RailLine {
    pub title: String,
    pub value: String,
    pub changed: bool,
    /// A real choice, which opens its tab; a placeholder stands where there's nothing to choose yet.
    pub enabled: bool,
    /// The tab a click opens: "restore", "audio" or "optional"; empty for a placeholder.
    pub tab: String,
}

/// The icon that stands for a row's value, as `RailLine.mark` numbers them; 0 keeps the words.
pub fn mark(value: &str) -> i32 {
    match value {
        "On" | "Use them" | "Already there" => 1,
        "Off" | "Skip" | "Leave it alone" | "Leave them out" => 2,
        "Install it" => 3,
        _ => 0,
    }
}

/// Every row the engine can offer for an install, in the order the setup lists them. The rail shows all of them
/// for every game, so its size never depends on the game; the ones a game doesn't use are greyed out.
const ALL_ROWS: [&str; 15] = [
    "Audio engine",
    "DSOAL build",
    "OpenAL Soft build",
    "Architecture",
    "Profile's sound values",
    "VC++ runtime",
    "EAX Unified",
    "DirectMusic",
    "Speakers",
    "COM routing",
    "Max sources",
    "CPU thread limit",
    "DLL override",
    "Game settings",
    "Optional",
];

/// The rail's rows: every possible one, with this game's choice where it has one and "N/A", greyed, where it
/// doesn't. `loading` is the install page still opening, when nothing is known yet and each shows a dash.
pub fn rail_rows(s: Option<&SetupDto>, loading: bool) -> Vec<RailLine> {
    let real = s
        .filter(|s| s.gate.is_none())
        .map(rail_lines)
        .unwrap_or_default();
    let mut rows: Vec<RailLine> = ALL_ROWS
        .iter()
        .map(|t| {
            real.iter()
                .find(|r| r.title == *t)
                .cloned()
                .unwrap_or_else(|| RailLine {
                    title: (*t).into(),
                    value: if loading { "–" } else { "N/A" }.into(),
                    changed: false,
                    enabled: false,
                    tab: String::new(),
                })
        })
        .collect();
    // A row this list doesn't know about still shows, after the rest.
    rows.extend(
        real.into_iter()
            .filter(|r| !ALL_ROWS.contains(&r.title.as_str())),
    );
    rows
}

/// One row for each choice the install will use, then how many game settings and optional ones are on.
pub fn rail_lines(s: &SetupDto) -> Vec<RailLine> {
    let mut rows: Vec<RailLine> = s
        .sections
        .iter()
        .flat_map(|sec| &sec.rows)
        .map(|r| RailLine {
            title: r.title.clone(),
            value: r
                .options
                .get(r.chosen)
                .map(|o| o.label.clone())
                .unwrap_or_default(),
            changed: r.chosen != r.original,
            enabled: true,
            tab: "restore".into(),
        })
        .collect();
    for (category, title, tab) in [
        ("audio", "Game settings", "audio"),
        ("optional", "Optional", "optional"),
    ] {
        let list: Vec<_> = s
            .settings
            .iter()
            .filter(|x| x.category == category)
            .collect();
        if !list.is_empty() {
            rows.push(RailLine {
                title: title.into(),
                value: format!("{} on", list.iter().filter(|x| x.ticked).count()),
                changed: false,
                enabled: true,
                tab: tab.into(),
            });
        }
    }
    rows
}

/// Whether the game has the fix in: the checks say it's on or list what's in, or
/// (before they have been read) the card says it's enabled.
pub fn is_installed(status: Option<&StatusDto>, card_status: i32) -> bool {
    match status {
        Some(s) => s.enabled || !s.installed.is_empty(),
        None => card_status == 0,
    }
}

/// The uninstall's note on a prefix other games use.
pub fn shared_text(n: usize) -> String {
    if n == 1 {
        "1 other game uses this prefix, so its shared files stay.".into()
    } else {
        format!("{n} other games use this prefix, so its shared files stay.")
    }
}

/// The uninstall's notes on what else it touches; empty when it touches nothing else.
pub fn uninstall_note(name: &str, u: &eax_restore_gui_backend::review::UninstallDto) -> String {
    let mut notes = Vec::new();
    if let Some((last, rest)) = u.also_in.split_last() {
        let from = if rest.len() == 1 {
            "both"
        } else {
            "all of them"
        };
        notes.push(format!(
            "{} and {last} share {name}'s folder, so uninstalling removes EAX from {from}.",
            rest.join(", ")
        ));
    }
    if u.shared_with > 0 {
        notes.push(shared_text(u.shared_with));
    }
    notes.join("\n")
}

/// One setting on the Game settings or Optional tab, or an extra on the former. `switch` is whether it has a
/// live switch (the install knows it); `status` says why it can't be flipped when it can't.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingItem {
    pub title: String,
    /// Label and tone: 0 verified, 1 unverified, 2 a limit on who it's for.
    pub badges: Vec<(String, i32)>,
    pub reason: String,
    pub follow_up: String,
    /// Lines shown as they are, in a box (OpenAL Soft's values).
    pub code: String,
    /// What it edits: file name, where, and the lines.
    pub files: Vec<(String, String, String)>,
    pub switch: bool,
    pub ticked: bool,
    pub tickable: bool,
    pub status: String,
    pub state: i32,
    pub note: String,
}

fn verified_badge(verified: bool) -> (String, i32) {
    if verified {
        ("Verified".into(), 0)
    } else {
        ("Unverified".into(), 1)
    }
}

fn setting_status(s: &str) -> &'static str {
    match s {
        "already" => "Already set",
        "applied" => "Already set by this app",
        "missing" => "Waiting for the game to create its file",
        "absent" => "This version doesn't have that file",
        "skip" => "Doesn't apply here",
        "invalid" => "Skipped",
        _ => "",
    }
}

/// The settings of one category as the tab lists them, each with the install's switch when it knows the setting.
pub fn setting_items(
    infos: &[SettingInfo],
    setup: Option<&SetupDto>,
    category: &str,
    store: &str,
) -> Vec<SettingItem> {
    infos
        .iter()
        .map(|i| {
            let now = setup.and_then(|s| {
                s.settings
                    .iter()
                    .find(|x| x.category == category && x.title == i.title)
            });
            let mut badges = vec![verified_badge(i.verified)];
            if !i.speakers.is_empty() {
                badges.push((format!("Only for {}", i.speakers.join(" or ")), 2));
            }
            if i.store_only {
                badges.push((format!("Only on {store}"), 2));
            }
            SettingItem {
                title: i.title.clone(),
                badges,
                reason: i.reason.clone(),
                follow_up: i.follow_up.clone(),
                code: String::new(),
                files: i
                    .files
                    .iter()
                    .map(|f| (f.name.clone(), f.place.clone(), f.lines.join("\n")))
                    .collect(),
                switch: now.is_some(),
                ticked: now.is_some_and(|n| n.ticked),
                tickable: now.is_some_and(|n| n.tickable),
                status: now
                    .filter(|n| !n.tickable)
                    .map(|n| setting_status(n.status).to_string())
                    .unwrap_or_default(),
                ..Default::default()
            }
        })
        .collect()
}

/// What the Game settings tab lists after the database's own settings: OpenAL Soft's values, and a note for
/// each tool the game's install leans on.
/// Each says on or off once the game has been read.
pub fn audio_extras(d: &GameDetail, setup: Option<&SetupDto>) -> Vec<SettingItem> {
    // Not installed, all of them are off.
    let state = |pick: fn(&ExtrasOn) -> bool| match setup {
        Some(s) if s.extras_on.as_ref().is_some_and(pick) => 2,
        Some(_) => 1,
        None => 0,
    };
    let mut items = Vec::new();
    if !d.openal.is_empty() {
        items.push(SettingItem {
            title: "OpenAL Soft settings".into(),
            state: state(|x| x.profile_values),
            badges: vec![verified_badge(d.openal_verified)],
            reason: d
                .openal
                .iter()
                .filter(|v| !v.help.is_empty())
                .map(|v| v.help.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            files: vec![(
                "alsoft.ini".into(),
                String::new(),
                d.openal
                    .iter()
                    .map(|v| format!("[{}] {} = {}", v.section, v.key, v.value))
                    .collect::<Vec<_>>()
                    .join("\n"),
            )],
            note:
                "1 file. Uninstall removes it, or puts back the alsoft.ini that was there before."
                    .into(),
            ..Default::default()
        });
    }
    if d.eax_unified {
        items.push(SettingItem {
            title: "EAX Unified".into(),
            state: state(|x| x.eax_unified),
            reason: "Put Creative's EAX Unified into a game's prefix, for a game that looks for Creative's eax.dll.".into(),
            ..Default::default()
        });
    }
    if d.directmusic {
        items.push(SettingItem {
            title: "DirectMusic".into(),
            state: state(|x| x.directmusic),
            reason: "Put Microsoft's DirectMusic into a game's prefix, for a game whose music is silent without it.".into(),
            ..Default::default()
        });
    }
    items
}

/// How many entries the Game settings tab lists (its tab's count); none for a game with nothing to restore.
pub fn audio_count(d: &GameDetail, offers: bool) -> usize {
    if offers {
        d.audio_settings.len()
            + usize::from(!d.openal.is_empty())
            + usize::from(d.eax_unified)
            + usize::from(d.directmusic)
    } else {
        0
    }
}

/// A settings tab's cards and the line over them. Without the fix in, nothing is on yet and there is nothing to
/// switch, so each card only says it's off.
pub fn on_page(mut items: Vec<SettingItem>, installed: Option<bool>) -> (Vec<SettingItem>, String) {
    // Not read yet, or not on this PC: there's nothing to say about what's on.
    let Some(installed) = installed else {
        return (items, String::new());
    };
    if !installed {
        for i in items.iter_mut().filter(|i| i.switch) {
            i.switch = false;
            i.state = 1;
        }
        return (
            items,
            "None of these are on yet. You choose them when you restore EAX.".into(),
        );
    }
    // Switches, and the cards that only say which they are.
    let listed = items.iter().filter(|i| i.switch || i.state > 0);
    let on = listed
        .clone()
        .filter(|i| (i.switch && i.ticked) || i.state == 2)
        .count();
    let line = match listed.count() {
        0 => String::new(),
        n => format!("{on} of {n} on"),
    };
    (items, line)
}

/// The tabs a game gets so far, in order: `(id, label, count)`, count 0 for none.
/// `audio` and `optional` are how many settings each of those tabs lists. `checks` is how many checks have been read (`None` before they have); `on_pc` is whether the game is here.
pub fn tab_list(
    audio: usize,
    optional: usize,
    patches: usize,
    sources: usize,
    checks: Option<usize>,
    on_pc: bool,
) -> Vec<(&'static str, &'static str, usize)> {
    let mut tabs = vec![("overview", "Overview", 0)];
    if audio > 0 {
        tabs.push(("audio", "Game settings", audio));
    }
    if optional > 0 {
        tabs.push(("optional", "Optional", optional));
    }
    if patches > 0 {
        tabs.push(("patches", "Patches", patches));
    }
    if sources > 0 {
        tabs.push(("sources", "Sources", sources));
    }
    if let Some(n) = checks {
        tabs.push(("checks", "Checks", n));
    }
    if on_pc {
        tabs.push(("files", "Files", 0));
    }
    tabs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::install::CheckDto;
    use crate::backend::status::Identified;

    fn dto(checks: &[(&'static str, &str, &str)]) -> StatusDto {
        StatusDto {
            unfinished: None,
            misplaced: false,
            missing: None,
            gate: None,
            gate_lines: vec![],
            how_to: None,
            cant_roll_back: None,
            launch: None,
            exes: Vec::new(),
            on_rollback_build: false,
            problem: None,
            blocked: false,
            checks: checks
                .iter()
                .map(|(level, label, value)| CheckDto {
                    level,
                    label: label.to_string(),
                    value: value.to_string(),
                })
                .collect(),
            warnings: vec![],
            failures: vec![],
            enabled: false,
            installed: vec![],
            update: None,
            folder: String::new(),
            prefix: Some("~/p".into()),
            identified: None,
        }
    }

    #[test]
    fn the_link_counts_what_passed_and_what_needs_a_look() {
        let s = dto(&[("ok", "A", ""), ("warn", "B", ""), ("fail", "C", "")]);
        assert_eq!(checks_link(&s), "2 to review, 1 check passed");
        let s = dto(&[("ok", "A", ""), ("ok", "B", "")]);
        assert_eq!(checks_link(&s), "2 checks passed");
        assert_eq!(checks_link(&dto(&[])), "0 checks passed");
    }

    #[test]
    fn the_rows_open_the_folders_and_list_a_retail_copys_files_first() {
        let mut s = dto(&[
            ("ok", "Location", "~/g"),
            ("warn", "Prefix", "~/p"),
            ("unknown", "X", "?"),
        ]);
        s.identified = Some(Identified {
            by: "markers",
            files: vec!["a.dat".into()],
        });
        let rows = check_lines(&s);
        assert_eq!(
            rows[0],
            CheckLine {
                level: 0,
                label: "Game file".into(),
                value: "a.dat".into(),
                link: 0
            }
        );
        assert_eq!(
            rows.iter()
                .map(|r| (r.label.as_str(), r.level, r.link))
                .collect::<Vec<_>>(),
            [
                ("Game file", 0, 0),
                ("Location", 0, 1),
                ("Prefix", 1, 2),
                ("X", 3, 0)
            ]
        );
        // With no prefix on disk there is nothing to open.
        s.prefix = None;
        assert_eq!(check_lines(&s)[2].link, 0);
        s.identified = Some(Identified {
            by: "exe",
            files: vec!["g.exe".into()],
        });
        assert_eq!(check_lines(&s)[0].label, "Program");
    }

    #[test]
    fn a_game_without_the_fix_shows_no_switches() {
        let item = |ticked| SettingItem {
            switch: true,
            ticked,
            ..Default::default()
        };
        let (items, line) = on_page(vec![item(true)], Some(false));
        assert_eq!((items[0].switch, items[0].state), (false, 1));
        assert_eq!(
            line,
            "None of these are on yet. You choose them when you restore EAX."
        );
        let (items, line) = on_page(vec![item(true), item(false)], Some(true));
        assert!(items.iter().all(|i| i.switch));
        assert_eq!(line, "1 of 2 on");
        assert_eq!(on_page(vec![item(true)], None).1, "");
    }

    #[test]
    fn the_tabs_follow_what_is_known() {
        fn ids(t: Vec<(&'static str, &'static str, usize)>) -> Vec<&'static str> {
            t.into_iter().map(|x| x.0).collect()
        }
        assert_eq!(ids(tab_list(0, 0, 0, 0, None, true)), ["overview", "files"]);
        assert_eq!(
            ids(tab_list(3, 2, 1, 2, Some(5), true)),
            ["overview", "audio", "optional", "patches", "sources", "checks", "files"]
        );
        // Empty tabs are left out.
        assert_eq!(
            ids(tab_list(0, 0, 0, 1, None, false)),
            ["overview", "sources"]
        );
    }

    #[test]
    fn a_card_that_only_says_on_or_off_is_counted_with_the_switches() {
        let card = |switch, ticked, state| SettingItem {
            switch,
            ticked,
            state,
            ..Default::default()
        };
        let items = vec![
            card(true, true, 0),
            card(false, false, 2),
            card(false, false, 1),
        ];
        assert_eq!(on_page(items.clone(), Some(true)).1, "2 of 3 on");
    }

    fn setup(rows: Vec<(&str, usize, usize, bool)>) -> SetupDto {
        use crate::backend::install::{OptionDto, RowDto, SectionDto};
        SetupDto {
            api_conflict: None,
            extras_on: None,
            paths: Vec::new(),
            launcher: None,
            key: "k".into(),
            name: "G".into(),
            installed: false,
            gate: None,
            problem: None,
            stopped: false,
            verdict: String::new(),
            checks: vec![],
            sections: vec![SectionDto {
                title: "Engine".into(),
                rows: rows
                    .into_iter()
                    .map(|(title, chosen, original, detected)| RowDto {
                        kind: title.to_lowercase(),
                        title: title.into(),
                        options: vec![
                            OptionDto {
                                label: "A".into(),
                                help: "short".into(),
                            },
                            OptionDto {
                                label: "Longer".into(),
                                help: "the longest help".into(),
                            },
                        ],
                        chosen,
                        original,
                        detected,
                    })
                    .collect(),
            }],
            settings: vec![],
            sound_log: None,
            sound_log_levels: false,
            sound_log_level: "basic",
            changed: false,
            caution: false,
        }
    }

    #[test]
    fn a_choice_carries_its_help_and_room_for_the_longest() {
        let s = setup(vec![("Speakers", 0, 0, true), ("Build", 1, 0, false)]);
        let sections = choice_sections(&s);
        assert_eq!(sections.len(), 1);
        let rows = &sections[0].1;
        assert_eq!(rows[0].title, "Speakers · Detected");
        assert_eq!(
            (rows[0].hint.as_str(), rows[0].hint_longest.as_str()),
            ("short", "the longest help")
        );
        assert_eq!((rows[0].widest.as_str(), rows[1].selected), ("Longer", 1));
    }

    #[test]
    fn latest_names_no_version() {
        assert_eq!(latest_only("Latest 1.25.2-33cf14b8 (2026-12-28)"), "Latest");
        assert_eq!(latest_only("DSOAL r697"), "DSOAL r697");
    }

    #[test]
    fn a_yes_or_no_value_gets_an_icon_and_the_rest_keep_their_words() {
        assert_eq!(
            ["Use them", "Skip", "Install it", "32-bit", "N/A"].map(mark),
            [1, 2, 3, 0, 0]
        );
    }

    #[test]
    fn the_rail_shows_each_choice_and_marks_what_changed() {
        let s = setup(vec![("Speakers", 0, 0, false), ("Build", 1, 0, false)]);
        let rail = rail_lines(&s);
        assert_eq!(
            rail[0],
            RailLine {
                title: "Speakers".into(),
                value: "A".into(),
                changed: false,
                enabled: true,
                tab: "restore".into()
            }
        );
        assert_eq!((rail[1].value.as_str(), rail[1].changed), ("Longer", true));
    }

    fn live(
        title: &str,
        category: &'static str,
        ticked: bool,
        tickable: bool,
        status: &'static str,
    ) -> crate::backend::install::SettingRowDto {
        crate::backend::install::SettingRowDto {
            title: title.into(),
            category,
            reason: String::new(),
            follow_up: String::new(),
            ticked,
            tickable,
            status,
        }
    }

    #[test]
    fn a_game_counts_as_installed_from_the_checks_or_else_its_card() {
        let mut s = dto(&[]);
        assert!(!is_installed(Some(&s), 0));
        s.enabled = true;
        assert!(is_installed(Some(&s), 1));
        s.enabled = false;
        s.installed = vec!["DSOAL".into()];
        assert!(is_installed(Some(&s), 1));
        assert!(is_installed(None, 0));
        assert!(!is_installed(None, 1));
        assert_eq!(
            shared_text(1),
            "1 other game uses this prefix, so its shared files stay."
        );
        assert!(shared_text(3).starts_with("3 other games use"));
    }

    #[test]
    fn the_rail_counts_the_settings_that_are_on_and_opens_their_tabs() {
        let mut s = setup(vec![("Speakers", 0, 0, false)]);
        s.settings = vec![
            live("A", "audio", true, true, "offer"),
            live("B", "audio", false, true, "offer"),
            live("C", "optional", true, true, "offer"),
        ];
        let rail = rail_lines(&s);
        let tail: Vec<_> = rail[1..]
            .iter()
            .map(|r| (r.title.as_str(), r.value.as_str(), r.tab.as_str()))
            .collect();
        assert_eq!(
            tail,
            [
                ("Game settings", "1 on", "audio"),
                ("Optional", "1 on", "optional")
            ]
        );
        // A game with no settings of a kind has no row for it live; the rail still lists it, greyed.
        let rows = rail_rows(Some(&setup(vec![])), false);
        assert!(rows[13..].iter().all(|r| !r.enabled && r.value == "N/A"));
    }

    fn info(title: &str, speakers: &[&str], store_only: bool, verified: bool) -> SettingInfo {
        SettingInfo {
            title: title.into(),
            reason: "why".into(),
            follow_up: String::new(),
            verified,
            speakers: speakers.iter().map(|s| s.to_string()).collect(),
            store_only,
            files: vec![],
        }
    }

    #[test]
    fn a_setting_has_a_switch_only_when_the_install_knows_it() {
        let infos = [
            info("Plain", &[], false, true),
            info("Fussy", &["Stereo", "Headphones"], true, false),
        ];
        let none = setting_items(&infos, None, "audio", "Steam");
        assert!(none.iter().all(|i| !i.switch));
        assert_eq!(none[0].badges, [("Verified".to_string(), 0)]);
        assert_eq!(
            none[1].badges,
            [
                ("Unverified".to_string(), 1),
                ("Only for Stereo or Headphones".to_string(), 2),
                ("Only on Steam".to_string(), 2)
            ]
        );
        let mut s = setup(vec![]);
        s.settings = vec![
            live("Plain", "audio", true, true, "offer"),
            live("Fussy", "audio", false, false, "already"),
            // The same title in the other category isn't this one.
            live("Plain", "optional", false, true, "offer"),
        ];
        let now = setting_items(&infos, Some(&s), "audio", "Steam");
        assert_eq!(
            (now[0].switch, now[0].ticked, now[0].tickable),
            (true, true, true)
        );
        assert_eq!(now[0].status, "");
        assert_eq!(
            (now[1].tickable, now[1].status.as_str()),
            (false, "Already set")
        );
    }

    #[test]
    fn the_rail_always_lists_every_row_greying_those_a_game_doesnt_use() {
        // Opening: every row, with a dash.
        let loading = rail_rows(None, true);
        assert_eq!(loading.len(), 15);
        assert!(loading.iter().all(|r| !r.enabled && r.value == "–"));
        // Nothing to choose, or gated: every row, N/A.
        let none = rail_rows(None, false);
        assert!(none.iter().all(|r| !r.enabled && r.value == "N/A"));
        let mut gated = setup(vec![("Speakers", 0, 0, false)]);
        gated.gate = Some(vec!["Run it once.".into()]);
        assert!(rail_rows(Some(&gated), false).iter().all(|r| !r.enabled));
        // A game with a few choices: the same 15 rows, those it has live and in place, the rest N/A.
        let some = rail_rows(Some(&setup(vec![("Speakers", 1, 0, false)])), false);
        assert_eq!(some.len(), 15);
        let speakers = some.iter().position(|r| r.title == "Speakers").unwrap();
        assert_eq!(speakers, 8);
        assert!(
            some[speakers].enabled && some[speakers].changed && some[speakers].value == "Longer"
        );
        assert_eq!(some.iter().filter(|r| r.enabled).count(), 1);
        assert_eq!(some[0].value, "N/A");
        // A row the list doesn't know is kept, after the others.
        let odd = rail_rows(Some(&setup(vec![("Brand new", 0, 0, false)])), false);
        assert_eq!((odd.len(), odd[15].title.as_str()), (16, "Brand new"));
    }
}

#[cfg(test)]
mod shared_folder_tests {
    use super::*;

    #[test]
    fn the_uninstall_note_names_every_launcher_that_shares_the_folder() {
        let mut u = eax_restore_gui_backend::review::UninstallDto {
            files: vec![],
            groups: vec![],
            directmusic: false,
            replaced: vec![],
            shared_with: 0,
            also_in: vec![],
            options: vec![],
        };
        assert_eq!(uninstall_note("Deus Ex", &u), "");
        u.also_in = vec!["Steam".into(), "Heroic".into()];
        assert_eq!(
            uninstall_note("Deus Ex", &u),
            "Steam and Heroic share Deus Ex's folder, so uninstalling removes EAX from both."
        );
        u.also_in.push("Lutris".into());
        assert_eq!(
            uninstall_note("Deus Ex", &u),
            "Steam, Heroic and Lutris share Deus Ex's folder, so uninstalling removes EAX from all of them."
        );
    }
}
