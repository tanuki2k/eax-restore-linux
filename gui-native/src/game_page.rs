//! The Game page's lists, worked out from what has been read: the tabs, the Checks tab's rows and the link
//! to it. Ports of `GameDetail.svelte`'s `tabs` and `gamePage.ts`'s `checksLink`.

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

/// The tabs a game gets so far, in the web page's order: `(id, label, count)`, count 0 for none.
/// `checks` is how many checks have been read (`None` before they have); `on_pc` is whether the game is here.
pub fn tab_list(
    sources: usize,
    checks: Option<usize>,
    on_pc: bool,
) -> Vec<(&'static str, &'static str, usize)> {
    let mut tabs = vec![("overview", "Overview", 0)];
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
        assert_eq!(ids(tab_list(0, None, true)), ["overview", "files"]);
        assert_eq!(
            ids(tab_list(2, Some(5), true)),
            ["overview", "sources", "checks", "files"]
        );
        assert_eq!(ids(tab_list(1, None, false)), ["overview", "sources"]);
        assert_eq!(tab_list(2, Some(5), true)[2], ("checks", "Checks", 5));
    }
}
