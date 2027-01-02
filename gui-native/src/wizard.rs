//! What the install steps show: which steps a game gets, the Review cards and the speaker diagram.

use crate::backend::install::SetupDto;
use crate::game_page::{self, Choice};

pub const CHOOSE: i32 = 0;
pub const AUDIO: i32 = 1;
pub const OPTIONAL: i32 = 2;
pub const REVIEW: i32 = 3;
pub const INSTALL: i32 = 4;

/// The steps this setup goes through, in order. A fresh install with no settings to pick and nothing
/// to warn about has no Review.
pub fn steps(s: &SetupDto) -> Vec<i32> {
    let has = |category: &str| s.settings.iter().any(|x| x.category == category);
    let (audio, optional) = (has("audio"), has("optional"));
    let mut out = vec![CHOOSE];
    if audio {
        out.push(AUDIO);
    }
    if optional {
        out.push(OPTIONAL);
    }
    if audio || optional || s.installed || s.caution {
        out.push(REVIEW);
    }
    out.push(INSTALL);
    out
}

pub fn step_name(id: i32) -> &'static str {
    match id {
        AUDIO => "Game settings",
        OPTIONAL => "Optional",
        REVIEW => "Review",
        INSTALL => "Install",
        _ => "Restore EAX",
    }
}

/// One Review card: its title, the step its Edit goes back to (-1 for none) and its `(label, value)` rows.
/// An empty label leaves the value on its own, under the card's heading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub title: String,
    pub step: i32,
    pub rows: Vec<(String, String)>,
}

/// The card for what no other card claims.
pub const OTHER: &str = "Also set up";
const SECTIONS: [&str; 5] = [
    "Audio engine",
    "Runtimes",
    "Speakers",
    "Compatibility tweaks",
    "DLL override",
];
/// Cards whose heading already names their only row.
const BARE: [&str; 4] = ["Speakers", "DLL override", "Sound logging", "Reinstall"];

const GAME_FOLDER: &str = "Game .exe folder:";
const WINE_PREFIX: &str = "Wine prefix:";

/// Restore EAX's paths card, worded as Review's is.
pub fn paths_card(s: &SetupDto) -> Card {
    let rows = s.paths.iter().map(|(label, value)| {
        let name = match label.as_str() {
            "Folder" => GAME_FOLDER,
            "Prefix" => WINE_PREFIX,
            _ => "",
        };
        (name.to_string(), value.clone())
    });
    Card {
        title: String::new(),
        step: -1,
        rows: rows.collect(),
    }
}

/// Sorts the engine's review lines into cards. A first install reads its choices from the setup, and takes
/// only where it goes and the sound log from the lines; a change takes everything from the lines. A line
/// nothing claims lands in "Also", so none can disappear.
pub fn review_cards(s: &SetupDto, lines: &[(String, String)]) -> Vec<Card> {
    let mut cards: Vec<Card> = Vec::new();
    let mut add = |title: &str, step: i32, label: &str, value: &str| {
        let label = if BARE.contains(&title) { "" } else { label };
        let row = (label.to_string(), value.to_string());
        match cards.iter_mut().find(|c| c.title == title) {
            Some(c) => c.rows.push(row),
            None => cards.push(Card {
                title: title.into(),
                step,
                rows: vec![row],
            }),
        }
    };
    let section_of = |label: &str| {
        s.sections
            .iter()
            .find(|sec| sec.rows.iter().any(|r| r.title == label))
            .map(|sec| sec.title.as_str())
    };
    let step_of = |title: &str| {
        let category = s
            .settings
            .iter()
            .find(|x| x.title == title)
            .map(|x| x.category);
        match category {
            Some("optional") => ("Optional", OPTIONAL),
            _ => ("Game settings", AUDIO),
        }
    };
    if s.installed {
        for (label, value) in lines {
            match label.as_str() {
                "Turn on" | "Put back" => {
                    let (card, step) = step_of(value);
                    add(card, step, label, value);
                }
                "Sound log" => add("Sound logging", CHOOSE, label, value),
                "Reinstall" => add("Reinstall", CHOOSE, label, "With the choices above"),
                _ => add(section_of(label).unwrap_or(OTHER), CHOOSE, label, value),
            }
        }
    } else {
        for sec in &s.sections {
            for r in &sec.rows {
                if let Some(o) = r.options.get(r.chosen) {
                    add(&sec.title, CHOOSE, &r.title, &o.label);
                }
            }
        }
        for x in s.settings.iter().filter(|x| x.ticked) {
            let (card, step) = step_of(&x.title);
            add(card, step, &x.title, "On");
        }
        // A step with nothing ticked still has its card, so what was passed over shows.
        for step in [AUDIO, OPTIONAL] {
            let category = if step == AUDIO { "audio" } else { "optional" };
            let mut of = s
                .settings
                .iter()
                .filter(|x| x.category == category)
                .peekable();
            if of.peek().is_some() && !of.any(|x| x.ticked) {
                add(step_name(step), step, "", "Nothing turned on.");
            }
        }
        let mut last = "";
        for (label, value) in lines {
            // A blank label carries on the one above.
            if !label.is_empty() {
                last = label;
            }
            match last {
                "Folder" => {
                    let name = if label.is_empty() { "" } else { GAME_FOLDER };
                    add("Where it goes", -1, name, value)
                }
                "Prefix" => add("Where it goes", -1, WINE_PREFIX, value),
                "Sound log" => add("Sound logging", CHOOSE, label, value),
                "Also" => add(OTHER, -1, "", value),
                l if section_of(l).is_some()
                    || l == "Game settings"
                    || l == "Optional"
                    || SECTIONS.contains(&l) => {}
                l => add(OTHER, -1, l, value),
            }
        }
    }
    const ORDER: [&str; 11] = [
        "Audio engine",
        "Runtimes",
        "Sound logging",
        "Speakers",
        "Compatibility tweaks",
        "DLL override",
        "Game settings",
        "Optional",
        "Where it goes",
        OTHER,
        "Reinstall",
    ];
    cards.sort_by_key(|c| ORDER.iter().position(|t| *t == c.title));
    cards
}

/// The speaker diagram as SVG path commands in a 300 by 280 box, seen from above with the head in the
/// middle. The head never changes size, so only what's around it differs between setups.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Diagram {
    pub speakers: String,
    /// Speakers that may or may not be there, drawn fainter.
    pub ghosts: String,
    /// The circle the speakers sit on, dashed.
    pub guide: String,
    /// The globe that stands for 3D positioning.
    pub rings: String,
    pub head: String,
    /// Headphones.
    pub cups: String,
}

const HEAD: &str = "M150 92 L139.5 110 A31.5 31.5 0 1 0 160.5 110 Z";
const EARS: &str =
    " M120 129.5 C106.5 125 106.5 155 120 150.5 M180 129.5 C193.5 125 193.5 155 180 150.5";
const CUPS: &str = "M114 140 A36 36 0 0 1 186 140 M108 131 h12 v30 h-12 Z M180 131 h12 v30 h-12 Z";

/// A point `r` from the middle, `deg` clockwise from straight ahead.
fn at(deg: f32, r: f32) -> (f32, f32) {
    let a = deg.to_radians();
    (150.0 + r * a.sin(), 140.0 - r * a.cos())
}

/// A speaker on the circle, facing the listener.
fn speaker(deg: f32) -> String {
    let (cx, cy) = at(deg, 105.0);
    let (sin, cos) = deg.to_radians().sin_cos();
    let shape = |points: &[(f32, f32)]| {
        let mut d = String::new();
        for (i, (x, y)) in points.iter().enumerate() {
            d += &format!(
                "{} {:.1} {:.1} ",
                if i == 0 { "M" } else { "L" },
                cx + x * cos - y * sin,
                cy + x * sin + y * cos
            );
        }
        d
    };
    shape(&[(-8.0, -10.0), (8.0, -10.0), (8.0, 0.0), (-8.0, 0.0)])
        + "Z "
        + &shape(&[(-6.0, 0.0), (-15.0, 12.0), (15.0, 12.0), (6.0, 0.0)])
}

/// The diagram for a choice of the Speakers row, numbered as `speaker_choices` lists them.
pub fn diagram(choice: usize) -> Diagram {
    const PLACES: [&[f32]; 9] = [
        &[],
        &[],
        &[-30.0, 30.0],
        &[-30.0, 30.0],
        &[-30.0, 30.0],
        &[-45.0, 45.0, -135.0, 135.0],
        &[0.0, -30.0, 30.0, -110.0, 110.0],
        &[0.0, -30.0, 30.0, -110.0, 110.0, 180.0],
        &[0.0, -30.0, 30.0, -90.0, 90.0, -150.0, 150.0],
    ];
    let places = PLACES.get(choice).copied().unwrap_or(&[]);
    let phones = choice < 2 || choice == 3;
    let mut d = Diagram {
        head: HEAD.to_string(),
        ..Diagram::default()
    };
    match choice {
        // Automatic: neither is certain.
        3 => d.ghosts = places.iter().map(|a| speaker(*a)).collect(),
        _ => d.speakers = places.iter().map(|a| speaker(*a)).collect(),
    }
    if choice == 4 {
        d.ghosts = [-135.0, 135.0].iter().map(|a| speaker(*a)).collect();
    }
    // The subwoofer.
    if choice >= 6 {
        d.speakers += "M275 30 A13 13 0 1 1 249 30 A13 13 0 1 1 275 30 M267 30 A5 5 0 1 1 257 30 A5 5 0 1 1 267 30";
    }
    // The globe draws this circle itself, and dashes over it look jagged.
    if choice != 0 {
        for i in 0..36 {
            let (a, b) = (at(i as f32 * 10.0, 105.0), at(i as f32 * 10.0 + 5.0, 105.0));
            d.guide += &format!("M {:.1} {:.1} L {:.1} {:.1} ", a.0, a.1, b.0, b.1);
        }
    }
    if choice == 0 {
        d.rings = "M255 140 A105 105 0 1 1 45 140 A105 105 0 1 1 255 140 \
                   M255 140 A105 37 0 1 1 45 140 A105 37 0 1 1 255 140 \
                   M187 140 A37 105 0 1 1 113 140 A37 105 0 1 1 187 140"
            .to_string();
    }
    if phones {
        d.cups = CUPS.to_string();
    } else {
        d.head += EARS;
    }
    d
}

/// The line under a choice on the Restore EAX step: shorter than the engine's, to stay on one line. `None`
/// keeps the engine's.
fn short_hint(title: &str, option: &str) -> Option<String> {
    let text = match (title, option) {
        ("Audio engine", "OpenAL Soft") => "For games that use OpenAL.",
        ("Audio engine", _) => "For games that use DirectSound3D.",
        ("OpenAL Soft build" | "DSOAL build", "Latest") => "The newest build.",
        ("Profile's sound values", "Use them") => "Adds them to alsoft.ini.",
        ("Profile's sound values", _) => "Leaves them out of alsoft.ini.",
        ("VC++ runtime", "Skip") => "Most games run without it.",
        ("VC++ runtime", "Install it") => "Installs VC++ 2022 in the prefix.",
        ("EAX Unified", "Install it") => "This game's profile asks for it.",
        ("EAX Unified", _) => "The game may play without EAX.",
        ("DirectMusic", "Install it") => "Stays after you uninstall.",
        ("DirectMusic", "Skip") => "Some game music may be silent.",
        ("VC++ runtime" | "DirectMusic", "Already there") => "Already in the prefix.",
        ("COM routing", "Off") => "Most games don't need it.",
        ("COM routing", _) => "Finds DirectSound by name.",
        ("Max sources", "Default") => "OpenAL Soft's own limit.",
        ("Max sources", _) => "Up to 256 sounds at once.",
        ("CPU thread limit", "On") => "Shows the game 8 CPU threads.",
        ("CPU thread limit", _) => "The game sees every CPU thread.",
        ("DLL override", "The prefix's registry") => "Set in the game's Wine prefix.",
        ("DLL override", "I'll set it myself") => "Shows you the line to add.",
        ("DLL override", place) => return Some(format!("Added to {place}.")),
        _ => return None,
    };
    Some(text.to_string())
}

/// What a setting is, for the "?" beside it. The builds and Speakers say enough on their own.
fn about(title: &str) -> &'static str {
    match title {
        "Audio engine" => "Which sound fix goes into the game. DSOAL with OpenAL Soft suits games that use DirectSound3D, which covers most classic games. OpenAL Soft on its own suits games that use OpenAL.",
        "Architecture" => "Whether the game's .exe is 32-bit or 64-bit. The sound files have to match it, or the game can crash without showing an error message.",
        "Profile's sound values" => "Extra sound settings from this game's profile, added to alsoft.ini (OpenAL Soft's settings file).",
        "VC++ runtime" => "These are Microsoft's C++ runtime files. Proton and Wine 9 and below need them to load the sound fix.",
        "EAX Unified" => "Creative's EAX Unified is for games that ask Windows for it instead of using DirectSound3D directly.",
        "DirectMusic" => "Some games play their music through Microsoft's DirectMusic, which Wine doesn't fully provide. Once installed, it stays in the prefix even if you uninstall.",
        "COM routing" => "Points the prefix's registry at the dsound.dll EAX Restore installs, for games that ask Windows for DirectSound by name.",
        "Max sources" => "How many sounds can play at once. 256 can stop sounds dropping out in busy games such as F.E.A.R., but uses more CPU.",
        "CPU thread limit" => "Limits the game to 8 CPU threads, for games that crash or hang at startup when they can see more.",
        "DLL override" => "Tells Wine to load the sound file EAX Restore installs instead of its built-in one. This picks where that override is set.",
        _ => "",
    }
}

/// The Restore EAX step's cards: the engine's rows under their plain names, with the short hints.
pub fn choices(s: &SetupDto) -> Vec<(String, Vec<Choice>)> {
    let mut sections = game_page::choice_sections(s);
    for ((_, rows), section) in sections.iter_mut().zip(&s.sections) {
        for (choice, row) in rows.iter_mut().zip(&section.rows) {
            choice.title = row.title.clone();
            choice.about = about(&row.title).to_string();
            let option = row
                .options
                .get(row.chosen)
                .map_or("", |o| game_page::latest_only(&o.label));
            // Which .exe it is was read from the game, so the row can say what the other one does.
            let hint = match row.title.as_str() {
                "Architecture" if row.detected && row.chosen == row.original => {
                    Some("Matches the game's .exe.".to_string())
                }
                "Architecture" if row.detected => row
                    .options
                    .get(row.original)
                    .map(|o| format!("Crashes this {} game.", o.label)),
                title => short_hint(title, option),
            };
            if let Some(hint) = hint {
                choice.hint = hint;
            }
            // The step has no room for hints, so each goes in its row's "?". A warning stays in view.
            let warning = row.title == "Architecture" && row.detected && row.chosen != row.original;
            if !warning {
                let hint = std::mem::take(&mut choice.hint);
                if !choice.about.is_empty() && !hint.is_empty() {
                    choice.about = format!("{}\n\n{hint}", choice.about);
                }
            }
        }
    }
    sections
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::install::{OptionDto, RowDto, SectionDto, SettingRowDto};

    fn setup() -> SetupDto {
        let row = |title: &str, label: &str| RowDto {
            kind: title.into(),
            title: title.into(),
            options: vec![OptionDto {
                label: label.into(),
                help: String::new(),
            }],
            chosen: 0,
            original: 0,
            detected: false,
        };
        let section = |title: &str, rows| SectionDto {
            title: title.into(),
            rows,
        };
        SetupDto {
            api_conflict: None,
            extras_on: None,
            paths: Vec::new(),
            key: "k".into(),
            name: "G".into(),
            launcher: None,
            installed: false,
            gate: None,
            problem: None,
            stopped: false,
            verdict: String::new(),
            checks: vec![],
            sections: vec![
                section("Audio engine", vec![row("Audio engine", "OpenAL Soft")]),
                section("DLL override", vec![row("DLL override", "Steam")]),
            ],
            settings: vec![],
            sound_log: None,
            sound_log_levels: false,
            sound_log_level: "basic",
            changed: false,
            caution: false,
        }
    }

    fn setting(title: &str, category: &'static str) -> SettingRowDto {
        SettingRowDto {
            title: title.into(),
            category,
            reason: String::new(),
            follow_up: String::new(),
            ticked: true,
            tickable: true,
            status: "offer",
        }
    }

    fn lines(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    fn flat(cards: &[Card]) -> Vec<String> {
        cards
            .iter()
            .flat_map(|c| {
                c.rows
                    .iter()
                    .map(move |(l, v)| format!("{}|{l}|{v}", c.title))
            })
            .collect()
    }

    #[test]
    fn a_game_gets_only_the_steps_it_has_something_for() {
        let mut s = setup();
        assert_eq!(steps(&s), [CHOOSE, INSTALL]);
        s.caution = true;
        assert_eq!(steps(&s), [CHOOSE, REVIEW, INSTALL]);
        s.caution = false;
        s.installed = true;
        assert_eq!(steps(&s), [CHOOSE, REVIEW, INSTALL]);
        s.installed = false;
        s.settings = vec![setting("Skip intro", "optional")];
        assert_eq!(steps(&s), [CHOOSE, OPTIONAL, REVIEW, INSTALL]);
        s.settings.push(setting("Enable EAX", "audio"));
        assert_eq!(steps(&s), [CHOOSE, AUDIO, OPTIONAL, REVIEW, INSTALL]);
    }

    #[test]
    fn a_first_install_review_keeps_every_line() {
        let mut s = setup();
        s.settings = vec![setting("Enable EAX", "audio")];
        let got = review_cards(
            &s,
            &lines(&[
                ("Folder", "~/g"),
                ("", "~/g/Bin"),
                ("Prefix", "~/p"),
                ("Audio engine", "OpenAL Soft"),
                ("Game settings", "Enable EAX"),
                ("Also", "Expansion"),
                ("Something new", "kept"),
                ("Sound log", "On"),
            ]),
        );
        assert_eq!(
            flat(&got),
            [
                "Audio engine|Audio engine|OpenAL Soft",
                "Sound logging||On",
                "DLL override||Steam",
                "Game settings|Enable EAX|On",
                "Where it goes|Game .exe folder:|~/g",
                "Where it goes||~/g/Bin",
                "Where it goes|Wine prefix:|~/p",
                "Also set up||Expansion",
                "Also set up|Something new|kept",
            ]
        );
    }

    #[test]
    fn a_hint_goes_in_the_question_mark_unless_it_warns_of_a_crash() {
        let mut s = setup();
        let row = |title: &str, chosen| RowDto {
            kind: title.into(),
            title: title.into(),
            options: ["32-bit", "64-bit"]
                .map(|l| OptionDto {
                    label: l.into(),
                    help: String::new(),
                })
                .into(),
            chosen,
            original: 0,
            detected: true,
        };
        s.sections = vec![SectionDto {
            title: "Audio engine".into(),
            rows: vec![row("Architecture", 0)],
        }];
        let got = &choices(&s)[0].1[0];
        assert_eq!(got.hint, "");
        assert!(got.about.ends_with("\n\nMatches the game's .exe."));
        s.sections[0].rows = vec![row("Architecture", 1)];
        assert_eq!(choices(&s)[0].1[0].hint, "Crashes this 32-bit game.");
    }

    #[test]
    fn the_paths_card_names_the_exe_folder_and_the_prefix() {
        let mut s = setup();
        let row = |l: &str, v: &str| (l.to_string(), v.to_string());
        s.paths = vec![
            row("Folder", "~/g"),
            row("", "~/g/Bin"),
            row("Prefix", "~/p"),
        ];
        assert_eq!(
            paths_card(&s).rows,
            [
                row("Game .exe folder:", "~/g"),
                row("", "~/g/Bin"),
                row("Wine prefix:", "~/p"),
            ]
        );
    }

    #[test]
    fn a_step_with_nothing_ticked_still_has_its_card() {
        let mut s = setup();
        s.settings = vec![setting("Skip intro", "optional")];
        s.settings[0].ticked = false;
        let got = flat(&review_cards(&s, &[]));
        assert!(
            got.contains(&"Optional||Nothing turned on.".to_string()),
            "{got:?}"
        );
    }

    #[test]
    fn restore_eax_hints_are_short_and_unknown_rows_keep_the_engines() {
        assert_eq!(
            short_hint("COM routing", "Off").as_deref(),
            Some("Most games don't need it.")
        );
        assert_eq!(
            short_hint("DLL override", "Heroic's environment variables").as_deref(),
            Some("Added to Heroic's environment variables.")
        );
        assert_eq!(short_hint("OpenAL Soft build", "1.24.3"), None);
        assert_eq!(short_hint("Something new", "On"), None);
    }

    #[test]
    fn a_change_review_shows_only_what_changes() {
        let mut s = setup();
        s.installed = true;
        s.settings = vec![setting("Skip intro", "optional")];
        let got = review_cards(
            &s,
            &lines(&[
                ("DLL override", "Steam → Registry"),
                ("Turn on", "Skip intro"),
                ("Reinstall", "with the choices above"),
                ("Sound log", "Off → On"),
                ("Unknown", "x → y"),
            ]),
        );
        assert_eq!(
            flat(&got),
            [
                "Sound logging||Off → On",
                "DLL override||Steam → Registry",
                "Optional|Turn on|Skip intro",
                "Also set up|Unknown|x → y",
                "Reinstall||With the choices above",
            ]
        );
    }

    #[test]
    fn every_setting_but_the_builds_and_speakers_says_what_it_is() {
        for title in [
            "Audio engine",
            "Architecture",
            "Profile's sound values",
            "VC++ runtime",
            "EAX Unified",
            "DirectMusic",
            "COM routing",
            "Max sources",
            "CPU thread limit",
            "DLL override",
        ] {
            assert_ne!(about(title), "", "{title}");
        }
        for title in ["DSOAL build", "OpenAL Soft build", "Speakers"] {
            assert_eq!(about(title), "", "{title}");
        }
    }

    #[test]
    fn every_speaker_setup_keeps_the_head_and_draws_its_own_surround() {
        let count = |d: &str| d.matches('Z').count();
        for i in 0..9 {
            assert!(diagram(i).head.starts_with(HEAD), "{i}");
        }
        assert_eq!(count(&diagram(5).speakers), 4);
        assert_eq!(count(&diagram(8).speakers), 7);
        assert_eq!(count(&diagram(3).ghosts), 2);
        assert!(diagram(0).speakers.is_empty() && !diagram(0).rings.is_empty());
        assert!(diagram(0).guide.is_empty());
        assert!(!diagram(1).cups.is_empty() && diagram(2).cups.is_empty());
        // The centre speaker's cone is on the listener's side of its box.
        assert!(speaker(0.0).contains("47.0") && !speaker(0.0).contains("23.0"));
        // The front left one is left of the middle, and ahead of it.
        let (x, y) = at(-30.0, 105.0);
        assert!(x < 150.0 && y < 140.0);
    }
}
