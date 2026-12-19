//! PCGamingWiki, for filling in a profile: the first Windows release date, the Steam and GOG ids, a description in the database's own
//! pattern, and what the wiki says about EAX.
//!
//! No account or key: a page's wikitext is public (`action=parse`). The wiki refuses arbitrary data queries, and its infobox already holds
//! the inputs the database's description is written from (modes, perspective, genres, series), so this reads the infobox and the Audio
//! box straight from the markup. The page comes from the profile's own PCGamingWiki source link, so there's no name search to get wrong.
//! The wiki's text is CC BY-NC-SA: only facts are taken from it, never its prose (the EAX notes are shown to the person, not saved).

use serde::Serialize;
use serde_json::Value;

use crate::artwork::{Got, Lost};

/// What the wiki says about a game, as suggestions for its profile.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Facts {
    /// The page's title, as the wiki spells it.
    pub title: String,
    /// The page's address.
    pub url: String,
    pub description: Option<String>,
    /// The first Windows release, as precise as the wiki is: `YYYY-MM-DD`, `YYYY-MM` or `YYYY`.
    pub released: Option<String>,
    pub steam: Option<u64>,
    pub gog: Option<u64>,
    /// Whether the Audio box says the game has EAX, when it says either way.
    pub eax: Option<bool>,
    /// The Audio box's own words about it, with the markup taken out.
    pub eax_notes: Option<String>,
}

/// Why a page couldn't be read, in words for the person.
#[derive(Debug, PartialEq)]
pub enum Trouble {
    NoPage(String),
    Offline,
    Unreadable,
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoPage(t) => write!(f, "PCGamingWiki has no page called \"{t}\"."),
            Self::Offline => write!(
                f,
                "Couldn't reach PCGamingWiki. Check your connection and try again."
            ),
            Self::Unreadable => write!(f, "PCGamingWiki sent a page the app couldn't read."),
        }
    }
}

impl From<Trouble> for String {
    fn from(t: Trouble) -> String {
        t.to_string()
    }
}

const SITE: &str = "https://www.pcgamingwiki.com";

fn percent(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn page_url(title: &str) -> String {
    format!("{SITE}/wiki/{}", percent(&title.replace(' ', "_")))
}

/// The value of `|key = value` in the template text: the first such line, trimmed.
fn param<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let (k, v) = line.trim_start().strip_prefix('|')?.split_once('=')?;
        k.trim().eq_ignore_ascii_case(key).then(|| v.trim())
    })
}

/// The comma-separated values of a one-line row such as `{{Infobox game/row/taxonomy/modes | Singleplayer, Multiplayer }}`.
fn row(text: &str, name: &str) -> Vec<String> {
    let Some(at) = text.find(&format!("{{{{{name}")) else {
        return Vec::new();
    };
    let rest = &text[at + name.len() + 2..];
    let inner = rest.split("}}").next().unwrap_or("");
    inner
        .trim_start()
        .strip_prefix('|')
        .unwrap_or("")
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// "October 18, 2005", "October 2005" or "2005" as (year, month, day), with 0 for a part the wiki doesn't give.
fn when(s: &str) -> Option<(u32, u32, u32)> {
    let mut year = 0;
    let mut month = 0;
    let mut day = 0;
    for w in s
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        if let Some(m) = MONTHS
            .iter()
            .position(|m| m.starts_with(&w.to_lowercase()) && w.len() >= 3)
        {
            month = m as u32 + 1;
        } else if let Ok(n) = w.parse::<u32>() {
            if w.len() == 4 {
                year = n;
            } else if (1..=31).contains(&n) {
                day = n;
            }
        }
    }
    (year != 0).then_some((year, month, day))
}

fn date_text((y, m, d): (u32, u32, u32)) -> String {
    match (m, d) {
        (0, _) => format!("{y:04}"),
        (m, 0) => format!("{y:04}-{m:02}"),
        (m, d) => format!("{y:04}-{m:02}-{d:02}"),
    }
}

/// The earliest Windows release in the infobox.
fn windows_release(text: &str) -> Option<String> {
    text.match_indices("{{Infobox game/row/date|")
        .filter_map(|(at, tag)| {
            let rest = &text[at + tag.len()..];
            let inner = rest.split("}}").next()?;
            let mut parts = inner.split('|');
            let platform = parts.next()?;
            (platform.trim().eq_ignore_ascii_case("windows"))
                .then(|| parts.next().and_then(when))
                .flatten()
        })
        .min_by_key(|&(y, m, d)| (y, if m == 0 { 13 } else { m }, if d == 0 { 32 } else { d }))
        .map(date_text)
}

/// The first whole number in a value such as `2210` or `2210, 9001`.
fn first_number(s: &str) -> Option<u64> {
    s.split(|c: char| !c.is_ascii_digit())
        .find(|p| !p.is_empty())
        .and_then(|p| p.parse().ok())
}

/// A wikitext value with its references, links and templates taken out.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix("<ref") {
            // `<ref name="x" />` or `<ref>…</ref>`.
            let end = if let Some(close) = r.find('>') {
                if r[..close].ends_with('/') {
                    close + 1
                } else {
                    r.find("</ref>").map(|e| e + 6).unwrap_or(r.len())
                }
            } else {
                r.len()
            };
            rest = &r[end.min(r.len())..];
        } else if let Some(r) = rest.strip_prefix("{{") {
            let end = r.find("}}").map(|e| e + 2).unwrap_or(r.len());
            rest = &r[end..];
        } else if let Some(r) = rest.strip_prefix("[[") {
            let end = r.find("]]").unwrap_or(r.len());
            let link = &r[..end];
            out.push_str(link.rsplit('|').next().unwrap_or(link));
            rest = &r[(end + 2).min(r.len())..];
        } else {
            let ch = rest.chars().next().unwrap();
            if ch != '\'' {
                out.push(ch);
            }
            rest = &rest[ch.len_utf8()..];
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn join_and(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// "Quake 4 is a singleplayer and multiplayer first-person shooter game in the Quake series." The wiki's own taxonomy supplies every part,
/// and a part it doesn't give is left out rather than guessed.
fn sentence(
    name: &str,
    modes: &[String],
    perspectives: &[String],
    genres: &[String],
    series: Option<&str>,
) -> Option<String> {
    let modes: Vec<String> = modes.iter().map(|m| m.to_lowercase()).collect();
    let perspective = perspectives.first().map(|p| p.to_lowercase());
    // FPS and TPS repeat the perspective, and Action repeats Shooter.
    let shooter = genres.iter().any(|g| g.eq_ignore_ascii_case("shooter"));
    let mut genres: Vec<String> = genres
        .iter()
        .filter(|g| !["fps", "tps"].contains(&g.to_lowercase().as_str()))
        .filter(|g| !(shooter && g.eq_ignore_ascii_case("action")))
        .map(|g| {
            if g.eq_ignore_ascii_case("rpg") {
                "role-playing".to_string()
            } else {
                g.to_lowercase()
            }
        })
        .collect();
    // The database writes Action + RPG as one genre: "action role-playing".
    if let Some(i) = genres.iter().position(|g| g == "action") {
        if genres.get(i + 1).is_some_and(|g| g == "role-playing") {
            genres[i] = "action role-playing".to_string();
            genres.remove(i + 1);
        }
    }
    genres.truncate(3);
    if modes.is_empty() && perspective.is_none() && genres.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    if !modes.is_empty() {
        parts.push(join_and(&modes));
    }
    parts.extend(perspective);
    if !genres.is_empty() {
        parts.push(join_and(&genres));
    }
    let lead = parts.join(" ");
    let article = if lead.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    let series = series
        .filter(|s| !s.is_empty() && *s != name)
        .map(|s| format!(" in the {s} series"))
        .unwrap_or_default();
    Some(format!("{name} is {article} {lead} game{series}."))
}

/// Reads a page's wikitext. `name` is the profile's own name, which the description begins with.
pub fn read(name: &str, title: &str, wikitext: &str) -> Facts {
    let series = row(wikitext, "Infobox game/row/taxonomy/series");
    let eax_text = param(wikitext, "eax support").unwrap_or("").to_lowercase();
    Facts {
        title: title.to_string(),
        url: page_url(title),
        description: sentence(
            name,
            &row(wikitext, "Infobox game/row/taxonomy/modes"),
            &row(wikitext, "Infobox game/row/taxonomy/perspectives"),
            &row(wikitext, "Infobox game/row/taxonomy/genres"),
            series.first().map(String::as_str),
        ),
        released: windows_release(wikitext),
        steam: param(wikitext, "steam appid").and_then(first_number),
        gog: param(wikitext, "gogcom id").and_then(first_number),
        eax: match eax_text.as_str() {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        },
        eax_notes: param(wikitext, "eax support notes")
            .map(plain)
            .filter(|n| !n.is_empty()),
    }
}

/// Fetches the page called `title` and reads it. `get` is the download, so a test can stand in for the network.
pub fn find_with(name: &str, title: &str, get: &dyn Fn(&str) -> Got) -> Result<Facts, Trouble> {
    let title = title.trim();
    if title.is_empty() || title.len() > 200 {
        return Err(Trouble::NoPage(title.to_string()));
    }
    let url = format!(
        "{SITE}/w/api.php?action=parse&prop=wikitext&format=json&formatversion=2&redirects=1&page={}",
        percent(title)
    );
    let body = match get(&url) {
        Ok(b) => b,
        Err(Lost::Gone) => return Err(Trouble::NoPage(title.to_string())),
        Err(Lost::Failed) => return Err(Trouble::Offline),
    };
    let v: Value = serde_json::from_slice(&body).map_err(|_| Trouble::Unreadable)?;
    if v["error"]["code"].as_str() == Some("missingtitle") {
        return Err(Trouble::NoPage(title.to_string()));
    }
    let page = &v["parse"];
    let text = page["wikitext"].as_str().ok_or(Trouble::Unreadable)?;
    Ok(read(name, page["title"].as_str().unwrap_or(title), text))
}

/// Looks the page up on the wiki.
pub fn find(name: &str, title: &str) -> Result<Facts, Trouble> {
    find_with(name, title, &crate::artwork::curl)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Trimmed from the live pages (PCGamingWiki, read December 2026), keeping only the lines this module reads.
    const QUAKE_4: &str = "{{Infobox game
|developers   =
{{Infobox game/row/developer|Raven Software}}
|release dates=
{{Infobox game/row/date|Windows|October 18, 2005}}
{{Infobox game/row/date|Linux|October 20, 2005}}
{{Infobox game/row/date|OS X|March 24, 2006}}
|taxonomy     =
{{Infobox game/row/taxonomy/modes             | Singleplayer, Multiplayer }}
{{Infobox game/row/taxonomy/perspectives      | First-person }}
{{Infobox game/row/taxonomy/genres            | Action, FPS, Shooter }}
{{Infobox game/row/taxonomy/series            | Quake }}
|steam appid  = 2210
|gogcom id    = 1836059896
}}
{{Audio
|surround sound           = true
|eax support              = true
|eax support notes        = EAX 4.0, EAX 5.0 (via [[Glossary:Sound card#Set up OpenAL|OpenAL]]).<ref>{{Refurl|url=https://example.org/a|title=A page|date=9 June 2023}}</ref>
}}";

    const THE_FALLEN: &str = "{{Infobox game
|release dates=
{{Infobox game/row/date|Windows|November 15, 2000}}
{{Infobox game/row/date|Mac OS|November 23, 2000}}
|taxonomy     =
{{Infobox game/row/taxonomy/modes             | Singleplayer }}
{{Infobox game/row/taxonomy/perspectives      | Third-person, First-person }}
{{Infobox game/row/taxonomy/genres            | Action, FPS, Shooter, TPS }}
{{Infobox game/row/taxonomy/series            | Star Trek }}
|steam appid  =
|gogcom id    =
}}
{{Audio
|eax support              = true
|eax support notes         = A3D 2.0 & EAX.<ref name=\"a3d\" />
}}";

    #[test]
    fn quake_4_reads_the_way_the_profile_says() {
        let f = read("Quake 4", "Quake 4", QUAKE_4);
        assert_eq!(f.released.as_deref(), Some("2005-10-18"));
        assert_eq!(f.steam, Some(2210));
        assert_eq!(f.gog, Some(1836059896));
        assert_eq!(
            f.description.as_deref(),
            Some("Quake 4 is a singleplayer and multiplayer first-person shooter game in the Quake series.")
        );
        assert_eq!(f.eax, Some(true));
        assert_eq!(
            f.eax_notes.as_deref(),
            Some("EAX 4.0, EAX 5.0 (via OpenAL).")
        );
        assert_eq!(f.url, "https://www.pcgamingwiki.com/wiki/Quake_4");
    }

    #[test]
    fn a_game_on_neither_store_has_no_ids_and_uses_its_first_perspective() {
        let name = "Star Trek: Deep Space Nine - The Fallen";
        let f = read(name, name, THE_FALLEN);
        assert_eq!(f.steam, None);
        assert_eq!(f.gog, None);
        assert_eq!(f.released.as_deref(), Some("2000-11-15"));
        assert_eq!(
            f.description.as_deref(),
            Some("Star Trek: Deep Space Nine - The Fallen is a singleplayer third-person shooter game in the Star Trek series.")
        );
        assert_eq!(f.eax_notes.as_deref(), Some("A3D 2.0 & EAX."));
        assert_eq!(
            f.url,
            "https://www.pcgamingwiki.com/wiki/Star_Trek%3A_Deep_Space_Nine_-_The_Fallen"
        );
    }

    #[test]
    fn dates_keep_only_the_precision_the_wiki_has() {
        let one = |d: &str| windows_release(&format!("{{{{Infobox game/row/date|Windows|{d}}}}}"));
        assert_eq!(one("October 2005").as_deref(), Some("2005-10"));
        assert_eq!(one("2005").as_deref(), Some("2005"));
        assert_eq!(one("March 3, 1998").as_deref(), Some("1998-03-03"));
        assert_eq!(
            windows_release("{{Infobox game/row/date|OS X|May 5, 2005}}"),
            None
        );
        // The earliest Windows row wins.
        let two = "{{Infobox game/row/date|Windows|June 2001}}\n{{Infobox game/row/date|Windows|May 5, 2001}}";
        assert_eq!(windows_release(two).as_deref(), Some("2001-05-05"));
    }

    #[test]
    fn genres_follow_the_databases_own_words() {
        let s = |g: &[&str]| {
            sentence(
                "Deus Ex",
                &["Singleplayer".into(), "Multiplayer".into()],
                &["First-person".into()],
                &g.iter().map(|x| x.to_string()).collect::<Vec<_>>(),
                Some("Deus Ex"),
            )
        };
        // The series line is dropped when it only repeats the name.
        assert_eq!(
            s(&["Action", "RPG", "Immersive sim"]).as_deref(),
            Some("Deus Ex is a singleplayer and multiplayer first-person action role-playing and immersive sim game.")
        );
        assert_eq!(sentence("X", &[], &[], &[], Some("Y")), None);
    }

    #[test]
    fn a_page_that_is_missing_or_unreadable_says_so() {
        let miss = |_: &str| -> Got { Ok(br#"{"error":{"code":"missingtitle"}}"#.to_vec()) };
        assert_eq!(
            find_with("X", "No Such Game", &miss),
            Err(Trouble::NoPage("No Such Game".into()))
        );
        let junk = |_: &str| -> Got { Ok(b"<html>".to_vec()) };
        assert_eq!(find_with("X", "Y", &junk), Err(Trouble::Unreadable));
        let down = |_: &str| -> Got { Err(Lost::Failed) };
        assert_eq!(find_with("X", "Y", &down), Err(Trouble::Offline));
        let gone = |_: &str| -> Got { Err(Lost::Gone) };
        assert_eq!(find_with("X", "Y", &gone), Err(Trouble::NoPage("Y".into())));
    }

    /// By hand only (`cargo test -- --ignored live`): one real request, to see the wiki's markup still reads the way the fixtures do.
    #[test]
    #[ignore]
    fn live_quake_4_page_still_reads() {
        let f = find("Quake 4", "Quake 4").expect("the wiki answered");
        assert_eq!(f.released.as_deref(), Some("2005-10-18"));
        assert_eq!(f.steam, Some(2210));
        assert_eq!(f.eax, Some(true));
        assert!(f.description.unwrap().contains("first-person shooter"));
    }

    #[test]
    fn the_request_names_the_page_and_follows_redirects() {
        let seen = std::cell::RefCell::new(String::new());
        let get = |u: &str| -> Got {
            *seen.borrow_mut() = u.to_string();
            Ok(br#"{"parse":{"title":"Quake 4","wikitext":"{{Infobox game\n|steam appid = 2210\n}}"}}"#.to_vec())
        };
        let f = find_with("Quake 4", "Quake IV", &get).unwrap();
        assert!(seen.borrow().contains("redirects=1"));
        assert!(seen.borrow().ends_with("&page=Quake%20IV"));
        // The title the wiki answers with is the one kept.
        assert_eq!((f.title.as_str(), f.steam), ("Quake 4", Some(2210)));
    }
}
