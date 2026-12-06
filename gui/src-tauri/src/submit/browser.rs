//! The browser route: GitHub's new-file page with the profile filled in.

use super::send::Target;
use serde::Serialize;

/// GitHub's new-file page takes the content in the address, and cuts off a
/// longer one.
const URL_LIMIT: usize = 7000;

#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct Page {
    pub url: String,
    /// The profile, when it's too long for the address: the player pastes it in.
    pub json: Option<String>,
    /// The project already has this profile, so the page is GitHub's edit page and the player pastes the profile over the old text.
    pub replaces: bool,
}

pub fn page(t: &Target, id: &str, text: &str, exists: bool) -> Page {
    if exists {
        // GitHub's edit page can't be filled in from the address, so the
        // player pastes the profile over the old text.
        return Page {
            url: format!(
                "https://github.com/{}/edit/{}/data/games/{id}.json",
                t.upstream, t.base
            ),
            json: Some(text.to_string()),
            replaces: true,
        };
    }
    let plain = format!(
        "https://github.com/{}/new/{}?filename={}",
        t.upstream,
        t.base,
        encode(&format!("data/games/{id}.json"))
    );
    let full = format!("{plain}&value={}", encode(text));
    if full.len() <= URL_LIMIT {
        Page {
            url: full,
            json: None,
            replaces: false,
        }
    } else {
        Page {
            url: plain,
            json: Some(text.to_string()),
            replaces: false,
        }
    }
}

/// Whether the project already has this profile, asked of GitHub without a
/// sign-in. A 404 and an unreachable GitHub both read as "no": the new-file
/// page is the safe guess.
pub fn project_has(get: &dyn Fn(&str) -> Result<Vec<u8>, String>, t: &Target, id: &str) -> bool {
    get(&format!(
        "https://raw.githubusercontent.com/{}/{}/data/games/{id}.json",
        t.upstream, t.base
    ))
    .is_ok()
}

/// Everything but letters, digits and `-_.~` as `%XX` bytes.
fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target() -> Target {
        Target {
            upstream: "tanuki2k/eax-restore-linux".into(),
            base: "dev".into(),
        }
    }

    #[test]
    fn a_short_profile_is_in_the_address() {
        let p = page(&target(), "q4", "{\"a\":1}\n", false);
        assert!(p.url.starts_with(
            "https://github.com/tanuki2k/eax-restore-linux/new/dev?filename=data%2Fgames%2Fq4.json&value="
        ));
        assert_eq!(p.json, None);
    }

    #[test]
    fn a_long_profile_gets_the_plain_page_and_its_json() {
        let text = "x".repeat(8000);
        let p = page(&target(), "q4", &text, false);
        assert!(!p.url.contains("value="));
        assert!(p.url.contains("filename=data%2Fgames%2Fq4.json"));
        assert_eq!(p.json.as_deref(), Some(text.as_str()));
    }

    #[test]
    fn reserved_characters_are_percent_encoded() {
        let p = page(&target(), "q4", "a b\n&#\"é", false);
        let value = p.url.split("value=").nth(1).unwrap();
        assert_eq!(value, "a%20b%0A%26%23%22%C3%A9");
    }

    #[test]
    fn a_profile_the_project_already_has_gets_the_edit_page_and_always_its_json() {
        let p = page(&target(), "q4", "{\"a\":1}\n", true);
        assert_eq!(
            p.url,
            "https://github.com/tanuki2k/eax-restore-linux/edit/dev/data/games/q4.json"
        );
        assert_eq!(p.json.as_deref(), Some("{\"a\":1}\n"));
        assert!(p.replaces);
    }

    #[test]
    fn the_project_has_a_profile_when_its_raw_file_is_there() {
        let seen = std::cell::RefCell::new(String::new());
        let get = |url: &str| {
            *seen.borrow_mut() = url.to_string();
            Ok(b"{}".to_vec())
        };
        assert!(project_has(&get, &target(), "q4"));
        assert_eq!(
            *seen.borrow(),
            "https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/dev/data/games/q4.json"
        );
    }

    #[test]
    fn a_404_or_no_connection_reads_as_not_there() {
        let missing = |_: &str| Err("curl: (22) The requested URL returned error: 404".to_string());
        let offline = |_: &str| Err("curl: (6) Could not resolve host".to_string());
        assert!(!project_has(&missing, &target(), "q4"));
        assert!(!project_has(&offline, &target(), "q4"));
    }
}
