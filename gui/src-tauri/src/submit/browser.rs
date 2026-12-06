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
}

pub fn page(t: &Target, id: &str, text: &str) -> Page {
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
        }
    } else {
        Page {
            url: plain,
            json: Some(text.to_string()),
        }
    }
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
        let p = page(&target(), "q4", "{\"a\":1}\n");
        assert!(p.url.starts_with(
            "https://github.com/tanuki2k/eax-restore-linux/new/dev?filename=data%2Fgames%2Fq4.json&value="
        ));
        assert_eq!(p.json, None);
    }

    #[test]
    fn a_long_profile_gets_the_plain_page_and_its_json() {
        let text = "x".repeat(8000);
        let p = page(&target(), "q4", &text);
        assert!(!p.url.contains("value="));
        assert!(p.url.contains("filename=data%2Fgames%2Fq4.json"));
        assert_eq!(p.json.as_deref(), Some(text.as_str()));
    }

    #[test]
    fn reserved_characters_are_percent_encoded() {
        let p = page(&target(), "q4", "a b\n&#\"é");
        let value = p.url.split("value=").nth(1).unwrap();
        assert_eq!(value, "a%20b%0A%26%23%22%C3%A9");
    }
}
