//! Values in a profile that look like they came from the sender's own
//! computer, found before anything is sent.

use serde::Serialize;
use serde_json::Value;

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    #[serde(rename = "where")]
    pub where_: String,
    pub value: String,
    pub why: String,
}

/// Every string and key in the profile that holds the sender's home folder or
/// user name, a path under someone's home folder, or a long number (a key or
/// an account ID). Store IDs are JSON numbers, so they never match.
pub fn findings(game: &Value, home: &str, user: &str) -> Vec<Finding> {
    let mut out = vec![];
    walk(game, "", &mut |where_, text| {
        if let Some(why) = reason(text, home, user) {
            out.push(Finding {
                where_: if where_.is_empty() {
                    "(root)".into()
                } else {
                    where_.to_string()
                },
                value: text.chars().take(120).collect(),
                why: why.to_string(),
            });
        }
    });
    out
}

/// Calls `f` with the path and text of every string and every key.
fn walk(node: &Value, path: &str, f: &mut dyn FnMut(&str, &str)) {
    match node {
        Value::String(s) => f(path, s),
        Value::Object(m) => {
            for (k, v) in m {
                f(&format!("{path}/{k} (key)"), k);
                walk(v, &format!("{path}/{k}"), f);
            }
        }
        Value::Array(a) => {
            for (i, v) in a.iter().enumerate() {
                walk(v, &format!("{path}/{i}"), f);
            }
        }
        _ => {}
    }
}

fn reason(text: &str, home: &str, user: &str) -> Option<&'static str> {
    if !home.is_empty() && home != "/" && text.contains(home) {
        Some("contains your home folder")
    } else if text.contains("/home/") || windows_users_path(text) {
        Some("contains a path to someone's home folder")
    } else if user.chars().count() > 2 && has_word(text, user) {
        Some("contains your user name")
    } else if has_digit_run(text, 9) {
        Some("contains a long number (a key or an account ID?)")
    } else {
        None
    }
}

/// `C:\Users\` with any drive letter.
fn windows_users_path(text: &str) -> bool {
    let b = text.as_bytes();
    text.match_indices(":\\Users\\")
        .any(|(i, _)| i > 0 && b[i - 1].is_ascii_alphabetic())
}

/// `word` with no letter or digit right before or after it.
fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(i, m)| {
        let before = text[..i].chars().next_back();
        let after = text[i + m.len()..].chars().next();
        !before.is_some_and(|c| c.is_ascii_alphanumeric())
            && !after.is_some_and(|c| c.is_ascii_alphanumeric())
    })
}

fn has_digit_run(text: &str, n: usize) -> bool {
    let mut run = 0;
    for c in text.chars() {
        run = if c.is_ascii_digit() { run + 1 } else { 0 };
        if run >= n {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn why(game: Value) -> Vec<String> {
        findings(&game, "/home/ben", "ben")
            .into_iter()
            .map(|f| f.why)
            .collect()
    }

    #[test]
    fn a_home_folder_is_found() {
        let f = findings(
            &json!({"notes": ["Saved in /home/ben/Games/q4"]}),
            "/home/ben",
            "zed",
        );
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].why, "contains your home folder");
        assert_eq!(f[0].where_, "/notes/0");
    }

    #[test]
    fn a_path_under_slash_home_is_found() {
        let f = findings(&json!({"a": "/home/someone/x"}), "/home/ben", "zed");
        assert_eq!(f[0].why, "contains a path to someone's home folder");
    }

    #[test]
    fn a_windows_users_path_is_found() {
        let f = findings(&json!({"a": "C:\\Users\\Sam\\Desktop"}), "/home/ben", "zed");
        assert_eq!(f[0].why, "contains a path to someone's home folder");
    }

    #[test]
    fn a_user_name_is_found_as_a_whole_word() {
        assert_eq!(
            why(json!({"a": "ben's notes"})),
            ["contains your user name"]
        );
        assert!(why(json!({"a": "a bench"})).is_empty());
    }

    #[test]
    fn a_short_user_name_is_ignored() {
        assert!(findings(&json!({"a": "al was here"}), "/home/al", "al").is_empty());
    }

    #[test]
    fn a_run_of_nine_digits_is_found() {
        assert_eq!(
            why(json!({"a": "key 123456789"})),
            ["contains a long number (a key or an account ID?)"]
        );
        assert!(why(json!({"a": "key 12345678"})).is_empty());
    }

    #[test]
    fn store_ids_that_are_numbers_never_match() {
        assert!(why(json!({"stores": {"steam": {"id": 1234567890123u64}}})).is_empty());
    }

    #[test]
    fn keys_are_checked_too() {
        let f = findings(&json!({"/home/ben/x": 1}), "/home/ben", "zed");
        assert_eq!(f.len(), 1);
        assert!(f[0].where_.ends_with("(key)"));
    }

    #[test]
    fn a_value_is_cut_to_120_characters() {
        let long = format!("/home/ben/{}", "a".repeat(300));
        let f = findings(&json!({"a": long}), "/home/ben", "zed");
        assert_eq!(f[0].value.chars().count(), 120);
    }
}
