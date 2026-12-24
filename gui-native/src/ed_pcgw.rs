//! Fill from PCGamingWiki: what the wiki offers for a profile, checked against what it says now, and the ticked
//! suggestions written in. Ported from `gui/src/lib/form/pcgw.ts`; nothing is written until they're applied.

use crate::backend::editor::pcgw::Facts;
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Description,
    Released,
    Steam,
    Gog,
    Source,
}

/// In the order the pop-up lists them.
const KEYS: [Key; 5] = [
    Key::Description,
    Key::Released,
    Key::Steam,
    Key::Gog,
    Key::Source,
];

impl Key {
    pub fn label(self) -> &'static str {
        match self {
            Key::Description => "Description",
            Key::Released => "Release date",
            Key::Steam => "Steam ID",
            Key::Gog => "GOG ID",
            Key::Source => "PCGamingWiki link",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    /// The wiki has something the profile doesn't.
    New,
    /// It agrees.
    Same,
    /// The wiki has nothing for this.
    None,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub key: Key,
    /// What the profile says now ("" for nothing).
    pub now: String,
    pub wiki: String,
    pub state: State,
    /// Ticked when the pop-up opens.
    pub tick: bool,
}

const PAGE: [&str; 4] = [
    "https://www.pcgamingwiki.com/wiki/",
    "http://www.pcgamingwiki.com/wiki/",
    "https://pcgamingwiki.com/wiki/",
    "http://pcgamingwiki.com/wiki/",
];

/// The same page, whatever its spelling of spaces and capitals.
fn same_key(title: &str) -> String {
    title.replace('_', " ").trim().to_lowercase()
}

fn unescape(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The wiki pages the profile's sources already link to.
fn wiki_pages(game: &Value) -> Vec<String> {
    let Some(sources) = game.get("sources").and_then(Value::as_array) else {
        return vec![];
    };
    sources
        .iter()
        .filter_map(|s| s.get("url").and_then(Value::as_str))
        .filter_map(|url| {
            let lower = url.to_ascii_lowercase();
            let prefix = PAGE.iter().find(|p| lower.starts_with(*p))?;
            let rest = &url[prefix.len()..];
            let page = rest.split(['?', '#']).next().filter(|p| !p.is_empty())?;
            Some(unescape(page)?.replace('_', " "))
        })
        .collect()
}

/// The page to look up: the one the profile already links to, else the game's own name. The bool says which.
pub fn page_title(game: &Value) -> (String, bool) {
    match wiki_pages(game).into_iter().next() {
        Some(t) => (t, true),
        None => (
            game.get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .into(),
            false,
        ),
    }
}

/// The suggestions, each checked against what the profile says. A description the profile already has is never ticked
/// for you (it's usually hand-written); a date or an ID is a fact a person can check, so it is.
pub fn rows(game: &Value, f: &Facts) -> Vec<Row> {
    let text = |p: &str| match game.pointer(p) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    let linked = wiki_pages(game)
        .iter()
        .any(|p| same_key(p) == same_key(&f.title));
    let num = |n: Option<u64>| n.map(|n| n.to_string()).unwrap_or_default();
    KEYS.iter()
        .map(|&key| {
            let (now, wiki) = match key {
                Key::Description => (
                    text("/description"),
                    f.description.clone().unwrap_or_default(),
                ),
                Key::Released => (text("/released"), f.released.clone().unwrap_or_default()),
                Key::Steam => (text("/stores/steam/id"), num(f.steam)),
                Key::Gog => (text("/stores/gog/id"), num(f.gog)),
                Key::Source => (
                    if linked { f.url.clone() } else { String::new() },
                    f.url.clone(),
                ),
            };
            let state = if wiki.is_empty() {
                State::None
            } else if wiki == now {
                State::Same
            } else {
                State::New
            };
            let tick =
                state == State::New && (key != Key::Description || text("/description").is_empty());
            Row {
                key,
                now,
                wiki,
                state,
                tick,
            }
        })
        .collect()
}

/// Writes the ticked suggestions into the profile.
pub fn apply(game: &mut Value, f: &Facts, ticked: &[Key]) {
    let has = |k: Key| ticked.contains(&k);
    if has(Key::Description) {
        if let Some(d) = &f.description {
            game["description"] = json!(d);
        }
    }
    if has(Key::Released) {
        if let Some(r) = &f.released {
            game["released"] = json!(r);
        }
    }
    for (key, name, id) in [(Key::Steam, "steam", f.steam), (Key::Gog, "gog", f.gog)] {
        if let (true, Some(id)) = (has(key), id) {
            game["stores"][name]["id"] = json!(id);
        }
    }
    if has(Key::Source) {
        let entry = json!({"title": "PCGamingWiki", "url": f.url});
        match game.get_mut("sources").and_then(Value::as_array_mut) {
            Some(list) => list.push(entry),
            None => game["sources"] = json!([entry]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts {
            title: "Quake 4".into(),
            url: "https://www.pcgamingwiki.com/wiki/Quake_4".into(),
            description: Some("Quake 4 is a shooter.".into()),
            released: Some("2005-10-18".into()),
            steam: Some(2210),
            gog: None,
            eax: None,
            eax_notes: None,
        }
    }

    #[test]
    fn the_page_is_the_linked_one_else_the_name() {
        let linked = json!({"name": "Q4", "sources": [
            {"title": "x", "url": "https://example.com"},
            {"title": "PCGW", "url": "https://www.pcgamingwiki.com/wiki/Thief_II%3A_The_Metal_Age?x=1"}]});
        assert_eq!(
            page_title(&linked),
            ("Thief II: The Metal Age".into(), true)
        );
        assert_eq!(
            page_title(&json!({"name": " Quake 4 "})),
            ("Quake 4".into(), false)
        );
    }

    #[test]
    fn suggestions_say_what_is_new_and_never_tick_a_description_already_there() {
        let game = json!({"name": "Quake 4", "description": "Mine.", "released": "2005-10-18"});
        let r = rows(&game, &facts());
        let by = |k: Key| r.iter().find(|x| x.key == k).unwrap();
        assert_eq!(by(Key::Description).state, State::New);
        assert!(
            !by(Key::Description).tick,
            "a hand-written description is left alone"
        );
        assert_eq!(by(Key::Released).state, State::Same);
        assert!(by(Key::Steam).tick);
        assert_eq!(by(Key::Gog).state, State::None);
        assert!(by(Key::Source).tick);
        // With no description of its own the wiki's is ticked.
        let r = rows(&json!({"name": "Quake 4"}), &facts());
        assert!(r[0].tick);
    }

    #[test]
    fn a_page_the_profile_links_to_is_not_offered_again() {
        let game = json!({"sources": [{"url": "https://pcgamingwiki.com/wiki/quake_4"}]});
        let r = rows(&game, &facts());
        assert_eq!(
            r.iter().find(|x| x.key == Key::Source).unwrap().state,
            State::Same
        );
    }

    #[test]
    fn only_the_ticked_suggestions_are_written() {
        let mut game = json!({"name": "Quake 4", "stores": {"gog": {"id": 1}}});
        apply(
            &mut game,
            &facts(),
            &[Key::Steam, Key::Source, Key::Released],
        );
        assert_eq!(game["stores"]["steam"]["id"], 2210);
        assert_eq!(game["stores"]["gog"]["id"], 1);
        assert_eq!(game["released"], "2005-10-18");
        assert!(game.get("description").is_none());
        assert_eq!(game["sources"][0]["title"], "PCGamingWiki");
    }
}
