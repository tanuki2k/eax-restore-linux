//! What has already been sent, so a profile isn't offered again until it's
//! edited. Kept beside `gui.json`, never in the game files (a download of the
//! project's files must not mistake a sent edit for upstream's).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The file beside the window's own settings.
pub fn file(gui_config: &Path) -> PathBuf {
    gui_config.with_file_name("submitted.json")
}

/// Profile id to the hash of the file as it was sent.
pub fn load(file: &Path) -> BTreeMap<String, String> {
    std::fs::read(file)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn mark(file: &Path, id: &str, hash: &str) -> Result<(), String> {
    let mut all = load(file);
    all.insert(id.to_string(), hash.to_string());
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
    std::fs::write(file, text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_reads_back_and_keeps_the_others() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("submitted.json");
        mark(&f, "a", "h1").unwrap();
        mark(&f, "b", "h2").unwrap();
        mark(&f, "a", "h3").unwrap();
        let m = load(&f);
        assert_eq!(m.get("a").map(String::as_str), Some("h3"));
        assert_eq!(m.get("b").map(String::as_str), Some("h2"));
    }

    #[test]
    fn a_missing_or_unreadable_file_reads_as_empty() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("submitted.json");
        assert!(load(&f).is_empty());
        std::fs::write(&f, "not json").unwrap();
        assert!(load(&f).is_empty());
    }

    #[test]
    fn the_file_sits_beside_the_window_settings() {
        assert_eq!(
            file(Path::new("/c/eax-restore-linux/gui.json")),
            Path::new("/c/eax-restore-linux/submitted.json")
        );
    }
}
