//! The Audio and Optional settings pages without the window: the table of what a setting changes, moving a setting
//! between the lists, and when it stops counting as checked. Ported from `gui/src/lib/form/settings.ts`.

use serde_json::{Map, Value};

/// What a row does with its key.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Text(String),
    On,
    Off,
    Remove,
}

impl Val {
    /// The slint drop-down's choice: Set to, Turn on, Turn off, Remove key.
    pub fn index(&self) -> i32 {
        match self {
            Val::Text(_) => 0,
            Val::On => 1,
            Val::Off => 2,
            Val::Remove => 3,
        }
    }

    fn to_json(&self) -> Value {
        match self {
            Val::Text(s) => Value::String(s.clone()),
            Val::On => Value::Bool(true),
            Val::Off => Value::Bool(false),
            Val::Remove => Value::Null,
        }
    }

    fn from_json(v: &Value) -> Val {
        match v {
            Value::Bool(true) => Val::On,
            Value::Bool(false) => Val::Off,
            Value::Null => Val::Remove,
            Value::String(s) => Val::Text(s.clone()),
            other => Val::Text(other.to_string()),
        }
    }
}

/// One value of `changes`, as a row of the table.
#[derive(Clone, Debug, PartialEq)]
pub struct ChangeRow {
    pub file: String,
    pub section: String,
    pub key: String,
    pub val: Val,
    /// Set on a section that was just added, so it isn't merged with the keys that have no section.
    pub fresh: u32,
}

/// These formats keep their keys under a section (or a registry key).
pub fn is_sectioned(format: &str) -> bool {
    matches!(format, "ini" | "ini_braces" | "xml_attributes" | "registry")
}

/// `changes` (file, then section, then key, then value) as one row per value.
pub fn changes_to_rows(changes: &Value, format_of: &dyn Fn(&str) -> String) -> Vec<ChangeRow> {
    let mut rows = vec![];
    let Some(files) = changes.as_object() else {
        return rows;
    };
    for (file, values) in files {
        let Some(values) = values.as_object() else {
            continue;
        };
        for (key, v) in values {
            match v {
                Value::Object(inner) if is_sectioned(&format_of(file)) => {
                    for (key2, v2) in inner {
                        rows.push(ChangeRow {
                            file: file.clone(),
                            section: key.clone(),
                            key: key2.clone(),
                            val: Val::from_json(v2),
                            fresh: 0,
                        });
                    }
                }
                _ => rows.push(ChangeRow {
                    file: file.clone(),
                    section: String::new(),
                    key: key.clone(),
                    val: Val::from_json(v),
                    fresh: 0,
                }),
            }
        }
    }
    rows
}

/// The rows back as `changes`. A row with no file or no key is a blank line in the table and goes.
pub fn rows_to_changes(rows: &[ChangeRow], format_of: &dyn Fn(&str) -> String) -> Value {
    let mut out = Map::new();
    for r in rows
        .iter()
        .filter(|r| !r.file.is_empty() && !r.key.is_empty())
    {
        let Value::Object(file) = out
            .entry(r.file.clone())
            .or_insert_with(|| Value::Object(Map::new()))
        else {
            continue;
        };
        // A row may still carry a section from the file it was switched away from; a format without sections ignores it.
        if !r.section.is_empty() && is_sectioned(&format_of(&r.file)) {
            if let Value::Object(sec) = file
                .entry(r.section.clone())
                .or_insert_with(|| Value::Object(Map::new()))
            {
                sec.insert(r.key.clone(), r.val.to_json());
            }
        } else {
            file.insert(r.key.clone(), r.val.to_json());
        }
    }
    Value::Object(out)
}

/// A run of rows under one section of one file.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub file: String,
    pub section: String,
    pub fresh: u32,
    /// The rows' places in the table.
    pub rows: Vec<usize>,
}

/// The rows by file, then section, in the order first seen. A file's groups follow each other.
pub fn groups(rows: &[ChangeRow]) -> Vec<Group> {
    let mut files: Vec<String> = vec![];
    for r in rows {
        if !files.contains(&r.file) {
            files.push(r.file.clone());
        }
    }
    let mut out: Vec<Group> = vec![];
    for f in &files {
        let first = out.len();
        for (i, r) in rows.iter().enumerate().filter(|(_, r)| &r.file == f) {
            match out[first..]
                .iter_mut()
                .find(|g| g.fresh == r.fresh && g.section == r.section)
            {
                Some(g) => g.rows.push(i),
                None => out.push(Group {
                    file: f.clone(),
                    section: r.section.clone(),
                    fresh: r.fresh,
                    rows: vec![i],
                }),
            }
        }
    }
    out
}

/// The rows to show for `changes`: the same rows when they already say the same thing (blank ones too), else rows made
/// fresh, so a rename or an undo made elsewhere isn't undone by the next edit here.
pub fn synced(
    rows: Vec<ChangeRow>,
    changes: &Value,
    format_of: &dyn Fn(&str) -> String,
) -> Vec<ChangeRow> {
    if rows_to_changes(&rows, format_of) == *changes
        || (changes.is_null() && rows_to_changes(&rows, format_of) == Value::Object(Map::new()))
    {
        rows
    } else {
        changes_to_rows(changes, format_of)
    }
}

/// The speakers a setting is offered for, whether the file wrote one as text or several as a list.
pub fn speakers_of(setting: &Value) -> Vec<String> {
    match setting.pointer("/only_if/speakers") {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect(),
        _ => vec![],
    }
}

pub const SPEAKERS: [(&str, &str); 8] = [
    ("stereo", "Stereo"),
    ("headphones", "Headphones"),
    ("matrix", "Pro Logic"),
    ("surround", "Any surround"),
    ("quad", "4.0"),
    ("surround51", "5.1"),
    ("surround61", "6.1"),
    ("surround71", "7.1"),
];

/// Writes the speakers: one is text and several a list, as the files already do, so an untouched file stays as it was.
pub fn set_speakers(setting: &mut Value, list: &[String]) {
    let mut next: Vec<&String> = list.iter().collect();
    next.sort_by_key(|s| SPEAKERS.iter().position(|(id, _)| id == s));
    set_only_if(
        setting,
        "speakers",
        match next.as_slice() {
            [] => None,
            [one] => Some(Value::String((*one).clone())),
            many => Some(Value::Array(
                many.iter().map(|s| Value::String((*s).clone())).collect(),
            )),
        },
    );
}

pub fn set_stores(setting: &mut Value, list: &[String]) {
    set_only_if(
        setting,
        "stores",
        (!list.is_empty()).then(|| Value::Array(list.iter().cloned().map(Value::String).collect())),
    );
}

/// Sets or drops one of `only_if`'s keys, and drops `only_if` itself once it's empty.
fn set_only_if(setting: &mut Value, key: &str, value: Option<Value>) {
    let Some(obj) = setting.as_object_mut() else {
        return;
    };
    match value {
        Some(v) => {
            let oi = obj
                .entry("only_if")
                .or_insert_with(|| Value::Object(Map::new()));
            if let Some(o) = oi.as_object_mut() {
                o.insert(key.into(), v);
            }
        }
        None => {
            if let Some(o) = obj.get_mut("only_if").and_then(Value::as_object_mut) {
                o.remove(key);
                if o.is_empty() {
                    obj.remove("only_if");
                }
            }
        }
    }
}

/// Moves a setting between Audio and Optional, to the end of the other list.
pub fn move_between(game: &mut Value, kind: &str, index: usize) {
    let other = if kind == "audio_settings" {
        "optional_settings"
    } else {
        "audio_settings"
    };
    let Some(gc) = game.get_mut("game_config").and_then(Value::as_object_mut) else {
        return;
    };
    let item = match gc.get_mut(kind).and_then(Value::as_array_mut) {
        Some(a) if index < a.len() => a.remove(index),
        _ => return,
    };
    if let Value::Array(a) = gc.entry(other).or_insert_with(|| Value::Array(vec![])) {
        a.push(item);
    }
}

/// What a verified setting changes was checked; editing it means it hasn't been any more.
/// True when this cleared the flag, so the page can say so.
pub fn clear_verified(setting: &mut Value) -> bool {
    setting
        .as_object_mut()
        .is_some_and(|o| o.remove("verified").is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fmt(f: &str) -> String {
        if f.ends_with(".ini") {
            "ini".into()
        } else {
            "set_commands".into()
        }
    }

    #[test]
    fn changes_become_rows_and_back() {
        let changes = json!({
            "a.cfg": {"s_useEAX": "1", "x": true},
            "b.ini": {"Audio": {"EAX": "On", "Old": null}},
        });
        let rows = changes_to_rows(&changes, &fmt);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[2].section, "Audio");
        assert_eq!(rows[3].val, Val::Remove);
        assert_eq!(rows_to_changes(&rows, &fmt), changes);
    }

    #[test]
    fn a_blank_row_stays_in_the_table_but_not_in_the_changes() {
        let mut rows = changes_to_rows(&json!({"a.cfg": {"k": "v"}}), &fmt);
        rows.push(ChangeRow {
            file: "a.cfg".into(),
            section: String::new(),
            key: String::new(),
            val: Val::Text(String::new()),
            fresh: 0,
        });
        let changes = rows_to_changes(&rows, &fmt);
        assert_eq!(changes, json!({"a.cfg": {"k": "v"}}));
        // The same changes keep the blank row; different ones start over.
        assert_eq!(synced(rows.clone(), &changes, &fmt).len(), 2);
        assert_eq!(synced(rows, &json!({"a.cfg": {"z": "1"}}), &fmt).len(), 1);
    }

    #[test]
    fn a_section_added_now_is_its_own_group() {
        let mut rows = changes_to_rows(&json!({"b.ini": {"Audio": {"EAX": "On"}}}), &fmt);
        for fresh in [1, 2] {
            rows.push(ChangeRow {
                file: "b.ini".into(),
                section: String::new(),
                key: "k".into(),
                val: Val::On,
                fresh,
            });
        }
        let g = groups(&rows);
        assert_eq!(g.len(), 3);
        assert_eq!(g[0].rows, [0]);
    }

    #[test]
    fn a_format_without_sections_ignores_a_stale_section() {
        let rows = vec![ChangeRow {
            file: "a.cfg".into(),
            section: "Old".into(),
            key: "k".into(),
            val: Val::Off,
            fresh: 0,
        }];
        assert_eq!(rows_to_changes(&rows, &fmt), json!({"a.cfg": {"k": false}}));
    }

    #[test]
    fn speakers_are_text_for_one_and_a_list_for_several() {
        let mut s = json!({"title": "t"});
        set_speakers(&mut s, &["surround51".into()]);
        assert_eq!(s["only_if"]["speakers"], "surround51");
        set_speakers(&mut s, &["surround51".into(), "stereo".into()]);
        assert_eq!(s["only_if"]["speakers"], json!(["stereo", "surround51"]));
        assert_eq!(speakers_of(&s), ["stereo", "surround51"]);
        set_stores(&mut s, &["gog".into()]);
        set_speakers(&mut s, &[]);
        assert_eq!(s["only_if"], json!({"stores": ["gog"]}));
        set_stores(&mut s, &[]);
        assert!(s.get("only_if").is_none());
    }

    #[test]
    fn a_setting_moves_to_the_other_list() {
        let mut g = json!({"game_config": {"audio_settings": [{"title": "a"}, {"title": "b"}]}});
        move_between(&mut g, "audio_settings", 0);
        assert_eq!(g["game_config"]["audio_settings"], json!([{"title": "b"}]));
        assert_eq!(
            g["game_config"]["optional_settings"],
            json!([{"title": "a"}])
        );
        move_between(&mut g, "audio_settings", 5);
        assert_eq!(
            g["game_config"]["audio_settings"].as_array().unwrap().len(),
            1
        );
    }

    #[test]
    fn editing_clears_the_checked_mark_once() {
        let mut s = json!({"title": "t", "verified": true});
        assert!(clear_verified(&mut s));
        assert!(!clear_verified(&mut s));
    }
}
