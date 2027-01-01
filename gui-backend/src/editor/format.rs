//! The game files' canonical form: a port of `tools/game-database.jq`'s
//! `normalize_*` and `render*`, which `tools/format-game-database.sh` writes.
//! The tests hold it to the repo's own files and to `jq` itself.

use serde_json::{Map, Value};

type Obj = Map<String, Value>;

/// jq's truthiness: only null and false are falsy.
pub(super) fn truthy(v: Option<&Value>) -> bool {
    !matches!(v, None | Some(Value::Null) | Some(Value::Bool(false)))
}

/// `order_keys`: the listed keys first, in that order, then any others in
/// the order they came.
fn order_keys(o: Obj, keys: &[&str]) -> Obj {
    let mut rest = o;
    let mut out = Obj::new();
    for k in keys {
        if let Some(v) = rest.shift_remove(*k) {
            out.insert((*k).to_string(), v);
        }
    }
    out.extend(rest);
    out
}

/// `drop_empty`: null, `[]` and `{}` mean "leave it out".
fn drop_empty(o: Obj) -> Obj {
    o.into_iter()
        .filter(|(_, v)| {
            !(v.is_null()
                || v.as_array().is_some_and(Vec::is_empty)
                || v.as_object().is_some_and(Map::is_empty))
        })
        .collect()
}

/// `.key |= f` when the key is truthy, as jq's `if .key then .key |= f`.
fn update(o: &mut Obj, key: &str, f: impl FnOnce(&Value) -> Value) {
    if truthy(o.get(key)) {
        let new = f(&o[key]);
        o.insert(key.to_string(), new);
    }
}

fn with_obj(v: &Value, f: impl FnOnce(Obj) -> Obj) -> Value {
    match v {
        Value::Object(o) => Value::Object(f(o.clone())),
        other => other.clone(),
    }
}

fn normalize_store(v: &Value) -> Value {
    with_obj(v, |o| {
        // An empty patches list is kept: it hides the game's list for this store.
        let no_patches = o
            .get("patches")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty);
        let mut o = drop_empty(o);
        if no_patches {
            o.insert("patches".into(), Value::Array(Vec::new()));
        }
        if o.get("delisted") == Some(&Value::Bool(false)) {
            o.shift_remove("delisted");
        }
        if o.get("id_source").and_then(Value::as_str) == Some("storefront_verified") {
            o.shift_remove("id_source");
        }
        order_keys(
            o,
            &[
                "id",
                "delisted",
                "id_source",
                "compatibility",
                "problem",
                "api",
                "beta_branch",
                "rollback_builds",
                "rollback_version",
                "rollback_steps",
                "rollback_steps_by_launcher",
                "extra_exe_folders",
                "companion_apps",
                "store_details",
                "patches",
                "official_patches",
            ],
        )
    })
}

fn normalize_eax(v: &Value) -> Value {
    with_obj(v, |o| {
        let mut o = drop_empty(o);
        if o.get("built_in") == Some(&Value::Bool(false)) {
            o.shift_remove("built_in");
        }
        order_keys(
            o,
            &[
                "api",
                "sound_system",
                "versions",
                "built_in",
                "problem",
                "fix",
            ],
        )
    })
}

fn normalize_install(v: &Value) -> Value {
    with_obj(v, |o| {
        order_keys(
            drop_empty(o),
            &["tweaks", "dll_overrides", "alsoft_ini", "alsoft_verified"],
        )
    })
}

fn normalize_fix(v: &Value) -> Value {
    with_obj(v, |mut o| {
        // `changes` is kept as it is: a null there deletes a key from the
        // game's config file. A fix without any gets an empty one.
        let changes = match o.shift_remove("changes") {
            Some(c) if truthy(Some(&c)) => c,
            _ => Value::Object(Obj::new()),
        };
        let mut o = drop_empty(o);
        update(&mut o, "only_if", |w| {
            with_obj(w, |w| order_keys(drop_empty(w), &["stores", "speakers"]))
        });
        o.insert("changes".to_string(), changes);
        order_keys(
            o,
            &[
                "title",
                "reason",
                "only_if",
                "changes",
                "follow_up",
                "verified",
            ],
        )
    })
}

fn normalize_game_config(v: &Value) -> Value {
    with_obj(v, |o| {
        let mut o = drop_empty(o);
        update(&mut o, "files", |f| {
            with_obj(f, |f| {
                f.into_iter()
                    .map(|(k, v)| {
                        let v = with_obj(&v, |x| {
                            order_keys(
                                drop_empty(x),
                                &["format", "locations", "all_locations", "if_missing"],
                            )
                        });
                        (k, v)
                    })
                    .collect()
            })
        });
        for k in ["audio_settings", "optional_settings"] {
            update(&mut o, k, |a| match a {
                Value::Array(a) => Value::Array(a.iter().map(normalize_fix).collect()),
                other => other.clone(),
            });
        }
        order_keys(o, &["files", "audio_settings", "optional_settings"])
    })
}

/// `normalize_game`: empty fields dropped, defaults dropped, keys in the
/// canonical order.
pub fn normalize(game: &Value) -> Value {
    with_obj(game, |mut o| {
        update(&mut o, "stores", |s| {
            with_obj(s, |s| {
                let s = s
                    .into_iter()
                    .map(|(k, v)| (k, normalize_store(&v)))
                    .collect();
                order_keys(s, &["steam", "gog", "non_store"])
            })
        });
        update(&mut o, "eax", normalize_eax);
        update(&mut o, "install", normalize_install);
        update(&mut o, "game_config", normalize_game_config);
        order_keys(
            drop_empty(o),
            &[
                "$schema",
                "name",
                "description",
                "released",
                "exe",
                "marker_files",
                "compatibility",
                "stores",
                "eax",
                "install",
                "game_config",
                "patches",
                "sources",
                "notes",
            ],
        )
    })
}

/// jq's `tojson` for a string: `"`, `\`, control characters and DEL escaped,
/// everything else as it is.
fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                out.push_str(&format!("\\u{:04x}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn width(s: &str) -> usize {
    s.chars().count()
}

/// `compact`: one line, with spaces inside braces: `{ "id": 6910 }`.
fn compact(v: &Value) -> String {
    match v {
        Value::Object(o) if o.is_empty() => "{}".to_string(),
        Value::Object(o) => {
            let parts: Vec<String> = o
                .iter()
                .map(|(k, v)| format!("{}: {}", json_string(k), compact(v)))
                .collect();
            format!("{{ {} }}", parts.join(", "))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(compact).collect::<Vec<_>>().join(", ")),
        Value::String(s) => json_string(s),
        other => other.to_string(),
    }
}

/// `render`: two-space indents, but an object or array stays on one line when
/// it fits in 100 columns at its position. `force` makes this level
/// multi-line whatever its width.
fn render(v: &Value, indent: &str, prefix_len: usize, force: bool) -> String {
    let non_empty = match v {
        Value::Object(o) => !o.is_empty(),
        Value::Array(a) => !a.is_empty(),
        _ => false,
    };
    if !non_empty || !(force || width(indent) + prefix_len + width(&compact(v)) > 100) {
        return compact(v);
    }
    let inner = format!("{indent}  ");
    match v {
        Value::Object(o) => {
            let parts: Vec<String> = o
                .iter()
                .map(|(k, v)| {
                    let k = json_string(k);
                    format!("{inner}{k}: {}", render(v, &inner, width(&k) + 2, false))
                })
                .collect();
            format!("{{\n{}\n{indent}}}", parts.join(",\n"))
        }
        Value::Array(a) => {
            let parts: Vec<String> = a
                .iter()
                .map(|v| format!("{inner}{}", render(v, &inner, 0, false)))
                .collect();
            format!("[\n{}\n{indent}]", parts.join(",\n"))
        }
        _ => unreachable!(),
    }
}

/// A whole game file in canonical form, ending in a newline: `$schema` first,
/// and the game object with its `stores`, `install` and `game_config` blocks
/// always multi-line, so every file reads the same way.
pub fn canonical(game: &Value) -> String {
    let mut o = game.as_object().cloned().unwrap_or_default();
    o.insert(
        "$schema".to_string(),
        Value::String("../schema.json".to_string()),
    );
    let Value::Object(o) = normalize(&Value::Object(o)) else {
        unreachable!()
    };
    let parts: Vec<String> = o
        .iter()
        .map(|(k, v)| {
            let force = matches!(k.as_str(), "stores" | "install" | "game_config");
            let key = json_string(k);
            format!("  {key}: {}", render(v, "  ", width(&key) + 2, force))
        })
        .collect();
    format!("{{\n{}\n}}\n", parts.join(",\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stores_empty_patch_list_survives_and_non_store_goes_last() {
        let game = json!({"name": "x", "stores": {"non_store": {}, "gog": {"id": 2, "patches": []}, "steam": {"id": 1}}});
        let out = normalize(&game);
        assert_eq!(out["stores"]["gog"]["patches"], json!([]));
        let keys: Vec<_> = out["stores"].as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["steam", "gog", "non_store"]);
    }
    use serde_json::{json, Map};
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn data() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../data")
    }

    /// Every game file in the repo, as (path, text).
    fn files() -> Vec<(PathBuf, String)> {
        let mut out = vec![];
        for dir in ["games", "drafts"] {
            let Ok(rd) = std::fs::read_dir(data().join(dir)) else {
                continue;
            };
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "json") {
                    out.push((p.clone(), std::fs::read_to_string(&p).unwrap()));
                }
            }
        }
        assert!(out.len() > 50, "the repo's game files weren't found");
        out
    }

    /// Reversed key order, plus (when `junk`) a null and an empty array: what
    /// the formatter has to undo on an object it normalises.
    fn mess(o: &Map<String, Value>, junk: bool) -> Map<String, Value> {
        let mut m: Map<String, Value> = o
            .iter()
            .rev()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if junk {
            m.insert("zz_null".into(), Value::Null);
            m.insert("zz_empty".into(), json!([]));
        }
        m
    }

    fn mess_fix(f: &Value) -> Value {
        let Some(o) = f.as_object() else {
            return f.clone();
        };
        let mut m = mess(o, true);
        if let Some(Value::Object(w)) = m.get("only_if") {
            let w = mess(w, true);
            m.insert("only_if".into(), Value::Object(w));
        }
        Value::Object(m)
    }

    /// Scrambles only what the formatter normalises, so the original is the
    /// one right answer. Drops `$schema`.
    fn scramble(game: &Value) -> Value {
        let mut m = mess(game.as_object().unwrap(), true);
        m.remove("$schema");
        if let Some(Value::Object(s)) = m.get("stores").cloned() {
            let mut s = mess(&s, false);
            for v in s.values_mut() {
                if let Some(o) = v.as_object() {
                    *v = Value::Object(mess(o, true));
                }
            }
            m.insert("stores".into(), Value::Object(s));
        }
        for k in ["eax", "install"] {
            if let Some(Value::Object(o)) = m.get(k).cloned() {
                m.insert(k.into(), Value::Object(mess(&o, true)));
            }
        }
        if let Some(Value::Object(g)) = m.get("game_config").cloned() {
            let mut g = mess(&g, true);
            if let Some(Value::Object(f)) = g.get("files").cloned() {
                let f = f
                    .into_iter()
                    .map(|(k, v)| {
                        let v = v
                            .as_object()
                            .map_or(v.clone(), |o| Value::Object(mess(o, true)));
                        (k, v)
                    })
                    .collect();
                g.insert("files".into(), Value::Object(f));
            }
            for k in ["audio_settings", "optional_settings"] {
                if let Some(Value::Array(a)) = g.get(k).cloned() {
                    g.insert(k.into(), Value::Array(a.iter().map(mess_fix).collect()));
                }
            }
            m.insert("game_config".into(), Value::Object(g));
        }
        Value::Object(m)
    }

    #[test]
    fn every_game_file_formats_to_itself() {
        for (p, text) in files() {
            let v: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(canonical(&v), text, "{}", p.display());
        }
    }

    #[test]
    fn a_scrambled_file_formats_back() {
        for (p, text) in files() {
            let v: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(canonical(&scramble(&v)), text, "{}", p.display());
        }
    }

    #[test]
    fn matches_jq_on_the_scrambled_files() {
        if Command::new("jq").arg("--version").output().is_err() {
            eprintln!("skipped: jq isn't installed");
            return;
        }
        let tools = data().join("../tools");
        let tmp = tempfile::tempdir().unwrap();
        for (p, text) in files() {
            let v = scramble(&serde_json::from_str::<Value>(&text).unwrap());
            let f = tmp.path().join("in.json");
            std::fs::write(&f, serde_json::to_string(&v).unwrap()).unwrap();
            let out = Command::new("jq")
                .args(["-r", "-L"])
                .arg(&tools)
                .args(["--arg", "schema", "../schema.json"])
                .arg(r#"include "game-database"; .["$schema"] = $schema | normalize_game | render_game"#)
                .arg(&f)
                .output()
                .unwrap();
            assert_eq!(
                canonical(&v),
                String::from_utf8(out.stdout).unwrap(),
                "{}",
                p.display()
            );
        }
    }

    /// A game whose steam store compacts to `chars` characters wide.
    fn store_of_width(chars: usize) -> Value {
        let base = r#"{ "id": 1, "problem": "" }"#.chars().count();
        json!({"name": "x", "stores": {"steam": {"id": 1, "problem": "é".repeat(chars - base)}}})
    }

    #[test]
    fn counts_characters_not_bytes() {
        // 4 spaces of indent + 9 for `"steam": ` + 87 = 100: still one line,
        // though the é's make it far more than 100 bytes.
        let one = canonical(&store_of_width(87));
        assert!(
            one.contains(r#""steam": { "id": 1, "problem": "é"#),
            "{one}"
        );
        let two = canonical(&store_of_width(88));
        assert!(two.contains("\"steam\": {\n"), "{two}");
    }

    #[test]
    fn escapes_like_tojson() {
        let out = canonical(&json!({"name": "a\"b\\c\td\u{7f}é"}));
        assert!(out.contains(r#""name": "a\"b\\c\td\u007fé""#), "{out}");
    }

    #[test]
    fn changes_keep_their_nulls() {
        let g = json!({"name": "x", "game_config": {
            "files": {"a.ini": {"format": "ini", "locations": ["x"]}},
            "audio_settings": [{"title": "T", "reason": "R", "changes": {"a.ini": {"Key": null}}}]}});
        let out = canonical(&g);
        assert!(out.contains("\"Key\": null"), "{out}");
    }

    #[test]
    fn a_fix_without_changes_gets_an_empty_one() {
        let g = json!({"name": "x", "game_config": {"audio_settings": [{"title": "T", "reason": "R"}]}});
        assert!(canonical(&g).contains("\"changes\": {}"));
    }
}
