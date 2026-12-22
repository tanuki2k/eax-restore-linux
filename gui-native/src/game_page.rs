//! The Game page's lists, worked out from what has been read: the tabs, the Checks tab's rows and the link
//! to it. Ports of `GameDetail.svelte`'s `tabs` and `gamePage.ts`'s `checksLink`.

use crate::backend::install::SetupDto;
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
        label: c.label.clone(),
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
    pub widest: String,
    pub options: Vec<String>,
    pub selected: usize,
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
                        widest: r
                            .options
                            .iter()
                            .map(|o| o.label.as_str())
                            .max_by_key(|l| l.len())
                            .unwrap_or("")
                            .to_string(),
                        options: r.options.iter().map(|o| o.label.clone()).collect(),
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
    /// A real choice, which opens the Restore EAX tab; a placeholder stands where there's nothing to choose yet.
    pub enabled: bool,
}

/// Every row the engine can offer for an install, in the order the setup lists them. The rail shows all of them
/// for every game, so its size never depends on the game; the ones a game doesn't use are greyed out.
const ALL_ROWS: [&str; 13] = [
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

/// One row for each choice the install will use. (The web rail ends with a count of the game settings and the
/// optional ones turned on; those come with their tabs.)
pub fn rail_lines(s: &SetupDto) -> Vec<RailLine> {
    s.sections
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
        })
        .collect()
}

/// The tabs a game gets so far, in the web page's order: `(id, label, count)`, count 0 for none.
/// `session` is whether there's an install to choose for. `checks` is how many checks have been read (`None` before they have); `on_pc` is whether the game is here.
pub fn tab_list(
    session: bool,
    sources: usize,
    checks: Option<usize>,
    on_pc: bool,
) -> Vec<(&'static str, &'static str, usize)> {
    let mut tabs = vec![("overview", "Overview", 0)];
    if session {
        tabs.push(("restore", "Restore EAX", 0));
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
            gate: None,
            gate_lines: vec![],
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
    fn the_tabs_follow_what_is_known() {
        fn ids(t: Vec<(&'static str, &'static str, usize)>) -> Vec<&'static str> {
            t.into_iter().map(|x| x.0).collect()
        }
        assert_eq!(ids(tab_list(false, 0, None, true)), ["overview", "files"]);
        assert_eq!(
            ids(tab_list(true, 2, Some(5), true)),
            ["overview", "restore", "sources", "checks", "files"]
        );
        assert_eq!(
            ids(tab_list(false, 1, None, false)),
            ["overview", "sources"]
        );
        assert_eq!(
            tab_list(false, 2, Some(5), true)[2],
            ("checks", "Checks", 5)
        );
    }

    fn setup(rows: Vec<(&str, usize, usize, bool)>) -> SetupDto {
        use crate::backend::install::{OptionDto, RowDto, SectionDto};
        SetupDto {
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
    fn the_rail_shows_each_choice_and_marks_what_changed() {
        let s = setup(vec![("Speakers", 0, 0, false), ("Build", 1, 0, false)]);
        let rail = rail_lines(&s);
        assert_eq!(
            rail[0],
            RailLine {
                title: "Speakers".into(),
                value: "A".into(),
                changed: false,
                enabled: true
            }
        );
        assert_eq!((rail[1].value.as_str(), rail[1].changed), ("Longer", true));
    }

    #[test]
    fn the_rail_always_lists_every_row_greying_those_a_game_doesnt_use() {
        // Opening: every row, with a dash.
        let loading = rail_rows(None, true);
        assert_eq!(loading.len(), 13);
        assert!(loading.iter().all(|r| !r.enabled && r.value == "–"));
        // Nothing to choose, or gated: every row, N/A.
        let none = rail_rows(None, false);
        assert!(none.iter().all(|r| !r.enabled && r.value == "N/A"));
        let mut gated = setup(vec![("Speakers", 0, 0, false)]);
        gated.gate = Some(vec!["Run it once.".into()]);
        assert!(rail_rows(Some(&gated), false).iter().all(|r| !r.enabled));
        // A game with a few choices: the same 13 rows, those it has live and in place, the rest N/A.
        let some = rail_rows(Some(&setup(vec![("Speakers", 1, 0, false)])), false);
        assert_eq!(some.len(), 13);
        let speakers = some.iter().position(|r| r.title == "Speakers").unwrap();
        assert_eq!(speakers, 8);
        assert!(
            some[speakers].enabled && some[speakers].changed && some[speakers].value == "Longer"
        );
        assert_eq!(some.iter().filter(|r| r.enabled).count(), 1);
        assert_eq!(some[0].value, "N/A");
        // A row the list doesn't know is kept, after the others.
        let odd = rail_rows(Some(&setup(vec![("Brand new", 0, 0, false)])), false);
        assert_eq!((odd.len(), odd[13].title.as_str()), (14, "Brand new"));
    }
}
