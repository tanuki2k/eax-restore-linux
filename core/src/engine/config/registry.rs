//! `registry`: one of Wine's registry files, system.reg (HKLM) or user.reg
//! (HKCU), kept as text in the prefix: "[Key\\Path] <time>" headers with
//! doubled backslashes, then "Name"=dword:0000000a or "Name"="text" lines.
//! The section is the key's path with single backslashes and the key a value
//! name, both matched without case, like Windows. A dword reads and is
//! written as a decimal number; any other type (hex:, str(2):, ...) reads as
//! `__RAW__` and is never changed, except one byte at a time: a value name
//! ending in `+N` is byte N, counted from 0, of the binary (`hex:`) value of
//! that name. Only a byte the value already has can be changed.
//!
//! Only safe to write while Wine isn't running in the prefix: wineserver
//! writes the file back from memory when it exits.

use super::text::{cat, records};
use super::Value;
use anyhow::{bail, Result};

fn double_backslashes(path: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(path.len());
    for &b in path {
        out.push(b);
        if b == b'\\' {
            out.push(b);
        }
    }
    out
}

/// A header line cut after its last `]`, so the time after it is ignored.
fn header(line: &[u8]) -> Option<&[u8]> {
    if !line.starts_with(b"[") {
        return None;
    }
    Some(match line.iter().rposition(|&b| b == b']') {
        Some(p) => &line[..=p],
        None => line,
    })
}

fn wanted(path: &[u8]) -> Vec<u8> {
    cat(&[b"[", &double_backslashes(path), b"]"]).to_ascii_lowercase()
}

fn has_key(data: &[u8], path: &[u8]) -> bool {
    let want = wanted(path);
    records(data)
        .into_iter()
        .filter_map(header)
        .any(|h| h.eq_ignore_ascii_case(&want))
}

/// The key path to use: the given one, or when the file doesn't have it, the
/// same key in the other registry view (with or without Wow6432Node\, so an
/// entry written for a 64-bit prefix also finds a 32-bit prefix's key).
fn section(data: &[u8], path: &[u8]) -> Vec<u8> {
    const WOW: &[u8] = b"software\\wow6432node\\";
    const SOFT: &[u8] = b"software\\";
    let starts = |p: &[u8]| path.len() >= p.len() && path[..p.len()].eq_ignore_ascii_case(p);
    let alt = if starts(WOW) {
        Some(cat(&[b"Software\\", &path[WOW.len()..]]))
    } else if starts(SOFT) {
        Some(cat(&[b"Software\\Wow6432Node\\", &path[SOFT.len()..]]))
    } else {
        None
    };
    match alt {
        Some(alt) if !has_key(data, path) && has_key(data, &alt) => alt,
        _ => path.to_vec(),
    }
}

enum Kind {
    Dword(u64),
    Text(Vec<u8>),
    Raw,
    Absent,
}

fn name_prefix(name: &[u8]) -> Vec<u8> {
    cat(&[b"\"", name, b"\"="]).to_ascii_lowercase()
}

fn has_prefix(line: &[u8], prefix: &[u8]) -> bool {
    line.len() >= prefix.len() && line[..prefix.len()].eq_ignore_ascii_case(prefix)
}

/// `\\` and `\"` back to the characters they stand for.
fn unescape(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if text[i] == b'\\' && matches!(text.get(i + 1), Some(b'\\' | b'"')) {
            i += 1;
        }
        out.push(text[i]);
        i += 1;
    }
    out
}

fn read(data: &[u8], sec: &[u8], name: &[u8]) -> Kind {
    let want = wanted(sec);
    let prefix = name_prefix(name);
    let mut insec = false;
    for line in records(data) {
        if let Some(h) = header(line) {
            insec = h.eq_ignore_ascii_case(&want);
            continue;
        }
        if !insec || !has_prefix(line, &prefix) {
            continue;
        }
        let v = &line[prefix.len()..];
        if let Some(hex) = v.strip_prefix(b"dword:") {
            if !hex.is_empty() && hex.iter().all(u8::is_ascii_hexdigit) {
                let n = hex.iter().fold(0u64, |n, &d| {
                    n.saturating_mul(16)
                        .saturating_add((d as char).to_digit(16).unwrap_or(0).into())
                });
                return Kind::Dword(n);
            }
        }
        if v.len() >= 2 && v.starts_with(b"\"") && v.ends_with(b"\"") {
            return Kind::Text(unescape(&v[1..v.len() - 1]));
        }
        return Kind::Raw;
    }
    Kind::Absent
}

/// `LS3D_setup+30` is the value's name and the byte's position.
pub(crate) fn byte_key(name: &[u8]) -> Option<(&[u8], usize)> {
    let plus = name.iter().rposition(|&b| b == b'+')?;
    let (name, n) = (&name[..plus], &name[plus + 1..]);
    if name.is_empty() || n.is_empty() || n.len() > 5 || !n.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some((name, std::str::from_utf8(n).ok()?.parse().ok()?))
}

enum Byte {
    /// Where its two hex digits start in the file, and what they say.
    At(usize, u8),
    Raw,
    Absent,
}

/// Byte `n` of a `hex:` value, which runs over several lines, each but the
/// last ending in a backslash.
fn byte(data: &[u8], sec: &[u8], name: &[u8], n: usize) -> Byte {
    let want = wanted(&section(data, sec));
    let prefix = name_prefix(name);
    let (mut insec, mut left, mut inside, mut offset) = (false, n, false, 0);
    for raw in data.split_inclusive(|&b| b == b'\n') {
        let start = offset;
        offset += raw.len();
        let line = raw.strip_suffix(b"\n").unwrap_or(raw);
        let mut from = 0;
        if !inside {
            if let Some(h) = header(line) {
                insec = h.eq_ignore_ascii_case(&want);
                continue;
            }
            if !insec || !has_prefix(line, &prefix) {
                continue;
            }
            if !has_prefix(&line[prefix.len()..], b"hex:") {
                return Byte::Raw;
            }
            from = prefix.len() + 4;
            inside = true;
        }
        while from + 1 < line.len() {
            let pair = &line[from..from + 2];
            if !pair.iter().all(u8::is_ascii_hexdigit) {
                from += 1;
                continue;
            }
            if left == 0 {
                let value = std::str::from_utf8(pair)
                    .ok()
                    .and_then(|s| u8::from_str_radix(s, 16).ok());
                return value.map_or(Byte::Raw, |v| Byte::At(start + from, v));
            }
            left -= 1;
            from += 2;
        }
        if !line.ends_with(b"\\") {
            break;
        }
    }
    Byte::Absent
}

fn set_byte(data: &[u8], sec: &[u8], name: &[u8], n: usize, value: &[u8]) -> Result<Vec<u8>> {
    let new = std::str::from_utf8(value)
        .ok()
        .filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|v| v.parse::<u8>().ok());
    let Some(new) = new else {
        bail!("a byte takes a number from 0 to 255");
    };
    let Byte::At(at, _) = byte(data, sec, name, n) else {
        bail!("the registry value has no byte {n}");
    };
    let mut out = data.to_vec();
    out[at..at + 2].copy_from_slice(format!("{new:02x}").as_bytes());
    Ok(out)
}

pub fn get(data: &[u8], sec: &[u8], name: &[u8]) -> Value {
    if let Some((name, n)) = byte_key(name) {
        return match byte(data, sec, name, n) {
            Byte::At(_, v) => Value::Text(v.to_string().into_bytes()),
            Byte::Raw => Value::Raw,
            Byte::Absent => Value::Absent,
        };
    }
    match read(data, &section(data, sec), name) {
        Kind::Dword(n) => Value::Text(n.to_string().into_bytes()),
        Kind::Text(t) => Value::Text(t),
        Kind::Raw => Value::Raw,
        Kind::Absent => Value::Absent,
    }
}

/// A value keeps its type: a dword stays a dword (so the new value must be a
/// number), a string stays a string. A new value is a dword when it's a
/// number, else a string; a new key goes at the end of the file with Wine's
/// own header lines, stamped with `now` (seconds since 1970).
pub fn set(data: &[u8], sec: &[u8], name: &[u8], value: &[u8], now: u64) -> Result<Vec<u8>> {
    if let Some((name, n)) = byte_key(name) {
        return set_byte(data, sec, name, n, value);
    }
    let sec = section(data, sec);
    let kind = read(data, &sec, name);
    if matches!(kind, Kind::Raw) {
        bail!("that registry value has a type this can't change");
    }
    let del = value == b"__DELETE__";
    let numeric = !value.is_empty() && value.iter().all(u8::is_ascii_digit);
    let val = if del {
        Vec::new()
    } else if matches!(kind, Kind::Dword(_)) || (matches!(kind, Kind::Absent) && numeric) {
        let n = std::str::from_utf8(value)
            .ok()
            .filter(|_| numeric && value.len() <= 10)
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&n| n <= u64::from(u32::MAX));
        let Some(n) = n else {
            bail!("a dword takes a number up to 4294967295");
        };
        format!("dword:{n:08x}").into_bytes()
    } else {
        let mut quoted = vec![b'"'];
        for &b in value {
            if b == b'\\' || b == b'"' {
                quoted.push(b'\\');
            }
            quoted.push(b);
        }
        quoted.push(b'"');
        quoted
    };

    let want = wanted(&sec);
    let prefix = name_prefix(name);
    let new_line = cat(&[b"\"", name, b"\"=", &val]);
    let mut out: Vec<u8> = Vec::with_capacity(data.len() + 128);
    let mut print = |line: &[u8]| {
        out.extend_from_slice(line);
        out.push(b'\n');
    };
    // Blank lines are held back, so a new value lands above the ones that
    // close its key.
    let mut blanks = 0usize;
    let (mut insec, mut seen, mut done) = (false, false, false);
    for line in records(data) {
        if let Some(h) = header(line) {
            if insec && !done && !del {
                print(&new_line);
                done = true;
            }
            for _ in 0..std::mem::take(&mut blanks) {
                print(b"");
            }
            insec = h.eq_ignore_ascii_case(&want);
            seen |= insec;
            print(line);
            continue;
        }
        if line.is_empty() {
            blanks += 1;
            continue;
        }
        for _ in 0..std::mem::take(&mut blanks) {
            print(b"");
        }
        if insec && !done && has_prefix(line, &prefix) {
            done = true;
            if !del {
                print(&cat(&[&line[..prefix.len()], &val]));
            }
            continue;
        }
        print(line);
    }
    if insec && !done && !del {
        print(&new_line);
    }
    for _ in 0..blanks {
        print(b"");
    }
    if !seen && !del {
        // #time= is the key's FILETIME (100 ns steps since 1601), as Wine writes it.
        let filetime = (u128::from(now) + 11_644_473_600) * 10_000_000;
        print(b"");
        print(&cat(&[
            b"[",
            &double_backslashes(&sec),
            b"] ",
            now.to_string().as_bytes(),
        ]));
        print(format!("#time={filetime:x}").as_bytes());
        print(&new_line);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_byte_of_a_binary_value_is_read_and_changed_in_place() {
        let reg =
            b"[Software\\\\Wow6432Node\\\\A] 1\n\"Setup\"=hex:14,00,\\\n  01,ff\n\"Name\"=\"x\"\n";
        let sec = b"Software\\A";
        assert_eq!(get(reg, sec, b"Setup+2"), Value::Text(b"1".to_vec()));
        assert_eq!(get(reg, sec, b"setup+3"), Value::Text(b"255".to_vec()));
        assert_eq!(get(reg, sec, b"Setup+4"), Value::Absent);
        assert_eq!(get(reg, sec, b"Name+0"), Value::Raw);
        let out = set(reg, sec, b"Setup+2", b"0", 0).unwrap();
        let mut expected = reg.to_vec();
        let at = expected.windows(5).position(|w| w == b"01,ff").unwrap();
        expected[at + 1] = b'0';
        assert_eq!(out, expected);
        assert!(set(reg, sec, b"Setup+4", b"0", 0).is_err());
        assert!(set(reg, sec, b"Setup+2", b"256", 0).is_err());
    }
}
