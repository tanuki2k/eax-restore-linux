//! The Welcome dialog's words and its "is it due" check. Ports of `notes.ts`, `welcome.ts` and the `welcome` strings.

/// One line of the "What's new" card: a paragraph, or a bullet.
#[derive(Debug, PartialEq, Eq)]
pub struct NoteLine {
    pub text: String,
    pub bullet: bool,
}

/// The release notes' Markdown reduced to the paragraphs and bullets the dialog draws. Bold marks and links are
/// shown as their text (a line can't mix styles), and the dialog's "full notes" button holds the one link.
pub fn lines(markdown: &str) -> Vec<NoteLine> {
    let plain = |s: &str| {
        let mut out = String::new();
        let mut rest = s;
        while let Some(i) = rest.find(['*', '[']) {
            out.push_str(&rest[..i]);
            rest = &rest[i..];
            if let Some(r) = rest.strip_prefix("**") {
                match r.find("**") {
                    Some(j) => {
                        out.push_str(&r[..j]);
                        rest = &r[j + 2..];
                    }
                    None => {
                        out.push_str("**");
                        rest = r;
                    }
                }
            } else if rest.starts_with('[') {
                let link = rest.find("](").and_then(|j| {
                    let end = rest[j..].find(')')? + j;
                    Some((j, end))
                });
                match link {
                    Some((j, end)) if !rest[j + 2..end].contains(char::is_whitespace) => {
                        out.push_str(&rest[1..j]);
                        rest = &rest[end + 1..];
                    }
                    _ => {
                        out.push('[');
                        rest = &rest[1..];
                    }
                }
            } else {
                out.push('*');
                rest = &rest[1..];
            }
        }
        out.push_str(rest);
        out
    };
    let mut out = Vec::new();
    let mut para: Vec<&str> = Vec::new();
    let flush = |para: &mut Vec<&str>, out: &mut Vec<NoteLine>| {
        if !para.is_empty() {
            out.push(NoteLine {
                text: plain(&para.join(" ")),
                bullet: false,
            });
            para.clear();
        }
    };
    for raw in markdown.lines() {
        let line = raw.trim();
        let bullet = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .map(str::trim_start);
        if line.is_empty() {
            flush(&mut para, &mut out);
        } else if let Some(b) = bullet {
            flush(&mut para, &mut out);
            out.push(NoteLine {
                text: plain(b),
                bullet: true,
            });
        } else {
            para.push(line);
        }
    }
    flush(&mut para, &mut out);
    out
}

/// What the card says for a build with no notes file: a local build or a nightly.
pub fn no_notes() -> Vec<NoteLine> {
    vec![NoteLine {
        text: "This is a development build, so there are no release notes for it. Numbered releases list what's new here.".into(),
        bullet: false,
    }]
}

pub fn notes_page(version: &str) -> String {
    format!("https://github.com/tanuki2k/eax-restore-linux/releases/tag/gui-v{version}")
}

/// Due when this build isn't the one the player last acknowledged.
pub fn due(seen: Option<&str>, key: &str) -> bool {
    seen != Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_with_no_notes_still_says_so() {
        assert!(lines("").is_empty());
        assert_eq!(no_notes().len(), 1);
    }

    #[test]
    fn notes_keep_paragraphs_and_bullets_and_drop_the_marks() {
        let md = "A **new** thing,\nover two lines.\n\n- First with [a link](https://github.com/x/y/pull/1)\n* Second [not a link](nope nope)\n";
        let l = lines(md);
        assert_eq!(
            l,
            vec![
                NoteLine {
                    text: "A new thing, over two lines.".into(),
                    bullet: false
                },
                NoteLine {
                    text: "First with a link".into(),
                    bullet: true
                },
                NoteLine {
                    text: "Second [not a link](nope nope)".into(),
                    bullet: true
                },
            ]
        );
        assert!(lines("  \n\n").is_empty());
    }

    #[test]
    fn the_dialog_is_due_until_this_build_is_acknowledged() {
        assert!(due(None, "build:7"));
        assert!(due(Some("build:6"), "build:7"));
        assert!(!due(Some("build:7"), "build:7"));
        assert_eq!(
            notes_page("1.0.0"),
            "https://github.com/tanuki2k/eax-restore-linux/releases/tag/gui-v1.0.0"
        );
    }
}
