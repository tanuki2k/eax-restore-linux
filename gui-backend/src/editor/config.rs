//! The window's own settings for Editor mode, in `gui.json` beside the preferences file
//! `gui.json`, which this never touches.

use super::files::{self, Home};
use super::plain;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const SAVE_FAILED: &str = "Couldn't save the editor settings";

#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq, Eq)]
#[serde(default)]
pub struct EditorConfig {
    pub enabled: bool,
    /// A clone of the project to edit instead of the app's own copy.
    pub clone: Option<PathBuf>,
    /// The Library reads the database rebuilt here instead of the downloaded one.
    pub in_library: bool,
}

/// `$XDG_CONFIG_HOME/eax-restore-linux/gui.json`, else under `~/.config`.
pub fn path(home: &Path) -> PathBuf {
    use eax_restore::engine::roots::{own_dir, OwnDir};
    own_dir(home, OwnDir::Config)
        .or_else(|| {
            std::env::var_os("XDG_CONFIG_HOME")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        })
        .unwrap_or_else(|| home.join(".config"))
        .join("eax-restore-linux/gui.json")
}

pub fn load(file: &Path) -> EditorConfig {
    std::fs::read(file)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v.get("editor").cloned())
        .and_then(|e| serde_json::from_value(e).ok())
        .unwrap_or_default()
}

/// Saves the editor's settings, keeping anything else in the file as it was.
pub fn save(file: &Path, cfg: &EditorConfig) -> Result<(), String> {
    let mut all = std::fs::read(file)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    // Keys this version doesn't know inside "editor" stay too.
    let mut editor = all
        .get("editor")
        .cloned()
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    let mine = serde_json::to_value(cfg).map_err(|_| SAVE_FAILED.to_string())?;
    if let (Some(e), Some(m)) = (editor.as_object_mut(), mine.as_object()) {
        e.extend(m.clone());
    }
    all["editor"] = editor;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| plain::io(SAVE_FAILED, &e))?;
    }
    let text = serde_json::to_string_pretty(&all).map_err(|_| SAVE_FAILED.to_string())?;
    let part = file.with_extension("json.part");
    // Kept owner-only if it was: it may hold an artwork key.
    std::fs::write(&part, "").map_err(|e| plain::io(SAVE_FAILED, &e))?;
    if let Ok(meta) = std::fs::metadata(file) {
        std::fs::set_permissions(&part, meta.permissions())
            .map_err(|e| plain::io(SAVE_FAILED, &e))?;
    }
    std::fs::write(&part, text + "\n").map_err(|e| plain::io(SAVE_FAILED, &e))?;
    std::fs::rename(&part, file).map_err(|e| plain::io(SAVE_FAILED, &e))
}

/// Which game files the editor works on.
pub fn home(cfg: &EditorConfig, data_home: &Path) -> Home {
    match &cfg.clone {
        Some(c) => Home::Clone(c.clone()),
        None => Home::Own(files::own_dir(data_home)),
    }
}

/// The database the Library should read instead of the downloaded one, when the user asked for it in
/// Editor mode. None until one has been built there.
pub fn library_database(file: &Path, data_home: &Path) -> Option<PathBuf> {
    let cfg = load(file);
    if !(cfg.enabled && cfg.in_library) {
        return None;
    }
    let built = home(&cfg, data_home).root().join("game-database.json");
    built.is_file().then_some(built)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_editor_is_off_by_default() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(load(&tmp.path().join("nope.json")), EditorConfig::default());
        std::fs::write(tmp.path().join("bad.json"), "{nope").unwrap();
        assert!(!load(&tmp.path().join("bad.json")).enabled);
    }

    #[test]
    fn config_round_trips_and_keeps_unknown_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("sub/gui.json");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(
            &f,
            r#"{"theme": "dark", "editor": {"enabled": false, "later": 1}}"#,
        )
        .unwrap();
        let cfg = EditorConfig {
            enabled: true,
            clone: Some("/x/clone".into()),
            in_library: false,
        };
        save(&f, &cfg).unwrap();
        assert_eq!(load(&f), cfg);
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
        assert_eq!(v["theme"], "dark");
        assert_eq!(v["editor"]["later"], 1);
    }

    #[cfg(unix)]
    #[test]
    fn an_owner_only_settings_file_stays_that_way() {
        use std::os::unix::fs::PermissionsExt;
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("gui.json");
        std::fs::write(&f, "{}").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600)).unwrap();
        let mode = || std::fs::metadata(&f).unwrap().permissions().mode() & 0o777;
        save(&f, &EditorConfig::default()).unwrap();
        assert_eq!(mode(), 0o600);
        crate::state::update_prefs(&f, |m| {
            m.insert("theme".into(), "brass".into());
        })
        .unwrap();
        assert_eq!(mode(), 0o600);
    }

    #[test]
    fn the_library_reads_a_built_database_only_when_asked() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("gui.json");
        let clone = t.path().join("clone");
        std::fs::create_dir(&clone).unwrap();
        let mut cfg = EditorConfig {
            enabled: true,
            clone: Some(clone.clone()),
            in_library: true,
        };
        let asked = |cfg: &EditorConfig| {
            save(&f, cfg).unwrap();
            library_database(&f, t.path())
        };
        assert_eq!(asked(&cfg), None, "nothing built yet");
        std::fs::write(clone.join("game-database.json"), "{}").unwrap();
        assert_eq!(asked(&cfg), Some(clone.join("game-database.json")));
        cfg.in_library = false;
        assert_eq!(asked(&cfg), None);
        cfg.in_library = true;
        cfg.enabled = false;
        assert_eq!(asked(&cfg), None);
    }

    #[test]
    fn save_creates_the_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("new/dir/gui.json");
        save(
            &f,
            &EditorConfig {
                enabled: true,
                clone: None,
                in_library: false,
            },
        )
        .unwrap();
        assert!(load(&f).enabled);
    }

    #[test]
    fn home_is_the_clone_when_one_is_named() {
        let own = home(&EditorConfig::default(), Path::new("/h"));
        assert_eq!(own.root(), files::own_dir(Path::new("/h")));
        assert!(matches!(own, Home::Own(_)));
        let c = home(
            &EditorConfig {
                enabled: true,
                clone: Some("/c".into()),
                in_library: false,
            },
            Path::new("/h"),
        );
        assert!(matches!(c, Home::Clone(_)));
        assert_eq!(c.root(), Path::new("/c"));
    }
}
