//! The Profile editor's form, apart from the window: a profile as JSON, how a field is read and changed, how a problem
//! finds its field, and the rows each tab draws. Ported from `gui/src/lib/form/` (paths.ts, rows.ts, labels.ts) and the
//! tab components, with the same words.
use serde_json::{Map, Value};
use std::collections::HashMap;

/// A place in a profile: object keys, with an array's positions as decimal strings.
pub type Path = Vec<String>;

/// An empty value means "leave it out". Null isn't empty: in a setting's changes it means "remove this key".
pub fn is_empty(v: &Value) -> bool {
    match v {
        Value::String(s) => s.is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        _ => false,
    }
}

/// What a setting changes, kept exactly (null, false and "" are real there); only files with nothing in them go.
fn prune_changes(v: &Value) -> Value {
    let Value::Object(o) = v else {
        return v.clone();
    };
    Value::Object(
        o.iter()
            .filter(|(_, values)| values.as_object().is_some_and(|m| !m.is_empty()))
            .map(|(file, values)| (file.clone(), values.clone()))
            .collect(),
    )
}

/// An empty store block is dropped, unless it is the only one: `{ "non_store": {} }` is how a profile says it has a
/// copy but no store.
fn prune_stores(v: &Value) -> Value {
    let Value::Object(o) = v else {
        return v.clone();
    };
    let kept = prune_value(v);
    if kept.as_object().is_some_and(|m| !m.is_empty()) {
        return kept;
    }
    Value::Object(
        o.iter()
            .filter(|(_, x)| x.is_object())
            .map(|(k, _)| (k.clone(), Value::Object(Map::new())))
            .collect(),
    )
}

fn prune_value(v: &Value) -> Value {
    match v {
        Value::Array(a) => {
            Value::Array(a.iter().map(prune_value).filter(|x| !is_empty(x)).collect())
        }
        Value::Object(o) => {
            let mut out = Map::new();
            for (k, x) in o {
                let p = match k.as_str() {
                    "changes" => prune_changes(x),
                    "stores" => prune_stores(x),
                    _ => prune_value(x),
                };
                // A setting's `changes` stays even when empty: the file always has it, so leaving it out would read as
                // a change.
                if !is_empty(&p) || (k == "changes" && p.is_object()) {
                    out.insert(k.clone(), p);
                }
            }
            Value::Object(out)
        }
        _ => v.clone(),
    }
}

/// A copy without the empty values: what would be written.
pub fn prune(v: &Value) -> Value {
    prune_value(v)
}

/// Whether the form holds edits that the file doesn't.
pub fn unsaved(game: &Value, saved: &Value) -> bool {
    prune(game) != prune(saved)
}

pub fn get_at<'a>(root: &'a Value, path: &[String]) -> Option<&'a Value> {
    path.iter().try_fold(root, |cur, k| match cur {
        Value::Object(o) => o.get(k),
        Value::Array(a) => a.get(k.parse::<usize>().ok()?),
        _ => None,
    })
}

/// Sets a value. An empty one deletes the key instead (an array item stays, so a new blank row can exist).
pub fn set_at(root: &mut Value, path: &[String], value: Value) {
    let Some((last, parents)) = path.split_last() else {
        return;
    };
    if is_empty(&value) {
        match parent_mut(root, parents) {
            Some(Value::Object(o)) => {
                o.remove(last);
            }
            Some(Value::Array(a)) => {
                if let Some(slot) = last.parse::<usize>().ok().and_then(|i| a.get_mut(i)) {
                    *slot = value;
                }
            }
            _ => {}
        }
        return;
    }
    let mut cur = root;
    for (i, k) in parents.iter().enumerate() {
        let next_is_index = path
            .get(i + 1)
            .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty());
        cur = match cur {
            Value::Object(o) => o.entry(k.clone()).or_insert(Value::Null),
            Value::Array(a) => match k.parse::<usize>().ok().and_then(|i| a.get_mut(i)) {
                Some(x) => x,
                None => return,
            },
            _ => return,
        };
        if !cur.is_object() && !cur.is_array() {
            *cur = if next_is_index {
                Value::Array(vec![])
            } else {
                Value::Object(Map::new())
            };
        }
    }
    match cur {
        Value::Object(o) => {
            o.insert(last.clone(), value);
        }
        Value::Array(a) => match last.parse::<usize>() {
            // One past the end adds an item.
            Ok(i) if i == a.len() => a.push(value),
            Ok(i) if i < a.len() => a[i] = value,
            _ => {}
        },
        _ => {}
    }
}

fn parent_mut<'a>(root: &'a mut Value, path: &[String]) -> Option<&'a mut Value> {
    path.iter().try_fold(root, |cur, k| match cur {
        Value::Object(o) => o.get_mut(k),
        Value::Array(a) => a.get_mut(k.parse::<usize>().ok()?),
        _ => None,
    })
}

/// Adds an item to the array at `path`, making the array if the profile has none yet.
pub fn push_at(root: &mut Value, path: &[String], item: Value) {
    let Some((last, parents)) = path.split_last() else {
        return;
    };
    // Make the array first, with a stand-in the final set replaces.
    if get_at(root, path).is_none() {
        set_at(root, path, Value::Array(vec![Value::Null]));
        if let Some(Value::Array(a)) =
            parent_mut(root, parents).and_then(|p| p.get_mut(last.as_str()))
        {
            a.clear();
        }
    }
    if let Some(Value::Array(a)) = parent_mut(root, path) {
        a.push(item);
    }
}

/// Swaps an array item with its neighbour, `by` places along; nothing at either end.
pub fn shift_at(root: &mut Value, path: &[String], by: i32) {
    let Some((last, parents)) = path.split_last() else {
        return;
    };
    let (Some(Value::Array(a)), Ok(i)) = (parent_mut(root, parents), last.parse::<usize>()) else {
        return;
    };
    let j = i as i64 + i64::from(by);
    if i < a.len() && j >= 0 && (j as usize) < a.len() {
        a.swap(i, j as usize);
    }
}

/// Drops an array item or an object key.
pub fn remove_at(root: &mut Value, path: &[String]) {
    let Some((last, parents)) = path.split_last() else {
        return;
    };
    match parent_mut(root, parents) {
        Some(Value::Array(a)) => {
            if let Some(i) = last.parse::<usize>().ok().filter(|i| *i < a.len()) {
                a.remove(i);
            }
        }
        Some(Value::Object(o)) => {
            o.remove(last);
        }
        _ => {}
    }
}

/// Whether what's at `path` differs from what was last saved (a missing value and an empty one are the same).
pub fn differs(game: &Value, saved: &Value, path: &[String]) -> bool {
    let norm = |v: Option<&Value>| v.filter(|x| !is_empty(x)).map(prune);
    norm(get_at(game, path)) != norm(get_at(saved, path))
}

/// Puts one field back as it was when last saved.
pub fn revert_at(game: &mut Value, saved: &Value, path: &[String]) {
    match get_at(saved, path) {
        Some(v) => set_at(game, path, v.clone()),
        None => remove_at(game, path),
    }
}

/// A path as one string for a row to carry (a JSON pointer, so a key with a slash in it stays one key).
pub fn pointer(path: &[String]) -> String {
    path.iter()
        .map(|k| format!("/{}", k.replace('~', "~0").replace('/', "~1")))
        .collect()
}

pub fn from_pointer(p: &str) -> Path {
    p.split('/')
        .skip(1)
        .map(|k| k.replace("~1", "/").replace("~0", "~"))
        .collect()
}

pub fn path_of(keys: &[&str]) -> Path {
    keys.iter().map(|k| k.to_string()).collect()
}

/// Names the schema can't give, from the web editor's `labels.ts`.
fn label_of(key: &str) -> String {
    let known = match key {
        "id" => "Store ID",
        "id_source" => "Where the ID came from",
        "api" => "Audio API",
        "exe" => "Executable",
        "store_details" => "Store details",
        "extra_exe_folders" => "Extra exe folders",
        "companion_apps" => "Companion apps",
        "beta_branch" => "Beta branch",
        "built_in" => "EAX already built in",
        "compatibility" => "Compatibility",
        "alsoft_ini" => "alsoft.ini settings",
        "only_if" => "Only offer when…",
        "follow_up" => "Follow-up for the player",
        "eax" => "EAX",
        "default_reverb" | "default-reverb" => "Default reverb",
        "versions" => "EAX versions",
        "tweaks" => "Compatibility tweaks",
        _ => "",
    };
    if !known.is_empty() {
        return known.to_string();
    }
    let spaced = key.replace(['_', '-'], " ");
    let mut c = spaced.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// "game_config/audio_settings/2/title: message" (the schema's form) or "game_config.audio_settings[0].changes:
/// message" (the editor's own rule), as a path and a message. A missing required field points at that field.
pub fn parse_problem(text: &str) -> (Path, String) {
    let Some(at) = text.find(": ").filter(|at| *at > 0) else {
        return (vec![], text.to_string());
    };
    let (head, message) = (&text[..at], &text[at + 2..]);
    let is_prose = (head.starts_with('(') && head.ends_with(')'))
        || (head.contains(char::is_whitespace) && !head.contains('/'));
    let mut path: Path = if is_prose {
        vec![]
    } else if head.contains('/') {
        head.split('/').map(str::to_string).collect()
    } else if head.contains(['.', '[']) {
        head.split(['.', '[', ']'])
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    } else {
        vec![head.to_string()]
    };
    if let Some(field) = message
        .strip_suffix("\" is a required property")
        .and_then(|m| m.strip_prefix('"'))
        .or_else(|| {
            message
                .strip_suffix("' is a required property")
                .and_then(|m| m.strip_prefix('\''))
        })
    {
        path.push(field.to_string());
    }
    (path, message.to_string())
}

/// A problem as the player reads it: the field's name, then what's wrong. A problem with the whole profile has no field
/// to name.
pub fn problem_line(text: &str) -> String {
    let (path, message) = parse_problem(text);
    let Some(name) = path.iter().rfind(|k| k.parse::<usize>().is_err()) else {
        return message;
    };
    let label = label_of(name);
    match path.last().and_then(|l| l.parse::<usize>().ok()) {
        Some(n) => format!("{label}, item {}: {message}", n + 1),
        None => format!("{label}: {message}"),
    }
}

/// The tab that holds a path.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    General,
    Eax,
    Stores,
    Patches,
    Compat,
    Openal,
    Game,
}

pub const SECTIONS: [(Section, &str); 7] = [
    (Section::General, "General"),
    (Section::Eax, "EAX"),
    (Section::Stores, "Stores"),
    (Section::Patches, "Patches"),
    (Section::Compat, "Compatibility"),
    (Section::Openal, "OpenAL Soft"),
    (Section::Game, "Game settings"),
];

pub fn section_of(path: &[String]) -> Section {
    let at = |i: usize| path.get(i).map_or("", String::as_str);
    match at(0) {
        "eax" | "compatibility" => Section::Eax,
        "stores" if at(2) == "patches" => Section::Patches,
        "stores" | "marker_files" => Section::Stores,
        "patches" => Section::Patches,
        "install" if at(1).starts_with("alsoft") || at(2) == "expand_audio_limits" => {
            Section::Openal
        }
        "install" => Section::Compat,
        "game_config" => Section::Game,
        _ => Section::General,
    }
}

/// What a row of the form is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A group's title and what it's for.
    Heading,
    Text,
    Long,
    /// A source: a title and an address, with the buttons that move and remove it.
    Source,
    /// The link that adds an item to the list above it.
    Add,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub kind: Kind,
    /// The field's place as a pointer, or for a list item the list's place.
    pub path: String,
    pub label: String,
    pub hint: String,
    pub value: String,
    /// A source's address (its title is `value`).
    pub value2: String,
    pub placeholder: String,
    pub error: String,
    pub edited: bool,
    pub required: bool,
    /// The most characters the schema allows; 0 for no limit.
    pub max: i32,
    pub index: i32,
    pub last: bool,
}

impl Row {
    fn new(kind: Kind) -> Row {
        Row {
            kind,
            path: String::new(),
            label: String::new(),
            hint: String::new(),
            value: String::new(),
            value2: String::new(),
            placeholder: String::new(),
            error: String::new(),
            edited: false,
            required: false,
            max: 0,
            index: 0,
            last: false,
        }
    }
}

/// The schema's `maxLength` for a top-level property, when it has one.
fn max_length(schema: &Value, key: &str) -> i32 {
    let prop = schema.pointer(&format!("/properties/{key}"));
    let resolved = prop
        .and_then(|p| p.get("$ref"))
        .and_then(Value::as_str)
        .and_then(|r| schema.pointer(r.trim_start_matches('#')))
        .or(prop);
    resolved
        .and_then(|p| p.get("maxLength"))
        .and_then(Value::as_i64)
        .unwrap_or(0) as i32
}

/// What a problem is about, as the pointer of the path's first `depth` keys, for a row to find its own.
fn error_for(errors: &HashMap<String, String>, pointer: &str) -> String {
    errors.get(pointer).cloned().unwrap_or_default()
}

/// The problems keyed by the field they're about (several on one field read one after the other).
pub fn errors_by_field(problems: &[String]) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    for p in problems {
        let (path, message) = parse_problem(p);
        let slot = out.entry(pointer(&path)).or_default();
        if !slot.is_empty() {
            slot.push(' ');
        }
        slot.push_str(&message);
    }
    out
}

/// The schema's address rule: http or https, no spaces.
pub fn is_url(v: &str) -> bool {
    (v.starts_with("http://") || v.starts_with("https://"))
        && v.split_once("://")
            .is_some_and(|(_, rest)| !rest.is_empty() && !rest.contains(char::is_whitespace))
}

/// A source's title and address: a bare address has no title.
pub fn source_parts(v: &Value) -> (String, String) {
    match v {
        Value::String(s) => (String::new(), s.clone()),
        Value::Object(o) => {
            let s = |k: &str| o.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            (s("title"), s("url"))
        }
        _ => (String::new(), String::new()),
    }
}

/// A source with no title is just its address; with one, a title and an address.
pub fn source_value(title: &str, url: &str) -> Value {
    if title.trim().is_empty() {
        Value::String(url.to_string())
    } else {
        serde_json::json!({ "title": title, "url": url })
    }
}

fn text_at(game: &Value, path: &[&str]) -> String {
    get_at(game, &path_of(path))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// The General tab: the game's name and how it's found, notes for the player, and where it came from.
pub fn general_rows(
    game: &Value,
    saved: &Value,
    schema: &Value,
    errors: &HashMap<String, String>,
) -> Vec<Row> {
    let mut rows = vec![];
    let heading = |title: &str, why: &str| {
        let mut r = Row::new(Kind::Heading);
        r.label = title.into();
        r.hint = why.into();
        r
    };
    rows.push(heading(
        "The game",
        "How it's listed, and how the install finds it on a player's computer.",
    ));
    let field = |kind: Kind, key: &str, label: &str, hint: &str, placeholder: &str| {
        let path = path_of(&[key]);
        let mut r = Row::new(kind);
        r.path = pointer(&path);
        r.label = label.into();
        r.hint = hint.into();
        r.placeholder = placeholder.into();
        r.value = text_at(game, &[key]);
        r.error = error_for(errors, &r.path);
        r.edited = differs(game, saved, &path);
        r.required = key == "name";
        r.max = max_length(schema, key);
        r
    };
    rows.push(field(
        Kind::Text,
        "name",
        "Name",
        "As the stores show it.",
        "",
    ));
    rows.push(field(
        Kind::Long,
        "description",
        "Description",
        "One sentence on what the game is.",
        "",
    ));
    rows.push(field(
        Kind::Text,
        "released",
        "First released on Windows",
        "Earliest date in any region.",
        "YYYY-MM-DD",
    ));
    rows.push(field(
        Kind::Text,
        "exe",
        "Program file",
        "Exact capitals, no folders.",
        "Game.exe",
    ));
    rows.push(heading(
        "For the player",
        "Anything the other tabs don't cover.",
    ));
    rows.push(field(Kind::Long, "notes", "Notes", "", ""));
    rows.push(heading(
        "Where this came from",
        "Pages that back up what the profile says.",
    ));
    let sources = get_at(game, &path_of(&["sources"]))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let last = sources.len().saturating_sub(1);
    for (i, s) in sources.iter().enumerate() {
        let (title, url) = source_parts(s);
        let item = path_of(&["sources", &i.to_string()]);
        let mut r = Row::new(Kind::Source);
        r.path = pointer(&item);
        r.error = [
            error_for(errors, &r.path),
            error_for(
                errors,
                &pointer(&path_of(&["sources", &i.to_string(), "url"])),
            ),
            error_for(
                errors,
                &pointer(&path_of(&["sources", &i.to_string(), "title"])),
            ),
        ]
        .into_iter()
        .filter(|e| !e.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
        if r.error.is_empty() && !url.is_empty() && !is_url(&url) {
            r.error = "Start with http:// or https:// and leave out spaces.".into();
        }
        r.value = title;
        r.value2 = url;
        r.edited = differs(game, saved, &item);
        r.index = i as i32;
        r.last = i == last;
        rows.push(r);
    }
    let mut add = Row::new(Kind::Add);
    add.path = pointer(&path_of(&["sources"]));
    add.label = "Add a source".into();
    rows.push(add);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn p(keys: &[&str]) -> Path {
        path_of(keys)
    }

    #[test]
    fn what_would_be_written_leaves_out_empty_values_but_keeps_a_settings_changes() {
        let game = json!({
            "name": "A", "notes": "", "sources": [], "eax": {"api": "openal", "versions": []},
            "game_config": {"audio_settings": [{"title": "T", "changes": {}}]},
            "stores": {"steam": {}, "gog": {"id": 5}}
        });
        assert_eq!(
            prune(&game),
            json!({
                "name": "A", "eax": {"api": "openal"},
                "game_config": {"audio_settings": [{"title": "T", "changes": {}}]},
                "stores": {"gog": {"id": 5}}
            })
        );
        // A profile with only an empty store keeps it: that is how it says it has a copy but no store.
        assert_eq!(
            prune(&json!({"stores": {"non_store": {}}})),
            json!({"stores": {"non_store": {}}})
        );
    }

    #[test]
    fn setting_a_field_to_nothing_removes_it_and_a_deep_set_makes_the_parents() {
        let mut g = json!({"name": "A", "notes": "x"});
        set_at(&mut g, &p(&["notes"]), json!(""));
        assert_eq!(g, json!({"name": "A"}));
        set_at(&mut g, &p(&["eax", "api"]), json!("openal"));
        set_at(&mut g, &p(&["sources", "0"]), json!("https://x"));
        assert_eq!(g["eax"]["api"], "openal");
        assert_eq!(g["sources"], json!(["https://x"]));
    }

    #[test]
    fn an_edit_shows_until_it_is_reverted_or_saved() {
        let saved = json!({"name": "A", "notes": "n"});
        let mut game = saved.clone();
        assert!(!unsaved(&game, &saved));
        set_at(&mut game, &p(&["notes"]), json!("changed"));
        assert!(unsaved(&game, &saved));
        assert!(differs(&game, &saved, &p(&["notes"])));
        assert!(!differs(&game, &saved, &p(&["name"])));
        revert_at(&mut game, &saved, &p(&["notes"]));
        assert!(!unsaved(&game, &saved));
        // A blank row is not an edit.
        set_at(&mut game, &p(&["description"]), json!(""));
        assert!(!unsaved(&game, &saved));
    }

    #[test]
    fn a_problem_finds_its_field_in_either_form_the_backend_writes_it() {
        assert_eq!(
            parse_problem("game_config/audio_settings/2/title: is too short"),
            (
                p(&["game_config", "audio_settings", "2", "title"]),
                "is too short".into()
            )
        );
        assert_eq!(
            parse_problem("game_config.audio_settings[0].changes: is empty").0,
            p(&["game_config", "audio_settings", "0", "changes"])
        );
        // A missing required field points at that field.
        assert_eq!(
            parse_problem("eax: \"api\" is a required property").0,
            p(&["eax", "api"])
        );
        // Prose with a space isn't a path.
        assert_eq!(
            parse_problem("The file has no name: fix it").0,
            Vec::<String>::new()
        );
        assert_eq!(
            problem_line("sources/1/url: is not a valid address"),
            "Url: is not a valid address"
        );
        assert_eq!(problem_line("eax/api: is wrong"), "Audio API: is wrong");
        assert_eq!(
            section_of(&p(&["stores", "steam", "patches"])),
            Section::Patches
        );
        assert_eq!(section_of(&p(&["install", "alsoft_ini"])), Section::Openal);
        assert_eq!(section_of(&p(&["marker_files"])), Section::Stores);
    }

    #[test]
    fn items_are_added_removed_and_moved_in_a_list() {
        let mut g = json!({"name": "A"});
        let list = p(&["sources"]);
        push_at(&mut g, &list, json!("a"));
        push_at(&mut g, &list, json!("b"));
        assert_eq!(g["sources"], json!(["a", "b"]));
        shift_at(&mut g, &p(&["sources", "0"]), 1);
        assert_eq!(g["sources"], json!(["b", "a"]));
        // The ends stay put.
        shift_at(&mut g, &p(&["sources", "0"]), -1);
        assert_eq!(g["sources"], json!(["b", "a"]));
        remove_at(&mut g, &p(&["sources", "0"]));
        assert_eq!(g["sources"], json!(["a"]));
    }

    #[test]
    fn a_pointer_keeps_a_key_with_a_slash_as_one_key() {
        let path = p(&["game_config", "files", "a/b~c.ini", "format"]);
        assert_eq!(from_pointer(&pointer(&path)), path);
    }

    #[test]
    fn the_general_tab_lists_each_field_and_each_source() {
        let game = json!({"name": "Quake 4", "sources": [{"title": "PCGW", "url": "https://x.y"}, "nope"]});
        let rows = general_rows(&game, &game, &json!({}), &HashMap::new());
        let texts: Vec<_> = rows
            .iter()
            .filter(|r| matches!(r.kind, Kind::Text | Kind::Long))
            .map(|r| (r.label.as_str(), r.value.as_str()))
            .collect();
        assert_eq!(texts[0], ("Name", "Quake 4"));
        assert_eq!(texts.len(), 5);
        let sources: Vec<_> = rows.iter().filter(|r| r.kind == Kind::Source).collect();
        assert_eq!(sources.len(), 2);
        assert_eq!(
            (sources[0].value.as_str(), sources[0].value2.as_str()),
            ("PCGW", "https://x.y")
        );
        assert!(sources[1].last && sources[1].error.starts_with("Start with"));
        assert_eq!(rows.last().unwrap().kind, Kind::Add);
    }

    #[test]
    fn a_source_with_no_title_is_a_bare_address() {
        assert_eq!(source_value("", "https://x.y"), json!("https://x.y"));
        assert_eq!(
            source_value("T", "https://x.y"),
            json!({"title": "T", "url": "https://x.y"})
        );
        assert_eq!(
            source_parts(&json!("https://x.y")),
            (String::new(), "https://x.y".into())
        );
    }
}
