//! The game database build: a port of `tools/build-game-database.sh` and of
//! `built_entry` in `tools/game-database.jq`, so the app needs neither `jq` nor
//! the script. The script stays for CI and contributors; the two must change
//! together, and the tests hold this one to the committed database and to the
//! script itself.
//!
//! Key order matters: a key the build adds (a store's `compatibility`, `tested`,
//! `eax.status`) goes at the end, and one it replaces stays where it was, which
//! is how jq's `=` and `+` behave and how `serde_json`'s `insert` behaves.

use super::format::truthy;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

type Obj = Map<String, Value>;

const README: &str = "Generated from data/games/*.json by tools/build-game-database.sh; do not edit by hand. Each store carries its worked-out compatibility (verified, playable, unsupported or unknown). tested, eax.status, eax.fix_in_place and the settings' tested are kept for older scripts. Field reference: data/schema.json and docs/database/game-file-reference.md.";

/// jq's `a // b`: `a` when it isn't null or false, else `b`.
fn alt<'a>(a: Option<&'a Value>, b: Option<&'a Value>) -> Option<&'a Value> {
    if truthy(a) {
        a
    } else {
        b
    }
}

/// jq's `length`, for what a game file holds.
fn length(v: Option<&Value>) -> usize {
    match v {
        Some(Value::Array(a)) => a.len(),
        Some(Value::Object(o)) => o.len(),
        Some(Value::String(s)) => s.chars().count(),
        Some(Value::Number(n)) => usize::from(n.as_f64() != Some(0.0)),
        _ => 0,
    }
}

fn is(v: Option<&Value>, s: &str) -> bool {
    v.and_then(Value::as_str) == Some(s)
}

fn not_null(v: Option<&Value>) -> bool {
    !matches!(v, None | Some(Value::Null))
}

/// A store's compatibility: its own, else the game's, else unknown.
fn store_compatibility(store: &Value, game: &Obj) -> Value {
    alt(store.get("compatibility"), game.get("compatibility"))
        .filter(|v| truthy(Some(v)))
        .cloned()
        .unwrap_or_else(|| Value::String("unknown".into()))
}

/// The store can roll back to a build that keeps EAX.
fn has_rollback(store: &Value) -> bool {
    let beta = store.get("beta_branch");
    (truthy(beta) && beta != Some(&Value::String(String::new())))
        || length(alt(store.get("rollback_builds"), None)) > 0
}

/// `.a.b = v`, making `a` an object if it isn't there.
fn set_in(e: &mut Obj, outer: &str, key: &str, v: Value) -> Result<(), String> {
    let slot = e
        .entry(outer.to_string())
        .or_insert_with(|| Value::Object(Obj::new()));
    if slot.is_null() {
        *slot = Value::Object(Obj::new());
    }
    slot.as_object_mut()
        .ok_or_else(|| format!("{outer} isn't an object"))?
        .insert(key.to_string(), v);
    Ok(())
}

/// The fields scripts released before the compatibility field read, worked out
/// from the new ones. Drop this once no released script reads them (see
/// `.claude/context/release.md`).
fn legacy_fields(e: &mut Obj) -> Result<(), String> {
    let per_store: Vec<Value> = e
        .get("stores")
        .and_then(Value::as_object)
        .map(|s| s.values().map(|st| store_compatibility(st, e)).collect())
        .unwrap_or_default();
    let per_store = if per_store.is_empty() {
        vec![alt(e.get("compatibility"), None)
            .cloned()
            .unwrap_or_else(|| Value::String("unknown".into()))]
    } else {
        per_store
    };
    if per_store.iter().all(|c| c.as_str() == Some("unknown")) {
        e.insert("tested".into(), Value::Bool(false));
    }
    let any_rollback = e
        .get("stores")
        .and_then(Value::as_object)
        .is_some_and(|s| s.values().any(has_rollback));
    if is(e.get("compatibility"), "unsupported") {
        let removed = length(alt(e.get("eax").and_then(|x| x.get("versions")), None)) > 0;
        let status = if removed {
            "removed_by_patch"
        } else {
            "not_implemented"
        };
        set_in(e, "eax", "status", status.into())?;
    } else if e.get("eax").and_then(|x| x.get("built_in")) == Some(&Value::Bool(true)) {
        set_in(e, "eax", "status", "built_in".into())?;
    } else if any_rollback {
        set_in(e, "eax", "status", "removed_by_patch".into())?;
        set_in(e, "eax", "fix_in_place", true.into())?;
    }
    if e.get("install").and_then(|i| i.get("alsoft_verified")) == Some(&Value::Bool(true)) {
        set_in(e, "install", "alsoft_tested", true.into())?;
    }
    if truthy(e.get("game_config")) {
        let config = e
            .get_mut("game_config")
            .and_then(Value::as_object_mut)
            .ok_or("game_config isn't an object")?;
        for list in ["audio_settings", "optional_settings"] {
            if !truthy(config.get(list)) {
                continue;
            }
            for setting in config
                .get_mut(list)
                .and_then(Value::as_array_mut)
                .ok_or_else(|| format!("{list} isn't a list"))?
            {
                if setting.get("verified") == Some(&Value::Bool(true)) {
                    setting
                        .as_object_mut()
                        .ok_or("a setting isn't an object")?
                        .insert("tested".into(), Value::Bool(true));
                }
            }
        }
    }
    Ok(())
}

/// One game's entry in `game-database.json`: its id and file (minus the
/// editor's `$schema` hint), each store's compatibility and problem worked out
/// so readers never have to fall back from store to game themselves, and the
/// legacy fields.
pub fn built_entry(id: &str, game: &Value) -> Result<Value, String> {
    let Value::Object(file) = game else {
        return Err("not shaped like a game file".into());
    };
    let mut g = file.clone();
    g.shift_remove("$schema");
    let mut e = Obj::new();
    e.insert("id".into(), Value::String(id.into()));
    for (k, v) in &g {
        e.insert(k.clone(), v.clone());
    }
    // Released scripts run .games[].stores[], which fails on a missing block,
    // so a retail-only game gets an empty one.
    let stores = match g.get("stores") {
        v if truthy(v) => v.cloned().unwrap_or_default(),
        _ => Value::Object(Obj::new()),
    };
    let Value::Object(stores) = stores else {
        return Err("stores isn't an object".into());
    };
    let game_problem = g.get("eax").and_then(|x| x.get("problem"));
    let mut built = Obj::new();
    for (name, store) in stores {
        let mut s = match store {
            Value::Object(o) => o,
            Value::Null => Obj::new(),
            _ => return Err(format!("the {name} store isn't an object")),
        };
        let compat = store_compatibility(&Value::Object(s.clone()), &g);
        s.insert("compatibility".into(), compat);
        let problem = alt(s.get("problem"), game_problem);
        if truthy(problem) {
            let p = problem.cloned().unwrap_or_default();
            s.insert("problem".into(), p);
        }
        built.insert(name, Value::Object(s));
    }
    e.insert("stores".into(), Value::Object(built));
    legacy_fields(&mut e)?;
    Ok(Value::Object(e))
}

/// The ways one game file is wrong that `data/schema.json` can't say. Each is
/// one line, naming the file; the words are the script's, so the app and CI
/// say the same thing.
pub fn problems(f: &str, g: &Value) -> Result<Vec<String>, String> {
    let shape = || "not valid JSON, or not shaped like a game file".to_string();
    let mut out = Vec::new();
    let config = g.get("game_config");
    let files = config
        .and_then(|c| c.get("files"))
        .filter(|v| truthy(Some(v)));
    let defined = files.and_then(Value::as_object);
    let list = |key: &str| -> Result<Vec<&Value>, String> {
        match config.and_then(|c| c.get(key)).filter(|v| truthy(Some(v))) {
            None => Ok(vec![]),
            Some(Value::Array(a)) => Ok(a.iter().collect()),
            Some(_) => Err(shape()),
        }
    };
    let settings: Vec<&Value> = [list("audio_settings")?, list("optional_settings")?].concat();
    for s in &settings {
        let title = s.get("title");
        let title_text = match title {
            Some(Value::String(t)) => t.clone(),
            Some(other) => other.to_string(),
            None => "null".into(),
        };
        let Some(changes) = s.get("changes").filter(|v| truthy(Some(v))) else {
            continue;
        };
        let Value::Object(changes) = changes else {
            return Err(shape());
        };
        for (file, v) in changes {
            let format = defined
                .and_then(|d| d.get(file))
                .and_then(|d| d.get("format"));
            let format_text = || match format {
                Some(Value::String(t)) => t.clone(),
                Some(other) => other.to_string(),
                None => "null".into(),
            };
            let items: Vec<&Value> = match v {
                Value::Object(o) => o.values().collect(),
                Value::Array(a) => a.iter().collect(),
                _ => return Err(shape()),
            };
            let has_bool = has_boolean(v);
            let is_format =
                |names: &[&str]| format.is_some_and(|f| names.iter().any(|n| is(Some(f), n)));
            if !defined.is_some_and(|d| d.contains_key(file)) {
                out.push(format!(
                    "{f}: \"{title_text}\" changes {file}, which isn't defined in game_config.files"
                ));
            } else if has_bool && !is(format, "key_value") {
                out.push(format!(
                    "{f}: \"{title_text}\" uses true or false for {file}, which is {}, not key_value — write the value as text",
                    format_text()
                ));
            } else if is_format(&["ini_braces", "xml_attributes", "registry"])
                && items.iter().any(|i| !i.is_object())
            {
                out.push(format!(
                    "{f}: \"{title_text}\" changes {file} without a section: {} needs file, section, key, value",
                    format_text()
                ));
            } else if !is_format(&["ini", "ini_braces", "xml_attributes", "registry"])
                && items.iter().any(|i| i.is_object())
            {
                out.push(format!(
                    "{f}: \"{title_text}\" changes {file} with a section: {} takes file, key, value",
                    format_text()
                ));
            }
        }
    }
    let eax = g.get("eax");
    if not_null(eax.and_then(|e| e.get("status")))
        || not_null(eax.and_then(|e| e.get("fix_in_place")))
    {
        out.push(format!("{f}: eax.status and eax.fix_in_place are replaced by compatibility, eax.built_in and the stores' rollback fields"));
    }
    if not_null(g.get("install").and_then(|i| i.get("alsoft_tested"))) {
        out.push(format!(
            "{f}: install.alsoft_tested is now install.alsoft_verified"
        ));
    }
    if not_null(g.get("tested")) {
        out.push(format!("{f}: tested is replaced by compatibility"));
    }
    let tested: Vec<String> = settings
        .iter()
        .filter(|s| s.as_object().is_some_and(|o| o.contains_key("tested")))
        .map(|s| match s.get("title") {
            Some(Value::String(t)) => t.clone(),
            Some(Value::Null) | None => String::new(),
            Some(other) => other.to_string(),
        })
        .collect();
    if !tested.is_empty() {
        out.push(format!(
            "{f}: settings use tested, which is now verified: {}",
            tested.join(", ")
        ));
    }
    let stores = g.get("stores").filter(|v| truthy(Some(v)));
    let problem_empty = |v: Option<&Value>| match v {
        None | Some(Value::Null) | Some(Value::Bool(false)) => true,
        Some(Value::String(s)) => s.is_empty(),
        _ => false,
    };
    let game_problem = g.get("eax").and_then(|e| e.get("problem"));
    let compat = g.get("compatibility");
    let bad = |c: Option<&Value>| is(c, "playable") || is(c, "unsupported");
    if stores != Some(&Value::Object(Obj::new())) && stores.is_some() {
        // Has stores: each is checked below.
    } else if !f.starts_with("data/drafts/")
        && (problem_empty(g.get("exe"))
            || alt(g.get("marker_files"), None).is_none_or(|m| m == &Value::Array(vec![])))
    {
        out.push(format!(
            "{f}: no stores, so it needs exe and marker_files to be found by"
        ));
    } else if bad(compat) && problem_empty(game_problem) {
        let c = compat.and_then(Value::as_str).unwrap_or_default();
        out.push(format!(
            "{f}: it is {c}, so it needs eax.problem saying what's wrong"
        ));
    }
    if let Some(Value::Object(stores)) = g.get("stores") {
        for (name, store) in stores {
            let c = alt(store.get("compatibility"), compat);
            let problem = alt(store.get("problem"), game_problem);
            if bad(c) && problem_empty(problem) {
                out.push(format!(
                    "{f}: {name} is {}, so it needs eax.problem (or the store's own problem) saying what's wrong",
                    c.and_then(Value::as_str).unwrap_or_default()
                ));
            }
        }
    }
    Ok(out)
}

/// True when a `true` or `false` is anywhere inside (jq's `.. | booleans`).
fn has_boolean(v: &Value) -> bool {
    match v {
        Value::Bool(_) => true,
        Value::Array(a) => a.iter().any(has_boolean),
        Value::Object(o) => o.values().any(has_boolean),
        _ => false,
    }
}

fn sort_key(g: &Value) -> Result<String, String> {
    g.get("name")
        .and_then(Value::as_str)
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| "a game has no name".to_string())
}

fn sort_games(games: &mut [Value]) -> Result<(), String> {
    let mut keyed: Vec<(String, Value)> = games
        .iter()
        .map(|g| Ok((sort_key(g)?, g.clone())))
        .collect::<Result<_, String>>()?;
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    for (slot, (_, g)) in games.iter_mut().zip(keyed) {
        *slot = g;
    }
    Ok(())
}

/// `jq`'s pretty print: two spaces, with DEL escaped, which `serde_json` leaves raw.
pub fn pretty(v: &Value) -> String {
    let mut text = serde_json::to_string_pretty(v).unwrap_or_default();
    if text.contains('\u{7f}') {
        text = text.replace('\u{7f}', "\\u007f");
    }
    text
}

fn json_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut v: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json") && p.is_file())
        .collect();
    v.sort();
    v
}

fn stem(p: &Path) -> String {
    p.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// What a build made: the database file's text, and warnings that don't stop it.
#[derive(Debug)]
pub struct Built {
    pub text: String,
    pub warnings: String,
}

/// Builds `game-database.json` from `data/games/`, refusing what the script
/// refuses. `data/drafts/` is checked but never built, and `data/owned.json`
/// never ships.
pub fn build(root: &Path) -> Result<Built, String> {
    let rel = |p: &Path| {
        p.strip_prefix(root)
            .unwrap_or(p)
            .to_string_lossy()
            .into_owned()
    };
    let games = json_files(&root.join("data/games"));
    let drafts = json_files(&root.join("data/drafts"));

    // The tested/ and untested/ folders were replaced by the compatibility field.
    let old: Vec<String> = ["tested", "untested"]
        .iter()
        .flat_map(|d| json_files(&root.join("data/games").join(d)))
        .map(|p| rel(&p))
        .collect();
    if !old.is_empty() {
        let list: String = old.iter().map(|f| format!("  {f}\n")).collect();
        return Err(format!(
            "These games are in data/games/tested or data/games/untested, which aren't used any more:\n{list}Move each to data/games/. One from tested/ gets \"compatibility\": \"verified\"; one from untested/ gets none (unknown)."
        ));
    }

    // A game lives in exactly one folder; its file name is its id.
    let dupes: Vec<String> = games
        .iter()
        .filter(|g| drafts.iter().any(|d| d.file_name() == g.file_name()))
        .map(|g| format!("  {}", g.file_name().unwrap_or_default().to_string_lossy()))
        .collect();
    if !dupes.is_empty() {
        return Err(format!(
            "These games are in both data/games and data/drafts — keep one copy:\n{}",
            dupes.join("\n")
        ));
    }

    let mut errors = Vec::new();
    let mut parsed: Vec<(PathBuf, Value)> = Vec::new();
    for f in games.iter().chain(&drafts) {
        let value: Value = std::fs::read(f)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .ok_or_else(|| format!("{}: not valid JSON, or not shaped like a game file", rel(f)))?;
        errors.extend(problems(&rel(f), &value).map_err(|e| format!("{}: {e}", rel(f)))?);
        if games.contains(f) {
            parsed.push((f.clone(), value));
        }
    }
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }

    // The maintainer's owned list only warns: a renamed or removed game
    // shouldn't stop a build.
    let mut warnings = String::new();
    if let Some(Value::Array(owned)) = std::fs::read(root.join("data/owned.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    {
        let stale: Vec<&str> = owned
            .iter()
            .filter_map(Value::as_str)
            .filter(|id| {
                !root.join(format!("data/games/{id}.json")).is_file()
                    && !root.join(format!("data/drafts/{id}.json")).is_file()
            })
            .collect();
        if !stale.is_empty() {
            warnings = format!(
                "Warning: data/owned.json lists games with no file (renamed or removed?):\n{}",
                stale
                    .iter()
                    .map(|id| format!("  {id}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
        }
    }

    let mut entries = Vec::new();
    for (f, game) in &parsed {
        entries.push(
            built_entry(&stem(f), game).map_err(|_| format!("{}: couldn't be built", rel(f)))?,
        );
    }
    sort_games(&mut entries).map_err(|_| "a game has no name".to_string())?;
    let mut db = Obj::new();
    db.insert("schema_version".into(), 3.into());
    db.insert("_readme".into(), README.into());
    db.insert("games".into(), Value::Array(entries));
    Ok(Built {
        text: format!("{}\n", pretty(&Value::Object(db))),
        warnings,
    })
}

/// Builds and writes `game-database.json` whole or not at all; the warnings
/// come back as the text.
pub fn rebuild(root: &Path) -> Result<String, String> {
    let built = build(root)?;
    let file = root.join("game-database.json");
    let part = root.join("game-database.json.part");
    std::fs::write(&part, built.text)
        .and_then(|()| std::fs::rename(&part, &file))
        .map_err(|e| format!("game-database.json couldn't be written ({e})."))?;
    Ok(built.warnings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn have_jq() -> bool {
        Command::new("jq").arg("--version").output().is_ok()
    }

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn put(root: &Path, file: &str, text: &str) {
        let p = root.join(file);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    /// A folder with the repo's build tools and these game files.
    fn work(games: &[(&str, &str)], drafts: &[(&str, &str)]) -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        for f in ["build-game-database.sh", "game-database.jq"] {
            put(
                t.path(),
                &format!("tools/{f}"),
                &std::fs::read_to_string(repo().join("tools").join(f)).unwrap(),
            );
        }
        std::fs::create_dir_all(t.path().join("data/games")).unwrap();
        std::fs::create_dir_all(t.path().join("data/drafts")).unwrap();
        for (id, text) in games {
            put(t.path(), &format!("data/games/{id}.json"), text);
        }
        for (id, text) in drafts {
            put(t.path(), &format!("data/drafts/{id}.json"), text);
        }
        t
    }

    /// What the script makes of the folder: the database and what it said, or
    /// what it said when it refused.
    fn script(root: &Path) -> Result<(String, String), String> {
        let out = Command::new("bash")
            .arg(root.join("tools/build-game-database.sh"))
            .current_dir(root)
            .output()
            .unwrap();
        // jq's own complaint comes first; the script's line after it is what the player is shown.
        let said = String::from_utf8_lossy(&out.stderr)
            .lines()
            .filter(|l| !l.starts_with("jq: "))
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string();
        if out.status.success() {
            Ok((
                std::fs::read_to_string(root.join("game-database.json")).unwrap(),
                said,
            ))
        } else {
            Err(said)
        }
    }

    /// The Rust build and the script agree to the byte, or refuse in the same words.
    fn same(root: &Path) -> Result<Built, String> {
        let theirs = script(root);
        let ours = build(root);
        match (&ours, theirs) {
            (Ok(b), Ok((text, said))) => {
                assert_eq!(b.text, text);
                assert_eq!(b.warnings.trim(), said);
            }
            (Err(e), Err(said)) => assert_eq!(e.trim(), said),
            (o, t) => panic!(
                "the build and the script disagree: {:?} against {:?}",
                o.as_ref().map(|_| "built"),
                t.map(|_| "built")
            ),
        }
        ours
    }

    #[test]
    fn the_projects_own_games_build_to_the_scripts_exact_bytes() {
        if !have_jq() {
            return;
        }
        let t = work(&[], &[]);
        for folder in ["games", "drafts"] {
            for f in std::fs::read_dir(repo().join("data").join(folder))
                .unwrap()
                .flatten()
            {
                std::fs::copy(
                    f.path(),
                    t.path().join("data").join(folder).join(f.file_name()),
                )
                .unwrap();
            }
        }
        std::fs::copy(
            repo().join("data/owned.json"),
            t.path().join("data/owned.json"),
        )
        .unwrap();
        same(t.path()).ok();
    }

    #[test]
    fn what_the_build_adds_lands_where_jq_puts_it() {
        if !have_jq() {
            return;
        }
        // The cases from tests/unit/tools.bats that build, plus the ones the real
        // games don't reach: a retail-only game, a store with its own problem, a
        // DEL character, a name that sorts by its lower case, a null store.
        let t = work(
            &[
                ("remaster", r#"{"name":"Remaster","compatibility":"unsupported","stores":{"steam":{"id":1}},"eax":{"api":"openal","problem":"No EAX."}}"#),
                ("patched", r#"{"$schema":"x","name":"Patched","compatibility":"unsupported","stores":{"steam":{"id":2}},"eax":{"api":"directsound3d","versions":["1.0"],"problem":"An update removed it."}}"#),
                ("rolled", r#"{"name":"Rolled","compatibility":"verified","stores":{"steam":{"id":3,"beta_branch":"old"},"gog":{"id":4,"compatibility":"playable","problem":"GOG only."}},"eax":{"api":"directsound3d"}}"#),
                ("built", r#"{"name":"Built","stores":{"steam":{"id":5}},"eax":{"api":"openal","built_in":true},"install":{"alsoft_ini":{"reverb":{"boost":"3"}},"alsoft_verified":true},"game_config":{"files":{"a.ini":{"format":"ini","locations":["game_exe:a.ini"]}},"audio_settings":[{"title":"Enable EAX","reason":"r","changes":{"a.ini":{"k":"1"}},"verified":true},{"title":"Other","reason":"r","changes":{"a.ini":{"j":"1"}}}],"optional_settings":[{"title":"Opt","reason":"r","changes":{"a.ini":{"j":"1"}},"verified":true}]}}"#),
                ("retail", r#"{"name":"retail only","exe":"a.exe","marker_files":["a.dat"],"eax":{"api":"openal"}}"#),
                ("rollback", r#"{"name":"Rollback","compatibility":"playable","stores":{"steam":{"id":6,"rollback_builds":["1"]}},"eax":{"api":"openal","problem":"p"}}"#),
                ("del", "{\"name\":\"Del\",\"description\":\"a\u{7f}b é \\u2028\",\"stores\":{\"steam\":{\"id\":7,\"problem\":\"mine\"}},\"eax\":{\"api\":\"openal\",\"problem\":\"game\"}}"),
                ("nullstore", r#"{"name":"Zed","id":"other","tested":null,"stores":{"steam":null},"eax":null}"#),
                ("emptyid", r#"{"name":"Empty problem","compatibility":"verified","stores":{"steam":{"id":8,"problem":""}},"eax":{"api":"openal","problem":"game"}}"#),
            ],
            &[("draft", r#"{"name":"Draft","stores":{"steam":{"id":9}},"eax":{"api":"openal"}}"#)],
        );
        put(t.path(), "data/owned.json", r#"["rolled", "gone"]"#);
        let built = same(t.path()).unwrap();
        assert!(built.warnings.contains("gone"));
        assert!(!built.text.contains("owned"));
        assert!(!built.text.contains("\"Draft\""));
    }

    #[test]
    fn the_build_refuses_in_the_scripts_words() {
        if !have_jq() {
            return;
        }
        let refused = |games: &[(&str, &str)], extra: &[(&str, &str)]| {
            let t = work(games, &[]);
            for (f, text) in extra {
                put(t.path(), f, text);
            }
            let e = same(t.path()).unwrap_err();
            assert!(!t.path().join("game-database.json").exists());
            e
        };
        assert!(refused(&[("broken", "{ not json")], &[]).contains("broken.json"));
        let e = refused(
            &[],
            &[(
                "data/games/tested/old.json",
                r#"{"name":"Old","stores":{"steam":{"id":1}}}"#,
            )],
        );
        assert!(
            e.contains("data/games/tested/old.json")
                && e.contains(r#""compatibility": "verified""#)
        );
        let e = refused(
            &[
                (
                    "p",
                    r#"{"name":"P","compatibility":"playable","stores":{"steam":{"id":1}},"eax":{"api":"openal"}}"#,
                ),
                (
                    "u",
                    r#"{"name":"U","stores":{"steam":{"id":2},"gog":{"id":3,"compatibility":"unsupported"}},"eax":{"api":"openal"}}"#,
                ),
            ],
            &[],
        );
        assert!(
            e.contains("p.json: steam is playable") && e.contains("u.json: gog is unsupported")
        );
        let e = refused(
            &[(
                "s",
                r#"{"name":"S","stores":{"steam":{"id":1}},"eax":{"api":"openal","status":"built_in"},"install":{"alsoft_tested":true},"tested":true,
               "game_config":{"files":{"a.ini":{"format":"ini","locations":["game_exe:a.ini"]}},"audio_settings":[{"title":"Enable EAX","reason":"r","changes":{"a.ini":{"k":"1"}},"tested":true}]}}"#,
            )],
            &[],
        );
        for want in [
            "eax.status and eax.fix_in_place are replaced",
            "alsoft_tested is now install.alsoft_verified",
            "tested is replaced by compatibility",
            "settings use tested, which is now verified: Enable EAX",
        ] {
            assert!(e.contains(want), "{want}: {e}");
        }
        // The shape rules: an undefined file, true/false in a format that takes text,
        // a section where there should be none and none where one is needed.
        let e = refused(
            &[(
                "c",
                r#"{"name":"C","stores":{"steam":{"id":1}},"eax":{"api":"openal"},
               "game_config":{"files":{"a.ini":{"format":"ini","locations":["x"]},"b.cfg":{"format":"set_commands","locations":["x"]},"r.reg":{"format":"registry","locations":["x"]}},
               "audio_settings":[
                 {"title":"Undefined","reason":"r","changes":{"zzz.ini":{"k":"1"}}},
                 {"title":"Bool","reason":"r","changes":{"b.cfg":{"k":true}}},
                 {"title":"Section","reason":"r","changes":{"b.cfg":{"sec":{"k":"1"}}}},
                 {"title":"Flat","reason":"r","changes":{"r.reg":{"k":"1"}}}],
               "optional_settings":[{"title":"Ini bool","reason":"r","changes":{"a.ini":{"k":false}}}]}}"#,
            )],
            &[],
        );
        for want in [
            "\"Undefined\" changes zzz.ini, which isn't defined in game_config.files",
            "\"Bool\" uses true or false for b.cfg, which is set_commands, not key_value",
            "\"Section\" changes b.cfg with a section: set_commands takes file, key, value",
            "\"Flat\" changes r.reg without a section: registry needs file, section, key, value",
            "\"Ini bool\" uses true or false for a.ini, which is ini, not key_value",
        ] {
            assert!(e.contains(want), "{want}: {e}");
        }
        // A game with no stores needs something to be found by, and a problem if it's bad.
        let e = refused(
            &[
                ("nothing", r#"{"name":"Nothing","eax":{"api":"openal"}}"#),
                (
                    "badretail",
                    r#"{"name":"Bad","compatibility":"unsupported","exe":"a.exe","marker_files":["a"],"eax":{"api":"openal"}}"#,
                ),
            ],
            &[],
        );
        assert!(e.contains("no stores") && e.contains("it is unsupported"));
    }

    #[test]
    fn a_draft_may_lack_stores_and_exe_but_a_game_may_not() {
        if !have_jq() {
            return;
        }
        let bare = r#"{"name":"B","eax":{"api":"openal"}}"#;
        let t = work(&[], &[("b", bare)]);
        assert!(same(t.path()).is_ok());
        let t = work(&[("b", bare)], &[]);
        assert!(same(t.path()).unwrap_err().contains("no stores"));
    }

    #[test]
    fn a_game_in_games_and_drafts_both_is_refused() {
        if !have_jq() {
            return;
        }
        let game = r#"{"name":"G","stores":{"steam":{"id":1}},"eax":{"api":"openal"}}"#;
        let t = work(&[("g", game)], &[("g", game)]);
        assert!(same(t.path())
            .unwrap_err()
            .contains("both data/games and data/drafts"));
        // Drafts are checked too, though never built.
        let t = work(
            &[],
            &[(
                "d",
                r#"{"name":"D","tested":true,"stores":{"steam":{"id":1}}}"#,
            )],
        );
        assert!(same(t.path())
            .unwrap_err()
            .contains("d.json: tested is replaced"));
    }

    #[test]
    fn a_rebuild_writes_the_file_whole_and_returns_the_warnings() {
        let t = work(&[], &[]);
        put(
            t.path(),
            "data/games/a.json",
            r#"{"name":"A","stores":{"steam":{"id":1}},"eax":{"api":"openal"}}"#,
        );
        put(t.path(), "data/owned.json", r#"["gone"]"#);
        let said = rebuild(t.path()).unwrap();
        assert!(said.contains("gone"));
        let text = std::fs::read_to_string(t.path().join("game-database.json")).unwrap();
        assert!(text.starts_with("{\n  \"schema_version\": 3,") && text.ends_with("}\n"));
        assert!(!t.path().join("game-database.json.part").exists());
        // A refused build leaves the last file alone.
        put(t.path(), "data/games/b.json", "{ nope");
        assert!(rebuild(t.path()).is_err());
        assert_eq!(
            std::fs::read_to_string(t.path().join("game-database.json")).unwrap(),
            text
        );
    }
}
