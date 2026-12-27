//! The Tools page "Uninstall" (the web's Manage installs): its words, and which games the list shows and in what
//! order. Ports `components/ManageInstalls.svelte` and `manageText` in `lib/strings.ts`; the drawing is in
//! `ui/tools.slint` and the runs in `main.rs`.

pub const NONE: &str = "No games were found on this PC.";
pub const NO_MATCH: &str = "No games match.";
pub const GOOD_TO_KNOW: &[&str] = &[
    "Uninstall removes the sound files EAX Restore put in the game and its prefix, and puts back the settings it changed.",
    "With more than one game ticked, each is uninstalled with the default choices. To change a game's choices, tick only that game.",
    "Delete prefix removes the game's whole Wine prefix, including any saves and settings kept inside it. The game folder isn't touched.",
    "A new prefix is made the next time you launch the game.",
];

pub struct Line {
    pub key: String,
    pub name: String,
    pub via: String,
    /// EAX is installed in it.
    pub has: bool,
}

pub fn selected(n: usize) -> String {
    if n == 1 {
        "1 game selected".into()
    } else {
        format!("{n} games selected")
    }
}

pub fn uninstall_selected(n: usize) -> String {
    match n {
        0 => "Uninstall".into(),
        1 => "Uninstall 1 game".into(),
        n => format!("Uninstall {n} games"),
    }
}

pub fn batch_title(n: usize, done: bool) -> String {
    if done {
        "Uninstall finished".into()
    } else if n == 1 {
        "Uninstalling 1 game…".into()
    } else {
        format!("Uninstalling {n} games…")
    }
}

/// How one game of a batch stands: 0 waiting, 1 working, 2 done, 3 didn't finish.
pub fn batch_chip(state: i32) -> &'static str {
    match state {
        0 => "Waiting",
        1 => "Working",
        2 => "Done",
        _ => "Didn't finish",
    }
}

pub fn all_done(n: usize) -> String {
    if n == 1 {
        "Uninstalled EAX from 1 game.".into()
    } else {
        format!("Uninstalled EAX from {n} games.")
    }
}

pub fn some_failed(done: usize, bad: usize) -> String {
    let bad = if bad == 1 {
        "1 game".to_string()
    } else {
        format!("{bad} games")
    };
    format!("Uninstalled EAX from {done}. {bad} didn't finish.")
}

/// The games on show: the launcher and search narrow the list, the filter (0 all, 1 EAX installed, 2 no EAX) and
/// the sort (0 game, 1 launcher, 2 EAX) order it. Ascending puts games with EAX first; ties fall back to the name.
pub fn shown(
    lines: &[Line],
    query: &str,
    filter: i32,
    launcher: &str,
    sort: i32,
    descending: bool,
) -> Vec<usize> {
    let kept: Vec<usize> = (0..lines.len())
        .filter(|&i| {
            let l = &lines[i];
            (launcher.is_empty() || l.via == launcher)
                && match filter {
                    1 => l.has,
                    2 => !l.has,
                    _ => true,
                }
        })
        .collect();
    // The launcher's name is searched with the game's, as the web does.
    let mut out = crate::search::narrow(kept, query, |&i| {
        format!("{} {}", lines[i].name, lines[i].via)
    });
    let name = |a: usize, b: usize| {
        lines[a]
            .name
            .to_lowercase()
            .cmp(&lines[b].name.to_lowercase())
    };
    let via = |a: usize, b: usize| {
        lines[a]
            .via
            .to_lowercase()
            .cmp(&lines[b].via.to_lowercase())
    };
    out.sort_by(|&a, &b| {
        let flip = |o: std::cmp::Ordering| if descending { o.reverse() } else { o };
        match sort {
            2 => flip(lines[b].has.cmp(&lines[a].has))
                .then_with(|| name(a, b))
                .then_with(|| via(a, b)),
            1 => flip(via(a, b)).then_with(|| name(a, b)),
            _ => flip(name(a, b)).then_with(|| via(a, b)),
        }
    });
    out
}

/// The distinct launchers, sorted.
pub fn launchers(lines: &[Line]) -> Vec<String> {
    let mut v: Vec<String> = lines
        .iter()
        .map(|l| l.via.clone())
        .filter(|v| !v.is_empty())
        .collect();
    v.sort();
    v.dedup();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(name: &str, via: &str, has: bool) -> Line {
        Line {
            key: format!("{name}|{via}"),
            name: name.into(),
            via: via.into(),
            has,
        }
    }
    fn sample() -> Vec<Line> {
        vec![
            line("Bioshock", "Steam", true),
            line("Alpha Prime", "Heroic", false),
            line("Alpha Prime", "Steam", true),
            line("Crysis", "Heroic", false),
        ]
    }

    #[test]
    fn a_game_two_launchers_run_is_listed_for_each() {
        let l = sample();
        // By name, ties by launcher.
        assert_eq!(shown(&l, "", 0, "", 0, false), [1, 2, 0, 3]);
        // Descending flips the name only; the two Alpha Primes stay in launcher order, as the web does.
        assert_eq!(shown(&l, "", 0, "", 0, true), [3, 0, 1, 2]);
    }

    #[test]
    fn eax_sort_puts_games_with_it_first() {
        let l = sample();
        assert_eq!(shown(&l, "", 0, "", 2, false), [2, 0, 1, 3]);
        assert_eq!(shown(&l, "", 0, "", 2, true), [1, 3, 2, 0]);
    }

    #[test]
    fn launcher_search_and_filter_narrow() {
        let l = sample();
        assert_eq!(shown(&l, "", 0, "Heroic", 0, false), [1, 3]);
        // The search matches the launcher's name too.
        assert_eq!(shown(&l, "steam", 0, "", 0, false), [2, 0]);
        assert_eq!(shown(&l, "", 1, "", 0, false), [2, 0]);
        assert_eq!(shown(&l, "", 2, "", 0, false), [1, 3]);
        assert_eq!(launchers(&l), ["Heroic", "Steam"]);
    }

    #[test]
    fn words_follow_the_count() {
        assert_eq!(uninstall_selected(0), "Uninstall");
        assert_eq!(uninstall_selected(3), "Uninstall 3 games");
        assert_eq!(selected(1), "1 game selected");
        assert_eq!(
            some_failed(2, 1),
            "Uninstalled EAX from 2. 1 game didn't finish."
        );
    }
}
