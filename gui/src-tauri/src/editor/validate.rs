//! Checks a game against `data/schema.json`, plus the one rule the schema
//! can't state.

use serde_json::Value;

/// The words for a game that has no store block at all.
fn no_way_to_find(game: &Value) -> String {
    let name = game
        .get("name")
        .and_then(Value::as_str)
        .filter(|n| !n.is_empty())
        .unwrap_or("This profile");
    format!("{name} needs a Steam or GOG ID, or, if it's a copy from neither store, an exe and marker files.")
}

/// What the schema library said, in words a profile editor can show next to the field.
fn plain(kind: &jsonschema::error::ValidationErrorKind, said: String) -> String {
    use jsonschema::error::{TypeKind, ValidationErrorKind as K};
    match kind {
        K::Required { .. } => "This field is required.".into(),
        K::Enum { options } => {
            let list: Vec<String> = options
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            format!("Pick one of: {}.", list.join(", "))
        }
        K::Constant { expected_value } => format!("This has to be {expected_value}."),
        K::Type { kind } => {
            let what = |t: &str| match t {
                "string" => "text",
                "integer" | "number" => "a number",
                "boolean" => "on or off",
                "array" => "a list",
                "object" => "a group of fields",
                _ => "something else",
            };
            let want = match kind {
                TypeKind::Single(t) => what(&t.to_string()).to_string(),
                TypeKind::Multiple(set) => set
                    .into_iter()
                    .map(|t| what(&t.to_string()))
                    .collect::<Vec<_>>()
                    .join(" or "),
            };
            format!("This needs to be {want}.")
        }
        K::MinLength { limit: 1 } | K::MinItems { limit: 1 } | K::MinProperties { limit: 1 } => {
            "This can't be empty.".into()
        }
        K::MinLength { limit } => format!("This needs at least {limit} characters."),
        K::MaxLength { limit } => format!("This is over the {limit}-character limit."),
        K::MinItems { limit } => format!("Add at least {limit} items."),
        K::MaxItems { limit } => format!("Keep this to {limit} items or fewer."),
        K::Pattern { .. } | K::Format { .. } => "This isn't in the right format.".into(),
        K::UniqueItems => "Each item can only be listed once.".into(),
        K::AdditionalProperties { unexpected } => {
            format!(
                "A profile doesn't use these fields, so remove them: {}.",
                unexpected
                    .iter()
                    .map(|u| format!("'{u}'"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
        _ => said,
    }
}

/// Every problem with `game`, as `where: message`, in the order of `where`.
pub fn errors(schema: &Value, game: &Value) -> Vec<String> {
    errors_for(schema, game, false)
}

/// The same, for a game that may be a draft. A draft may still lack the store IDs
/// or exe and marker files a finished game needs, as CI and the build allow.
pub fn errors_for(schema: &Value, game: &Value, draft: bool) -> Vec<String> {
    let mut schema = schema.clone();
    if draft {
        if let Some(o) = schema.as_object_mut() {
            o.remove("anyOf");
        }
    }
    let mut out = vec![];
    match compiled(&schema) {
        Some(v) => {
            let mut found: Vec<(String, String)> = v
                .iter_errors(game)
                .map(|e| {
                    let at = e.instance_path().to_string();
                    let mut at = at.trim_start_matches('/').to_string();
                    // A missing field is reported at the field, so it can be jumped to.
                    if let jsonschema::error::ValidationErrorKind::Required { property } = e.kind() {
                        if let Some(p) = property.as_str() {
                            at = if at.is_empty() { p.to_string() } else { format!("{at}/{p}") };
                        }
                    }
                    // The library's own words for these quote the whole game back.
                    let msg: String = if matches!(
                        e.kind(),
                        jsonschema::error::ValidationErrorKind::AnyOf { .. }
                            | jsonschema::error::ValidationErrorKind::OneOfNotValid { .. }
                    ) {
                        if at.is_empty() {
                            no_way_to_find(game)
                        } else {
                            "This doesn't match any of the forms allowed here.".to_string()
                        }
                    } else {
                        plain(e.kind(), e.to_string().chars().take(200).collect())
                    };
                    (at, msg)
                })
                .collect();
            found.sort();
            out.extend(found.into_iter().map(|(at, msg)| {
                let at = if at.is_empty() {
                    "(root)".to_string()
                } else {
                    at
                };
                format!("{at}: {msg}")
            }));
        }
        None => out.push("(schema): The downloaded game files couldn't be read, so update them in Settings, then try again.".to_string()),
    }
    out.extend(undefined_files(game));
    out
}

/// Compiling the schema is most of a check's cost and the form asks after every
/// edit, so the last few are kept by their text. `None` is a schema that won't compile.
fn compiled(schema: &Value) -> Option<std::sync::Arc<jsonschema::Validator>> {
    use std::sync::{Arc, Mutex, OnceLock};
    type Kept = Vec<(String, Arc<jsonschema::Validator>)>;
    static KEPT: OnceLock<Mutex<Kept>> = OnceLock::new();
    let key = schema.to_string();
    let mut kept = KEPT
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, v)) = kept.iter().find(|(k, _)| *k == key) {
        return Some(v.clone());
    }
    let v = Arc::new(jsonschema::draft202012::new(schema).ok()?);
    // shortcut: two entries (the game and draft schemas), so no eviction; a third kind needs a bound.
    kept.push((key, v.clone()));
    Some(v)
}

/// A setting's `changes` may only name files in `game_config.files`. (The
/// build script checks this too.)
fn undefined_files(game: &Value) -> Vec<String> {
    let Some(gc) = game.get("game_config").and_then(Value::as_object) else {
        return vec![];
    };
    let files = gc.get("files").and_then(Value::as_object);
    let mut out = vec![];
    for kind in ["audio_settings", "optional_settings"] {
        let Some(list) = gc.get(kind).and_then(Value::as_array) else {
            continue;
        };
        for (i, s) in list.iter().enumerate() {
            let Some(changes) = s.get("changes").and_then(Value::as_object) else {
                continue;
            };
            for name in changes
                .keys()
                .filter(|n| !files.is_some_and(|f| f.contains_key(*n)))
            {
                out.push(format!(
                    "game_config.{kind}[{i}].changes: This changes {name}, which isn't in the game's config file list. Add it there first."
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::Path;

    fn schema() -> Value {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/schema.json");
        serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap()
    }

    #[test]
    fn every_real_game_validates() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/games");
        let schema = schema();
        let mut n = 0;
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let v: Value = serde_json::from_slice(&std::fs::read(e.path()).unwrap()).unwrap();
            let errs = errors(&schema, &v);
            assert!(errs.is_empty(), "{}: {errs:?}", e.path().display());
            n += 1;
        }
        assert!(n > 50);
    }

    #[test]
    fn it_names_the_failing_path() {
        let g = json!({"name": "x", "compatibility": "bogus", "stores": {}, "eax": {"api": "directsound3d"}});
        let errs = errors(&schema(), &g);
        assert!(
            errs.iter().any(|e| e.starts_with("compatibility: ")),
            "{errs:?}"
        );
    }

    #[test]
    fn a_missing_required_field_is_at_the_root() {
        let errs = errors(
            &schema(),
            &json!({"name": "x", "stores": {"gog": {"id": 1}}}),
        );
        assert!(
            errs.contains(&"eax: This field is required.".to_string()),
            "{errs:?}"
        );
    }

    #[test]
    fn no_store_and_no_exe_says_so_instead_of_quoting_the_game() {
        let g = json!({"name": "x", "eax": {"api": "directsound3d"}});
        let errs = errors(&schema(), &g);
        assert_eq!(
            errs,
            ["(root): x needs a Steam or GOG ID, or, if it's a copy from neither store, an exe and marker files."]
        );
        // A draft is let off it.
        assert!(errors_for(&schema(), &g, true).is_empty());
    }

    #[test]
    fn a_change_to_an_undefined_file_is_flagged() {
        let g = json!({"name": "x", "stores": {}, "eax": {"api": "directsound3d"}, "game_config": {
            "files": {"a.ini": {"format": "ini", "locations": ["x"]}},
            "audio_settings": [{"title": "T", "reason": "R", "changes": {"b.ini": {}}}]}});
        let errs = errors(&schema(), &g);
        assert!(
            errs.contains(&"game_config.audio_settings[0].changes: This changes b.ini, which isn't in the game's config file list. Add it there first.".to_string()),
            "{errs:?}"
        );
    }
}

#[cfg(test)]
mod plain_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_wrong_choice_lists_the_right_ones_instead_of_quoting_json() {
        let schema: Value = serde_json::from_slice(
            &std::fs::read(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/schema.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let g = json!({"name": "x", "compatibility": "bogus", "stores": {"gog": {"id": 1}}, "eax": {"api": "directsound3d"}});
        let errs = errors(&schema, &g);
        let e = errs
            .iter()
            .find(|e| e.starts_with("compatibility: "))
            .unwrap();
        assert!(e.starts_with("compatibility: Pick one of: "), "{e}");
    }
}
