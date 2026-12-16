//! A game's settings in Irori's `games/<runner>/<app>.json`: its environment
//! variables (`enviromentOptions`, Heroic's spelling, kept by Irori) and its
//! DLL overrides (`iroriDllOverrides`, which Irori turns into
//! WINEDLLOVERRIDES at launch). Ports of `irori_get_env`, `irori_set_env`,
//! `irori_get_override` and `irori_set_override` in `src/launcher-config.sh`
//! and of `irori_sanitize` in `src/detection.sh`, which use jq: the file is
//! written back the way jq prints it, two-space indents and no trailing
//! newline, as Irori writes it too.

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

use super::{jq_text, read_env, text, EnvValue};

/// The name Irori derives from a title or app name: `/ \ : * ? " < > |` each
/// become `_`, and a name of only dots and spaces becomes `_`. Unlike
/// Heroic's title scrubbing, apostrophes and spaces are KEPT, so "Baldur's
/// Gate 2" gets a settings file and prefix folder named "Baldur's Gate 2".
pub fn sanitize(s: &str) -> String {
    let s: String = s
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    if !s.is_empty() && s.chars().all(|c| c == '.' || c.is_ascii_whitespace()) {
        return "_".into();
    }
    s
}

/// The game's settings file in Irori's config folder `root`. The runner is
/// the folder Irori keeps its per-game settings under (`games/<runner>/`).
pub fn settings_path(root: &Path, runner: &str, app_name: &str) -> PathBuf {
    root.join("games")
        .join(runner)
        .join(format!("{}.json", sanitize(app_name)))
}

/// The game's value for an environment variable. A missing file is Absent,
/// not NoApp: Irori writes the game's file on its first setting, and the game
/// is known to be in the library by the time the script gets here.
pub fn get_env(path: &Path, var: &str) -> EnvValue {
    if !path.is_file() {
        return EnvValue::Absent;
    }
    let Some(v) = read_settings(path) else {
        return EnvValue::NoApp;
    };
    let Some(o) = v.as_object() else {
        return EnvValue::NoApp;
    };
    read_env(o, var)
}

/// Sets the variable (adding it at the end of the list when it isn't there)
/// or with `None` removes every entry for it, keeping the game's other
/// settings.
pub fn set_env_file(path: &Path, var: &str, value: Option<&str>) -> Result<()> {
    let mut v = settings_doc(path)?;
    set_env(&mut v, var, value)?;
    write_settings(path, &v)
}

fn set_env(v: &mut Value, var: &str, value: Option<&str>) -> Result<()> {
    // jq's assignment turns a null document into an object; anything else
    // that isn't one stops it.
    if v.is_null() {
        *v = json!({});
    }
    let Some(root) = v.as_object_mut() else {
        bail!("the file isn't a JSON object");
    };
    // Taken in place, so the key keeps its position in the object.
    let slot = root.entry("enviromentOptions").or_insert(Value::Null);
    let list = match std::mem::take(slot) {
        Value::Null | Value::Bool(false) => Vec::new(),
        Value::Array(a) => a,
        _ => bail!("enviromentOptions isn't a list"),
    };
    let is_var = |o: &Value| o.get("key") == Some(&Value::String(var.to_string()));
    let list: Vec<Value> = match value {
        None => list.into_iter().filter(|o| !is_var(o)).collect(),
        Some(val) if list.iter().any(is_var) => list
            .into_iter()
            .map(|mut o| {
                if is_var(&o) {
                    o["value"] = Value::String(val.to_string());
                }
                o
            })
            .collect(),
        Some(val) => {
            let mut list = list;
            list.push(json!({ "key": var, "value": val }));
            list
        }
    };
    // A removal that empties the list drops the key, so turning the sound log
    // off after it was on doesn't leave an empty "enviromentOptions": [] behind
    // — Irori only writes the list when it has something in it.
    if list.is_empty() {
        root.shift_remove("enviromentOptions");
    } else {
        *slot = Value::Array(list);
    }
    Ok(())
}

/// The game's DLL overrides as a "dll=mode;dll=mode" list. Irori turns this
/// into WINEDLLOVERRIDES at launch, so a merged override fits it the way it
/// fits Heroic's variable.
pub fn get_override(path: &Path) -> EnvValue {
    if !path.is_file() {
        return EnvValue::Absent;
    }
    let Some(v) = read_settings(path) else {
        return EnvValue::NoApp;
    };
    let Some(o) = v.as_object() else {
        return EnvValue::NoApp;
    };
    let list: Vec<&Value> = match o.get("iroriDllOverrides") {
        None | Some(Value::Null) | Some(Value::Bool(false)) => Vec::new(),
        Some(Value::Array(a)) => a.iter().collect(),
        Some(Value::Object(m)) => m.values().collect(),
        // jq can't iterate anything else, and the script falls back.
        Some(_) => return EnvValue::NoApp,
    };
    let mut entries = Vec::new();
    for e in list {
        // `.dll` on anything but an object or null stops jq.
        let (dll, mode) = match e {
            Value::Object(m) => (m.get("dll"), m.get("mode")),
            Value::Null => (None, None),
            _ => return EnvValue::NoApp,
        };
        entries.push(format!("{}={}", interpolated(dll), interpolated(mode)));
    }
    let joined = entries.join(";");
    if joined.is_empty() {
        EnvValue::Absent
    } else {
        EnvValue::Set(joined)
    }
}

/// Replaces the whole list; `None` drops the key and keeps the game's
/// environment variables, the way removing Heroic's WINEDLLOVERRIDES keeps
/// the rest of its settings.
pub fn set_override_file(path: &Path, value: Option<&str>) -> Result<()> {
    let mut v = settings_doc(path)?;
    set_override(&mut v, value)?;
    write_settings(path, &v)
}

fn set_override(v: &mut Value, value: Option<&str>) -> Result<()> {
    match value {
        // `del(.iroriDllOverrides)` on a null document leaves it null.
        None if v.is_null() => {}
        None => {
            let Some(root) = v.as_object_mut() else {
                bail!("the file isn't a JSON object");
            };
            // shift_remove, not remove: the latter is IndexMap's swap_remove,
            // which would move the last setting into the freed slot and shuffle
            // the game's file, where jq's del leaves the order alone.
            root.shift_remove("iroriDllOverrides");
        }
        Some(val) => {
            if v.is_null() {
                *v = json!({});
            }
            let Some(root) = v.as_object_mut() else {
                bail!("the file isn't a JSON object");
            };
            root.insert("iroriDllOverrides".into(), Value::Array(dll_overrides(val)));
        }
    }
    Ok(())
}

/// The "dll=mode;dll=mode" list as Irori's own settings UI stores it: one
/// object per DLL, so a "a,b=mode" entry expands to both.
fn dll_overrides(value: &str) -> Vec<Value> {
    value
        .split(';')
        .filter(|p| !p.is_empty())
        .flat_map(|p| {
            let mut parts = p.split('=');
            let names = parts.next().unwrap_or("");
            let mode = parts.next().unwrap_or("");
            names
                .split(',')
                .filter(|dll| !dll.is_empty())
                .map(move |dll| json!({ "dll": dll, "mode": mode }))
        })
        .collect()
}

/// jq's `\(.dll // "")`: nothing there, or false, is the empty string.
fn interpolated(v: Option<&Value>) -> String {
    v.and_then(text).unwrap_or_default()
}

/// The document to edit: what's in the file, or an empty object when it has
/// nothing in it — the script writes `{}` first, the way Irori would for a
/// game it hasn't set anything up yet.
fn settings_doc(path: &Path) -> Result<Value> {
    let data = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e).with_context(|| format!("can't read {}", path.display())),
    };
    if data.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(&data).with_context(|| format!("{} isn't JSON", path.display()))
}

/// The settings object to read, `None` when the file isn't one jq can read.
fn read_settings(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn write_settings(path: &Path, v: &Value) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("can't create {}", parent.display()))?;
    }
    crate::engine::files::write_through_temp(path, jq_text(v).as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_keeps_apostrophes_and_spaces() {
        assert_eq!(sanitize("Baldur's Gate 2"), "Baldur's Gate 2");
        assert_eq!(sanitize("a/b\\c:d*e?f\"g<h>i|j"), "a_b_c_d_e_f_g_h_i_j");
        assert_eq!(sanitize("...  "), "_");
        assert_eq!(sanitize(""), "");
    }

    #[test]
    fn env_set_get_remove() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("gog").join("BioShock 2.json");
        assert_eq!(get_env(&f, "A"), EnvValue::Absent);
        set_env_file(&f, "A", Some("1")).unwrap();
        assert_eq!(get_env(&f, "A"), EnvValue::Set("1".into()));
        assert_eq!(get_env(&f, "B"), EnvValue::Absent);
        set_env_file(&f, "B", Some("x y")).unwrap();
        set_env_file(&f, "A", None).unwrap();
        assert_eq!(get_env(&f, "A"), EnvValue::Absent);
        assert_eq!(get_env(&f, "B"), EnvValue::Set("x y".into()));
        let text = std::fs::read_to_string(&f).unwrap();
        assert!(text.starts_with("{\n  \"enviromentOptions\": [\n"));
        assert!(!text.ends_with('\n'));
    }

    #[test]
    fn removing_the_last_variable_drops_the_list() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("g.json");
        set_env_file(&f, "A", Some("1")).unwrap();
        // Removing the only variable leaves no "enviromentOptions": [] behind —
        // Irori only writes the list when it has something in it.
        set_env_file(&f, "A", None).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert!(v.get("enviromentOptions").is_none());
        assert_eq!(get_env(&f, "A"), EnvValue::Absent);
    }

    #[test]
    fn override_replaces_the_whole_list() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("g.json");
        assert_eq!(get_override(&f), EnvValue::Absent);
        // A rule naming two DLLs becomes one object each, as Irori's own UI
        // stores them; read back it's the list the script wrote.
        set_override_file(&f, Some("dsound,openal32=n,b;winmm=b")).unwrap();
        assert_eq!(
            get_override(&f),
            EnvValue::Set("dsound=n,b;openal32=n,b;winmm=b".into())
        );
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(
            v["iroriDllOverrides"]
                .as_array()
                .unwrap()
                .iter()
                .map(|o| (o["dll"].as_str().unwrap(), o["mode"].as_str().unwrap()))
                .collect::<Vec<_>>(),
            vec![("dsound", "n,b"), ("openal32", "n,b"), ("winmm", "b")]
        );
        set_override_file(&f, Some("")).unwrap();
        assert_eq!(get_override(&f), EnvValue::Absent);
        set_override_file(&f, Some("dsound=n")).unwrap();
        set_env_file(&f, "A", Some("1")).unwrap();
        set_override_file(&f, None).unwrap();
        assert_eq!(get_override(&f), EnvValue::Absent);
        assert_eq!(get_env(&f, "A"), EnvValue::Set("1".into()));
    }

    #[test]
    fn a_file_jq_cant_read_is_noapp() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("g.json");
        std::fs::write(&f, "not json").unwrap();
        assert_eq!(get_env(&f, "A"), EnvValue::NoApp);
        assert_eq!(get_override(&f), EnvValue::NoApp);
        std::fs::write(&f, "[1,2]").unwrap();
        assert_eq!(get_env(&f, "A"), EnvValue::NoApp);
        assert!(set_override_file(&f, Some("dsound=n")).is_err());
        std::fs::write(&f, r#"{"iroriDllOverrides":"dsound=n"}"#).unwrap();
        assert_eq!(get_override(&f), EnvValue::NoApp);
        std::fs::write(&f, r#"{"iroriDllOverrides":[42]}"#).unwrap();
        assert_eq!(get_override(&f), EnvValue::NoApp);
    }
}
