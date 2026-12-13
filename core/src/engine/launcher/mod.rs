//! A game's settings in its launcher: Steam's launch options in
//! localconfig.vdf, Heroic's environment variables in GamesConfig, Irori's DLL
//! overrides in games/<runner>/<app>.json, Faugus's launch arguments in
//! games.json and Lutris's DLL overrides table in the game's YAML, where the
//! DLL override (WINEDLLOVERRIDES) goes, and for the first four the sound-log
//! variables too. Ports of `src/launcher-config.sh` and the change half of
//! `src/dsoal-log-flow.sh`.

pub mod changes;
pub mod control;
pub mod faugus;
pub mod heroic;
pub mod irori;
pub mod lutris;
pub mod options;
pub mod target;
pub mod vdf;

use serde_json::Value;

/// The environment variable the DLL override goes in.
pub const OVERRIDE_VAR: &str = "WINEDLLOVERRIDES";

/// What a launcher's settings file holds for a game. Heroic and Irori both
/// report all three: the two launchers keep one file per game, and a file
/// that isn't a settings object at all is the third case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvValue {
    /// No file, no settings for the game, or a file jq can't read.
    NoApp,
    Absent,
    Set(String),
}

pub(super) fn text(v: &Value) -> Option<String> {
    match v {
        // jq's `// "__ABSENT__"` also catches false.
        Value::Null | Value::Bool(false) => None,
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    }
}

/// The game's value for an environment variable, from the settings object
/// Heroic and Irori both keep: one list, `enviromentOptions` (Heroic's
/// spelling, kept by Irori too), of `{"key": …, "value": …}` objects, where
/// the first entry for the variable wins.
pub(super) fn read_env(settings: &serde_json::Map<String, Value>, var: &str) -> EnvValue {
    let options: Vec<&Value> = match settings.get("enviromentOptions") {
        None | Some(Value::Null) | Some(Value::Bool(false)) => Vec::new(),
        Some(Value::Array(a)) => a.iter().collect(),
        Some(Value::Object(o)) => o.values().collect(),
        // jq can't iterate anything else, and the script falls back.
        Some(_) => return EnvValue::NoApp,
    };
    let mut first = None;
    for o in options {
        // `.key` on anything but an object or null stops jq.
        let key = match o {
            Value::Object(m) => m.get("key"),
            Value::Null => None,
            _ => return EnvValue::NoApp,
        };
        if first.is_none() && key == Some(&Value::String(var.to_string())) {
            first = Some(o.get("value").cloned().unwrap_or(Value::Null));
        }
    }
    match first.as_ref().and_then(text) {
        Some(s) => EnvValue::Set(s),
        None => EnvValue::Absent,
    }
}

/// jq's layout: two-space indents, `"key": value`, and empty lists and
/// objects as `[]` and `{}`. Heroic and Irori write their files this way
/// too, so a file the script has only added a key to stays byte-identical
/// apart from that key.
pub(super) fn jq_text(v: &Value) -> String {
    let mut buf = Vec::new();
    let fmt = serde_json::ser::PrettyFormatter::with_indent(b"  ");
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, fmt);
    serde::Serialize::serialize(v, &mut ser).expect("a JSON value serialises");
    String::from_utf8(buf).expect("serde_json writes UTF-8")
}
