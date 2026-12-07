//! The database's values in the player's words, the same wherever they're shown.

use crate::db::{ConfigFile, OnlyIf, Setting};
use crate::library::StoreKind;
use serde_json::Value;

/// The database's name for a store.
pub fn key_of(k: StoreKind) -> &'static str {
    match k {
        StoreKind::Steam => "steam",
        StoreKind::Gog => "gog",
    }
}

/// A value as the player reads it.
pub fn show_value(v: &Value) -> String {
    match v {
        Value::Null => "(removed)".into(),
        Value::Bool(true) => "on".into(),
        Value::Bool(false) => "off".into(),
        Value::String(s) if s.is_empty() => "(empty)".into(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// `folder with the game's .exe: q4base/Quake4Config.cfg`, or just the folder
/// when the path is the file's own name.
pub fn location_label(loc: &str, file: &str) -> String {
    let (base, rel) = loc.split_once(':').unwrap_or((loc, ""));
    let name = match base {
        "game_exe" | "game" => "folder with the game's .exe",
        "game_root" | "install" => "game's install folder",
        "prefix_documents" => "Documents in the Wine prefix",
        "prefix_appdata" => "AppData in the Wine prefix",
        "prefix_localappdata" => "Local AppData in the Wine prefix",
        "prefix_public_documents" => "Public Documents in the Wine prefix",
        "prefix" => "Wine prefix",
        other => other,
    };
    if rel == file || rel.is_empty() {
        name.to_string()
    } else {
        format!("{name}: {rel}")
    }
}

/// `Quake4Config.cfg (folder with the game's .exe: q4base/Quake4Config.cfg)`
pub fn file_label(name: &str, def: Option<&ConfigFile>) -> String {
    match places(name, def) {
        Some(p) => format!("{name}  ({p})"),
        None => name.to_string(),
    }
}

/// Where the file `name` is looked for, in plain words; None when the
/// database doesn't say.
pub fn places(name: &str, def: Option<&ConfigFile>) -> Option<String> {
    let def = def.filter(|d| !d.locations.is_empty())?;
    let places: Vec<String> = def
        .locations
        .iter()
        .map(|l| location_label(l, name))
        .collect();
    let joiner = if def.all_locations { " and " } else { " or " };
    Some(places.join(joiner))
}

pub fn speaker_name(s: &str) -> &str {
    match s {
        "stereo" => "Stereo",
        "headphones" => "Headphones",
        "matrix" => "Matrix encoding",
        "surround" => "Surround (any layout)",
        "quad" => "Quad (4.0)",
        "surround51" => "Surround 5.1",
        "surround61" => "Surround 6.1",
        "surround71" => "Surround 7.1",
        other => other,
    }
}

/// What a known alsoft.ini key does, in plain words.
pub fn alsoft_help(section: &str, key: &str) -> Option<&'static str> {
    Some(match (section, key) {
        ("reverb", "boost") => "Makes all reverb louder by this many decibels.",
        ("general", "sources") => "How many sounds the game can play at once.",
        ("general", "frequency") => "The sample rate the sound is mixed at, in Hz.",
        ("general", "default-reverb") => {
            "The reverb preset used where the game doesn't choose one."
        }
        ("general", "resampler") => "How sounds at another sample rate are converted.",
        _ => return None,
    })
}

/// A setting this store's build is offered: all of them, unless it names stores.
pub fn offered(s: &Setting, k: StoreKind) -> bool {
    match s.only_if.as_ref().and_then(|o| o.stores.as_ref()) {
        None => true,
        Some(_) => OnlyIf::list(&s.only_if.as_ref().and_then(|o| o.stores.clone()))
            .iter()
            .any(|x| x == key_of(k)),
    }
}

/// `2000-06-23` as `23 June 2000`; `2000-06` as `June 2000`; `2000` as it is.
pub fn release_date(s: &str) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let mut parts = s.split('-');
    let (y, m, d) = (parts.next().unwrap_or(""), parts.next(), parts.next());
    let month = m
        .and_then(|m| m.parse::<usize>().ok())
        .and_then(|m| MONTHS.get(m.wrapping_sub(1)));
    match (d.and_then(|d| d.parse::<u32>().ok()), month) {
        (Some(d), Some(month)) => format!("{d} {month} {y}"),
        (_, Some(month)) => format!("{month} {y}"),
        _ => y.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn location_labels_use_plain_words() {
        assert_eq!(
            location_label("game_exe:a.cfg", "a.cfg"),
            "folder with the game's .exe"
        );
        assert_eq!(
            location_label("game_root:sub/a.cfg", "a.cfg"),
            "game's install folder: sub/a.cfg"
        );
        assert_eq!(location_label("prefix:user.reg", "user.reg"), "Wine prefix");
    }

    #[test]
    fn release_dates_read_in_full_when_the_day_is_known() {
        assert_eq!(release_date("2000-06-23"), "23 June 2000");
        assert_eq!(release_date("2000-06"), "June 2000");
        assert_eq!(release_date("2000"), "2000");
    }
}
