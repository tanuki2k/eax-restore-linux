//! The player's SteamGridDB key, kept in `gui.json` beside the editor's
//! settings. It is only ever read here and passed to curl; the window can ask
//! whether one is set, never what it is.

use std::path::Path;

const FIELD: &str = "steamgriddb_key";

/// The saved key, trimmed; None when there isn't one.
pub fn load(file: &Path) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    let key = v.get(FIELD)?.as_str()?.trim();
    (!key.is_empty()).then(|| key.to_string())
}

/// Saves the key, or removes it when it's blank, keeping everything else in
/// the file. A key that could end a line in curl's config is refused.
pub fn save(file: &Path, key: &str) -> Result<(), String> {
    let key = key.trim();
    if key.chars().any(|c| matches!(c, '\n' | '\r' | '"' | '\\')) {
        return Err("That doesn't look like a SteamGridDB key.".to_string());
    }
    let mut all = std::fs::read(file)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    if key.is_empty() {
        all.as_object_mut().map(|o| o.remove(FIELD));
    } else {
        all[FIELD] = serde_json::Value::String(key.to_string());
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
    let part = file.with_extension("json.part");
    std::fs::write(&part, text + "\n").map_err(|e| e.to_string())?;
    // The key is a secret, so only the player can read the file.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| e.to_string())?;
    }
    std::fs::rename(&part, file).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_key_is_read_back_trimmed() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("cfg/gui.json");
        assert_eq!(load(&f), None);
        save(&f, "  abc123  ").unwrap();
        assert_eq!(load(&f).as_deref(), Some("abc123"));
    }

    #[test]
    fn an_empty_key_removes_it() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("gui.json");
        save(&f, "abc").unwrap();
        save(&f, "   ").unwrap();
        assert_eq!(load(&f), None);
    }

    #[test]
    fn the_editors_settings_survive_a_save() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("gui.json");
        std::fs::write(&f, r#"{"editor":{"enabled":true,"clone":"/x"}}"#).unwrap();
        save(&f, "abc").unwrap();
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
        assert_eq!(v["editor"]["enabled"], true);
        assert_eq!(v["editor"]["clone"], "/x");
        assert_eq!(v["steamgriddb_key"], "abc");
    }

    #[test]
    fn a_key_with_a_line_break_or_quote_is_refused() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("gui.json");
        for bad in ["a\nb", "a\"b", "a\\b", "a\rb"] {
            assert!(save(&f, bad).is_err(), "{bad:?}");
        }
        assert_eq!(load(&f), None);
    }
}
