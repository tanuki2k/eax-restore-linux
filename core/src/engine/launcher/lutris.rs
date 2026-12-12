//! A game's DLL overrides and environment variables in Lutris: the `overrides:`
//! table under `wine:` (Runner options > Wine > DLL overrides) and the `env:`
//! table under `system:` (System options > Environment variables) of its
//! `games/<configpath>.yml`, one `<name>: <value>` entry each. The file's text is edited in place, not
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

/// A YAML scalar as Lutris writes or a player types it: plain, 'single' or
/// "double" quoted, with `''` standing for a quote inside single quotes.
fn unquote(v: &str) -> String {
    let v = v.trim();
    let n = v.len();
    if n >= 2 && v.starts_with('\'') && v.ends_with('\'') {
        return v[1..n - 1].replace("''", "'");
    }
    if n >= 2 && v.starts_with('"') && v.ends_with('"') {
        return v[1..n - 1].to_string();
    }
    v.to_string()
}

/// A value as a single-quoted scalar, which keeps `3` a string, as Lutris's
/// own environment table has it, and anything with a `:` or `#` in it intact.
fn quoted(v: &str) -> String {
    format!("'{}'", v.replace('\'', "''"))
}

/// Where a table is: `parent:` at the top level and `key:` inside it, the line
/// of each when they exist. DLL overrides are `wine:` / `overrides:`; the
/// environment is `system:` / `env:`.
struct Spot {
    parent: Option<usize>,
    key: Option<usize>,
}

const OVERRIDES: (&str, &str) = ("wine", "overrides");
const ENV: (&str, &str) = ("system", "env");

fn locate(lines: &[String], (parent, key): (&str, &str)) -> Spot {
    let at = lines.iter().position(|l| key_value(l, parent, 0).is_some());
    let found = at.and_then(|w| {
        let end = block_end(lines, w);
        let child = lines[w + 1..end]
            .iter()
            .find(|l| !is_blank(l))
            .map(|l| indent_of(l))?;
        (w + 1..end).find(|&i| key_value(&lines[i], key, child).is_some())
    });
    Spot {
        parent: at,
        key: found,
    }
}

/// The table's entries as written, and an error for a layout this doesn't edit
/// (a flow map with entries in it).
fn read_table(lines: &[String], at: usize, key: &str) -> Result<Vec<(String, String)>> {
    let rest = key_value(&lines[at], key, indent_of(&lines[at])).unwrap_or("");
    if rest.is_empty() || rest == "null" || rest == "~" || rest == "{}" {
        let end = block_end(lines, at);
        let mut out = Vec::new();
        for l in lines[at + 1..end].iter().filter(|l| !is_blank(l)) {
            let Some((k, v)) = l.trim().split_once(':') else {
                bail!("a line in Lutris's {key} that isn't `name: value`");
            };
            out.push((unquote(k), unquote(v)));
        }
        return Ok(out);
    }
    bail!("Lutris's {key} are written in a layout this doesn't edit")
}

fn read_lines(path: &Path) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(path).ok()?;
    Some(text.lines().map(str::to_string).collect())
}

pub fn get_override(path: &Path) -> EnvValue {
    let Some(lines) = read_lines(path) else {
        return EnvValue::NoApp;
    };
    let Some(at) = locate(&lines, OVERRIDES).key else {
        return EnvValue::Absent;
    };
    match read_table(&lines, at, OVERRIDES.1) {
        Ok(pairs) => {
            let pairs: Vec<_> = pairs
                .into_iter()
                .map(|(d, m)| (d.to_lowercase(), m))
                .collect();
            if pairs.is_empty() {
                EnvValue::Absent
            } else {
                EnvValue::Set(join(&pairs))
            }
        }
        Err(_) => EnvValue::NoApp,
    }
}

/// The game's value for an environment variable.
pub fn get_env(path: &Path, var: &str) -> EnvValue {
    let Some(lines) = read_lines(path) else {
        return EnvValue::NoApp;
    };
    let Some(at) = locate(&lines, ENV).key else {
        return EnvValue::Absent;
    };
    match read_table(&lines, at, ENV.1) {
        Ok(pairs) => pairs
            .into_iter()
            .find(|(k, _)| k == var)
            .map_or(EnvValue::Absent, |(_, v)| EnvValue::Set(v)),
        Err(_) => EnvValue::NoApp,
    }
}

/// The file's text with the table of `spot` set to these `name: value` lines
/// (replacing what was there) or, with `None`, taken out, and its parent with
/// it when that leaves the parent empty.
fn set_table(data: &str, spot: (&str, &str), entries: Option<Vec<String>>) -> Result<String> {
    let (parent, key) = spot;
    let trailing_newline = data.ends_with('\n');
    let mut lines: Vec<String> = data.lines().map(str::to_string).collect();
    let entries = entries.filter(|e| !e.is_empty());
    let found = locate(&lines, spot);

    // The table's own lines, as block entries under `child` spaces.
    let step = 2;
    let table = |child: usize, entries: &[String]| -> Vec<String> {
        let mut t = vec![format!("{}{key}:", " ".repeat(child))];
        t.extend(
            entries
                .iter()
                .map(|e| format!("{}{e}", " ".repeat(child + step))),
        );
        t
    };

    match (found.parent, found.key, entries) {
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
        (Some(_), Some(o), Some(e)) => {
            read_table(&lines, o, key)?;
            let end = block_end(&lines, o);
            let child = indent_of(&lines[o]);
            lines.splice(o..end, table(child, &e));
        }
        (Some(w), None, Some(e)) => {
            let rest = key_value(&lines[w], parent, 0).unwrap_or("");
            let end = block_end(&lines, w);
            if rest == "{}" || rest == "null" || rest == "~" || rest.is_empty() {
                let child = lines[w + 1..end]
                    .iter()
                    .find(|l| !is_blank(l))
                    .map_or(step, |l| indent_of(l));
                lines[w] = format!("{parent}:");
                lines.splice(w + 1..w + 1, table(child, &e));
            } else {
                bail!("Lutris's {parent} settings are written in a layout this doesn't edit");
            }
        }
        (None, _, Some(e)) => {
            lines.push(format!("{parent}:"));
            lines.extend(table(step, &e));
        }
    }
    let mut out = lines.join("\n");
    // Nothing left means an empty file, as awk's print of no lines.
    if !out.is_empty() && (trailing_newline || data.is_empty()) {
        out.push('\n');
    }
    Ok(out)
}

/// The file's text with the DLL overrides set to the list or, with `None`,
/// taken out.
pub fn set_override(data: &str, value: Option<&str>) -> Result<String> {
    let entries = value
        .map(parse)
        .map(|p| p.iter().map(|(d, m)| format!("{d}: {m}")).collect());
    set_table(data, OVERRIDES, entries)
}

/// The file's text with the environment variable set (added at the end of the
/// table when it isn't there) or, with `None`, taken out. The other entries
/// keep their text.
pub fn set_env(data: &str, var: &str, value: Option<&str>) -> Result<String> {
    let lines: Vec<String> = data.lines().map(str::to_string).collect();
    let mut entries: Vec<String> = Vec::new();
    if let Some(at) = locate(&lines, ENV).key {
        read_table(&lines, at, ENV.1)?;
        let end = block_end(&lines, at);
        entries = lines[at + 1..end]
            .iter()
            .filter(|l| !is_blank(l))
            .map(|l| l.trim().to_string())
            .collect();
    }
    let is_var = |e: &String| e.split_once(':').is_some_and(|(k, _)| unquote(k) == var);
    match value {
        None => entries.retain(|e| !is_var(e)),
        Some(v) => {
            let new = format!("{var}: {}", quoted(v));
            match entries.iter().position(is_var) {
                Some(at) => {
                    entries[at] = new;
                    let mut seen = false;
                    entries.retain(|e| {
                        let keep = !(is_var(e) && seen);
                        seen |= is_var(e);
                        keep
                    });
                }
                None => entries.push(new),
            }
        }
    }
    set_table(data, ENV, Some(entries))
}

pub fn set_override_file(path: &Path, value: Option<&str>) -> Result<()> {
    let data = std::fs::read_to_string(path)?;
    let out = set_override(&data, value)?;
    crate::engine::files::write_through_temp(path, out.as_bytes())
}

pub fn set_env_file(path: &Path, var: &str, value: Option<&str>) -> Result<()> {
    let data = std::fs::read_to_string(path)?;
    let out = set_env(&data, var, value)?;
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
    fn an_environment_variable_joins_the_players_own_and_comes_out_again() {
        let data = "game:\n  exe: x\nsystem:\n  env:\n    DXVK_HUD: fps\n  disable_runtime: true\n";
        let with = set_env(data, "DSOAL_LOGLEVEL", Some("4")).unwrap();
        assert_eq!(
            with,
            "game:\n  exe: x\nsystem:\n  env:\n    DXVK_HUD: fps\n    DSOAL_LOGLEVEL: '4'\n  disable_runtime: true\n"
        );
        assert_eq!(set_env(&with, "DSOAL_LOGLEVEL", None).unwrap(), data);
    }

    #[test]
    fn a_path_with_a_quote_round_trips_and_a_flow_map_is_refused() {
        let out = set_env("system:\n  env:\n    A: 1\n", "F", Some("C:\\it's")).unwrap();
        assert!(out.contains("F: 'C:\\it''s'"));
        let f = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(f.path(), &out).unwrap();
        assert_eq!(get_env(f.path(), "F"), EnvValue::Set("C:\\it's".into()));
        assert!(set_env("system:\n  env: {A: 1}\n", "B", Some("2")).is_err());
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
