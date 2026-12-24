//! The JSON view's colours: a port of the web's `lib/form/highlight.ts`. It works on half-typed text too. Whatever
//! isn't recognised stays plain, and the pieces always join back into exactly what went in.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Plain = 0,
    Key = 1,
    Str = 2,
    Number = 3,
    Word = 4,
}

/// The text split into lines, each a list of coloured pieces (a piece never spans a line break).
pub fn lines(text: &str) -> Vec<Vec<(Kind, String)>> {
    let mut out: Vec<Vec<(Kind, String)>> = vec![Vec::new()];
    let mut push = |kind: Kind, piece: &str| {
        for (n, part) in piece.split('\n').enumerate() {
            if n > 0 {
                out.push(Vec::new());
            }
            if !part.is_empty() {
                out.last_mut()
                    .expect("a line")
                    .push((kind, part.to_string()));
            }
        }
    };
    let b = text.as_bytes();
    let word = |i: usize| {
        b.get(i)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
    };
    let (mut at, mut i) = (0, 0);
    while i < b.len() {
        let hit = match b[i] {
            b'"' => string_end(b, i).map(|e| {
                let rest = text[e..].trim_start();
                (
                    e,
                    if rest.starts_with(':') {
                        Kind::Key
                    } else {
                        Kind::Str
                    },
                )
            }),
            c if c.is_ascii_alphabetic() && (i == 0 || !word(i - 1)) => ["true", "false", "null"]
                .iter()
                .find(|w| text[i..].starts_with(**w) && !word(i + w.len()))
                .map(|w| (i + w.len(), Kind::Word)),
            c if c.is_ascii_digit() || c == b'-' => number_end(b, i).map(|e| (e, Kind::Number)),
            _ => None,
        };
        match hit {
            Some((end, kind)) => {
                push(Kind::Plain, &text[at..i]);
                push(kind, &text[i..end]);
                at = end;
                i = end;
            }
            None => i += 1,
        }
    }
    push(Kind::Plain, &text[at..]);
    out
}

/// Where a string that starts at `i` ends (after its closing quote), if it closes on the same line.
fn string_end(b: &[u8], i: usize) -> Option<usize> {
    let mut j = i + 1;
    while j < b.len() {
        match b[j] {
            b'"' => return Some(j + 1),
            b'\\' if b.get(j + 1).is_some_and(|c| *c != b'\n') => j += 2,
            b'\\' | b'\n' => return None,
            _ => j += 1,
        }
    }
    None
}

/// Where a number that starts at `i` ends: `-?digits`, then an optional fraction and exponent.
fn number_end(b: &[u8], i: usize) -> Option<usize> {
    let digits = |mut j: usize| {
        let s = j;
        while b.get(j).is_some_and(u8::is_ascii_digit) {
            j += 1;
        }
        (j > s).then_some(j)
    };
    let mut j = digits(if b[i] == b'-' { i + 1 } else { i })?;
    if b.get(j) == Some(&b'.') {
        if let Some(k) = digits(j + 1) {
            j = k;
        }
    }
    if matches!(b.get(j), Some(b'e' | b'E')) {
        let k = if matches!(b.get(j + 1), Some(b'+' | b'-')) {
            j + 2
        } else {
            j + 1
        };
        if let Some(k) = digits(k) {
            j = k;
        }
    }
    Some(j)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn joined(text: &str) -> String {
        lines(text)
            .iter()
            .map(|l| l.iter().map(|(_, t)| t.as_str()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn colours_keys_strings_numbers_and_words() {
        let l = lines("{\n  \"a\": [1, -2.5e3, true, null, \"x\"]\n}");
        assert_eq!(l.len(), 3);
        let kinds: Vec<Kind> = l[1].iter().map(|p| p.0).collect();
        assert_eq!(kinds[1], Kind::Key);
        assert!(kinds.contains(&Kind::Number) && kinds.contains(&Kind::Word));
        assert_eq!(l[1].iter().filter(|p| p.0 == Kind::Str).count(), 1);
        assert!(l[1].contains(&(Kind::Number, "-2.5e3".into())));
    }

    #[test]
    fn half_typed_text_stays_plain_and_joins_back_whole() {
        for t in [
            "",
            "\n\n",
            "{\"a\": \"open",
            "tru",
            "trueish 12ab",
            "-",
            "\"a\\",
            "é\"ü\": 1",
        ] {
            assert_eq!(joined(t), t);
        }
        assert!(lines("\"open").iter().flatten().all(|p| p.0 == Kind::Plain));
        assert!(lines("truest").iter().flatten().all(|p| p.0 == Kind::Plain));
    }
}
