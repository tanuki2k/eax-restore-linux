//! The player's SteamGridDB key. Like Heroic, it goes in the system's secret
//! store (the desktop's wallet) and `gui.json` only records that it's there.
//! With no wallet running it falls back to the file, readable by the player
//! only. It's only ever read here and passed to curl; the window can ask
//! whether one is set, never what it is.

use std::path::Path;

const FIELD: &str = "steamgriddb_key";
/// What `gui.json` holds when the key itself is in the wallet.
const IN_WALLET: &str = "keyring:v1";

/// Somewhere to keep a secret. The wallet in the app, a map in the tests.
pub trait Vault {
    fn get(&self) -> Option<String>;
    fn set(&self, secret: &str) -> bool;
    fn delete(&self);
}

pub struct Wallet;

impl Wallet {
    fn entry() -> Option<keyring::Entry> {
        keyring::Entry::new("eax-restore-linux", "steamgriddb-key").ok()
    }
}

impl Vault for Wallet {
    fn get(&self) -> Option<String> {
        Self::entry()?.get_password().ok()
    }
    fn set(&self, secret: &str) -> bool {
        Self::entry().is_some_and(|e| e.set_password(secret).is_ok())
    }
    fn delete(&self) {
        if let Some(e) = Self::entry() {
            let _ = e.delete_credential();
        }
    }
}

fn read(file: &Path) -> serde_json::Value {
    std::fs::read(file)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}))
}

fn write(file: &Path, all: &serde_json::Value) -> Result<(), String> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(all).map_err(|e| e.to_string())?;
    let part = file.with_extension("json.part");
    std::fs::write(&part, text + "\n").map_err(|e| e.to_string())?;
    // The file may hold the key itself, so only the player can read it.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| e.to_string())?;
    }
    std::fs::rename(&part, file).map_err(|e| e.to_string())
}

/// The saved key, trimmed; None when there isn't one. A key an older version
/// left in the file is moved into the wallet.
pub fn load_with(vault: &dyn Vault, file: &Path) -> Option<String> {
    let all = read(file);
    let stored = all.get(FIELD)?.as_str()?.trim().to_string();
    if stored.is_empty() {
        return None;
    }
    if stored == IN_WALLET {
        return vault
            .get()
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty());
    }
    if vault.set(&stored) {
        let mut moved = all;
        moved[FIELD] = serde_json::Value::String(IN_WALLET.to_string());
        let _ = write(file, &moved);
    }
    Some(stored)
}

/// Saves the key, or removes it when it's blank, keeping everything else in
/// the file. A key that could end a line in curl's config is refused.
pub fn save_with(vault: &dyn Vault, file: &Path, key: &str) -> Result<(), String> {
    let key = key.trim();
    if key.chars().any(|c| matches!(c, '\n' | '\r' | '"' | '\\')) {
        return Err("That doesn't look like a SteamGridDB key.".to_string());
    }
    let mut all = read(file);
    if key.is_empty() {
        vault.delete();
        all.as_object_mut().map(|o| o.remove(FIELD));
    } else if vault.set(key) {
        all[FIELD] = serde_json::Value::String(IN_WALLET.to_string());
    } else {
        // No wallet running: keep it in the file, as Heroic does.
        all[FIELD] = serde_json::Value::String(key.to_string());
    }
    write(file, &all)
}

pub fn load(file: &Path) -> Option<String> {
    load_with(&Wallet, file)
}

pub fn save(file: &Path, key: &str) -> Result<(), String> {
    save_with(&Wallet, file, key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// A wallet in memory; `open: false` is a desktop with no wallet running.
    struct Mem {
        open: bool,
        held: RefCell<Option<String>>,
    }
    impl Mem {
        fn new(open: bool) -> Mem {
            Mem {
                open,
                held: RefCell::new(None),
            }
        }
    }
    impl Vault for Mem {
        fn get(&self) -> Option<String> {
            self.open.then(|| self.held.borrow().clone()).flatten()
        }
        fn set(&self, s: &str) -> bool {
            if self.open {
                *self.held.borrow_mut() = Some(s.to_string());
            }
            self.open
        }
        fn delete(&self) {
            *self.held.borrow_mut() = None;
        }
    }

    fn text(f: &Path) -> String {
        std::fs::read_to_string(f).unwrap_or_default()
    }

    #[test]
    fn a_saved_key_goes_in_the_wallet_and_the_file_only_says_so() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("cfg/gui.json");
        let v = Mem::new(true);
        assert_eq!(load_with(&v, &f), None);
        save_with(&v, &f, "  abc123  ").unwrap();
        assert_eq!(load_with(&v, &f).as_deref(), Some("abc123"));
        assert_eq!(v.held.borrow().as_deref(), Some("abc123"));
        assert!(!text(&f).contains("abc123"), "{}", text(&f));
        assert!(text(&f).contains(IN_WALLET));
    }

    #[test]
    fn with_no_wallet_the_key_is_kept_in_the_file_for_the_player_only() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("gui.json");
        let v = Mem::new(false);
        save_with(&v, &f, "abc123").unwrap();
        assert_eq!(load_with(&v, &f).as_deref(), Some("abc123"));
        assert!(text(&f).contains("abc123"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&f).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }

    #[test]
    fn a_key_an_older_version_left_in_the_file_moves_into_the_wallet() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("gui.json");
        std::fs::write(&f, r#"{"steamgriddb_key":"old-key"}"#).unwrap();
        let v = Mem::new(true);
        assert_eq!(load_with(&v, &f).as_deref(), Some("old-key"));
        assert!(!text(&f).contains("old-key"));
        assert_eq!(load_with(&v, &f).as_deref(), Some("old-key"));
    }

    #[test]
    fn a_wallet_that_has_lost_the_key_reads_as_no_key() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("gui.json");
        let v = Mem::new(true);
        save_with(&v, &f, "abc").unwrap();
        v.delete();
        assert_eq!(load_with(&v, &f), None);
    }

    #[test]
    fn an_empty_key_removes_it_everywhere() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("gui.json");
        let v = Mem::new(true);
        save_with(&v, &f, "abc").unwrap();
        save_with(&v, &f, "   ").unwrap();
        assert_eq!(load_with(&v, &f), None);
        assert_eq!(*v.held.borrow(), None);
        assert!(!text(&f).contains(FIELD));
    }

    #[test]
    fn the_editors_settings_survive_a_save() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("gui.json");
        std::fs::write(&f, r#"{"editor":{"enabled":true,"clone":"/x"}}"#).unwrap();
        save_with(&Mem::new(true), &f, "abc").unwrap();
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
        assert_eq!(v["editor"]["enabled"], true);
        assert_eq!(v["editor"]["clone"], "/x");
        assert_eq!(v[FIELD], IN_WALLET);
    }

    #[test]
    fn a_key_with_a_line_break_or_quote_is_refused() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("gui.json");
        let v = Mem::new(true);
        for bad in ["a\nb", "a\"b", "a\\b", "a\rb"] {
            assert!(save_with(&v, &f, bad).is_err(), "{bad:?}");
        }
        assert_eq!(load_with(&v, &f), None);
        assert_eq!(*v.held.borrow(), None);
    }
}
