//! A game's environment variables in Faugus's `games.json`, in the game's
//! `launch_arguments` text: one `NAME=value` per line, put in front of the
//! command Faugus runs, so each one is an environment variable for the game.
//! The text after the exe (`game_arguments`) is never touched. Faugus writes
//! the file with four-space indents and no trailing newline, and so does this.
//! Ports of `faugus_get_env` and `faugus_set_env` in `src/launcher-config.sh`.

use super::heroic::EnvValue;
use anyhow::{bail, Result};
use serde_json::Value;
use std::path::Path;

/// The game's entry: the one with this `gameid`, in a list or in an object
/// of games, as `_faugus_records` reads either.
fn game_mut<'a>(root: &'a mut Value, gameid: &str) -> Option<&'a mut Value> {
    let games: Vec<&mut Value> = match root {
        Value::Array(a) => a.iter_mut().collect(),
        Value::Object(o) => o.values_mut().collect(),
        _ => return None,
    };
    games
        .into_iter()
        .find(|g| g.get("gameid").and_then(Value::as_str) == Some(gameid))
}

/// The value on a `NAME=value` line, with the quotes Faugus's own parser
/// would take off.
fn line_value(line: &str, var: &str) -> Option<String> {
    let rest = line.trim().strip_prefix(var)?.strip_prefix('=')?;
    let unquoted = match (rest.chars().next(), rest.chars().last()) {
        (Some('"'), Some('"')) | (Some('\''), Some('\'')) if rest.len() >= 2 => {
            &rest[1..rest.len() - 1]
        }
        _ => rest,
    };
    Some(unquoted.to_string())
}

fn is_var_line(line: &str, var: &str) -> bool {
    line.trim()
        .strip_prefix(var)
        .is_some_and(|r| r.starts_with('='))
}

/// The line for a variable: quoted when the value has anything a shell would
/// split on (`;` in a DLL override list, or a space).
fn assignment(var: &str, value: &str) -> String {
    if value.contains([';', ' ', '\t']) {
        format!("{var}=\"{value}\"")
    } else {
        format!("{var}={value}")
    }
}

pub fn get_env(path: &Path, gameid: &str, var: &str) -> EnvValue {
    let Some(mut v) = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        return EnvValue::NoApp;
    };
    let Some(game) = game_mut(&mut v, gameid) else {
        return EnvValue::NoApp;
    };
    let args = game
        .get("launch_arguments")
        .and_then(Value::as_str)
        .unwrap_or("");
    match args.lines().find_map(|l| line_value(l, var)) {
        Some(s) => EnvValue::Set(s),
        None => EnvValue::Absent,
    }
}

/// Sets the variable's line (adding it at the end when it isn't there) or
/// with `None` takes every line for it out. Every other line stays as it was.
pub fn set_env(data: &str, gameid: &str, var: &str, value: Option<&str>) -> Result<String> {
    let mut v: Value = serde_json::from_str(data)?;
    let Some(game) = game_mut(&mut v, gameid) else {
        bail!("Faugus has no game with that ID");
    };
    let Some(game) = game.as_object_mut() else {
        bail!("the game's entry isn't a JSON object");
    };
    let current = match game.get("launch_arguments") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(_) => bail!("launch_arguments isn't text"),
    };
    let mut lines: Vec<String> = current.lines().map(str::to_string).collect();
    match value {
        None => lines.retain(|l| !is_var_line(l, var)),
        Some(val) => {
            let new = assignment(var, val);
            match lines.iter().position(|l| is_var_line(l, var)) {
                Some(at) => {
                    lines[at] = new;
                    // A second line for the same variable would win or lose by
                    // chance, so only the first stays.
                    let mut seen = false;
                    lines.retain(|l| {
                        let this = is_var_line(l, var);
                        let keep = !(this && seen);
                        seen |= this;
                        keep
                    });
                }
                None => lines.push(new),
            }
        }
    }
    game.insert("launch_arguments".into(), Value::String(lines.join("\n")));
    Ok(pretty(&v))
}

fn pretty(v: &Value) -> String {
    let mut buf = Vec::new();
    let fmt = serde_json::ser::PrettyFormatter::with_indent(b"    ");
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, fmt);
    serde::Serialize::serialize(v, &mut ser).expect("a JSON value serialises");
    String::from_utf8(buf).expect("serde_json writes UTF-8")
}

pub fn set_env_file(path: &Path, gameid: &str, var: &str, value: Option<&str>) -> Result<()> {
    let data = std::fs::read_to_string(path)?;
    let out = set_env(&data, gameid, var, value)?;
    crate::engine::files::write_through_temp(path, out.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAMES: &str = r#"[
    {
        "gameid": "abc",
        "title": "Rune",
        "launch_arguments": "GAMEID=umu-1\nWINE_X=1",
        "game_arguments": "-d3d11"
    },
    {
        "gameid": "other",
        "title": "Other"
    }
]"#;

    fn file(tmp: &tempfile::TempDir, text: &str) -> std::path::PathBuf {
        let f = tmp.path().join("games.json");
        std::fs::write(&f, text).unwrap();
        f
    }

    #[test]
    fn reads_a_line_and_tells_absent_from_no_game() {
        let tmp = tempfile::tempdir().unwrap();
        let f = file(&tmp, GAMES);
        assert_eq!(get_env(&f, "abc", "WINE_X"), EnvValue::Set("1".into()));
        assert_eq!(get_env(&f, "abc", "WINEDLLOVERRIDES"), EnvValue::Absent);
        assert_eq!(get_env(&f, "other", "WINEDLLOVERRIDES"), EnvValue::Absent);
        assert_eq!(get_env(&f, "missing", "WINE_X"), EnvValue::NoApp);
        assert_eq!(
            get_env(&tmp.path().join("none.json"), "abc", "A"),
            EnvValue::NoApp
        );
    }

    #[test]
    fn a_list_is_quoted_and_everything_else_is_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let f = file(&tmp, GAMES);
        set_env_file(
            &f,
            "abc",
            "WINEDLLOVERRIDES",
            Some("dsound=n,b;openal32=n,b"),
        )
        .unwrap();
        let text = std::fs::read_to_string(&f).unwrap();
        assert!(text.contains(
            r#""launch_arguments": "GAMEID=umu-1\nWINE_X=1\nWINEDLLOVERRIDES=\"dsound=n,b;openal32=n,b\"""#
        ));
        assert!(text.contains(r#""game_arguments": "-d3d11""#));
        assert!(text.starts_with("[\n    {\n        \"gameid\""));
        assert!(!text.ends_with('\n'));
        assert_eq!(
            get_env(&f, "abc", "WINEDLLOVERRIDES"),
            EnvValue::Set("dsound=n,b;openal32=n,b".into())
        );
        // Replacing keeps one line, in the same place.
        set_env_file(&f, "abc", "WINEDLLOVERRIDES", Some("dsound=n,b")).unwrap();
        let text = std::fs::read_to_string(&f).unwrap();
        assert_eq!(text.matches("WINEDLLOVERRIDES").count(), 1);
        set_env_file(&f, "abc", "WINEDLLOVERRIDES", None).unwrap();
        assert_eq!(get_env(&f, "abc", "WINEDLLOVERRIDES"), EnvValue::Absent);
        assert_eq!(get_env(&f, "abc", "WINE_X"), EnvValue::Set("1".into()));
    }

    #[test]
    fn a_game_with_no_launch_arguments_gets_the_key() {
        let tmp = tempfile::tempdir().unwrap();
        let f = file(&tmp, GAMES);
        set_env_file(&f, "other", "WINEDLLOVERRIDES", Some("dsound=n,b")).unwrap();
        assert_eq!(
            get_env(&f, "other", "WINEDLLOVERRIDES"),
            EnvValue::Set("dsound=n,b".into())
        );
        assert!(set_env_file(&f, "missing", "A", Some("1")).is_err());
    }
}
