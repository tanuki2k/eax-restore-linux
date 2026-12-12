//! A game's DLL overrides in Lutris, in the `overrides:` table under `wine:`
//! (Runner options > Wine > DLL overrides) of its `games/<configpath>.yml`,
//! one `<dll>: <mode>` entry per DLL. The file's text is edited in place, not
//! read and written back, so Lutris's key order and anything else in it
//! stays exactly as it was. The value goes in and out as a WINEDLLOVERRIDES
//! list (`dsound=n,b;openal32=n,b`), the same text the other launchers hold.
//! Ports of `lutris_get_override` and `lutris_set_override` in
//! `src/launcher-config.sh`.

use super::heroic::EnvValue;
use anyhow::{bail, Result};
use std::path::Path;

/// `(dll, mode)` pairs of a WINEDLLOVERRIDES list, a grouped `a,b=mode` rule
/// split into one pair each. A rule with no mode says nothing, so it's left out.
fn parse(list: &str) -> Vec<(String, String)> {
    let list = list.split('\n').next().unwrap_or("");
    let mut out: Vec<(String, String)> = Vec::new();
    for rule in list.split(';').filter(|r| !r.is_empty()) {
        let Some((names, mode)) = rule.split_once('=') else {
            continue;
        };
        for n in names.split(',').filter(|n| !n.is_empty()) {
            let l = n.to_lowercase();
            let dll = l.strip_suffix(".dll").unwrap_or(&l).to_string();
            out.retain(|(d, _)| *d != dll);
            out.push((dll, mode.to_string()));
        }
    }
    out
}

fn join(pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .map(|(d, m)| format!("{d}={m}"))
        .collect::<Vec<_>>()
        .join(";")
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn is_blank(line: &str) -> bool {
    let t = line.trim();
    t.is_empty() || t.starts_with('#')
}

/// `key:` or `key: value` at exactly `indent` spaces: the text after the colon.
fn key_value<'a>(line: &'a str, key: &str, indent: usize) -> Option<&'a str> {
    if indent_of(line) != indent {
        return None;
    }
    let rest = line
        .trim_start_matches(' ')
        .strip_prefix(key)?
        .strip_prefix(':')?;
    // `wine:` and `wine: x`, not `wine2:` (handled by the colon above) or `wine:x`.
    (rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\t')).then_some(rest.trim())
}

/// The lines after `at` that belong to it: indented deeper than it, with the
/// blank and comment lines between them. Ends before the next line that isn't.
fn block_end(lines: &[String], at: usize) -> usize {
    let base = indent_of(&lines[at]);
    let mut end = at + 1;
    let mut i = at + 1;
    while i < lines.len() {
        if is_blank(&lines[i]) {
            i += 1;
            continue;
        }
        if indent_of(&lines[i]) <= base {
            break;
        }
        i += 1;
        end = i;
    }
    end
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    let n = v.len();
    if n >= 2
        && ((v.starts_with('"') && v.ends_with('"')) || (v.starts_with('\'') && v.ends_with('\'')))
    {
        return v[1..n - 1].to_string();
    }
    v.to_string()
}

/// Where `wine:` and its `overrides:` are: the line of each, when they exist.
struct Spot {
    wine: Option<usize>,
    overrides: Option<usize>,
}

fn locate(lines: &[String]) -> Spot {
    let wine = lines.iter().position(|l| key_value(l, "wine", 0).is_some());
    let overrides = wine.and_then(|w| {
        let end = block_end(lines, w);
        let child = lines[w + 1..end]
            .iter()
            .find(|l| !is_blank(l))
            .map(|l| indent_of(l))?;
        (w + 1..end).find(|&i| key_value(&lines[i], "overrides", child).is_some())
    });
    Spot { wine, overrides }
}

/// The overrides the file holds, `None` when there's no table, and an error
/// for a layout this doesn't edit (a flow map with entries in it).
fn read_table(lines: &[String], at: usize) -> Result<Vec<(String, String)>> {
    let rest = key_value(&lines[at], "overrides", indent_of(&lines[at])).unwrap_or("");
    if rest.is_empty() || rest == "null" || rest == "~" || rest == "{}" {
        let end = block_end(lines, at);
        let mut out = Vec::new();
        for l in lines[at + 1..end].iter().filter(|l| !is_blank(l)) {
            let Some((k, v)) = l.trim().split_once(':') else {
                bail!("a DLL override line that isn't `dll: mode`");
            };
            out.push((unquote(k).to_lowercase(), unquote(v)));
        }
        return Ok(out);
    }
    bail!("the DLL overrides are written in a layout this doesn't edit")
}

pub fn get_override(path: &Path) -> EnvValue {
    let Ok(text) = std::fs::read_to_string(path) else {
        return EnvValue::NoApp;
    };
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    let spot = locate(&lines);
    let Some(at) = spot.overrides else {
        return EnvValue::Absent;
    };
    match read_table(&lines, at) {
        Ok(pairs) if !pairs.is_empty() => EnvValue::Set(join(&pairs)),
        Ok(_) => EnvValue::Absent,
        Err(_) => EnvValue::NoApp,
    }
}

/// The file's text with the table set to the list (replacing what was there)
/// or, with `None`, taken out; `wine:` goes too when that leaves it empty.
pub fn set_override(data: &str, value: Option<&str>) -> Result<String> {
    let trailing_newline = data.ends_with('\n');
    let mut lines: Vec<String> = data.lines().map(str::to_string).collect();
    let pairs = value.map(parse).filter(|p| !p.is_empty());
    let spot = locate(&lines);

    // The table's own lines, as block entries under `child` spaces.
    let step = 2;
    let table = |child: usize, pairs: &[(String, String)]| -> Vec<String> {
        let mut t = vec![format!("{}overrides:", " ".repeat(child))];
        t.extend(
            pairs
                .iter()
                .map(|(d, m)| format!("{}{d}: {m}", " ".repeat(child + step))),
        );
        t
    };

    match (spot.wine, spot.overrides, pairs) {
        // Nothing to write and no table: nothing to do.
        (_, None, None) | (None, Some(_), None) => {}
        (Some(w), Some(o), None) => {
            let end = block_end(&lines, o);
            lines.drain(o..end);
            let wend = block_end(&lines, w);
            if lines[w + 1..wend].iter().all(|l| is_blank(l)) {
                lines.drain(w..wend);
            }
        }
        (Some(_), Some(o), Some(p)) => {
            read_table(&lines, o)?;
            let end = block_end(&lines, o);
            let child = indent_of(&lines[o]);
            lines.splice(o..end, table(child, &p));
        }
        (Some(w), None, Some(p)) => {
            let rest = key_value(&lines[w], "wine", 0).unwrap_or("");
            let end = block_end(&lines, w);
            if rest == "{}" || rest == "null" || rest == "~" || rest.is_empty() {
                let child = lines[w + 1..end]
                    .iter()
                    .find(|l| !is_blank(l))
                    .map_or(step, |l| indent_of(l));
                lines[w] = "wine:".to_string();
                lines.splice(w + 1..w + 1, table(child, &p));
            } else {
                bail!("the wine settings are written in a layout this doesn't edit");
            }
        }
        (None, _, Some(p)) => {
            lines.push("wine:".to_string());
            lines.extend(table(step, &p));
        }
    }
    let mut out = lines.join("\n");
    // Nothing left means an empty file, as awk's print of no lines.
    if !out.is_empty() && (trailing_newline || data.is_empty()) {
        out.push('\n');
    }
    Ok(out)
}

pub fn set_override_file(path: &Path, value: Option<&str>) -> Result<()> {
    let data = std::fs::read_to_string(path)?;
    let out = set_override(&data, value)?;
    crate::engine::files::write_through_temp(path, out.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    const WITH: &str = "game:\n  exe: /g/a.exe\nwine:\n  overrides:\n    d3d9: n\n  version: lutris-9\nsystem: {}\n";

    fn set(data: &str, v: Option<&str>) -> String {
        set_override(data, v).unwrap()
    }

    #[test]
    fn no_wine_key_gets_the_whole_block() {
        let out = set("game:\n  exe: x\n", Some("dsound=n,b;openal32=n,b"));
        assert_eq!(
            out,
            "game:\n  exe: x\nwine:\n  overrides:\n    dsound: n,b\n    openal32: n,b\n"
        );
    }

    #[test]
    fn wine_without_overrides_gets_the_table_first_and_keeps_the_rest() {
        let out = set(
            "wine:\n  version: lutris-9\nsystem: {}\n",
            Some("dsound=n,b"),
        );
        assert_eq!(
            out,
            "wine:\n  overrides:\n    dsound: n,b\n  version: lutris-9\nsystem: {}\n"
        );
    }

    #[test]
    fn a_block_table_is_replaced_whole_and_others_survive_through_the_list() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("g.yml");
        std::fs::write(&f, WITH).unwrap();
        assert_eq!(get_override(&f), EnvValue::Set("d3d9=n".into()));
        // The install merges into what's held, then writes the whole list back.
        set_override_file(&f, Some("d3d9=n;dsound=n,b")).unwrap();
        let text = std::fs::read_to_string(&f).unwrap();
        assert_eq!(
            text,
            "game:\n  exe: /g/a.exe\nwine:\n  overrides:\n    d3d9: n\n    dsound: n,b\n  version: lutris-9\nsystem: {}\n"
        );
        assert_eq!(get_override(&f), EnvValue::Set("d3d9=n;dsound=n,b".into()));
        // Uninstall writes back what the install found, and the rest is as it was.
        set_override_file(&f, Some("d3d9=n")).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), WITH);
    }

    #[test]
    fn an_empty_inline_table_becomes_a_block() {
        let out = set("wine:\n  overrides: {}\n  version: x\n", Some("dsound=n,b"));
        assert_eq!(out, "wine:\n  overrides:\n    dsound: n,b\n  version: x\n");
    }

    #[test]
    fn taking_the_table_out_leaves_the_file_as_it_was_before() {
        let ours = "game:\n  exe: x\nwine:\n  overrides:\n    dsound: n,b\n";
        assert_eq!(set(ours, None), "game:\n  exe: x\n");
        assert_eq!(
            set(WITH, None),
            "game:\n  exe: /g/a.exe\nwine:\n  version: lutris-9\nsystem: {}\n"
        );
    }

    #[test]
    fn a_missing_file_is_no_app_and_a_file_with_no_table_is_absent() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(get_override(&tmp.path().join("none.yml")), EnvValue::NoApp);
        let f = tmp.path().join("g.yml");
        std::fs::write(&f, "game:\n  exe: x\n").unwrap();
        assert_eq!(get_override(&f), EnvValue::Absent);
    }

    #[test]
    fn a_layout_it_doesnt_edit_is_an_error_not_a_rewrite() {
        assert!(set_override("wine: {version: x}\n", Some("dsound=n,b")).is_err());
        assert!(set_override("wine:\n  overrides: {a: n}\n", Some("dsound=n,b")).is_err());
    }

    #[test]
    fn grouped_and_dll_suffixed_rules_are_split_into_one_entry_each() {
        assert_eq!(
            parse("dsound.dll,openal32=n,b;D3D9=n"),
            vec![
                ("dsound".to_string(), "n,b".to_string()),
                ("openal32".to_string(), "n,b".to_string()),
                ("d3d9".to_string(), "n".to_string())
            ]
        );
    }
}
