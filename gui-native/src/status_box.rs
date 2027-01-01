//! What the Game page's status box says. The facts come from the engine's checks and the database; only the
//! headlines are written here.

use crate::backend::detail::GameDetail;
use crate::backend::status::{Concern, StatusDto};

/// The box's colour, as the page draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    None,
    Ready,
    Catch,
    Warn,
    Blocked,
    /// An unsupported game: information, not a warning.
    Info,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Box {
    pub tone: Tone,
    pub mark: &'static str,
    pub title: String,
    pub text: Vec<String>,
    /// Shown as a numbered list, one per line.
    pub steps: Vec<String>,
    /// The database's own extra steps, under a heading.
    pub extra: String,
    pub recheck: bool,
    /// Offers "Finish setup".
    pub finish: bool,
    /// The box already says what's wrong, so the notes leave it out.
    pub says_problem: bool,
    /// Ways round a launcher that can't roll back: through another, then by hand.
    pub choices: Vec<String>,
}

fn make(tone: Tone, mark: &'static str, title: impl Into<String>) -> Box {
    Box {
        tone,
        mark,
        title: title.into(),
        text: Vec::new(),
        steps: Vec::new(),
        extra: String::new(),
        recheck: false,
        finish: false,
        says_problem: false,
        choices: Vec::new(),
    }
}

/// The card's rating and status as the Library holds them (see `Meta`).
const UNSUPPORTED: i32 = 2;
pub const ENABLED: i32 = 0;
pub const NOT_ON_PC: i32 = 3;
const PLAYABLE: i32 = 1;

/// Whether the box needs the engine's checks to say anything. A game with no EAX to restore, or one that
/// isn't on this PC, is answered from the card alone, so reading its folder would be wasted.
pub fn needs_check(rating: i32, card_status: i32) -> bool {
    !(rating == UNSUPPORTED && card_status != ENABLED) && card_status != NOT_ON_PC
}

pub fn sentence(c: &Concern, game: &str) -> String {
    match c {
        Concern::Config { file, settings } => format!(
            "{game} hasn't created {file} yet, so {} will be skipped.",
            settings
                .iter()
                .map(|s| format!("“{s}”"))
                .collect::<Vec<_>>()
                .join(" and ")
        ),
        Concern::Eax { text } => text.clone(),
        Concern::Companion { name } => format!(
            "{name} doesn't have a Wine prefix yet, so it won't be set up until you've launched it once."
        ),
        Concern::Api { found, used } => format!(
            "The game's files point to {found}, but the game database says {used}, so the install will use {used}."
        ),
        Concern::NoExe { exe } if exe.is_empty() => {
            "No .exe file was found in the game's folder.".into()
        }
        Concern::NoExe { exe } => format!("{exe} wasn't found in the game's folder."),
        Concern::NoWine => format!("Couldn't find a version of Wine to set up {game} with."),
        Concern::NoProtontricks => format!(
            "protontricks isn't installed, and {game} needs it to make changes in its Proton prefix.\nInstall protontricks, then check again."
        ),
        Concern::SharedPrefix => {
            "Other games use this Wine prefix too, so they'll get the same audio files.".into()
        }
        Concern::Ntfs => {
            "The game is on an NTFS drive, which Linux handles less well than its own drives."
                .into()
        }
        Concern::NoLauncher => {
            "This game wasn't found in Steam, or on GOG through Heroic, Irori, Lutris, Bottles or Faugus."
                .into()
        }
        Concern::Other { label, value } => format!("{label}: {value}"),
    }
}

fn count_word(n: usize) -> String {
    match n {
        1 => "one setting".into(),
        2 => "two settings".into(),
        n => format!("{n} settings"),
    }
}

/// The words a red card puts in bold.
const BOLD: [&str; 4] = ["prefix", "Linux version", "Windows version", "update"];

/// A card line as markdown, with [`BOLD`] marked. All punctuation is escaped, so a game's name, a path or
/// the database's text is never read as markup.
fn markdown(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    let mut before = ' ';
    'next: while let Some(c) = rest.chars().next() {
        if !before.is_alphanumeric() {
            for word in BOLD {
                if let Some(after) = rest.strip_prefix(word) {
                    if !after.starts_with(char::is_alphanumeric) {
                        out.push_str(&format!("**{word}**"));
                        rest = after;
                        before = '*';
                        continue 'next;
                    }
                }
            }
        }
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(c);
        before = c;
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// A card line as the page draws it.
pub fn line(tone: Tone, line: &str) -> crate::CardLine {
    crate::CardLine {
        text: rich(tone, line),
        plain: line.into(),
    }
}

fn rich(tone: Tone, line: &str) -> slint::StyledText {
    if tone == Tone::Blocked {
        if let Ok(text) = slint::StyledText::from_markdown(&markdown(line)) {
            return text;
        }
    }
    slint::StyledText::from_plain_text(line)
}

/// `rating` and `card_status` are the card's (`Meta`); `status` is `None` until the check has run.
pub fn status_box(
    rating: i32,
    card_status: i32,
    game: &GameDetail,
    status: Option<&StatusDto>,
    error: Option<&str>,
) -> Box {
    let name = game.name.as_str();
    let problem: Vec<String> = if game.problem.is_empty() {
        Vec::new()
    } else {
        vec![game.problem.clone()]
    };
    let installed = match status {
        Some(s) => s.enabled || !s.installed.is_empty(),
        None => card_status == ENABLED,
    };
    // The files another launcher's install left don't make this one set up.
    let unfinished = status.and_then(|s| s.unfinished.as_deref());
    let installed = installed && unfinished.is_none();

    if !installed && rating == UNSUPPORTED {
        let mut b = make(Tone::Info, "⊘", "No EAX to restore");
        b.text = if problem.is_empty() {
            vec![format!("{name} has no EAX, so there's nothing to install.")]
        } else {
            problem
        };
        b.extra = game.fix.clone();
        b.says_problem = true;
        return b;
    }
    if card_status == NOT_ON_PC {
        let mut b = make(Tone::None, "–", "Not on this PC");
        b.text = vec![format!(
            "Install {name} in Steam, or on GOG through Heroic, Irori, Lutris, Bottles or Faugus, to set up EAX here."
        )];
        return b;
    }
    if let Some(why) = error {
        let mut b = make(Tone::Blocked, "✕", "Couldn't check this game");
        b.text = vec![why.to_string()];
        b.recheck = true;
        return b;
    }
    let Some(status) = status else {
        return make(Tone::None, "…", format!("Checking {name}…"));
    };
    if let Some(missing) = status.missing.filter(|_| installed) {
        let mut b = make(Tone::Catch, "!", "EAX is only partly set up");
        b.text = vec![format!("{name} is missing {missing}.")];
        b.recheck = true;
        b.finish = true;
        return b;
    }
    if installed && status.misplaced {
        let mut b = make(Tone::Catch, "!", "EAX is in the wrong folder");
        b.text = paragraphs(status.problem.as_ref());
        b.recheck = true;
        return b;
    }
    if installed {
        let mut b = make(Tone::Ready, "✓", "EAX is set up");
        if !status.installed.is_empty() {
            let n = status.installed.len();
            b.text = vec![format!(
                "{} {} installed.",
                status.installed.join(" and "),
                if n > 1 { "are" } else { "is" }
            )];
        }
        return b;
    }

    // Everything past here is about installing, and can be checked again.
    let stopped = |title: String| {
        let mut b = make(Tone::Blocked, "✕", title);
        b.recheck = true;
        b
    };
    if let Some(gate) = status.gate {
        let mut lines = status.gate_lines.iter().cloned();
        let first = lines.next();
        let rest: Vec<String> = lines.collect();
        let title = match gate {
            "no_prefix" => format!("Launch {name} once before installing"),
            "linux_build" => "Switch to the Windows version before installing".into(),
            _ => format!("Roll {name} back before installing"),
        };
        let stuck = status.cant_roll_back.as_ref();
        let mut b = stopped(match stuck {
            Some((launcher, _)) => format!("{launcher} doesn't support rollback"),
            None => title,
        });
        if gate == "no_prefix" {
            // Not a failure: the game only has to be run once.
            b.tone = Tone::Warn;
            b.mark = "▶";
        } else if gate == "not_rolled_back" {
            // Drawn as an arrow going back (struck through when it can't), not as text.
            b.mark = if stuck.is_some() { "⤺" } else { "↺" };
        } else if gate == "linux_build" {
            b.mark = "⇄";
        }
        // With a button that starts the game, the title says it all.
        if status.launch.is_some() {
            return b;
        }
        b.says_problem = gate == "not_rolled_back";
        // Said once here, in place of the engine's longer lines, which the script prints.
        if let Some((launcher, version)) = stuck {
            let (need, that) = match version.as_str() {
                "" => ("an older version".to_string(), "it"),
                v => (format!("version {v}"), "that version"),
            };
            b.text = vec![format!("An update removed EAX. You need {need}.")];
            b.choices = vec![
                "Install the game through Heroic or Irori.".into(),
                format!("Or download {that} yourself and add it to {launcher}."),
            ];
            return b;
        }
        let rest = paragraphs(rest);
        // A single follow-on sentence reads as text; a list of one isn't a list.
        if rest.len() > 1 {
            b.text = paragraphs(first);
            b.steps = rest;
        } else {
            b.text = paragraphs(&status.gate_lines);
        }
        return b;
    }
    if status.blocked {
        let mut b = stopped(format!("{name} isn't ready to install"));
        b.text = match &status.problem {
            Some(p) => paragraphs([p]),
            None => paragraphs(status.failures.iter().map(|c| sentence(c, name))),
        };
        return b;
    }

    let ready = |tone, mark, title: String| {
        let mut b = make(tone, mark, title);
        b.recheck = true;
        b
    };
    if !status.warnings.is_empty() {
        let waiting: usize = status
            .warnings
            .iter()
            .map(|c| match c {
                Concern::Config { settings, .. } => settings.len(),
                _ => 0,
            })
            .sum();
        // When missing files are all that's wrong, the headline can say what that costs.
        let only_files = status
            .warnings
            .iter()
            .all(|c| matches!(c, Concern::Config { .. }));
        let mut text: Vec<String> = status.warnings.iter().map(|c| sentence(c, name)).collect();
        if waiting > 0 {
            text.push("Launch the game at least once, close it, then check again.".into());
        }
        let title = if only_files {
            format!(
                "You can install, but {} will be skipped",
                count_word(waiting)
            )
        } else {
            "You can install, but check this first".into()
        };
        let mut b = ready(Tone::Warn, "!", title);
        b.text = text;
        return b;
    }
    if let Some(launcher) = unfinished {
        let mut b = ready(
            Tone::Catch,
            "!",
            format!("Files installed, but {launcher} isn't set up yet"),
        );
        b.text = vec![format!(
            "The EAX files are already in {name}'s folder. Restore EAX to set up {launcher} too."
        )];
        return b;
    }
    if rating == PLAYABLE {
        // The catch itself is in the "Known issue" card underneath, as in every other state.
        return ready(Tone::Catch, "!", "Ready to install, with a catch".into());
    }
    let mut b = ready(Tone::Ready, "✓", "Ready to install".into());
    b.text = vec!["Everything the install needs was found.".into()];
    b
}

/// Each line of a message as its own paragraph: a problem and its solution are
/// written with a line break between them.
fn paragraphs(messages: impl IntoIterator<Item = impl AsRef<str>>) -> Vec<String> {
    messages
        .into_iter()
        .flat_map(|m| m.as_ref().lines().map(str::to_string).collect::<Vec<_>>())
        .collect()
}

/// The "Known issue" card's problem and extra steps: nothing when the box already
/// says what's wrong, and no steps the box already lists. An empty problem means no card.
/// A warning or a stopped box is about something else, so the card still shows under it.
pub fn known_issue(b: &Box, game: &GameDetail, on_rollback: bool) -> (String, String) {
    if b.says_problem || on_rollback {
        return (String::new(), String::new());
    }
    // A rollback game's warning already lists the steps.
    let listed = game.rollback && b.tone == Tone::Warn;
    let fix = if b.extra.is_empty() && !listed {
        game.fix.clone()
    } else {
        String::new()
    };
    (game.problem.clone(), fix)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_red_card_bolds_the_key_words_and_nothing_reads_as_markup() {
        assert_eq!(
            markdown("A prefix, not prefixes: the Windows version's update."),
            r"A **prefix**\, not prefixes\: the **Windows version**\'s **update**\."
        );
        for line in ["1. A_*[b](c)* <u> # `d` & e\\", "- update"] {
            let parsed = slint::StyledText::from_markdown(&markdown(line));
            assert!(parsed.is_ok(), "{line}: {parsed:?}");
        }
        // Escaped text comes out as it went in.
        let line = "Game_*1* [x] # <b>";
        assert_eq!(
            slint::StyledText::from_markdown(&markdown(line)).unwrap(),
            slint::StyledText::from_plain_text(line)
        );
        assert_eq!(
            rich(Tone::Ready, "update"),
            slint::StyledText::from_plain_text("update")
        );
        assert_ne!(
            rich(Tone::Blocked, "update"),
            slint::StyledText::from_plain_text("update")
        );
    }

    fn game() -> GameDetail {
        GameDetail {
            name: "Test".into(),
            ..Default::default()
        }
    }

    fn status() -> StatusDto {
        StatusDto {
            unfinished: None,
            misplaced: false,
            missing: None,
            gate: None,
            gate_lines: vec![],
            how_to: None,
            cant_roll_back: None,
            launch: None,
            exe: String::new(),
            on_rollback_build: false,
            problem: None,
            blocked: false,
            checks: vec![],
            warnings: vec![],
            failures: vec![],
            enabled: false,
            installed: vec![],
            update: None,
            folder: String::new(),
            prefix: None,
            identified: None,
        }
    }

    #[test]
    fn only_a_game_the_box_needs_the_engine_for_is_checked() {
        assert!(needs_check(0, 1), "a ready game");
        assert!(
            needs_check(UNSUPPORTED, ENABLED),
            "an unsupported game with EAX already in"
        );
        assert!(!needs_check(UNSUPPORTED, 2), "no EAX to restore");
        assert!(!needs_check(0, NOT_ON_PC), "not on this PC");
        // What the box decides without a check is what it says without one.
        for (rating, st) in [(UNSUPPORTED, 2), (0, NOT_ON_PC)] {
            let b = status_box(rating, st, &game(), None, None);
            assert_ne!(b.mark, "…");
        }
    }

    #[test]
    fn a_gate_with_its_own_fix_is_marked_with_an_arrow() {
        for (gate, mark) in [
            ("not_rolled_back", "↺"),
            ("linux_build", "⇄"),
            ("no_prefix", "▶"),
        ] {
            let mut s = status();
            s.gate = Some(gate);
            assert_eq!(status_box(0, 1, &game(), Some(&s), None).mark, mark);
        }
    }

    #[test]
    fn a_launcher_that_cant_roll_back_says_it_once_and_offers_two_ways_round() {
        let mut s = status();
        s.gate = Some("not_rolled_back");
        s.gate_lines = [
            "No EAX.",
            "Use Heroic.",
            "Or add it yourself.",
            "Then check again.",
        ]
        .map(String::from)
        .to_vec();
        s.cant_roll_back = Some(("Faugus", "1.0b".into()));
        let b = status_box(0, 1, &game(), Some(&s), None);
        assert_eq!(b.title, "Faugus doesn't support rollback");
        assert_eq!(b.mark, "⤺");
        assert_eq!(b.text, ["An update removed EAX. You need version 1.0b."]);
        assert!(b.steps.is_empty());
        assert_eq!(
            b.choices[1],
            "Or download that version yourself and add it to Faugus."
        );
    }

    #[test]
    fn a_partly_set_up_game_offers_to_finish() {
        let mut s = status();
        s.enabled = true;
        s.missing = Some("the DLL override");
        let b = status_box(0, ENABLED, &game(), Some(&s), None);
        assert_eq!(b.title, "EAX is only partly set up");
        assert_eq!(b.text, ["Test is missing the DLL override."]);
        assert!(b.finish);
    }

    #[test]
    fn a_game_with_no_eax_says_so_before_anything_is_checked() {
        let mut g = game();
        g.problem = "It has none.".into();
        let b = status_box(UNSUPPORTED, 2, &g, None, None);
        assert_eq!(
            (b.tone, b.title.as_str()),
            (Tone::Info, "No EAX to restore")
        );
        assert_eq!(b.text, ["It has none."]);
        assert!(b.says_problem);
        // Without a note, the box makes one up.
        let b = status_box(UNSUPPORTED, 2, &game(), None, None);
        assert_eq!(b.text, ["Test has no EAX, so there's nothing to install."]);
    }

    #[test]
    fn a_problem_and_its_solution_are_two_paragraphs() {
        let mut s = status();
        s.gate = Some("no_prefix");
        s.gate_lines = vec![eax_restore::checks::no_prefix_line("Test")];
        let b = status_box(0, 1, &game(), Some(&s), None);
        assert_eq!(
            b.text,
            [
                "Test doesn't have a Wine prefix yet.",
                "Please launch the game at least once, close it, and check again."
            ]
        );
        assert!(b.steps.is_empty());
    }

    #[test]
    fn the_steps_stay_with_the_known_issue_unless_it_is_the_catch() {
        let mut g = game();
        g.problem = "A problem.".into();
        g.fix = "Do a thing.".into();
        let mut warned = status();
        warned.warnings = vec![Concern::Ntfs];
        for (card, s) in [(ENABLED, status()), (1, status()), (1, warned)] {
            let b = status_box(0, card, &g, Some(&s), None);
            assert_eq!(b.extra, "", "{}", b.title);
            assert_eq!(
                known_issue(&b, &g, false),
                ("A problem.".into(), "Do a thing.".into())
            );
        }
    }

    #[test]
    fn a_game_off_this_pc_and_a_wait_for_the_check() {
        let b = status_box(0, NOT_ON_PC, &game(), None, None);
        assert_eq!(b.title, "Not on this PC");
        let b = status_box(0, 1, &game(), None, None);
        assert_eq!(
            (b.tone, b.mark, b.title.as_str()),
            (Tone::None, "…", "Checking Test…")
        );
        let b = status_box(0, 1, &game(), None, Some("It broke."));
        assert_eq!(
            (b.tone, b.recheck, b.text),
            (Tone::Blocked, true, vec!["It broke.".to_string()])
        );
    }

    #[test]
    fn an_installed_game_lists_what_is_in() {
        let mut s = status();
        s.installed = vec!["DSOAL r1".into(), "OpenAL Soft 1.2".into()];
        let b = status_box(0, ENABLED, &game(), Some(&s), None);
        assert_eq!((b.tone, b.title.as_str()), (Tone::Ready, "EAX is set up"));
        assert_eq!(b.text, ["DSOAL r1 and OpenAL Soft 1.2 are installed."]);
        s.installed = vec!["OpenAL Soft 1.2".into()];
        assert_eq!(
            status_box(0, ENABLED, &game(), Some(&s), None).text,
            ["OpenAL Soft 1.2 is installed."]
        );
    }

    #[test]
    fn a_game_that_can_be_launched_needs_only_the_title() {
        let mut s = status();
        s.gate = Some("no_prefix");
        s.gate_lines = vec![eax_restore::checks::no_prefix_line("Test")];
        s.launch = Some("steam://rungameid/1".into());
        let b = status_box(0, 1, &game(), Some(&s), None);
        assert!(b.text.is_empty() && b.steps.is_empty());
    }

    #[test]
    fn a_gate_stops_the_install_and_a_long_list_becomes_steps() {
        let mut s = status();
        s.gate = Some("no_prefix");
        s.gate_lines = vec!["Do this:".into(), "one".into(), "two".into()];
        let b = status_box(0, 1, &game(), Some(&s), None);
        assert_eq!(b.title, "Launch Test once before installing");
        assert_eq!(
            (b.text, b.steps),
            (
                vec!["Do this:".to_string()],
                vec!["one".to_string(), "two".to_string()]
            )
        );
        // One follow-on line stays text.
        s.gate_lines = vec!["Do this:".into(), "one".into()];
        let b = status_box(0, 1, &game(), Some(&s), None);
        assert!(b.steps.is_empty());
        assert_eq!(b.text.len(), 2);
        s.gate = Some("not_rolled_back");
        assert!(status_box(0, 1, &game(), Some(&s), None).says_problem);
    }

    #[test]
    fn warnings_name_the_settings_that_will_be_skipped() {
        let mut s = status();
        s.warnings = vec![Concern::Config {
            file: "a.ini".into(),
            settings: vec!["Speakers".into(), "EAX".into()],
        }];
        let b = status_box(0, 1, &game(), Some(&s), None);
        assert_eq!(b.title, "You can install, but two settings will be skipped");
        assert_eq!(b.tone, Tone::Warn);
        assert_eq!(
            b.text.last().unwrap(),
            "Launch the game at least once, close it, then check again."
        );
        // Another kind of warning gets the general headline and no launch line.
        s.warnings = vec![Concern::Ntfs];
        let b = status_box(0, 1, &game(), Some(&s), None);
        assert_eq!(b.title, "You can install, but check this first");
        assert_eq!(b.text.len(), 1);
    }

    #[test]
    fn a_playable_game_has_a_catch_and_a_clean_one_is_ready() {
        let mut g = game();
        g.problem = "A catch.".into();
        g.fix = "Do a thing.".into();
        let b = status_box(PLAYABLE, 1, &g, Some(&status()), None);
        assert_eq!(b.title, "Ready to install, with a catch");
        // Said once, in the card under the box rather than behind its Details.
        assert!(b.text.is_empty() && b.extra.is_empty());
        assert_eq!(
            known_issue(&b, &g, false),
            ("A catch.".into(), "Do a thing.".into())
        );
        let b = status_box(0, 1, &game(), Some(&status()), None);
        assert_eq!(
            (b.tone, b.title.as_str()),
            (Tone::Ready, "Ready to install")
        );
        assert!(!b.says_problem);
    }

    #[test]
    fn a_blocked_install_gives_the_problem_or_each_failure() {
        let mut s = status();
        s.blocked = true;
        s.failures = vec![Concern::NoLauncher];
        let b = status_box(0, 1, &game(), Some(&s), None);
        assert_eq!(b.title, "Test isn't ready to install");
        assert!(b.text[0].starts_with("This game wasn't found in Steam"));
        s.problem = Some("Folder missing.".into());
        assert_eq!(
            status_box(0, 1, &game(), Some(&s), None).text,
            ["Folder missing."]
        );
    }

    #[test]
    fn the_known_issue_card_shows_only_what_the_box_has_not_said() {
        let game = GameDetail {
            problem: "No music.".into(),
            fix: "Restart.".into(),
            ..Default::default()
        };
        let mut b = make(Tone::Ready, "✓", "EAX is set up");
        b.extra = "Restart.".into();
        assert_eq!(
            known_issue(&b, &game, false),
            ("No music.".into(), "".into())
        );
        assert_eq!(known_issue(&b, &game, true), ("".into(), "".into()));
        b.says_problem = true;
        assert_eq!(known_issue(&b, &game, false), ("".into(), "".into()));
        for tone in [Tone::Blocked, Tone::Warn] {
            let other = make(tone, "!", "Something else");
            assert_eq!(
                known_issue(&other, &game, false),
                ("No music.".into(), "Restart.".into())
            );
        }
        let rollback = GameDetail {
            rollback: true,
            ..game
        };
        let warn = make(Tone::Warn, "!", "An update removed EAX");
        assert_eq!(
            known_issue(&warn, &rollback, false),
            ("No music.".into(), "".into())
        );
    }

    #[test]
    fn files_from_another_launcher_say_this_one_still_needs_setting_up() {
        for rating in [0, PLAYABLE] {
            let mut s = status();
            s.enabled = true;
            s.unfinished = Some("Heroic".into());
            let b = status_box(rating, ENABLED, &game(), Some(&s), None);
            assert_eq!(
                b.title, "Files installed, but Heroic isn't set up yet",
                "{rating}"
            );
            assert!(!b.says_problem);
        }
    }
}
