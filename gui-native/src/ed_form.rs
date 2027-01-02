//! The Profile editor's form, apart from the window: a profile as JSON, how a field is read and changed, how a problem
//! finds its field, and the rows each tab draws.
use crate::backend::editor::sniff::Found;
use crate::ed_settings::{self, ChangeRow};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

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

/// An empty store block is dropped, unless it is the only one, or it is `non_store`: `{ "non_store": {} }` is how a
/// profile says a copy from no store has been looked at.
fn prune_stores(v: &Value) -> Value {
    let Value::Object(o) = v else {
        return v.clone();
    };
    let Value::Object(mut kept) = prune_value(v) else {
        return v.clone();
    };
    let none_left = kept.is_empty();
    for (k, x) in o {
        if x.is_object() && (none_left || k == "non_store") {
            kept.entry(k.clone())
                .or_insert_with(|| Value::Object(Map::new()));
        }
    }
    Value::Object(kept)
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
                    "rollback_steps" | "rollback_steps_by_launcher" => clean_steps(x),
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

/// Steps are one text with a line each; a blank line (a step not typed yet) isn't one.
fn clean_steps(v: &Value) -> Value {
    match v {
        Value::String(s) => Value::String(
            s.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join("\n"),
        ),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| (k.clone(), clean_steps(x)))
                .filter(|(_, x)| !is_empty(x))
                .collect(),
        ),
        _ => v.clone(),
    }
}

/// Whether `path` is a steps text: the rollback steps, or one launcher's.
fn is_steps_path(p: &[String]) -> bool {
    matches!(p, [.., a] if a == "rollback_steps")
        || matches!(p, [.., a, _] if a == "rollback_steps_by_launcher")
}

/// A step of a steps text, by the list's place and its number.
fn steps_item(path: &[String]) -> Option<(&[String], usize)> {
    let (last, parent) = path.split_last()?;
    let i = last.parse::<usize>().ok()?;
    is_steps_path(parent).then_some((parent, i))
}

fn steps_of(root: &Value, list: &[String]) -> Vec<String> {
    get_at(root, list)
        .and_then(Value::as_str)
        .map(|s| s.split('\n').map(String::from).collect())
        .unwrap_or_default()
}

/// Writes the steps back as one text. A lone blank step is kept as a space, or it would vanish before it's typed in.
fn put_steps(root: &mut Value, list: &[String], steps: Vec<String>) {
    let Some((last, parents)) = list.split_last() else {
        return;
    };
    let text = match steps.as_slice() {
        [] => None,
        [one] if one.is_empty() => Some(" ".to_string()),
        _ => Some(steps.join("\n")),
    };
    // The launcher's own block may not exist yet.
    if text.is_some() && parent_mut(root, parents).is_none() {
        let mut cur = &mut *root;
        for k in parents {
            let Value::Object(o) = cur else { return };
            cur = o
                .entry(k.clone())
                .or_insert_with(|| Value::Object(Map::new()));
        }
    }
    match (parent_mut(root, parents), text) {
        (Some(Value::Object(o)), Some(t)) => {
            o.insert(last.clone(), Value::String(t));
        }
        (Some(Value::Object(o)), None) => {
            o.remove(last);
        }
        _ => {}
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
    if let Some((list, i)) = steps_item(path) {
        let mut steps = steps_of(root, list);
        if let (Some(slot), Value::String(t)) = (steps.get_mut(i), &value) {
            *slot = t.replace('\n', " ");
        }
        put_steps(root, list, steps);
        return;
    }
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
    if is_steps_path(path) {
        let mut steps = steps_of(root, path);
        // A lone blank step is held as a space (see put_steps); a second one starts from nothing.
        if steps.len() == 1 && steps[0].trim().is_empty() {
            steps[0].clear();
        }
        steps.push(item.as_str().unwrap_or("").into());
        put_steps(root, path, steps);
        return;
    }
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
    if let Some((list, i)) = steps_item(path) {
        let mut steps = steps_of(root, list);
        let j = i as i64 + i64::from(by);
        if i < steps.len() && j >= 0 && (j as usize) < steps.len() {
            steps.swap(i, j as usize);
            put_steps(root, list, steps);
        }
        return;
    }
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
    if let Some((list, i)) = steps_item(path) {
        let mut steps = steps_of(root, list);
        if i < steps.len() {
            steps.remove(i);
        }
        put_steps(root, list, steps);
        return;
    }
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

/// Names the schema can't give.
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
        "follow_up" => "Follow-up for the user",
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
    (Section::Compat, "Compatibility"),
    (Section::Openal, "OpenAL Soft"),
    (Section::Game, "Game settings"),
    (Section::Patches, "Patches"),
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
    /// Cards, one of which is picked.
    Choice,
    /// Chips, any of which are on.
    Chips,
    /// An on/off switch with its words beside it.
    Switch,
    /// A link that shows a field nobody has filled in.
    Reveal,
    /// One pick out of a few, in a drop-down.
    Dropdown,
    /// A row of tabs: pick one.
    Tabs,
    /// A button; `value` says what it does.
    Action,
    /// A field's name and what it's for, above rows that fill it in (a list).
    Label,
    /// A config file's name, which can be renamed, and its Remove button.
    FileHead,
    /// A place to look for a file: its base folder and the path under it.
    Place,
    /// A heading that opens and closes the rows under it.
    Fold,
    /// The box and button that add a config file.
    AddFile,
    /// What a config format looks like: a sentence and a sample.
    Sample,
    /// Every format's sample, one of which is picked.
    Formats,
    /// A config file in the list beside the one showing.
    ListItem,
    /// A setting in the Audio or Optional list.
    SettingItem,
    /// The row above a setting's fields: checked, move, delete.
    SettingBar,
    /// A small heading inside a setting.
    BlockHead,
    /// One section of one file in what a setting edits: its keys and values.
    KvGroup,
    /// A setting that follows another tab until someone asks for its own.
    Inherit,
    /// Plain explanation.
    Note,
    /// A tick box with its words; `value` is `true` when ticked and `placeholder` is `disabled` when it can't be.
    Tick,
    /// A community patch: name and address on one line, what it does below.
    Patch,
}

/// One card or chip of a Choice or Chips row.
#[derive(Clone, Debug)]
pub struct Opt {
    pub id: String,
    pub title: String,
    pub help: String,
    pub on: bool,
    /// A rating icon before the title (0 verified, 1 playable, 2 unsupported, 3 unknown), or -1 for none.
    pub icon: i32,
    /// A dot on a tab: 1 for an unsaved edit, 2 for a problem.
    pub dot: i32,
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
    /// A patch's description.
    pub value3: String,
    pub placeholder: String,
    pub error: String,
    pub edited: bool,
    pub required: bool,
    /// The most characters the schema allows; 0 for no limit.
    pub max: i32,
    /// The schema's full description, kept behind the "?" beside the label.
    pub help: String,
    pub index: i32,
    pub last: bool,
    pub options: Vec<Opt>,
    /// How many cards sit side by side in a Choice row.
    pub cols: i32,
    /// On a section's heading: its fields sit in a panel.
    pub boxed: bool,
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
            value3: String::new(),
            placeholder: String::new(),
            error: String::new(),
            edited: false,
            required: false,
            max: 0,
            help: String::new(),
            index: 0,
            last: false,
            options: vec![],
            cols: 1,
            boxed: false,
        }
    }
}

/// The schema's description of the field at `keys`, following `$ref`s, a list's items and a map's values.
pub fn describe(schema: &Value, keys: &[&str]) -> String {
    let Some(cur) = schema_node(schema, keys) else {
        return String::new();
    };
    [cur, resolve_ref(schema, cur)]
        .iter()
        .find_map(|n| n.get("description").and_then(Value::as_str))
        .unwrap_or("")
        .to_string()
}

fn resolve_ref<'a>(schema: &'a Value, n: &'a Value) -> &'a Value {
    n.get("$ref")
        .and_then(Value::as_str)
        .and_then(|r| schema.pointer(r.trim_start_matches('#')))
        .unwrap_or(n)
}

/// The schema node for the field at `keys`, following `$ref`s, a list's items and a map's values.
fn schema_node<'a>(schema: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    let mut cur = schema;
    for k in keys {
        let node = resolve_ref(schema, cur);
        cur = if let Some(p) = node.pointer(&format!("/properties/{k}")) {
            p
        } else if k.parse::<usize>().is_ok() && node.get("items").is_some() {
            &node["items"]
        } else if node
            .get("additionalProperties")
            .is_some_and(Value::is_object)
        {
            &node["additionalProperties"]
        } else {
            return None;
        };
    }
    Some(cur)
}

/// The choices of the schema's `enum` at `at` (a JSON pointer), as value, label and help, in the schema's
/// order. `x-labels` names each one, as a label or a [label, help] pair; a value without one shows as itself.
/// A `""` label is the "not set" choice, which also stands for the schema's default.
pub fn enum_opts(schema: &Value, at: &str) -> Vec<(String, String, String)> {
    let Some(node) = schema.pointer(at) else {
        return Vec::new();
    };
    let words = |value: &str| {
        let label = &node["x-labels"][value];
        let text = |v: &Value| v.as_str().map(String::from);
        (
            value.to_string(),
            text(label)
                .or_else(|| text(&label[0]))
                .unwrap_or_else(|| value.to_string()),
            text(&label[1]).unwrap_or_default(),
        )
    };
    let blank = node["x-labels"].get("").is_some();
    let values = node["enum"].as_array().into_iter().flatten();
    blank
        .then(|| words(""))
        .into_iter()
        .chain(
            values
                .filter_map(Value::as_str)
                .filter(|v| !(blank && node["default"] == *v))
                .map(words),
        )
        .collect()
}

/// What the schema calls `value`, or the value itself.
pub fn enum_label(schema: &Value, at: &str, value: &str) -> String {
    enum_opts(schema, at)
        .into_iter()
        .find(|o| o.0 == value)
        .map_or_else(|| value.to_string(), |o| o.1)
}

const API: &str = "/$defs/api";
const SPEAKER: &str = "/$defs/speaker_choice";
const ONLY_IF_STORES: &str = "/$defs/setting/properties/only_if/properties/stores/items";

/// Whether the schema lists the field at `keys` among its parent's required properties.
pub fn is_required(schema: &Value, keys: &[&str]) -> bool {
    let Some((last, parent)) = keys.split_last() else {
        return false;
    };
    schema_node(schema, parent).is_some_and(|p| {
        resolve_ref(schema, p)
            .get("required")
            .and_then(Value::as_array)
            .is_some_and(|r| r.iter().any(|x| x.as_str() == Some(last)))
    })
}

/// The schema's `maxLength` for a property, when it has one (following a `$ref`).
fn max_length(schema: &Value, keys: &[&str]) -> i32 {
    let pointer: String = keys.iter().map(|k| format!("/properties/{k}")).collect();
    let prop = schema.pointer(&pointer);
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

/// A patch's name, address and description.
pub fn patch_parts(v: &Value) -> (String, String, String) {
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    (s("title"), s("url"), s("description"))
}

/// A patch from its three boxes; an empty description is left out.
pub fn patch_value(title: &str, url: &str, description: &str) -> Value {
    let mut o = Map::new();
    o.insert("title".into(), title.into());
    o.insert("url".into(), url.into());
    if !description.is_empty() {
        o.insert("description".into(), description.into());
    }
    Value::Object(o)
}

/// What an empty new item of the list at `path` is: a patch is an object, a source a bare address.
pub fn blank_item(path: &[String]) -> Value {
    if path.last().is_some_and(|k| k == "patches") {
        patch_value("", "", "")
    } else {
        Value::String(String::new())
    }
}

/// Sets one key of a patch and leaves the rest. An empty or false optional key is dropped.
pub fn set_patch_key(item: &mut Value, key: &str, value: Value) {
    let Some(o) = item.as_object_mut() else {
        return;
    };
    let empty = value == Value::Bool(false) || value.as_str() == Some("");
    if empty && !matches!(key, "title" | "url") {
        o.shift_remove(key);
    } else {
        o.insert(key.into(), value);
    }
}

/// Moves or copies the patch at `path` to the list of `to` ("game" or a store). A store still using the
/// game's list gets its own copy first, so what it shows doesn't vanish. A list never gets the same name
/// and address twice.
pub fn send_patch(game: &mut Value, path: &[String], to: &str, moving: bool) {
    let Some(item) = get_at(game, path).cloned() else {
        return;
    };
    let list = match to {
        "game" => path_of(&["patches"]),
        store => path_of(&["stores", store, "patches"]),
    };
    if path[..path.len() - 1] == list[..] {
        return;
    }
    let mut items = get_at(game, &list)
        .or_else(|| get_at(game, &path_of(&["patches"])))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let same = |p: &Value| {
        let (a, b) = (patch_parts(p), patch_parts(&item));
        (a.0, a.1) == (b.0, b.1)
    };
    if !items.iter().any(same) {
        items.push(item.clone());
    }
    set_at(game, &list, Value::Array(items));
    if moving {
        remove_at(game, path);
    }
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
    match get_at(game, &path_of(path)) {
        Some(Value::String(s)) => s.clone(),
        // A store ID is a number in the file and text in the box.
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// What typing `text` into the field at `path` writes: a store's ID is a number when it reads as one.
pub fn typed(path: &[String], text: &str) -> Value {
    let id = matches!(path, [a, _, b] if a == "stores" && b == "id")
        || matches!(path, [a, _, b, i] if a == "stores" && b == "companion_apps" && i.parse::<usize>().is_ok());
    match text.trim().parse::<u64>() {
        Ok(n) if id => Value::from(n),
        _ => Value::String(text.to_string()),
    }
}

/// One text field at `keys`: its value, its problem, whether it's edited and the schema's length limit.
#[allow(clippy::too_many_arguments)]
fn text_row(
    game: &Value,
    saved: &Value,
    schema: &Value,
    errors: &HashMap<String, String>,
    kind: Kind,
    keys: &[&str],
    label: &str,
    hint: &str,
    placeholder: &str,
) -> Row {
    let path = path_of(keys);
    let mut r = Row::new(kind);
    r.path = pointer(&path);
    r.label = label.into();
    r.hint = hint.into();
    r.placeholder = placeholder.into();
    r.value = text_at(game, keys);
    r.error = error_for(errors, &r.path);
    r.edited = differs(game, saved, &path);
    r.required = is_required(schema, keys);
    r.max = max_length(schema, keys);
    r.help = describe(schema, keys);
    r
}

/// What the form holds beyond the tab's own rows, to decide what to show.
pub struct View<'a> {
    pub game: &'a Value,
    pub saved: &'a Value,
    pub schema: &'a Value,
    pub errors: &'a HashMap<String, String>,
    /// Fields the player asked to see even though they're empty (pointers).
    pub revealed: &'a HashSet<String>,
    /// The store showing on the Stores tab: steam, gog or non_store.
    pub store: &'a str,
    /// The list showing on the Patches tab: game, steam, gog or non_store.
    pub pick: &'a str,
    /// Removing that store was asked for once; the button now asks to confirm.
    pub confirm: bool,
    /// The pointer the confirm is about, so asking on one button never confirms another.
    pub confirm_path: &'a str,
    /// The page showing on the Game settings tab: files, audio or optional.
    pub gsub: &'a str,
    /// The config file showing on the Config files page.
    pub gfile: &'a str,
    /// The setting showing on the Audio or Optional page.
    pub gpick: usize,
    /// The table of what that setting changes.
    pub crows: &'a [ChangeRow],
    /// What browsing for a config file last turned up; with no name, why it couldn't.
    pub sniffed: Option<&'a Found>,
}

impl View<'_> {
    /// A field with a value, an edit, a problem or a request to see it is never folded away.
    pub fn keeps(&self, keys: &[&str]) -> bool {
        let path = path_of(keys);
        let p = pointer(&path);
        if get_at(self.game, &path).is_some_and(|v| *v != Value::Bool(false) && !is_empty(v)) {
            return true;
        }
        differs(self.game, self.saved, &path)
            || self.revealed.contains(&p)
            || self
                .errors
                .keys()
                .any(|k| k == &p || k.starts_with(&format!("{p}/")))
    }

    fn text(&self, kind: Kind, keys: &[&str], label: &str, hint: &str) -> Row {
        text_row(
            self.game,
            self.saved,
            self.schema,
            self.errors,
            kind,
            keys,
            label,
            hint,
            "",
        )
    }

    /// Cards for one pick out of several; an unset field is the option whose id is empty.
    fn choice(&self, keys: &[&str], label: &str, opts: &[(String, String, String)]) -> Row {
        let mut r = text_row(
            self.game,
            self.saved,
            self.schema,
            self.errors,
            Kind::Choice,
            keys,
            label,
            "",
            "",
        );
        r.options = opts
            .iter()
            .map(|(id, title, help)| Opt {
                id: id.into(),
                title: title.into(),
                help: help.into(),
                on: r.value == *id,
                icon: -1,
                dot: 0,
            })
            .collect();
        r
    }

    /// The link that shows a field nobody has filled in.
    fn reveal(&self, keys: &[&str], label: &str) -> Row {
        let mut r = Row::new(Kind::Reveal);
        r.path = pointer(&path_of(keys));
        r.label = format!("+ {label}");
        r
    }
}

/// The values of a list field, as text.
fn list_of(game: &Value, keys: &[&str]) -> Vec<String> {
    get_at(game, &path_of(keys))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn heading(title: &str, why: &str) -> Row {
    let mut r = Row::new(Kind::Heading);
    r.label = title.into();
    r.hint = why.into();
    r
}

/// The EAX tab: how well it works, what's wrong, and how the game plays sound.
pub fn eax_rows(v: &View) -> Vec<Row> {
    let rating = text_at(v.game, &["compatibility"]);
    let mut rows = vec![heading("Rating", "How well EAX works with this game.")];
    let mut rating_row = v.choice(
        &["compatibility"],
        "",
        &enum_opts(v.schema, "/$defs/compatibility"),
    );
    rating_row.cols = 2;
    for o in &mut rating_row.options {
        o.icon = match o.id.as_str() {
            "verified" => 0,
            "playable" => 1,
            "unsupported" => 2,
            _ => 3,
        };
    }
    rows.push(rating_row);
    let bad = rating == "playable" || rating == "unsupported";
    let problem_label = match rating.as_str() {
        "playable" => "What sounds wrong",
        "unsupported" => "Why it can't be restored",
        _ => "Known limitation",
    };
    let hint = "Shown on the game's page.";
    // With a problem to describe, the description and the fix are boxed together under the rating.
    let first = rows.len();
    if bad || v.keeps(&["eax", "problem"]) {
        rows.push(v.text(Kind::Long, &["eax", "problem"], problem_label, hint));
    } else {
        rows.push(v.reveal(&["eax", "problem"], "Add a known limitation"));
    }
    if v.keeps(&["eax", "fix"]) {
        rows.push(v.text(
            Kind::Long,
            &["eax", "fix"],
            "How to fix it",
            "A workaround, or how to get a build where EAX works.",
        ));
    } else {
        rows.push(v.reveal(&["eax", "fix"], "Add how to fix it"));
    }
    if bad {
        for r in &mut rows[first..] {
            r.cols = 5;
        }
    }
    rows.push(heading(
        "How the game plays sound",
        "This decides which files the install adds.",
    ));
    let mut api = v.choice(&["eax", "api"], "Audio API", &enum_opts(v.schema, API));
    api.cols = 2;
    rows.push(api);
    let mut versions = v.text(
        Kind::Chips,
        &["eax", "versions"],
        "EAX versions",
        "From a source you can check.",
    );
    let on = list_of(v.game, &["eax", "versions"]);
    versions.options = enum_opts(v.schema, "/properties/eax/properties/versions/items")
        .into_iter()
        .map(|(id, title, help)| Opt {
            on: on.contains(&id),
            id,
            title,
            help,
            icon: -1,
            dot: 0,
        })
        .collect();
    versions.edited = differs(v.game, v.saved, &path_of(&["eax", "versions"]));
    rows.push(versions);
    let mut built_in = v.text(
        Kind::Switch,
        &["eax", "built_in"],
        "EAX already works without the install",
        "Users can still install, but the app asks first.",
    );
    built_in.value = if get_at(v.game, &path_of(&["eax", "built_in"])) == Some(&Value::Bool(true)) {
        "true".into()
    } else {
        String::new()
    };
    built_in.edited = differs(v.game, v.saved, &path_of(&["eax", "built_in"]));
    rows.push(built_in);
    let mut middleware = v.choice(
        &["eax", "sound_system"],
        "Sound system",
        &enum_opts(v.schema, "/properties/eax/properties/sound_system"),
    );
    middleware.kind = Kind::Dropdown;
    rows.push(middleware);
    let last = rows.len() - 1;
    rows[last].hint = "Leave it as unknown unless you've checked.".into();
    rows
}

fn store_name(store: &str) -> &'static str {
    match store {
        "steam" => "Steam",
        "gog" => "GOG",
        _ => "Sideloaded",
    }
}

fn note(text: &str) -> Row {
    let mut r = Row::new(Kind::Note);
    r.label = text.into();
    r
}

/// The button on the General tab that looks the game up on PCGamingWiki.
pub fn fill_row(busy: bool, error: &str) -> Row {
    let mut r = Row::new(Kind::Action);
    r.path = "/fill".into();
    r.value = "fill".into();
    r.label = if busy {
        "Searching PCGamingWiki…"
    } else {
        "Fill from PCGamingWiki"
    }
    .into();
    if busy {
        r.placeholder = "busy".into();
    }
    r.error = error.into();
    r
}

fn action(path: &[&str], label: &str, id: &str, danger: bool) -> Row {
    let mut r = Row::new(Kind::Action);
    r.path = pointer(&path_of(path));
    r.label = label.into();
    r.value = id.into();
    if danger {
        r.placeholder = "danger".into();
    }
    r
}

/// The files a copy with no store ID is recognised by, and the button that picks them.
fn marker_rows(v: &View) -> Vec<Row> {
    let mut rows = vec![heading(
        "Listing",
        "Copies not bought from Steam or GOG are found by the files below and by the program file on the General tab.",
    )];
    rows.extend(list_rows(
        v,
        &["marker_files"],
        "Files only this game has",
        "Required for a game no store sells. Start each path from the program's folder.",
        "folder/file.dat",
        "Add",
        ListKind::Plain,
    ));
    let mut browse = Row::new(Kind::Action);
    browse.path = "/browse".into();
    browse.value = "markers".into();
    browse.label = "Browse…".into();
    browse.error = error_for(v.errors, "/browse_markers");
    rows.push(browse);
    rows
}

/// The Stores tab: a picker for the store, then what's special about this game's listing there.
pub fn stores_rows(v: &View) -> Vec<Row> {
    let present = |s: &str| get_at(v.game, &path_of(&["stores", s])).is_some();
    let mut tabs = Row::new(Kind::Tabs);
    tabs.path = pointer(&path_of(&["stores"]));
    tabs.options = ["steam", "gog", "non_store"]
        .iter()
        .map(|s| {
            let at = path_of(&["stores", s]);
            let key = pointer(&at);
            let sideloaded_edit =
                *s == "non_store" && differs(v.game, v.saved, &path_of(&["marker_files"]));
            let problem = v.errors.keys().any(|k| {
                k == &key
                    || k.starts_with(&format!("{key}/"))
                    || (*s == "non_store" && k.starts_with("/marker_files"))
            });
            Opt {
                id: (*s).into(),
                title: store_name(s).into(),
                help: if present(s) {
                    String::new()
                } else {
                    "not listed".into()
                },
                on: *s == v.store,
                icon: -1,
                dot: if problem {
                    2
                } else if differs(v.game, v.saved, &at) || sideloaded_edit {
                    1
                } else {
                    0
                },
            }
        })
        .collect();
    let mut rows = vec![tabs];
    let store = v.store;
    let name = store_name(store);
    if !present(store) {
        let any = ["steam", "gog", "non_store"].iter().any(|s| present(s));
        if !any {
            rows.push(note(
                "Add a store, or add a sideloaded copy if no store sells the game.",
            ));
        }
        rows.push(note(&format!(
            "This profile has no {name} entry for this game."
        )));
        rows.push(action(
            &["stores", store],
            &format!("Add {name}"),
            "add",
            false,
        ));
        return rows;
    }
    let remove_label = if v.confirm {
        format!("Click again to remove {name}")
    } else {
        format!("Remove {name}")
    };
    // The button sits beside the picker, and acts on the store showing.
    rows[0].label = remove_label;
    rows[0].value2 = pointer(&path_of(&["stores", store]));
    let key = |k: &'static str| -> [&str; 3] { ["stores", store, k] };
    if store == "non_store" {
        rows.extend(marker_rows(v));
        rows.push(v.text(
            Kind::Long,
            &key("store_details"),
            "What's different about this listing",
            "",
        ));
    } else {
        rows.push(heading("Listing", &format!("What {name} sells.")));
        let hint = if store == "steam" {
            "The AppID. For a pack, the game's own."
        } else {
            "The ID GOG gives it. For a pack, the game's own."
        };
        rows.push(v.text(Kind::Text, &key("id"), &format!("{name} ID"), hint));
        let mut delisted = v.text(
            Kind::Switch,
            &key("delisted"),
            "No longer on sale",
            "People who own it keep it.",
        );
        let on = get_at(v.game, &path_of(&key("delisted"))) == Some(&Value::Bool(true));
        delisted.value = if on { "true".into() } else { String::new() };
        rows.push(delisted);
        rows.push(v.text(
            Kind::Long,
            &key("store_details"),
            "What's different about this listing",
            "",
        ));
    }
    rows.push(heading(
        "Differences from other copies",
        &format!("Change these only if {name} needs something different from the settings for every copy."),
    ));
    for k in ["api", "compatibility"] {
        let own = v.keeps(&key(k));
        let label = if k == "api" { "Audio API" } else { "Rating" };
        if own {
            let opts = if k == "api" {
                enum_opts(v.schema, API)
            } else if store == "non_store" {
                enum_opts(v.schema, "/$defs/non_store/properties/compatibility")
            } else {
                let mut o = enum_opts(v.schema, "/$defs/compatibility");
                // A store that says nothing takes the game's rating, so it has no "Unknown".
                o.retain(|o| !o.0.is_empty());
                o
            };
            let mut r = v.choice(&key(k), label, &opts);
            r.cols = 2;
            if k == "compatibility" {
                for o in &mut r.options {
                    o.icon = match o.id.as_str() {
                        "verified" => 0,
                        "playable" => 1,
                        "unsupported" => 2,
                        _ => 3,
                    };
                }
            }
            rows.push(r);
            rows.push(action(
                &key(k),
                "Use the same as the EAX tab",
                "same",
                false,
            ));
        } else {
            let inherited = if k == "api" {
                match text_at(v.game, &["eax", "api"]).as_str() {
                    "" => "not set".to_string(),
                    api => enum_label(v.schema, API, api),
                }
            } else {
                enum_label(
                    v.schema,
                    "/$defs/compatibility",
                    &text_at(v.game, &["compatibility"]),
                )
            };
            let mut r = Row::new(Kind::Inherit);
            r.path = pointer(&path_of(&key(k)));
            r.label = label.into();
            r.hint = format!("Same as the EAX tab: {inherited}");
            r.placeholder = format!("Change for {name}");
            rows.push(r);
        }
    }
    let rating = {
        let own = text_at(v.game, &["stores", store, "compatibility"]);
        if own.is_empty() {
            text_at(v.game, &["compatibility"])
        } else {
            own
        }
    };
    if rating == "playable" || rating == "unsupported" || v.keeps(&key("problem")) {
        rows.push(v.text(
            Kind::Long,
            &key("problem"),
            &format!("The problem for {name}"),
            "Shown instead of the one on the EAX tab.",
        ));
    }
    if store != "non_store" {
        rows.extend(rollback_rows(v, store));
    }
    rows.extend(rare_rows(v, store));
    rows
}

#[derive(Clone, Copy, PartialEq)]
enum ListKind {
    /// Single-line values, nothing to reorder.
    Plain,
    /// Steps: numbered, and in an order that matters.
    Steps,
}

/// A list of single-line values: its name and what it's for, a row for each item, and the link that adds one.
fn list_rows(
    v: &View,
    keys: &[&str],
    label: &str,
    hint: &str,
    placeholder: &str,
    add: &str,
    kind: ListKind,
) -> Vec<Row> {
    let list = path_of(keys);
    let items: Vec<String> = match get_at(v.game, &list) {
        Some(Value::String(s)) => s.split('\n').map(String::from).collect(),
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| match x {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .collect(),
        _ => vec![],
    };
    let mut head = Row::new(Kind::Label);
    head.path = pointer(&list);
    head.label = label.into();
    head.hint = hint.into();
    head.help = describe(v.schema, keys);
    head.required = is_required(v.schema, keys);
    head.edited = differs(v.game, v.saved, &list);
    let mut rows = vec![head];
    for (i, item) in items.iter().enumerate() {
        let mut at = list.clone();
        at.push(i.to_string());
        let mut r = Row::new(Kind::Source);
        r.path = pointer(&at);
        r.value = item.trim().into();
        r.placeholder = placeholder.into();
        r.error = error_for(v.errors, &r.path);
        r.cols = if kind == ListKind::Steps { 4 } else { 1 };
        if kind == ListKind::Steps {
            r.label = format!("{}.", i + 1);
        }
        r.index = i as i32;
        r.last = i + 1 == items.len();
        rows.push(r);
    }
    let mut link = Row::new(Kind::Add);
    link.path = pointer(&list);
    link.label = format!("+ {add}");
    rows.push(link);
    rows
}

/// What a fold shows when it's open, and its closed words.
fn fold_row(v: &View, store: &str, name: &str, shut: &str, set: bool) -> (Row, bool) {
    let ptr = format!("{}/{name}", pointer(&path_of(&["stores", store])));
    let open = fold_open(v.revealed, &ptr, set);
    let mut fold = Row::new(Kind::Fold);
    fold.path = ptr;
    fold.label = if set { "Set for this store" } else { shut }.into();
    fold.value = if open { "open".into() } else { String::new() };
    (fold, open)
}

/// Whether a fold shows its fields: one with something set opens by itself, and can still be closed.
fn fold_open(revealed: &HashSet<String>, ptr: &str, set: bool) -> bool {
    if revealed.contains(&format!("{ptr}/shut")) {
        return false;
    }
    set || revealed.contains(ptr)
}

fn store_has(store: &str, key: &str) -> bool {
    match key {
        "beta_branch" | "companion_apps" => store == "steam",
        "rollback_builds" | "rollback_version" | "rollback_steps_by_launcher" => store == "gog",
        "id_source" | "rollback_steps" => store != "non_store",
        _ => true,
    }
}

const LAUNCHERS: [(&str, &str); 5] = [
    ("heroic", "Heroic"),
    ("irori", "Irori"),
    ("faugus", "Faugus"),
    ("lutris", "Lutris"),
    ("bottles", "Bottles"),
];

/// Getting an EAX build back: a beta branch, a version, steps and the build IDs that keep EAX.
fn rollback_rows(v: &View, store: &str) -> Vec<Row> {
    let key = |k: &'static str| -> [&str; 3] { ["stores", store, k] };
    let kept = |k: &'static str| store_has(store, k) && v.keeps(&key(k));
    let set = [
        "beta_branch",
        "rollback_version",
        "rollback_steps",
        "rollback_builds",
    ]
    .iter()
    .any(|k| kept(k))
        || LAUNCHERS.iter().any(|(l, _)| {
            store_has(store, "rollback_steps_by_launcher")
                && v.keeps(&["stores", store, "rollback_steps_by_launcher", l])
        });
    let mut rows = vec![heading(
        "Getting an EAX build back",
        "For games where an update removed EAX, but that can be rolled back to an older version.",
    )];
    let (fold, open) = fold_row(v, store, "rollback", "Nothing set", set);
    rows.push(fold);
    if !open {
        return rows;
    }
    if store_has(store, "beta_branch") {
        rows.push(v.text(
            Kind::Text,
            &key("beta_branch"),
            "Beta branch that brings EAX back",
            "",
        ));
    }
    if store_has(store, "rollback_version") {
        rows.push(v.text(
            Kind::Text,
            &key("rollback_version"),
            "Version to go back to",
            "As the launcher lists it. Add the date when versions share a name, for example 1.0b · 2019-05-29.",
        ));
    }
    rows.extend(list_rows(
        v,
        &key("rollback_steps"),
        "Steps to roll back",
        "One action per step. The game page numbers them and shows them instead of the EAX tab's steps.",
        "",
        "Add a step",
        ListKind::Steps,
    ));
    if store_has(store, "rollback_builds") {
        rows.extend(list_rows(
            v,
            &key("rollback_builds"),
            "Build IDs that keep EAX",
            "An install on one of these skips the warning.",
            "",
            "Add",
            ListKind::Plain,
        ));
    }
    if store_has(store, "rollback_steps_by_launcher") {
        rows.push(note(
            "Use this for launchers that need different steps. Faugus, Lutris and Bottles can't roll a game back yet, so leave their steps empty. Older scripts only show the steps above, so those steps must make sense on their own.",
        ));
        for (l, name) in LAUNCHERS {
            let keys = ["stores", store, "rollback_steps_by_launcher", l];
            if v.keeps(&keys) {
                rows.extend(list_rows(
                    v,
                    &keys,
                    &format!("Steps for {name}"),
                    "",
                    "",
                    "Add a step",
                    ListKind::Steps,
                ));
            } else {
                rows.push(v.reveal(&keys, &format!("Add steps for {name}")));
            }
        }
    }
    rows
}

/// Rarely needed: other folders with a program, other Steam apps, and how the ID was checked.
fn rare_rows(v: &View, store: &str) -> Vec<Row> {
    let key = |k: &'static str| -> [&str; 3] { ["stores", store, k] };
    let present: Vec<&str> = ["extra_exe_folders", "companion_apps", "id_source"]
        .into_iter()
        .filter(|k| store_has(store, k))
        .collect();
    let set = present.iter().any(|k| v.keeps(&key(k)));
    let mut rows = vec![heading(
        "Rarely needed",
        "Extra programs, and how the ID was checked.",
    )];
    let (fold, open) = fold_row(v, store, "rare", "Extra programs and ID check", set);
    rows.push(fold);
    if !open {
        return rows;
    }
    for k in present {
        match k {
            "extra_exe_folders" => rows.extend(list_rows(
                v,
                &key(k),
                "Other folders with their own program",
                "They get the same files.",
                "folder",
                "Add",
                ListKind::Plain,
            )),
            "companion_apps" => rows.extend(list_rows(
                v,
                &key(k),
                "Other Steam apps that run this game",
                "Their Steam IDs.",
                "",
                "Add",
                ListKind::Plain,
            )),
            _ => {
                let mut r = v.choice(
                    &key(k),
                    "How the ID was checked",
                    &enum_opts(v.schema, "/$defs/store/properties/id_source"),
                );
                r.kind = Kind::Dropdown;
                rows.push(r);
            }
        }
    }
    rows
}

/// The patches in the list at `list`, each a row, then the link that adds one.
fn patch_rows(v: &View, list: &[&str]) -> Vec<Row> {
    // The lists a patch here can go to: every other list the game has room for.
    let here = match list {
        ["stores", store, _] => store,
        _ => "game",
    };
    let targets: Vec<(&str, &str)> = [("game", "Every copy")]
        .into_iter()
        .chain(
            ["steam", "gog", "non_store"]
                .into_iter()
                .filter(|s| get_at(v.game, &path_of(&["stores", s])).is_some())
                .map(|s| (s, store_name(s))),
        )
        .filter(|(id, _)| *id != here)
        .collect();
    let items = get_at(v.game, &path_of(list))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut rows = vec![];
    for (i, item) in items.iter().enumerate() {
        let (title, url, description) = patch_parts(item);
        let mut at = path_of(list);
        at.push(i.to_string());
        let mut r = Row::new(Kind::Patch);
        r.path = pointer(&at);
        r.error = ["", "url", "title", "description", "version", "official"]
            .iter()
            .map(|k| {
                let mut p = at.clone();
                if !k.is_empty() {
                    p.push((*k).into());
                }
                error_for(v.errors, &pointer(&p))
            })
            .filter(|e| !e.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if r.error.is_empty() && !url.is_empty() && !is_url(&url) {
            r.error =
                "Enter a web address that starts with http:// or https://, without spaces.".into();
        }
        r.value = title;
        r.value2 = url;
        r.value3 = description;
        let official = item.get("official") == Some(&Value::Bool(true));
        // Only a copy from outside a store can need the publisher's patches.
        if here == "non_store" {
            r.cols = 7;
            r.help = if official { "on".into() } else { String::new() };
            r.hint = item
                .get("version")
                .and_then(Value::as_str)
                .unwrap_or("")
                .into();
        }
        // An official patch can't go to a store's list, so it stays where it is.
        if !official && !targets.is_empty() {
            let choice = |id: String, title: String| Opt {
                id,
                title,
                help: String::new(),
                on: false,
                icon: -1,
                dot: 0,
            };
            r.options =
                std::iter::once(choice(String::new(), "Move or copy…".into()))
                    .chain([("move", "Move"), ("copy", "Copy")].into_iter().flat_map(
                        |(act, word)| {
                            targets.iter().map(move |(id, name)| {
                                choice(format!("{act}:{id}"), format!("{word} to {name}"))
                            })
                        },
                    ))
                    .collect();
        }
        r.edited = differs(v.game, v.saved, &at);
        r.index = i as i32;
        r.last = i + 1 == items.len();
        rows.push(r);
    }
    if items.is_empty() {
        rows.push(note(
            "No patches yet. Add a patch or mod that's worth trying with this game.",
        ));
    }
    let mut add = Row::new(Kind::Add);
    add.path = pointer(&path_of(list));
    add.label = "+ Add a patch".into();
    rows.push(add);
    rows
}

/// The Patches tab: the game's own list, and a store's list that replaces it for that store.
pub fn patches_rows(v: &View) -> Vec<Row> {
    let sold: Vec<&str> = ["steam", "gog", "non_store"]
        .into_iter()
        .filter(|s| get_at(v.game, &path_of(&["stores", s])).is_some())
        .collect();
    let game_list = list_len(v.game, &["patches"]);
    let pick = if v.pick != "game" && sold.contains(&v.pick) {
        v.pick
    } else {
        "game"
    };
    let mut rows = vec![];
    if !sold.is_empty() {
        let mut tabs = Row::new(Kind::Tabs);
        tabs.path = pointer(&path_of(&["patches"]));
        let dot = |at: &[&str], key_prefix: &str| {
            if v.errors.keys().any(|k| k.starts_with(key_prefix)) {
                2
            } else if differs(v.game, v.saved, &path_of(at)) {
                1
            } else {
                0
            }
        };
        tabs.options.push(Opt {
            id: "game".into(),
            title: "Every copy".into(),
            help: game_list.to_string(),
            on: pick == "game",
            icon: -1,
            dot: dot(&["patches"], "/patches"),
        });
        for s in &sold {
            let own =
                get_at(v.game, &path_of(&["stores", s, "patches"])).is_some_and(Value::is_array);
            tabs.options.push(Opt {
                id: (*s).into(),
                title: store_name(s).into(),
                help: if own {
                    list_len(v.game, &["stores", s, "patches"]).to_string()
                } else {
                    "same".into()
                },
                on: pick == *s,
                icon: -1,
                dot: dot(&["stores", s, "patches"], &format!("/stores/{s}/patches")),
            });
        }
        rows.push(tabs);
    }
    if pick == "game" {
        rows.push(heading(
            "Patches",
            "Patches and mods worth trying with this game. Every copy gets this list, including sideloaded ones, unless its store has a list of its own.",
        ));
        rows.extend(patch_rows(v, &["patches"]));
        return rows;
    }
    let name = store_name(pick);
    rows.push(heading(
        &format!("Patches for {name}"),
        &if pick == "non_store" {
            format!("Only {name} gets this list. It replaces the Every copy list for {name}. Turn on Official for the publisher's own patches.")
        } else {
            format!("Only {name} gets this list. It replaces the Every copy list for {name}.")
        },
    ));
    let key = ["stores", pick, "patches"];
    let own_list = get_at(v.game, &path_of(&key)).is_some_and(Value::is_array);
    if own_list || v.revealed.contains(&pointer(&path_of(&key))) {
        if own_list && list_len(v.game, &key) == 0 && game_list > 0 {
            rows.push(note(&format!(
                "No patches are shown for {name}, even though the list for every copy has some."
            )));
        }
        rows.extend(patch_rows(v, &key));
        rows.push(action(&key, "Use the same as Every copy", "same", false));
    } else {
        let titles: Vec<String> = get_at(v.game, &path_of(&["patches"]))
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|p| patch_parts(p).0)
                    .filter(|t| !t.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let mut r = Row::new(Kind::Inherit);
        r.path = pointer(&path_of(&key));
        r.label = "Patches".into();
        r.hint = format!(
            "Same as Every copy: {}",
            if titles.is_empty() {
                "no patches yet".to_string()
            } else {
                titles.join(", ")
            }
        );
        r.placeholder = format!("Change for {name}");
        rows.push(r);
        if game_list > 0 {
            rows.push(action(
                &key,
                &format!("Show none for {name}"),
                "none",
                false,
            ));
        }
    }
    rows
}

fn list_len(game: &Value, keys: &[&str]) -> usize {
    get_at(game, &path_of(keys))
        .and_then(Value::as_array)
        .map_or(0, Vec::len)
}

/// The format a new config file starts with, from its name; it can be changed after.
pub fn format_for(name: &str) -> &'static str {
    if name.ends_with(".reg") {
        "registry"
    } else if name.ends_with(".gdb") {
        "binary_switches"
    } else if name.ends_with(".ltx") {
        "key_value"
    } else if name.ends_with(".gas") {
        "ini_braces"
    } else {
        "ini"
    }
}

/// A new config file as the profile holds it: its format, and the place its name suggests.
pub fn new_file(name: &str) -> Value {
    let place = if name.ends_with(".reg") {
        "prefix"
    } else {
        "game_exe"
    };
    serde_json::json!({ "format": format_for(name), "locations": [format!("{place}:{name}")] })
}

/// Adds the file browsing turned up, with its format and place. False when the profile already lists it.
pub fn add_found(game: &mut Value, found: &Found) -> bool {
    let at = path_of(&["game_config", "files", &found.name]);
    if get_at(game, &at).is_some() {
        return false;
    }
    let mut file = new_file(&found.name);
    file["locations"] = serde_json::json!([found.location]);
    if let Some(format) = found.format {
        file["format"] = format.into();
    }
    set_at(game, &at, file);
    true
}

/// Why the pop-up that adds a config file couldn't: the typed name is taken, or browsing failed.
pub fn add_file_error(game: &Value, adding: &str, sniffed: Option<&Found>) -> String {
    let name = adding.trim();
    if let Some(failed) = sniffed.filter(|f| f.name.is_empty()) {
        failed.note.clone()
    } else if !name.is_empty() && get_at(game, &path_of(&["game_config", "files", name])).is_some()
    {
        format!("{name} is already in this profile.")
    } else {
        String::new()
    }
}

/// Where a config file can be looked for, from the schema's pattern.
fn location_bases(schema: &Value) -> Vec<String> {
    let mut out: Vec<String> = schema
        .pointer("/$defs/config_file/properties/locations/items/anyOf/0/pattern")
        .and_then(Value::as_str)
        .and_then(|p| p.strip_prefix("^("))
        .and_then(|p| p.split("):").next())
        .map(|g| g.split('|').map(String::from).collect())
        .unwrap_or_default();
    if out.is_empty() {
        out = ["game_exe", "game_root", "prefix_documents"]
            .map(String::from)
            .to_vec();
    }
    out.push("prefix".into());
    out
}

/// A place as "base:path", in its two halves.
/// Audio and Optional need a config file to edit, so they stay shut until there is one (or a setting already there).
pub fn game_sub_locked(game: &Value, sub: &str) -> bool {
    let n = |k: &str| match game.pointer(&format!("/game_config/{k}")) {
        Some(Value::Object(o)) => o.len(),
        Some(Value::Array(a)) => a.len(),
        _ => 0,
    };
    let key = match sub {
        "audio" => "audio_settings",
        "optional" => "optional_settings",
        _ => return false,
    };
    n("files") == 0 && n(key) == 0
}

/// The page Game settings opens on: Audio when there is something to edit there.
pub fn game_sub_start(game: &Value) -> &'static str {
    let n = |k: &str| match game.pointer(&format!("/game_config/{k}")) {
        Some(Value::Object(o)) => o.len(),
        Some(Value::Array(a)) => a.len(),
        _ => 0,
    };
    if n("files") > 0 || n("audio_settings") > 0 {
        "audio"
    } else {
        "files"
    }
}

pub fn place_parts(item: &str) -> (&str, &str) {
    item.split_once(':').unwrap_or(("", item))
}

/// How many settings change a config file.
fn files_in_use(game: &Value, file: &str) -> usize {
    ["audio_settings", "optional_settings"]
        .iter()
        .filter_map(|k| get_at(game, &path_of(&["game_config", k])).and_then(Value::as_array))
        .flatten()
        .filter(|s| {
            s.pointer("/changes")
                .and_then(Value::as_object)
                .is_some_and(|c| c.contains_key(file))
        })
        .count()
}

/// Renames a config file in the list and in every setting that changes it. False when the name is empty, taken or
/// unchanged, so the box goes back to the old name.
pub fn rename_file(game: &mut Value, from: &str, to: &str) -> bool {
    let to = to.trim();
    let rekey = |m: &Map<String, Value>| -> Map<String, Value> {
        m.iter()
            .map(|(k, v)| {
                (
                    if k == from { to.to_string() } else { k.clone() },
                    v.clone(),
                )
            })
            .collect()
    };
    let taken = get_at(game, &path_of(&["game_config", "files", to])).is_some();
    if to.is_empty() || to == from || taken {
        return false;
    }
    if let Some(Value::Object(files)) = game.pointer_mut("/game_config/files") {
        *files = rekey(files);
    }
    for k in ["audio_settings", "optional_settings"] {
        if let Some(Value::Array(list)) = game.pointer_mut(&format!("/game_config/{k}")) {
            for s in list {
                if let Some(Value::Object(c)) = s.get_mut("changes") {
                    if c.contains_key(from) {
                        *c = rekey(c);
                    }
                }
            }
        }
    }
    true
}

/// The Game settings tab. The config files page is here; the two settings pages are still to come.
pub fn game_rows(v: &View) -> Vec<Row> {
    let at = |k: &str| path_of(&["game_config", k]);
    let count = |k: &str| match get_at(v.game, &at(k)) {
        Some(Value::Object(o)) => o.len(),
        Some(Value::Array(a)) => a.len(),
        _ => 0,
    };
    let mut tabs = Row::new(Kind::Tabs);
    tabs.path = "/game".into();
    tabs.options = [
        ("files", "Config files", "files"),
        ("audio", "Audio settings", "audio_settings"),
        ("optional", "Optional settings", "optional_settings"),
    ]
    .iter()
    .map(|(id, title, key)| {
        let key_ptr = pointer(&at(key));
        let n = count(key);
        Opt {
            id: (*id).into(),
            title: (*title).into(),
            help: if n > 0 { n.to_string() } else { String::new() },
            on: *id == v.gsub,
            icon: -1,
            dot: if game_sub_locked(v.game, id) {
                3
            } else if v
                .errors
                .keys()
                .any(|e| e == &key_ptr || e.starts_with(&format!("{key_ptr}/")))
            {
                2
            } else if differs(v.game, v.saved, &at(key)) {
                1
            } else {
                0
            },
        }
    })
    .collect();
    let mut rows = vec![tabs];
    if v.gsub != "files" {
        let kind = if v.gsub == "audio" {
            "audio_settings"
        } else {
            "optional_settings"
        };
        rows.extend(settings_rows(v, kind));
        return rows;
    }
    let files: Vec<String> = match get_at(v.game, &at("files")) {
        Some(Value::Object(o)) => o.keys().cloned().collect(),
        _ => vec![],
    };
    if files.is_empty() {
        rows.push(note("No config files yet."));
    }
    let opts = enum_opts(v.schema, "/$defs/config_file/properties/format");
    let bases = location_bases(v.schema);
    // The files are listed at the left and the one picked is shown at the right, as the audio settings are.
    let shown = files
        .iter()
        .find(|f| f.as_str() == v.gfile)
        .or_else(|| files.first())
        .cloned();
    let mut card = heading("", "");
    card.boxed = shown.is_some();
    rows.push(card);
    for name in &files {
        let mut item = Row::new(Kind::ListItem);
        item.path = pointer(&path_of(&["game_config", "files", name]));
        item.label = name.clone();
        item.hint = get_at(v.game, &path_of(&["game_config", "files", name, "format"]))
            .and_then(Value::as_str)
            .unwrap_or("")
            .into();
        item.value = if shown.as_deref() == Some(name.as_str()) {
            "on".into()
        } else {
            String::new()
        };
        item.cols = 3;
        rows.push(item);
    }
    let mut adding = Row::new(Kind::AddFile);
    adding.path = "/adding".into();
    adding.cols = 3;
    rows.push(adding);
    for name in files
        .iter()
        .filter(|f| shown.as_deref() == Some(f.as_str()))
    {
        let base = ["game_config", "files", name.as_str()];
        let field = |k: &str| path_of(&[base[0], base[1], base[2], k]);
        let ptr = pointer(&path_of(&base));
        let used = files_in_use(v.game, name);
        let mut head = Row::new(Kind::FileHead);
        head.path = ptr.clone();
        head.value = name.clone();
        head.label = if v.confirm && v.confirm_path == ptr {
            if used > 0 {
                format!("Click again to remove ({used} used)")
            } else {
                "Click again to remove".into()
            }
        } else {
            "Remove".into()
        };
        rows.push(head);
        // The drop-down names each format by its id; its sentence goes under it.
        let names: Vec<_> = opts
            .iter()
            .map(|(id, _, _)| (id.clone(), id.clone(), String::new()))
            .collect();
        let mut format = v.choice(&[base[0], base[1], base[2], "format"], "Format", &names);
        format.kind = Kind::Dropdown;
        format.help = String::new();
        let format_path = format.path.clone();
        rows.push(format);
        let chosen = text_at(v.game, &[base[0], base[1], base[2], "format"]);
        let example = |id: &str| {
            v.schema
                .pointer(&format!(
                    "/$defs/config_file/properties/format/x-examples/{id}"
                ))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        let mut sample = Row::new(Kind::Sample);
        sample.path = format_path.clone();
        sample.label = opts
            .iter()
            .find(|o| o.0 == chosen)
            .map(|o| o.1.clone())
            .unwrap_or_default();
        sample.value = example(&chosen);
        // The user's own lines stand in for the sample while the format is the one they showed.
        if let Some(found) = v.sniffed.filter(|f| f.name == *name) {
            sample.placeholder = found.note.clone();
            if found.format == Some(chosen.as_str()) && !found.lines.is_empty() {
                sample.hint = "These lines from your file matched:".into();
                sample.value = found.lines.join("\n");
            }
        }
        rows.push(sample);
        let compare = format!("{ptr}/compare");
        let comparing = fold_open(v.revealed, &compare, false);
        let mut fold = Row::new(Kind::Fold);
        fold.path = compare;
        fold.label = "Compare formats".into();
        fold.value = if comparing {
            "open".into()
        } else {
            String::new()
        };
        rows.push(fold);
        if comparing {
            let mut all = Row::new(Kind::Formats);
            all.path = format_path;
            all.options = opts
                .iter()
                .map(|(id, _, _)| Opt {
                    id: id.clone(),
                    title: id.clone(),
                    help: example(id),
                    on: *id == chosen,
                    icon: -1,
                    dot: 0,
                })
                .collect();
            rows.push(all);
        }
        let registry = get_at(v.game, &field("format")) == Some(&Value::String("registry".into()));
        let mut label = Row::new(Kind::Label);
        label.label = "Where to look".into();
        label.help = describe(v.schema, &[base[0], base[1], base[2], "locations"]);
        label.required = is_required(v.schema, &[base[0], base[1], base[2], "locations"]);
        label.hint = if registry {
            "A registry file is always in the game's prefix."
        } else {
            "Tried in order. The first one found is used."
        }
        .into();
        rows.push(label);
        let list = field("locations");
        let places = get_at(v.game, &list)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for (i, p) in places.iter().enumerate() {
            let at = {
                let mut x = list.clone();
                x.push(i.to_string());
                x
            };
            let (b, rest) = place_parts(p.as_str().unwrap_or(""));
            let mut r = Row::new(Kind::Place);
            r.path = pointer(&at);
            r.value = b.into();
            r.value2 = rest.into();
            r.options = bases
                .iter()
                .map(|x| Opt {
                    id: x.clone(),
                    title: x.clone(),
                    help: String::new(),
                    on: x == b,
                    icon: -1,
                    dot: 0,
                })
                .collect();
            r.error = error_for(v.errors, &r.path);
            r.edited = differs(v.game, v.saved, &at);
            r.index = i as i32;
            r.last = i + 1 == places.len();
            rows.push(r);
        }
        let mut add = Row::new(Kind::Add);
        add.path = pointer(&list);
        add.label = "+ Add a place to look".into();
        rows.push(add);
        let keys = ["if_missing", "all_locations", "crash_marker"];
        let more = format!("{ptr}/more");
        let set = keys.iter().any(|k| {
            get_at(v.game, &field(k)).is_some_and(|x| !is_empty(x) && x != &Value::Bool(false))
        });
        let open = fold_open(v.revealed, &more, set);
        let mut fold = Row::new(Kind::Fold);
        fold.path = more;
        fold.label = if set {
            "More options (some in use)"
        } else {
            "More options"
        }
        .into();
        fold.value = if open { "open".into() } else { String::new() };
        rows.push(fold);
        if open {
            let mut missing = v.choice(
                &[base[0], base[1], base[2], "if_missing"],
                "If the file isn't there",
                &enum_opts(v.schema, "/$defs/config_file/properties/if_missing"),
            );
            missing.kind = Kind::Dropdown;
            rows.push(missing);
            let second = places.len() > 1;
            let every = get_at(v.game, &field("all_locations")) == Some(&Value::Bool(true));
            let mut all = v.text(
                Kind::Switch,
                &[base[0], base[1], base[2], "all_locations"],
                "Change every copy found",
                if second {
                    "Not just the first."
                } else {
                    "Needs a second place above."
                },
            );
            all.value = if every { "true".into() } else { String::new() };
            if !second && !every {
                all.placeholder = "disabled".into();
            }
            all.edited = differs(v.game, v.saved, &field("all_locations"));
            rows.push(all);
            let mut marker = v.text(
                Kind::Text,
                &[base[0], base[1], base[2], "crash_marker"],
                "File left by a crash",
                "The install removes it before editing the config file.",
            );
            marker.max = 0;
            rows.push(marker);
        }
    }
    rows
}

/// The Audio or Optional page: the settings listed at the left, the one picked shown at the right.
fn settings_rows(v: &View, kind: &str) -> Vec<Row> {
    let audio = kind == "audio_settings";
    let list = path_of(&["game_config", kind]);
    let items = get_at(v.game, &list)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let add = || {
        let mut a = Row::new(Kind::Action);
        a.path = "/sadd".into();
        a.value = "add".into();
        a.label = "Add a setting".into();
        a
    };
    if items.is_empty() {
        return vec![
            note(if audio {
                "No audio settings yet. These turn on EAX and 3D sound for the user."
            } else {
                "No optional settings yet. These are extras the user can pick, such as sharper textures."
            }),
            add(),
        ];
    }
    let shown = v.gpick.min(items.len() - 1);
    let stores = get_at(v.game, &path_of(&["stores"]))
        .and_then(Value::as_object)
        .map_or(0, |o| o.len());
    let at = |i: usize, k: &str| {
        let mut p = list.clone();
        p.push(i.to_string());
        p.push(k.to_string());
        p
    };
    let mut rows = vec![heading("", "")];
    for (i, s) in items.iter().enumerate() {
        let mut r = Row::new(Kind::SettingItem);
        let mut ptr = list.clone();
        ptr.push(i.to_string());
        r.path = pointer(&ptr);
        let title = s.get("title").and_then(Value::as_str).unwrap_or("");
        r.label = if title.is_empty() {
            "New setting".into()
        } else {
            title.to_string()
        };
        let mut when: Vec<String> = s
            .pointer("/only_if/stores")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(|x| enum_label(v.schema, ONLY_IF_STORES, x))
                    .collect()
            })
            .unwrap_or_default();
        when.extend(
            ed_settings::speakers_of(s)
                .iter()
                .map(|x| enum_label(v.schema, SPEAKER, x)),
        );
        r.hint = if when.is_empty() {
            "Always offered".into()
        } else {
            format!("Only for {}", when.join(", "))
        };
        r.value = if i == shown {
            "on".into()
        } else {
            String::new()
        };
        r.last = s.get("verified") == Some(&Value::Bool(true));
        r.edited = differs(v.game, v.saved, &ptr);
        let key = pointer(&ptr);
        if v.errors
            .keys()
            .any(|e| *e == key || e.starts_with(&format!("{key}/")))
        {
            r.error = "problem".into();
        }
        r.index = i as i32;
        r.cols = 3;
        rows.push(r);
    }
    let mut a = add();
    a.cols = 3;
    rows.push(a);

    let s = &items[shown];
    let mut ptr = list.clone();
    ptr.push(shown.to_string());
    let ptr_s = pointer(&ptr);
    let verified = s.get("verified") == Some(&Value::Bool(true));
    let mut bar = Row::new(Kind::SettingBar);
    bar.path = ptr_s.clone();
    bar.value = if verified { "on".into() } else { String::new() };
    bar.label = if verified {
        "Verified in the game"
    } else {
        "Not verified yet"
    }
    .into();
    bar.hint = if verified {
        "Changing what it edits unticks this."
    } else {
        "Until you tick this, only users who ask for unverified settings see it."
    }
    .into();
    bar.placeholder = if audio {
        "Move to Optional"
    } else {
        "Move to Audio"
    }
    .into();
    bar.value2 = "Delete".into();
    bar.index = shown as i32;
    bar.last = shown + 1 == items.len();
    bar.edited = differs(v.game, v.saved, &ptr);
    rows.push(bar);
    if v.revealed.contains(&format!("{ptr_s}/cleared")) {
        rows.push(note(
            "Marked not verified because you changed what it edits.",
        ));
    }

    let block = |title: &str| {
        let mut b = Row::new(Kind::BlockHead);
        b.label = title.into();
        b
    };
    rows.push(block("What the user reads"));
    let text = |kind: Kind, k: &str, label: &str, hint: &str, max: i32| {
        let p = at(shown, k);
        let keys: Vec<&str> = p.iter().map(String::as_str).collect();
        let mut r = v.text(kind, &keys, label, hint);
        r.max = max;
        r
    };
    rows.push(text(
        Kind::Text,
        "title",
        "Title",
        "Starts with Enable, Fix, Remove or Raise.",
        60,
    ));
    rows.push(text(
        Kind::Long,
        "reason",
        "Reason",
        "One or two short sentences.",
        300,
    ));
    let follow = at(shown, "follow_up");
    let follow_keys: Vec<&str> = follow.iter().map(String::as_str).collect();
    if v.keeps(&follow_keys) {
        rows.push(text(
            Kind::Long,
            "follow_up",
            "After installing",
            "Shown in the final summary.",
            300,
        ));
    } else {
        rows.push(v.reveal(&follow_keys, "Add something to do after installing"));
    }

    rows.push(block("When it's offered"));
    let only_if = at(shown, "only_if");
    let sometimes = s.get("only_if").is_some() || v.revealed.contains(&format!("{ptr_s}/only_if"));
    let mut when = Row::new(Kind::Choice);
    when.path = pointer(&only_if);
    when.cols = 2;
    when.edited = differs(v.game, v.saved, &only_if);
    when.options = [
        ("s-always", "Always", "Every user gets it.", !sometimes),
        (
            "s-sometimes",
            "Only sometimes",
            "Depends on the speakers or the store.",
            sometimes,
        ),
    ]
    .iter()
    .map(|(id, title, help, on)| Opt {
        id: (*id).into(),
        title: (*title).into(),
        help: (*help).into(),
        on: *on,
        icon: -1,
        dot: 0,
    })
    .collect();
    rows.push(when);
    if sometimes {
        let chips = |k: &str, label: &str, all: Vec<(String, String)>, on: Vec<String>| {
            let mut q = only_if.clone();
            q.push(k.to_string());
            let mut r = Row::new(Kind::Chips);
            r.path = pointer(&q);
            r.label = label.into();
            r.edited = differs(v.game, v.saved, &q);
            r.error = error_for(v.errors, &r.path);
            r.options = all
                .into_iter()
                .map(|(id, title)| Opt {
                    on: on.contains(&id),
                    id,
                    title,
                    help: String::new(),
                    icon: -1,
                    dot: 0,
                })
                .collect();
            r
        };
        rows.push(chips(
            "speakers",
            "Speakers the user picked",
            enum_opts(v.schema, SPEAKER)
                .into_iter()
                .map(|(id, title, _)| (id, title))
                .collect(),
            ed_settings::speakers_of(s),
        ));
        let on_stores: Vec<String> = s
            .pointer("/only_if/stores")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();
        if stores > 1 || !on_stores.is_empty() {
            rows.push(chips(
                "stores",
                "Store the copy came from",
                enum_opts(v.schema, ONLY_IF_STORES)
                    .into_iter()
                    .map(|(id, title, _)| (id, title))
                    .collect(),
                on_stores,
            ));
        }
    }

    rows.push(block("What it edits"));
    rows.extend(changes_rows(v));
    rows
}

/// What a setting edits: its files, each with the sections and keys it sets, then the box for another file.
fn changes_rows(v: &View) -> Vec<Row> {
    let files: Vec<String> = match get_at(v.game, &path_of(&["game_config", "files"])) {
        Some(Value::Object(o)) => o.keys().cloned().collect(),
        _ => vec![],
    };
    let format_of = |f: &str| text_at(v.game, &["game_config", "files", f, "format"]);
    let mut rows = vec![];
    if files.is_empty() && v.crows.is_empty() {
        rows.push(note("Add a config file first."));
        return rows;
    }
    if v.crows.is_empty() {
        rows.push(note("No changes yet."));
    }
    let groups = ed_settings::groups(v.crows);
    for (gi, g) in groups.iter().enumerate() {
        let format = format_of(&g.file);
        let sectioned = ed_settings::is_sectioned(&format);
        if gi == 0 || groups[gi - 1].file != g.file {
            let mut head = Row::new(Kind::Label);
            head.label = g.file.clone();
            head.hint = format.clone();
            rows.push(head);
        }
        let mut r = Row::new(Kind::KvGroup);
        r.path = format!("/cgrp/{gi}");
        r.value = g.section.clone();
        r.hint = if !sectioned {
            ""
        } else if format == "registry" {
            "Registry key"
        } else {
            "Section"
        }
        .into();
        r.options = g
            .rows
            .iter()
            .map(|&i| {
                let c = &v.crows[i];
                Opt {
                    id: i.to_string(),
                    title: c.key.clone(),
                    help: match &c.val {
                        ed_settings::Val::Text(t) => t.clone(),
                        _ => String::new(),
                    },
                    on: false,
                    icon: c.val.index(),
                    dot: 0,
                }
            })
            .collect();
        rows.push(r);
        if sectioned && groups.get(gi + 1).is_none_or(|n| n.file != g.file) {
            let mut add = Row::new(Kind::Reveal);
            add.path = format!("/csec/{}", g.file);
            add.label = "+ Add a section".into();
            rows.push(add);
        }
    }
    let unused: Vec<&String> = files
        .iter()
        .filter(|f| !v.crows.iter().any(|r| &r.file == *f))
        .collect();
    if !unused.is_empty() {
        let mut pick = Row::new(Kind::Dropdown);
        pick.path = "/cadd".into();
        pick.options = std::iter::once(("".to_string(), "+ Change another file…".to_string()))
            .chain(unused.iter().map(|f| ((*f).clone(), (*f).clone())))
            .map(|(id, title)| Opt {
                id,
                title,
                help: String::new(),
                on: false,
                icon: -1,
                dot: 0,
            })
            .collect();
        rows.push(pick);
    }
    rows
}

/// A unified diff as lines to draw: 4 where a group of changes starts ("Line 90"), 1 added, 2 removed, 3 unchanged,
/// each without its marker. The file headers are left out; the dialog names the file itself.
pub fn diff_lines(diff: &str) -> Vec<(i32, String)> {
    diff.lines()
        .filter(|l| !l.is_empty() && !l.starts_with("---") && !l.starts_with("+++"))
        .map(|l| {
            if l.starts_with("@@") {
                // "@@ -1,6 +90,5 @@": the new file's first line is the number after the plus.
                let first = l
                    .split('+')
                    .nth(1)
                    .and_then(|r| r.split([',', ' ']).next())
                    .unwrap_or("1");
                (4, format!("Line {first}"))
            } else if let Some(t) = l.strip_prefix('+') {
                (1, t.to_string())
            } else if let Some(t) = l.strip_prefix('-') {
                (2, t.to_string())
            } else {
                (3, l.chars().skip(1).collect())
            }
        })
        .collect()
}

/// The number beside a tab's name: how much the profile holds there.
pub fn tab_count(game: &Value, section: Section) -> usize {
    let len = |p: &str| {
        game.pointer(p)
            .and_then(Value::as_array)
            .map_or(0, Vec::len)
    };
    let tweaks: Vec<&str> = game
        .pointer("/install/tweaks")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let limits = tweaks
        .iter()
        .filter(|t| **t == "expand_audio_limits")
        .count();
    match section {
        Section::Stores => game
            .get("stores")
            .and_then(Value::as_object)
            .map_or(0, |o| o.len()),
        Section::Patches => {
            len("/patches")
                + game
                    .get("stores")
                    .and_then(Value::as_object)
                    .map_or(0, |o| {
                        o.values()
                            .filter(|s| {
                                s.get("patches")
                                    .and_then(Value::as_array)
                                    .is_some_and(|a| !a.is_empty())
                            })
                            .count()
                    })
        }
        Section::Compat => tweaks.len() - limits + len("/install/dll_overrides"),
        Section::Openal => {
            limits
                + [
                    ("reverb", "boost"),
                    ("general", "sources"),
                    ("general", "frequency"),
                    ("general", "default-reverb"),
                    ("general", "resampler"),
                ]
                .iter()
                .filter(|(g, k)| {
                    game.pointer(&format!("/install/alsoft_ini/{g}/{k}"))
                        .is_some_and(|v| !is_empty(v) && *v != Value::Bool(false))
                })
                .count()
        }
        Section::Game => len("/game_config/audio_settings") + len("/game_config/optional_settings"),
        _ => 0,
    }
}

/// The tweaks in the order the schema lists them, so a tick keeps the file's order.
pub const TWEAK_ORDER: [&str; 5] = [
    "eax_unified",
    "expand_audio_limits",
    "com_registry_routing",
    "limit_cpu_threads",
    "directmusic",
];

fn ticked(game: &Value) -> Vec<String> {
    list_of(game, &["install", "tweaks"])
}

/// False only when the game, and every store that says otherwise, is OpenAL. An unset API doesn't rule it out.
fn uses_direct_sound(game: &Value) -> bool {
    text_at(game, &["eax", "api"]) != "openal"
        || ["steam", "gog", "non_store"]
            .iter()
            .any(|s| text_at(game, &["stores", s, "api"]) == "directsound3d")
}

fn tweak_row(v: &View, name: &str) -> Row {
    let (title, help) = enum_opts(v.schema, "/properties/install/properties/tweaks/items")
        .into_iter()
        .find(|o| o.0 == name)
        .map_or_else(|| (name.to_string(), String::new()), |o| (o.1, o.2));
    let on = ticked(v.game).iter().any(|t| t == name);
    let ds_only = name == "eax_unified" || name == "com_registry_routing";
    let useless = ds_only && !uses_direct_sound(v.game);
    let mut r = Row::new(Kind::Tick);
    r.path = pointer(&path_of(&["install", "tweaks", name]));
    r.label = title;
    r.hint = if useless {
        "Only for DirectSound3D games.".into()
    } else {
        help
    };
    r.value = if on { "true".into() } else { String::new() };
    // A tick that's already there can still be taken off.
    if useless && !on {
        r.placeholder = "disabled".into();
    }
    r.edited = tweak_differs(v.game, v.saved, name);
    r
}

fn tweak_differs(game: &Value, saved: &Value, name: &str) -> bool {
    ticked(game).iter().any(|t| t == name) != ticked(saved).iter().any(|t| t == name)
}

/// The Compatibility tab: extra Windows components, and workarounds.
pub fn compat_rows(v: &View) -> Vec<Row> {
    let mut rows = vec![heading(
        "Windows components",
        "Extra Windows components added for the game.",
    )];
    rows.push(tweak_row(v, "eax_unified"));
    rows.push(tweak_row(v, "directmusic"));
    rows.push(heading(
        "Workarounds",
        "For games that ignore the new files, or crash.",
    ));
    rows.push(tweak_row(v, "com_registry_routing"));
    rows.push(tweak_row(v, "limit_cpu_threads"));
    rows.extend(list_rows(
        v,
        &["install", "dll_overrides"],
        "DLLs to load from the game folder",
        "Add a DLL the game ships with that Wine would otherwise replace with its own copy. Leave off .dll, e.g. winmm.",
        "winmm",
        "Add",
        ListKind::Plain,
    ));
    // Its own untitled section, so the note spans the page under a divider.
    rows.push(heading("", ""));
    rows.push(note(
        "Ticked ones are offered to the user with Yes already chosen.",
    ));
    rows
}

/// What alsoft.ini keys take.
fn alsoft_choices(key: &str) -> &'static [&'static str] {
    match key {
        "boost" => &["0", "3", "6", "9", "12"],
        "sources" => &["256", "512", "1024"],
        "frequency" => &["22050", "44100", "48000", "96000"],
        "resampler" => &[
            "point",
            "linear",
            "spline",
            "gaussian",
            "bsinc12",
            "fast_bsinc12",
            "bsinc24",
            "fast_bsinc24",
        ],
        _ => &[
            "Generic",
            "PaddedCell",
            "Room",
            "Bathroom",
            "Livingroom",
            "Stoneroom",
            "Auditorium",
            "ConcertHall",
            "Cave",
            "Arena",
            "Hangar",
            "CarpetedHallway",
            "Hallway",
            "StoneCorridor",
            "Alley",
            "Forest",
            "City",
            "Mountains",
            "Quarry",
            "Plain",
            "ParkingLot",
            "SewerPipe",
            "Underwater",
            "Drugged",
            "Dizzy",
            "Psychotic",
        ],
    }
}

/// The OpenAL Soft tab: the audio limit tweak, and the alsoft.ini values to offer.
pub fn openal_rows(v: &View, cleared: bool) -> Vec<Row> {
    let mut rows = vec![heading(
        "Audio limits",
        "For games that drop sounds in busy scenes.",
    )];
    rows.push(tweak_row(v, "expand_audio_limits"));
    rows.push(heading(
        "alsoft.ini changes",
        "Leave each row on Default unless this game needs a change.",
    ));
    let mut any = false;
    for (group, key, title, help) in [
        (
            "reverb",
            "boost",
            "Reverb boost",
            "Louder or quieter reverb, in decibels.",
        ),
        (
            "general",
            "sources",
            "Sounds at once",
            "Raise it if sounds cut out in busy scenes.",
        ),
        (
            "general",
            "frequency",
            "Sample rate",
            "Set it if the game sounds too high or too low.",
        ),
        (
            "general",
            "default-reverb",
            "Default reverb",
            "Used where the game doesn't pick one.",
        ),
        (
            "general",
            "resampler",
            "Resampler",
            "Better ones sound cleaner and use more of the processor.",
        ),
    ] {
        let keys = ["install", "alsoft_ini", group, key];
        let current = text_at(v.game, &keys);
        any |= !current.is_empty();
        let known = alsoft_choices(key);
        let mut r = text_row(
            v.game,
            v.saved,
            v.schema,
            v.errors,
            Kind::Dropdown,
            &keys,
            title,
            help,
            "",
        );
        // Label and hint on the left, the drop-down on the right.
        r.cols = 2;
        // A value that isn't one of the known choices stays selectable, so opening a profile never changes it.
        let mut opts = vec![("", "Default")];
        opts.extend(known.iter().map(|k| (*k, *k)));
        if !current.is_empty() && !known.contains(&current.as_str()) {
            opts.push((current.as_str(), current.as_str()));
        }
        r.options = opts
            .iter()
            .map(|(id, t)| Opt {
                id: (*id).into(),
                title: (*t).into(),
                help: String::new(),
                on: current == *id,
                icon: -1,
                dot: 0,
            })
            .collect();
        rows.push(r);
    }
    let keys = ["install", "alsoft_verified"];
    let mut checked = v.text(
        Kind::Switch,
        &keys,
        "Verified in the game",
        if any {
            "Only users who ask for unverified settings get unverified values."
        } else {
            "Change a value above first."
        },
    );
    let on = get_at(v.game, &path_of(&keys)) == Some(&Value::Bool(true));
    checked.value = if any && on {
        "true".into()
    } else {
        String::new()
    };
    if !any {
        checked.placeholder = "disabled".into();
    }
    checked.edited = differs(v.game, v.saved, &path_of(&keys));
    // cols 3 puts the row under the section's description, not among its fields.
    checked.cols = 3;
    rows.push(checked);
    if cleared {
        let mut n = note("Marked not verified because you changed the alsoft.ini values.");
        n.cols = 3;
        rows.push(n);
    }
    rows
}

/// How many fields differ from the last save: a block that was added or removed is one change,
/// and a tweak ticked on one tab counts on its own.
pub fn unsaved_count(game: &Value, saved: &Value) -> usize {
    let keys = |a: Option<&Value>, b: Option<&Value>| -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for v in [a, b].into_iter().flatten() {
            for k in v.as_object().into_iter().flat_map(|m| m.keys()) {
                if !out.contains(k) {
                    out.push(k.clone());
                }
            }
        }
        out
    };
    let mut n = 0;
    let d = |path: Vec<String>| usize::from(differs(game, saved, &path));
    for k in keys(Some(game), Some(saved)) {
        if !matches!(
            k.as_str(),
            "$schema" | "stores" | "eax" | "install" | "game_config"
        ) {
            n += d(vec![k]);
        }
    }
    for k in keys(game.get("eax"), saved.get("eax")) {
        n += d(path_of(&["eax", &k]));
    }
    let mut blocks: Vec<Vec<String>> = vec![];
    for k in keys(game.get("stores"), saved.get("stores")) {
        blocks.push(path_of(&["stores", &k]));
    }
    for k in keys(
        game.pointer("/game_config/files"),
        saved.pointer("/game_config/files"),
    ) {
        blocks.push(path_of(&["game_config", "files", &k]));
    }
    let len = |v: &Value, list: &str| {
        v.pointer(&format!("/game_config/{list}"))
            .and_then(Value::as_array)
            .map_or(0, Vec::len)
    };
    let mut lists_shorter = 0;
    for list in ["audio_settings", "optional_settings"] {
        for i in 0..len(game, list) {
            blocks.push(path_of(&["game_config", list, &i.to_string()]));
        }
        if len(saved, list) > len(game, list) {
            lists_shorter += 1;
        }
    }
    for path in blocks {
        match (get_at(game, &path), get_at(saved, &path)) {
            (Some(a), Some(b)) => {
                for k in keys(Some(a), Some(b)) {
                    let mut p = path.clone();
                    p.push(k);
                    n += d(p);
                }
            }
            (a, b) if a != b => n += 1,
            _ => {}
        }
    }
    let mut tweaks: Vec<String> = vec![];
    for v in [game, saved] {
        for t in ticked(v) {
            if !tweaks.contains(&t) {
                tweaks.push(t);
            }
        }
    }
    n += tweaks
        .iter()
        .filter(|t| tweak_differs(game, saved, t))
        .count();
    for g in keys(
        game.pointer("/install/alsoft_ini"),
        saved.pointer("/install/alsoft_ini"),
    ) {
        for k in keys(
            game.pointer(&format!("/install/alsoft_ini/{g}")),
            saved.pointer(&format!("/install/alsoft_ini/{g}")),
        ) {
            n += d(path_of(&["install", "alsoft_ini", &g, &k]));
        }
    }
    n += d(path_of(&["install", "alsoft_verified"]));
    n + lists_shorter
}

/// The tabs that hold what has changed since the last save. One list of tweaks is ticked on two tabs, and a store's
/// patches live on a third, so each piece is compared on its own.
pub fn changed_sections(game: &Value, saved: &Value) -> Vec<Section> {
    let mut out = vec![];
    let mut mark = |s: Section| {
        if !out.contains(&s) {
            out.push(s);
        }
    };
    let keys: HashSet<&String> = [game, saved]
        .iter()
        .filter_map(|v| v.as_object())
        .flat_map(|m| m.keys())
        .collect();
    for k in keys {
        if matches!(k.as_str(), "install" | "stores" | "patches") {
            continue;
        }
        let path = vec![k.clone()];
        if differs(game, saved, &path) {
            mark(section_of(&path));
        }
    }
    if differs(game, saved, &path_of(&["patches"])) {
        mark(Section::Patches);
    }
    let without_patches = |v: &Value| {
        let mut v = v.clone();
        if let Some(Value::Object(stores)) = v.get_mut("stores") {
            for s in stores.values_mut() {
                if let Value::Object(o) = s {
                    o.remove("patches");
                }
            }
        }
        v
    };
    if differs(
        &without_patches(game),
        &without_patches(saved),
        &path_of(&["stores"]),
    ) {
        mark(Section::Stores);
    }
    for s in ["steam", "gog", "non_store"] {
        if differs(game, saved, &path_of(&["stores", s, "patches"])) {
            mark(Section::Patches);
        }
    }
    for t in TWEAK_ORDER {
        if tweak_differs(game, saved, t) {
            mark(if t == "expand_audio_limits" {
                Section::Openal
            } else {
                Section::Compat
            });
        }
    }
    if differs(game, saved, &path_of(&["install", "dll_overrides"])) {
        mark(Section::Compat);
    }
    for k in ["alsoft_ini", "alsoft_verified"] {
        if differs(game, saved, &path_of(&["install", k])) {
            mark(Section::Openal);
        }
    }
    out
}

/// Ticks or unticks one tweak, keeping the schema's order.
fn toggle_tweak(game: &mut Value, name: &str) {
    let mut next = ticked(game);
    match next.iter().position(|t| t == name) {
        Some(i) => {
            next.remove(i);
        }
        None => next.push(name.to_string()),
    }
    next.sort_by_key(|t| {
        TWEAK_ORDER
            .iter()
            .position(|o| o == t)
            .unwrap_or(usize::MAX)
    });
    set_at(
        game,
        &path_of(&["install", "tweaks"]),
        serde_json::json!(next),
    );
}

/// Puts one tweak back as it was when last saved.
pub fn revert_tweak(game: &mut Value, saved: &Value, name: &str) {
    if tweak_differs(game, saved, name) {
        toggle_tweak(game, name);
    }
}

/// A tab's rows in groups: a title and what it's for, then the fields under it.
/// Ticks, and settings drop-downs that share a list, sit closer together than fields do. `last` marks the end of a
/// run, and `index` is 0 at its start.
fn tick_runs(mut rows: Vec<Row>) -> Vec<Row> {
    let same = |a: &Row, b: &Row| a.kind == b.kind && a.cols == b.cols;
    for i in 0..rows.len() {
        let inline = rows[i].kind == Kind::Dropdown && rows[i].cols == 2;
        if rows[i].kind == Kind::Tick || inline {
            rows[i].last = rows.get(i + 1).is_none_or(|n| !same(&rows[i], n));
        }
        if inline {
            rows[i].index = if i > 0 && same(&rows[i - 1], &rows[i]) {
                1
            } else {
                0
            };
        }
    }
    rows
}

pub fn sections(rows: Vec<Row>) -> Vec<(Row, Vec<Row>)> {
    let mut out: Vec<(Row, Vec<Row>)> = vec![];
    let rows = tick_runs(rows);
    for r in rows {
        match (r.kind == Kind::Heading, out.last_mut()) {
            (false, Some((_, fields))) => fields.push(r),
            (false, None) => {
                out.push((Row::new(Kind::Heading), vec![r]));
            }
            _ => out.push((r, vec![])),
        }
    }
    out
}

/// A pick on a Choice, Chips or Switch row, or a Reveal link, as a change to the profile. Returns whether it was one
/// that shows a field (the rows then change shape).
pub fn choose(game: &mut Value, revealed: &mut HashSet<String>, path: &[String], id: &str) {
    let p = pointer(path);
    match id {
        "reveal" | "own" => {
            revealed.remove(&format!("{p}/shut"));
            revealed.insert(p);
            return;
        }
        // A fold the player closed stays closed, even with something set inside it.
        "hide" => {
            revealed.remove(&p);
            revealed.insert(format!("{p}/shut"));
            return;
        }
        // A place's base folder: the path after it stays.
        b if b.starts_with("base=") => {
            let item = get_at(game, path)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let rest = place_parts(&item).1.to_string();
            set_at(game, path, Value::String(format!("{}:{rest}", &b[5..])));
            return;
        }
        "same" => {
            revealed.remove(&p);
            remove_at(game, path);
            return;
        }
        "none" => {
            // An empty list is an answer: this store shows no patches at all.
            if let Some((last, parents)) = path.split_last() {
                if let Some(Value::Object(o)) = parent_mut(game, parents) {
                    o.insert(last.clone(), Value::Array(vec![]));
                }
            }
            revealed.insert(p);
            return;
        }
        "add" => {
            // An empty block is a real answer (a copy with no details yet), which set_at would drop.
            if let Some((last, parents)) = path.split_last() {
                // A copy from no store is unrated until someone has tried one.
                let block = if last == "non_store" {
                    serde_json::json!({"compatibility": "unknown"})
                } else {
                    Value::Object(Map::new())
                };
                if let Some(Value::Object(o)) = parent_mut(game, parents) {
                    o.insert(last.clone(), block);
                } else if get_at(game, parents).is_none() {
                    set_at(game, parents, serde_json::json!({ last.as_str(): {} }));
                    // set_at drops an object holding only an empty one; put it back by hand.
                    if let Some(Value::Object(o)) = parent_mut(game, parents) {
                        o.insert(last.clone(), block);
                    }
                }
            }
            return;
        }
        _ => {}
    }
    let keys: Vec<&str> = path.iter().map(String::as_str).collect();
    if id == "toggle" {
        if let ["install", "tweaks", name] = keys.as_slice() {
            toggle_tweak(game, name);
        } else {
            // Any switch: on writes true, off leaves the key out.
            let on = get_at(game, path) == Some(&Value::Bool(true));
            set_at(
                game,
                path,
                if on {
                    Value::String(String::new())
                } else {
                    Value::Bool(true)
                },
            );
        }
        return;
    }
    match keys.as_slice() {
        ["eax", "versions"] => {
            let mut list = list_of(game, &["eax", "versions"]);
            match list.iter().position(|x| x == id) {
                Some(i) => {
                    list.remove(i);
                }
                None => list.push(id.to_string()),
            }
            list.sort();
            set_at(game, path, serde_json::json!(list));
        }
        _ => set_at(game, path, Value::String(id.to_string())),
    }
}

/// The General tab: the game's name and how it's found, notes for the player, and where it came from.
pub fn general_rows(
    game: &Value,
    saved: &Value,
    schema: &Value,
    errors: &HashMap<String, String>,
) -> Vec<Row> {
    let mut rows = vec![];
    rows.push(heading(
        "The game",
        "How it's listed, and how the install finds it on a user's computer.",
    ));
    let field = |kind: Kind, key: &str, label: &str, hint: &str, placeholder: &str| {
        text_row(
            game,
            saved,
            schema,
            errors,
            kind,
            &[key],
            label,
            hint,
            placeholder,
        )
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
    // These two sit side by side.
    for (key, label, hint, placeholder) in [
        (
            "released",
            "First released on Windows",
            "Earliest date in any region.",
            "YYYY-MM-DD",
        ),
        (
            "exe",
            "Program file",
            "The .exe's name with its exact capitals, without folders.",
            "Game.exe",
        ),
    ] {
        let mut r = field(Kind::Text, key, label, hint, placeholder);
        r.cols = 6;
        // The program file has a Browse button beside it.
        if key == "exe" {
            r.value2 = "browse".into();
        }
        rows.push(r);
    }
    rows.push(heading(
        "For the user",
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
        r.cols = 2;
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
            r.error =
                "Enter a web address that starts with http:// or https://, without spaces.".into();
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
    add.label = "+ Add a source".into();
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
        // So does one beside a store: it says a copy from no store has been looked at.
        assert_eq!(
            prune(&json!({"stores": {"gog": {"id": 5}, "non_store": {}}})),
            json!({"stores": {"gog": {"id": 5}, "non_store": {}}})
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
        assert!(sources[1].last && sources[1].error.starts_with("Enter a web address"));
        assert_eq!(rows.last().unwrap().kind, Kind::Add);
    }

    #[test]
    fn the_eax_tab_folds_away_empty_fields_until_asked_and_picks_toggle_values() {
        let mut game = json!({"name": "A", "compatibility": "verified", "eax": {"api": "openal"}});
        let saved = game.clone();
        let (schema, errors) = (json!({}), HashMap::new());
        let mut revealed = HashSet::new();
        let kinds = |game: &Value, revealed: &HashSet<String>| {
            eax_rows(&View {
                game,
                saved: &saved,
                schema: &schema,
                errors: &errors,
                revealed,
                store: "steam",
                pick: "game",
                confirm: false,
                confirm_path: "",
                gsub: "files",
                gfile: "",
                gpick: 0,
                crows: &[],
                sniffed: None,
            })
            .iter()
            .map(|r| r.kind)
            .collect::<Vec<_>>()
        };
        assert_eq!(
            kinds(&game, &revealed)
                .iter()
                .filter(|k| **k == Kind::Reveal)
                .count(),
            2
        );
        // Asking to see the limitation turns its link into the field.
        choose(&mut game, &mut revealed, &p(&["eax", "problem"]), "reveal");
        assert_eq!(
            kinds(&game, &revealed)
                .iter()
                .filter(|k| **k == Kind::Reveal)
                .count(),
            1
        );
        // A game that's playable always shows what sounds wrong.
        choose(&mut game, &mut revealed, &p(&["compatibility"]), "playable");
        assert_eq!(game["compatibility"], "playable");
        choose(&mut game, &mut revealed, &p(&["compatibility"]), "");
        assert!(game.get("compatibility").is_none());
        // Chips toggle, stay sorted, and an empty list leaves the key out when pruned.
        choose(&mut game, &mut revealed, &p(&["eax", "versions"]), "3.0");
        choose(&mut game, &mut revealed, &p(&["eax", "versions"]), "2.0");
        assert_eq!(game["eax"]["versions"], json!(["2.0", "3.0"]));
        choose(&mut game, &mut revealed, &p(&["eax", "versions"]), "2.0");
        choose(&mut game, &mut revealed, &p(&["eax", "versions"]), "3.0");
        assert!(game["eax"].get("versions").is_none());
        // The switch writes true, and off removes the key.
        choose(&mut game, &mut revealed, &p(&["eax", "built_in"]), "toggle");
        assert_eq!(game["eax"]["built_in"], json!(true));
        choose(&mut game, &mut revealed, &p(&["eax", "built_in"]), "toggle");
        assert!(game["eax"].get("built_in").is_none());
    }

    #[test]
    fn rows_group_under_the_heading_before_them() {
        let game = json!({"name": "A"});
        let g = sections(general_rows(&game, &game, &json!({}), &HashMap::new()));
        let titles: Vec<_> = g.iter().map(|(h, _)| h.label.as_str()).collect();
        assert_eq!(titles, ["The game", "For the user", "Where this came from"]);
        assert_eq!(g[0].1.len(), 4);
        assert_eq!(g[2].1.last().unwrap().kind, Kind::Add);
    }

    fn real_schema() -> Value {
        serde_json::from_str(include_str!("../../data/schema.json")).unwrap()
    }

    #[test]
    fn a_value_added_to_the_schema_is_offered_by_its_label_or_as_itself() {
        let schema = json!({"x": {"enum": ["a", "b", "c"], "default": "a",
            "x-labels": {"": "Unset", "b": ["Bee", "Help."]}}});
        let opt = |v: &str, l: &str, h: &str| (v.to_string(), l.to_string(), h.to_string());
        assert_eq!(
            enum_opts(&schema, "/x"),
            [
                opt("", "Unset", ""),
                opt("b", "Bee", "Help."),
                opt("c", "c", "")
            ]
        );
    }

    #[test]
    fn the_stores_tab_follows_the_store_picked_and_can_add_and_drop_one() {
        let mut game = json!({"name": "A", "compatibility": "verified", "eax": {"api": "openal"},
            "stores": {"steam": {"id": 12}}});
        let saved = game.clone();
        let (schema, errors) = (real_schema(), HashMap::new());
        let mut revealed = HashSet::new();
        let rows = |game: &Value, revealed: &HashSet<String>, store: &str| {
            stores_rows(&View {
                game,
                saved: &saved,
                schema: &schema,
                errors: &errors,
                revealed,
                store,
                pick: "game",
                confirm: false,
                confirm_path: "",
                gsub: "files",
                gfile: "",
                gpick: 0,
                crows: &[],
                sniffed: None,
            })
        };
        let steam = rows(&game, &revealed, "steam");
        assert_eq!(steam[0].kind, Kind::Tabs);
        assert_eq!(steam[0].options[1].help, "not listed");
        let id = steam.iter().find(|r| r.label == "Steam ID").unwrap();
        assert_eq!(id.value, "12");
        // Both overrides start as "same as the EAX tab" and open when asked.
        let inherit: Vec<_> = steam.iter().filter(|r| r.kind == Kind::Inherit).collect();
        assert_eq!(inherit.len(), 2);
        assert_eq!(inherit[0].hint, "Same as the EAX tab: OpenAL");
        choose(
            &mut game,
            &mut revealed,
            &p(&["stores", "steam", "api"]),
            "own",
        );
        assert!(rows(&game, &revealed, "steam")
            .iter()
            .any(|r| r.kind == Kind::Choice));
        choose(
            &mut game,
            &mut revealed,
            &p(&["stores", "steam", "api"]),
            "same",
        );
        assert_eq!(
            rows(&game, &revealed, "steam")
                .iter()
                .filter(|r| r.kind == Kind::Inherit)
                .count(),
            2
        );
        // A store nobody listed offers to add it, and the empty block survives.
        let gog = rows(&game, &revealed, "gog");
        assert_eq!(gog.last().unwrap().value, "add");
        choose(&mut game, &mut revealed, &p(&["stores", "gog"]), "add");
        assert_eq!(game["stores"]["gog"], json!({}));
        assert_eq!(prune(&game)["stores"]["gog"], Value::Null);
        // A copy from no store starts unrated, and the page can say so.
        choose(
            &mut game,
            &mut revealed,
            &p(&["stores", "non_store"]),
            "add",
        );
        assert_eq!(
            game["stores"]["non_store"],
            json!({"compatibility": "unknown"})
        );
        assert!(
            rows(&game, &revealed, "non_store")
                .iter()
                .any(|r| r.kind == Kind::Choice
                    && r.options.iter().any(|o| o.id == "unknown" && o.on))
        );
        // A store's ID is a number once it reads as one.
        assert_eq!(typed(&p(&["stores", "steam", "id"]), " 77 "), json!(77));
        assert_eq!(typed(&p(&["stores", "steam", "id"]), "x7"), json!("x7"));
        assert_eq!(typed(&p(&["name"]), "77"), json!("77"));
    }

    #[test]
    fn an_empty_patch_list_says_so_before_the_add_link() {
        let game = json!({"name": "A", "patches": []});
        let (schema, errors, revealed) = (json!({}), HashMap::new(), HashSet::new());
        let rows = patches_rows(&View {
            game: &game,
            saved: &game,
            schema: &schema,
            errors: &errors,
            revealed: &revealed,
            store: "steam",
            pick: "game",
            confirm: false,
            confirm_path: "",
            gsub: "files",
            gfile: "",
            gpick: 0,
            crows: &[],
            sniffed: None,
        });
        let kinds: Vec<Kind> = rows.iter().map(|r| r.kind).collect();
        assert_eq!(kinds, [Kind::Heading, Kind::Note, Kind::Add]);
    }

    #[test]
    fn the_patches_tab_lists_a_games_patches_and_lets_a_store_replace_them() {
        let mut game = json!({"name": "A", "patches": [{"title": "Fix", "url": "https://x.y"}],
            "stores": {"steam": {"id": 1}}});
        let saved = game.clone();
        let (schema, errors) = (json!({}), HashMap::new());
        let mut revealed = HashSet::new();
        let rows = |game: &Value, revealed: &HashSet<String>, pick: &str| {
            patches_rows(&View {
                game,
                saved: &saved,
                schema: &schema,
                errors: &errors,
                revealed,
                store: "steam",
                pick,
                confirm: false,
                confirm_path: "",
                gsub: "files",
                gfile: "",
                gpick: 0,
                crows: &[],
                sniffed: None,
            })
        };
        let all = rows(&game, &revealed, "game");
        assert_eq!(all[0].kind, Kind::Tabs);
        assert_eq!(all[0].options[0].help, "1");
        assert_eq!(all[0].options[1].help, "same");
        assert_eq!(all.iter().filter(|r| r.kind == Kind::Patch).count(), 1);
        // A store with no list of its own follows the game's, and can show none.
        let steam = rows(&game, &revealed, "steam");
        assert_eq!(
            steam.iter().find(|r| r.kind == Kind::Inherit).unwrap().hint,
            "Same as Every copy: Fix"
        );
        choose(
            &mut game,
            &mut revealed,
            &p(&["stores", "steam", "patches"]),
            "none",
        );
        assert_eq!(game["stores"]["steam"]["patches"], json!([]));
        assert!(rows(&game, &revealed, "steam")
            .iter()
            .any(|r| r.kind == Kind::Note));
        choose(
            &mut game,
            &mut revealed,
            &p(&["stores", "steam", "patches"]),
            "same",
        );
        assert!(game["stores"]["steam"].get("patches").is_none());
        // An empty description isn't written.
        assert_eq!(
            patch_value("T", "https://x.y", ""),
            json!({"title": "T", "url": "https://x.y"})
        );
        assert_eq!(
            blank_item(&p(&["patches"])),
            json!({"title": "", "url": ""})
        );
        assert_eq!(blank_item(&p(&["sources"])), json!(""));
    }

    #[test]
    fn tweaks_keep_the_schemas_order_and_the_order_matches_the_schema_file() {
        let schema: Value = serde_json::from_str(include_str!("../../data/schema.json")).unwrap();
        let listed: Vec<&str> = schema["properties"]["install"]["properties"]["tweaks"]["items"]
            ["enum"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(listed, TWEAK_ORDER);
        let mut game = json!({});
        choose(
            &mut game,
            &mut HashSet::new(),
            &p(&["install", "tweaks", "directmusic"]),
            "toggle",
        );
        choose(
            &mut game,
            &mut HashSet::new(),
            &p(&["install", "tweaks", "eax_unified"]),
            "toggle",
        );
        assert_eq!(
            game["install"]["tweaks"],
            json!(["eax_unified", "directmusic"])
        );
        let saved = json!({"install": {"tweaks": ["directmusic"]}});
        revert_tweak(&mut game, &saved, "eax_unified");
        assert_eq!(game["install"]["tweaks"], json!(["directmusic"]));
    }

    #[test]
    fn any_switch_writes_true_and_off_leaves_the_key_out() {
        let mut game = json!({"stores": {"steam": {}}});
        let path = p(&["stores", "steam", "delisted"]);
        choose(&mut game, &mut HashSet::new(), &path, "toggle");
        assert_eq!(game["stores"]["steam"]["delisted"], json!(true));
        choose(&mut game, &mut HashSet::new(), &path, "toggle");
        assert!(game["stores"]["steam"].get("delisted").is_none());
    }

    #[test]
    fn a_change_marks_the_tab_that_holds_it() {
        let saved = json!({"name": "A", "stores": {"steam": {"id": 1}},
            "install": {"tweaks": ["directmusic"]}});
        let mut game = saved.clone();
        assert!(changed_sections(&game, &saved).is_empty());
        set_at(
            &mut game,
            &p(&["stores", "steam", "patches"]),
            json!([{"title": "T", "url": "https://x.y"}]),
        );
        assert_eq!(changed_sections(&game, &saved), [Section::Patches]);
        toggle_tweak(&mut game, "expand_audio_limits");
        set_at(
            &mut game,
            &p(&["install", "alsoft_ini", "reverb", "boost"]),
            json!("6"),
        );
        toggle_tweak(&mut game, "limit_cpu_threads");
        let got = changed_sections(&game, &saved);
        assert!(
            got.contains(&Section::Openal)
                && got.contains(&Section::Compat)
                && !got.contains(&Section::Stores)
        );
    }

    #[test]
    fn the_openal_tab_keeps_an_unknown_value_and_a_check_needs_a_value() {
        let game = json!({"install": {"alsoft_ini": {"general": {"frequency": "44100", "resampler": "mine"}}}});
        let (schema, errors, revealed) = (json!({}), HashMap::new(), HashSet::new());
        let rows = openal_rows(
            &View {
                game: &game,
                saved: &game,
                schema: &schema,
                errors: &errors,
                revealed: &revealed,
                store: "steam",
                pick: "game",
                confirm: false,
                confirm_path: "",
                gsub: "files",
                gfile: "",
                gpick: 0,
                crows: &[],
                sniffed: None,
            },
            false,
        );
        let resampler = rows.iter().find(|r| r.label == "Resampler").unwrap();
        assert!(resampler.options.iter().any(|o| o.id == "mine" && o.on));
        let checked = rows
            .iter()
            .find(|r| r.label == "Verified in the game")
            .unwrap();
        assert_ne!(checked.placeholder, "disabled");
        let empty = json!({});
        let rows = openal_rows(
            &View {
                game: &empty,
                saved: &empty,
                schema: &schema,
                errors: &errors,
                revealed: &revealed,
                store: "steam",
                pick: "game",
                confirm: false,
                confirm_path: "",
                gsub: "files",
                gfile: "",
                gpick: 0,
                crows: &[],
                sniffed: None,
            },
            false,
        );
        assert_eq!(
            rows.iter()
                .find(|r| r.label == "Verified in the game")
                .unwrap()
                .placeholder,
            "disabled"
        );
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
    #[test]
    fn a_new_config_file_takes_its_format_and_place_from_its_name() {
        assert_eq!(new_file("game.ini")["format"], "ini");
        assert_eq!(
            new_file("game.ini")["locations"],
            json!(["game_exe:game.ini"])
        );
        assert_eq!(
            new_file("user.reg")["locations"],
            json!(["prefix:user.reg"])
        );
        assert_eq!(format_for("Profile000.gdb"), "binary_switches");
        assert_eq!(format_for("user.ltx"), "key_value");
        assert_eq!(format_for("prefs.gas"), "ini_braces");
    }

    #[test]
    fn the_config_files_page_has_a_format_a_list_of_places_and_a_remove_per_file() {
        let game = json!({"game_config": {"files": {
            "a.ini": {"format": "ini", "locations": ["game_exe:a.ini", "prefix_documents:a.ini"]}
        }}});
        let schema = json!({"$defs": {"config_file": {"properties": {"format": {"enum": ["ini", "registry"]}}}}});
        let errors = HashMap::new();
        let revealed = HashSet::new();
        let v = View {
            game: &game,
            saved: &game,
            schema: &schema,
            errors: &errors,
            revealed: &revealed,
            store: "steam",
            pick: "game",
            confirm: false,
            confirm_path: "",
            gsub: "files",
            gfile: "",
            gpick: 0,
            crows: &[],
            sniffed: None,
        };
        let rows = game_rows(&v);
        let format = rows
            .iter()
            .find(|r| r.kind == Kind::Dropdown)
            .expect("a format row");
        assert_eq!(format.options.len(), 2);
        assert!(format.options[0].on);
        let places: Vec<_> = rows.iter().filter(|r| r.kind == Kind::Place).collect();
        assert_eq!(places.len(), 2);
        assert!(!places[0].last && places[1].last);
        assert_eq!(
            (places[0].value.as_str(), places[0].value2.as_str()),
            ("game_exe", "a.ini")
        );
        assert!(places[0].options.iter().any(|o| o.id == "prefix"));
        assert!(rows
            .iter()
            .any(|r| r.kind == Kind::FileHead && r.label == "Remove"));
        // Asking to remove another file doesn't turn this button into a confirm.
        let v = View {
            confirm: true,
            confirm_path: "/game_config/files/other.ini",
            ..v
        };
        let rows = game_rows(&v);
        let head = rows
            .iter()
            .find(|r| r.kind == Kind::FileHead)
            .expect("a file row");
        assert_eq!(head.label, "Remove");
    }

    #[test]
    fn renaming_a_config_file_renames_it_in_the_settings_that_change_it() {
        let mut g = json!({"game_config": {
            "files": {"a.ini": {"format": "ini", "locations": ["game_exe:a.ini"]}, "b.ini": {"format": "ini", "locations": ["game_exe:b.ini"]}},
            "audio_settings": [{"title": "t", "changes": {"a.ini": {"S": {"k": "1"}}}}]
        }});
        assert!(!rename_file(&mut g, "a.ini", "b.ini"), "taken");
        assert!(!rename_file(&mut g, "a.ini", "  "), "empty");
        assert!(rename_file(&mut g, "a.ini", " c.ini "));
        let names: Vec<_> = g["game_config"]["files"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(names, ["c.ini", "b.ini"]);
        assert!(g["game_config"]["audio_settings"][0]["changes"]["c.ini"].is_object());
        assert!(g["game_config"]["audio_settings"][0]["changes"]
            .get("a.ini")
            .is_none());
    }

    #[test]
    fn picking_a_places_base_keeps_its_path() {
        let mut g =
            json!({"game_config": {"files": {"a.ini": {"locations": ["game_exe:q4base/a.ini"]}}}});
        let path = path_of(&["game_config", "files", "a.ini", "locations", "0"]);
        choose(&mut g, &mut HashSet::new(), &path, "base=prefix_documents");
        assert_eq!(
            g["game_config"]["files"]["a.ini"]["locations"][0],
            "prefix_documents:q4base/a.ini"
        );
    }

    #[test]
    fn steps_are_one_text_with_a_line_each() {
        let mut g = json!({"stores": {"gog": {"id": 1}}});
        let list = path_of(&["stores", "gog", "rollback_steps"]);
        push_at(&mut g, &list, json!(""));
        // A step not typed yet still has a row.
        assert_eq!(steps_of(&g, &list), [" "]);
        let first = path_of(&["stores", "gog", "rollback_steps", "0"]);
        set_at(&mut g, &first, json!("Open Heroic"));
        push_at(&mut g, &list, json!(""));
        set_at(
            &mut g,
            &path_of(&["stores", "gog", "rollback_steps", "1"]),
            json!("Pick the beta"),
        );
        assert_eq!(
            g["stores"]["gog"]["rollback_steps"],
            "Open Heroic\nPick the beta"
        );
        shift_at(&mut g, &first, 1);
        assert_eq!(
            g["stores"]["gog"]["rollback_steps"],
            "Pick the beta\nOpen Heroic"
        );
        remove_at(&mut g, &first);
        remove_at(&mut g, &first);
        assert!(g["stores"]["gog"].get("rollback_steps").is_none());
        // A blank step isn't written.
        push_at(&mut g, &list, json!(""));
        assert!(prune(&g)["stores"]["gog"].get("rollback_steps").is_none());
    }

    #[test]
    fn a_launchers_steps_make_their_own_block() {
        let mut g = json!({"stores": {"gog": {"id": 1}}});
        let list = path_of(&["stores", "gog", "rollback_steps_by_launcher", "heroic"]);
        push_at(&mut g, &list, json!(""));
        let mut item = list.clone();
        item.push("0".into());
        set_at(&mut g, &item, json!("Do this"));
        assert_eq!(
            g["stores"]["gog"]["rollback_steps_by_launcher"]["heroic"],
            "Do this"
        );
    }

    #[test]
    fn a_companion_app_is_a_number() {
        assert_eq!(
            typed(&path_of(&["stores", "steam", "companion_apps", "0"]), "480"),
            json!(480)
        );
        assert_eq!(
            typed(
                &path_of(&["stores", "steam", "rollback_builds", "0"]),
                "480"
            ),
            json!("480")
        );
    }

    #[test]
    fn the_stores_tab_offers_rollback_rare_and_marker_files() {
        let game = json!({"stores": {"gog": {"id": 1, "rollback_version": "1.0"}, "non_store": {}}, "marker_files": ["a/b.dat"]});
        let (errors, schema) = (HashMap::new(), json!({}));
        let revealed = HashSet::new();
        let mk = |store: &'static str| View {
            game: &game,
            saved: &game,
            schema: &schema,
            errors: &errors,
            revealed: &revealed,
            store,
            pick: "game",
            confirm: false,
            confirm_path: "",
            gsub: "files",
            gfile: "",
            gpick: 0,
            crows: &[],
            sniffed: None,
        };
        let gog = stores_rows(&mk("gog"));
        // Something is set, so the fold is open and shows the GOG-only fields.
        assert!(gog.iter().any(|r| r.label == "Version to go back to"));
        assert!(gog.iter().any(|r| r.label == "Build IDs that keep EAX"));
        assert!(gog.iter().any(|r| r.label == "+ Add steps for Heroic"));
        assert!(!gog
            .iter()
            .any(|r| r.label == "Beta branch that brings EAX back"));
        let side = stores_rows(&mk("non_store"));
        let marker = side
            .iter()
            .find(|r| r.kind == Kind::Source)
            .expect("a marker file");
        assert_eq!(marker.value, "a/b.dat");
        assert!(!side.iter().any(|r| r.label.contains("Steps to roll back")));
    }

    #[test]
    fn marker_files_wait_for_the_sideloaded_entry() {
        let game = json!({"stores": {"gog": {"id": 1}}, "marker_files": ["a/b.dat"]});
        let (errors, schema) = (HashMap::new(), json!({}));
        let revealed = HashSet::new();
        let rows = stores_rows(&View {
            game: &game,
            saved: &game,
            schema: &schema,
            errors: &errors,
            revealed: &revealed,
            store: "non_store",
            pick: "game",
            confirm: false,
            confirm_path: "",
            gsub: "files",
            gfile: "",
            gpick: 0,
            crows: &[],
            sniffed: None,
        });
        assert!(!rows
            .iter()
            .any(|r| r.value == "a/b.dat" || r.label == "Browse…"));
        assert!(rows.iter().any(|r| r.label == "Add Sideloaded"));
    }

    #[test]
    fn the_audio_page_lists_the_settings_and_shows_the_one_picked() {
        let game = json!({"game_config": {
        "files": {"a.cfg": {"format": "set_commands", "locations": ["game_exe:a.cfg"]}},
        "audio_settings": [
            {"title": "Enable EAX", "reason": "r", "verified": true, "changes": {"a.cfg": {"k": "1"}}},
            {"title": "Enable 5.1", "reason": "r", "only_if": {"speakers": "surround51"}, "changes": {"a.cfg": {"s": "6"}}},
        ]}});
        let (errors, schema) = (HashMap::new(), real_schema());
        let revealed = HashSet::new();
        let crows = ed_settings::changes_to_rows(
            &game["game_config"]["audio_settings"][1]["changes"],
            &|_| "set_commands".into(),
        );
        let v = View {
            game: &game,
            saved: &game,
            schema: &schema,
            errors: &errors,
            revealed: &revealed,
            store: "steam",
            pick: "game",
            confirm: false,
            confirm_path: "",
            gsub: "audio",
            gfile: "",
            gpick: 1,
            crows: &crows,
            sniffed: None,
        };
        let rows = game_rows(&v);
        let items: Vec<_> = rows
            .iter()
            .filter(|r| r.kind == Kind::SettingItem)
            .collect();
        assert_eq!(items.len(), 2);
        assert_eq!(items[1].hint, "Only for 5.1");
        assert_eq!(items[1].value, "on");
        assert!(items[0].last && !items[1].last);
        // The second setting is the one in the detail, with its speakers open and the key it sets.
        assert!(rows
            .iter()
            .any(|r| r.kind == Kind::Text && r.value == "Enable 5.1"));
        let chips = rows
            .iter()
            .find(|r| r.kind == Kind::Chips)
            .expect("speakers");
        assert!(chips.options.iter().any(|o| o.id == "surround51" && o.on));
        let kv = rows
            .iter()
            .find(|r| r.kind == Kind::KvGroup)
            .expect("a table");
        assert_eq!(kv.options[0].title, "s");
        // One store only, so no store chips.
        assert!(!rows.iter().any(|r| r.label == "Store the copy came from"));
    }

    #[test]
    fn a_fields_help_is_the_schemas_description_through_refs_lists_and_maps() {
        let schema = json!({
            "properties": {
                "name": {"description": "The name."},
                "game_config": {"properties": {
                    "files": {"additionalProperties": {"$ref": "#/$defs/file"}},
                    "audio_settings": {"items": {"$ref": "#/$defs/setting"}},
                }},
            },
            "$defs": {
                "file": {"properties": {"format": {"description": "The layout."}}},
                "setting": {"properties": {"title": {"description": "Starts with Enable."}}},
            },
        });
        assert_eq!(describe(&schema, &["name"]), "The name.");
        assert_eq!(
            describe(&schema, &["game_config", "files", "a.cfg", "format"]),
            "The layout."
        );
        assert_eq!(
            describe(&schema, &["game_config", "audio_settings", "3", "title"]),
            "Starts with Enable."
        );
        assert_eq!(describe(&schema, &["nope"]), "");
    }

    #[test]
    fn a_tab_counts_what_the_profile_holds_there() {
        let game = json!({
            "stores": {"steam": {"id": 1, "patches": [{}]}, "gog": {}},
            "patches": [{}, {}],
            "install": {"tweaks": ["eax_unified", "expand_audio_limits"], "alsoft_ini": {"general": {"sources": "512"}}},
            "game_config": {"audio_settings": [{}], "optional_settings": [{}, {}]},
        });
        assert_eq!(tab_count(&game, Section::Stores), 2);
        assert_eq!(tab_count(&game, Section::Patches), 3);
        assert_eq!(tab_count(&game, Section::Compat), 1);
        assert_eq!(tab_count(&game, Section::Openal), 2);
        assert_eq!(tab_count(&game, Section::Game), 3);
        assert_eq!(tab_count(&game, Section::General), 0);
    }

    #[test]
    fn a_diff_is_split_into_heading_added_removed_and_unchanged_lines() {
        let lines = diff_lines("--- a\n+++ b\n@@ -1 +90,5 @@\n context\n-old\n+new\n");
        assert_eq!(
            lines,
            [
                (4, "Line 90".to_string()),
                (3, "context".to_string()),
                (2, "old".to_string()),
                (1, "new".to_string()),
            ]
        );
    }

    #[test]
    fn moving_a_patch_seeds_a_store_and_never_doubles_it() {
        let a = serde_json::json!({"title": "A", "url": "https://example.com/a"});
        let b = serde_json::json!({"title": "B", "url": "https://example.com/b"});
        let mut game = serde_json::json!({"patches": [a, b], "stores": {"steam": {}, "gog": {}}});
        // Copying to a store that used the game's list keeps that list and adds nothing twice.
        send_patch(&mut game, &path_of(&["patches", "0"]), "steam", false);
        assert_eq!(
            game["stores"]["steam"]["patches"],
            serde_json::json!([a, b])
        );
        // Moving to another leaves it there once, and takes it from where it was.
        send_patch(&mut game, &path_of(&["patches", "0"]), "gog", true);
        assert_eq!(game["stores"]["gog"]["patches"], serde_json::json!([a, b]));
        assert_eq!(game["patches"], serde_json::json!([b]));
    }

    #[test]
    fn a_patch_keeps_its_other_keys_when_one_is_edited() {
        let mut item = patch_value("A", "https://example.com/a", "");
        set_patch_key(&mut item, "official", Value::Bool(true));
        set_patch_key(&mut item, "version", "1.1".into());
        set_patch_key(&mut item, "title", "B".into());
        assert_eq!(
            item,
            serde_json::json!({"title": "B", "url": "https://example.com/a", "official": true, "version": "1.1"})
        );
        set_patch_key(&mut item, "official", Value::Bool(false));
        set_patch_key(&mut item, "version", "".into());
        assert_eq!(item, patch_value("B", "https://example.com/a", ""));
    }

    #[test]
    fn a_fold_with_something_set_opens_itself_and_can_still_be_closed() {
        let mut revealed = HashSet::new();
        let mut game = json!({});
        let path = path_of(&["stores", "steam", "rare"]);
        assert!(!fold_open(&revealed, "/stores/steam/rare", false));
        assert!(fold_open(&revealed, "/stores/steam/rare", true));
        choose(&mut game, &mut revealed, &path, "hide");
        assert!(!fold_open(&revealed, "/stores/steam/rare", true));
        choose(&mut game, &mut revealed, &path, "reveal");
        assert!(fold_open(&revealed, "/stores/steam/rare", false));
    }

    #[test]
    fn a_field_is_required_when_its_parents_schema_lists_it() {
        let schema = json!({
            "required": ["name"],
            "properties": {
                "name": {},
                "released": {},
                "stores": {"properties": {"steam": {"$ref": "#/$defs/store"}}},
                "game_config": {"properties": {"files": {"additionalProperties": {"$ref": "#/$defs/file"}}}},
            },
            "$defs": {"store": {"required": ["id"]}, "file": {"required": ["format"]}},
        });
        assert!(is_required(&schema, &["name"]));
        assert!(!is_required(&schema, &["released"]));
        assert!(is_required(&schema, &["stores", "steam", "id"]));
        assert!(is_required(
            &schema,
            &["game_config", "files", "a.ini", "format"]
        ));
        assert!(!is_required(
            &schema,
            &["game_config", "files", "a.ini", "locations"]
        ));
    }

    #[test]
    fn unsaved_edits_are_counted_a_field_at_a_time_and_a_block_as_one() {
        let saved = json!({"name": "A", "stores": {"steam": {"id": 1}}, "install": {"tweaks": ["directmusic"]}});
        assert_eq!(unsaved_count(&saved, &saved), 0);
        let mut game = saved.clone();
        game["name"] = json!("B");
        game["released"] = json!("2001-01-01");
        // A store added whole is one change, however many fields it has.
        game["stores"]["gog"] = json!({"id": 2, "note": "x"});
        game["install"]["tweaks"] = json!(["directmusic", "eax_unified"]);
        assert_eq!(unsaved_count(&game, &saved), 4);
    }

    #[test]
    fn game_settings_open_on_audio_and_stay_shut_without_a_config_file() {
        let bare = serde_json::json!({"name": "x"});
        assert_eq!(game_sub_start(&bare), "files");
        assert!(game_sub_locked(&bare, "audio"));
        assert!(game_sub_locked(&bare, "optional"));
        assert!(!game_sub_locked(&bare, "files"));
        let with_file = serde_json::json!({"game_config": {"files": {"a.ini": {"format": "ini"}}}});
        assert_eq!(game_sub_start(&with_file), "audio");
        assert!(!game_sub_locked(&with_file, "optional"));
        // A setting that is already there keeps its page open even with no file listed.
        let orphan = serde_json::json!({"game_config": {"optional_settings": [{}]}});
        assert!(!game_sub_locked(&orphan, "optional"));
        assert!(game_sub_locked(&orphan, "audio"));
    }

    #[test]
    fn a_browsed_file_is_added_once_with_its_format_and_place() {
        let found = Found {
            name: "a.cfg".into(),
            format: Some("set_commands"),
            lines: vec![],
            note: String::new(),
            location: "prefix_documents:G/a.cfg".into(),
        };
        let mut game = serde_json::json!({});
        assert!(add_found(&mut game, &found));
        assert_eq!(
            game["game_config"]["files"]["a.cfg"],
            serde_json::json!({"format": "set_commands", "locations": ["prefix_documents:G/a.cfg"]})
        );
        assert!(!add_found(&mut game, &found));
        // The pop-up says why it stayed open: a taken name, or browsing that failed.
        assert_eq!(add_file_error(&game, "new.ini", None), "");
        let taken = format!("{} is already in this profile.", found.name);
        assert_eq!(add_file_error(&game, &found.name, None), taken);
        let failed = Found {
            name: String::new(),
            format: None,
            lines: Vec::new(),
            note: "No file picker.".into(),
            location: String::new(),
        };
        assert_eq!(add_file_error(&game, "", Some(&failed)), "No file picker.");
    }
}
