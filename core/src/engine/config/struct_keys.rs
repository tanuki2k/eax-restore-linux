//! `struct_keys`: `KEY "name" TYPE value` lines inside `STRUCT "name"` ...
//! `END_OF_STRUCT` blocks. The section is the innermost block's name.

use super::text::{cat, is_ws, strip_quotes, trim_end, Document, Edit, Writer};

/// The first word, the quoted name after it, and what follows the name.
fn parts(line: &[u8]) -> Option<(&[u8], &[u8], usize)> {
    let start = line.iter().take_while(|&&b| is_ws(b)).count();
    let word = line[start..]
        .iter()
        .take_while(|&&b| !is_ws(b) && b != b'"')
        .count();
    let gap = line[start + word..]
        .iter()
        .take_while(|&&b| is_ws(b))
        .count();
    let open = start + word + gap;
    if word == 0 || gap == 0 || line.get(open) != Some(&b'"') {
        return None;
    }
    let close = open + 1 + line[open + 1..].iter().position(|&b| b == b'"')?;
    Some((
        &line[start..start + word],
        &line[open + 1..close],
        close + 1,
    ))
}

/// Where a `KEY` line's value starts: past the spaces, the type and the spaces.
fn value_start(line: &[u8], mut at: usize) -> Option<usize> {
    for spaces in [true, false, true] {
        let n = line[at..]
            .iter()
            .take_while(|&&b| is_ws(b) == spaces)
            .count();
        if n == 0 {
            return None;
        }
        at += n;
    }
    Some(at)
}

/// The line number and value position of the first `lkey` in a `lsec` block.
fn find(doc: &Document, lsec: &[u8], lkey: &[u8]) -> Option<(usize, usize)> {
    let mut blocks: Vec<&[u8]> = Vec::new();
    for (i, line) in doc.lines.iter().enumerate() {
        let text = line.text;
        let start = text.iter().take_while(|&&b| is_ws(b)).count();
        let word = text[start..].split(|&b| is_ws(b)).next().unwrap_or(b"");
        if word.eq_ignore_ascii_case(b"end_of_struct") {
            blocks.pop();
            continue;
        }
        let Some((word, name, after)) = parts(text) else {
            continue;
        };
        if word.eq_ignore_ascii_case(b"struct") {
            blocks.push(name);
        } else if word.eq_ignore_ascii_case(b"key")
            && name.eq_ignore_ascii_case(lkey)
            && blocks
                .last()
                .map_or(lsec.is_empty(), |b| b.eq_ignore_ascii_case(lsec))
        {
            if let Some(at) = value_start(text, after) {
                return Some((i, at));
            }
        }
    }
    None
}

pub fn get(doc: &Document, lsec: &[u8], lkey: &[u8]) -> Option<Vec<u8>> {
    find(doc, lsec, lkey).map(|(i, at)| strip_quotes(trim_end(&doc.lines[i].text[at..])).to_vec())
}

/// False when there's no such line to change: a new one would have no type.
pub fn set(doc: &Document, w: &mut Writer, e: &Edit) -> bool {
    let hit = find(doc, &e.lsec, &e.lkey);
    for (i, line) in doc.lines.iter().enumerate() {
        w.eol = line.eol;
        match hit {
            Some((n, at)) if n == i => {
                if !e.del {
                    let q: &[u8] = if line.text.get(at) == Some(&b'"') {
                        b"\""
                    } else {
                        b""
                    };
                    w.line(&cat(&[&line.text[..at], q, e.val, q]));
                }
            }
            _ => w.line(line.text),
        }
    }
    hit.is_some() || e.del
}
