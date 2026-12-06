//! Checks a game against `data/schema.json`, plus the one rule the schema
//! can't state.

use serde_json::Value;

/// Every problem with `game`, as `where: message`, in the order of `where`.
pub fn errors(schema: &Value, game: &Value) -> Vec<String> {
    let mut out = vec![];
    match jsonschema::draft202012::new(schema) {
        Ok(v) => {
            let mut found: Vec<(String, String)> = v
                .iter_errors(game)
                .map(|e| {
                    let at = e.instance_path().to_string();
                    let at = at.trim_start_matches('/').to_string();
                    let msg: String = e.to_string().chars().take(200).collect();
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
        Err(e) => out.push(format!("(schema): data/schema.json couldn't be read: {e}")),
    }
    out.extend(undefined_files(game));
    out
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
                    "game_config.{kind}[{i}].changes: '{name}' is not defined in game_config.files"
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
        let errs = errors(&schema(), &json!({"name": "x"}));
        assert!(errs.iter().any(|e| e.starts_with("(root): ")), "{errs:?}");
    }

    #[test]
    fn a_change_to_an_undefined_file_is_flagged() {
        let g = json!({"name": "x", "stores": {}, "eax": {"api": "directsound3d"}, "game_config": {
            "files": {"a.ini": {"format": "ini", "locations": ["x"]}},
            "audio_settings": [{"title": "T", "reason": "R", "changes": {"b.ini": {}}}]}});
        let errs = errors(&schema(), &g);
        assert!(
            errs.contains(&"game_config.audio_settings[0].changes: 'b.ini' is not defined in game_config.files".to_string()),
            "{errs:?}"
        );
    }
}
