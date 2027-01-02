//! What a config file someone picked looks like: its format, worked out from
//! its contents, and where the profile should look for it, from where it sits.

use std::path::Path;

/// Enough of a file to tell what it is.
const READ: u64 = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The file's own name, which the profile lists it by.
    pub name: String,
    /// None when the contents don't settle it.
    pub format: Option<&'static str>,
    /// Up to three of the file's lines that show the format.
    pub lines: Vec<String>,
    /// Anything the user should check.
    pub note: String,
    /// "base:path", as the profile's `locations` holds it.
    pub location: String,
}

pub fn sniff(path: &Path, exe: &str) -> Result<Found, String> {
    use std::io::Read;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("That file's name can't be read.")?
        .to_string();
    let mut data = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(READ).read_to_end(&mut data))
        .map_err(|_| format!("Couldn't read {name}, so it wasn't added."))?;
    let (format, lines, note) = contents(&data);
    let (location, unsure) = place(path, &name, exe);
    let note = [note, unsure]
        .iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    Ok(Found {
        name,
        format,
        lines,
        note,
        location,
    })
}

/// The format, the lines that show it, and what to tell the user.
fn contents(data: &[u8]) -> (Option<&'static str>, Vec<String>, &'static str) {
    if data.starts_with(b"GADB") {
        return (Some("binary_switches"), Vec::new(), "");
    }
    if data.starts_with(&[0xFF, 0xFE]) || data.starts_with(&[0xFE, 0xFF]) {
        return (
            None,
            Vec::new(),
            "This file is UTF-16 text, which can't be edited yet.",
        );
    }
    if data.contains(&0) {
        return (
            Some("binary_offset"),
            Vec::new(),
            "It's a binary file. If it stores text, it may be binary_text instead.",
        );
    }
    let text = String::from_utf8_lossy(data);
    let lines: Vec<&str> = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| {
            !l.is_empty()
                && !["//", ";", "#", "<!--", "<?"]
                    .iter()
                    .any(|c| l.starts_with(c))
        })
        .collect();
    let (format, shown) = text_format(&lines);
    let shown = shown
        .into_iter()
        .take(3)
        .map(|l| l.chars().take(60).collect())
        .collect();
    (format, shown, "")
}

fn header(l: &str) -> bool {
    l.starts_with('[') && l.ends_with(']')
}

fn text_format<'a>(lines: &[&'a str]) -> (Option<&'static str>, Vec<&'a str>) {
    let all = |f: &dyn Fn(&str) -> bool| -> Vec<&'a str> {
        lines.iter().copied().filter(|l| f(l)).collect()
    };
    // Shapes no other format has, so a few are enough among other lines.
    let braced_section = lines.windows(2).any(|w| header(w[0]) && w[1] == "{");
    let distinct = [
        (
            "struct_keys",
            all(&|l| l.starts_with("KEY \"") || l.starts_with("STRUCT \"")),
        ),
        (
            "set_commands",
            all(&|l| l.starts_with("set ") || l.starts_with("seta ")),
        ),
        (
            "braced_pairs",
            all(&|l| l.starts_with('{') && l.contains("} = {")),
        ),
        (
            "quoted_pairs",
            all(&|l| {
                l.starts_with('"')
                    && l.ends_with('"')
                    && l.matches('"').count() >= 4
                    && !l.contains('=')
            }),
        ),
        (
            "xml_attributes",
            all(&|l| l.starts_with('<') && l.contains("=\"") && l.ends_with('>')),
        ),
        (
            "ini_braces",
            if braced_section {
                all(&|l| header(l) || (l.contains('=') && l.ends_with(';')))
            } else {
                Vec::new()
            },
        ),
    ];
    let enough = (lines.len() / 5).max(1);
    let best = distinct.iter().map(|d| d.1.len()).max().unwrap_or(0);
    if best >= enough {
        let mut winners = distinct.into_iter().filter(|d| d.1.len() == best);
        return match (winners.next(), winners.next()) {
            (Some((name, shown)), None) => (Some(name), shown),
            _ => (None, Vec::new()),
        };
    }
    // The two loose shapes need most of the file behind them.
    let ini = all(&|l| header(l) || l.find('=').is_some_and(|i| i > 0));
    let key_value = all(&|l| {
        !l.contains('=')
            && !l.starts_with(['[', '{', '}', '<', '"'])
            && l.split_whitespace().count() == 2
    });
    if ini.len() * 2 > lines.len() {
        (Some("ini"), ini)
    } else if key_value.len() * 2 > lines.len() {
        (Some("key_value"), key_value)
    } else {
        (None, Vec::new())
    }
}

/// The `locations` entry for a picked file, and a warning when it's a guess.
fn place(path: &Path, name: &str, exe: &str) -> (String, &'static str) {
    let full = path.to_string_lossy();
    if let Some((_, rest)) = full.split_once("/drive_c/users/") {
        let (user, rest) = rest.split_once('/').unwrap_or((rest, ""));
        const FOLDERS: [(&str, &str); 6] = [
            ("Documents/", "prefix_documents"),
            ("My Documents/", "prefix_documents"),
            ("AppData/Roaming/", "prefix_appdata"),
            ("Application Data/", "prefix_appdata"),
            ("AppData/Local/", "prefix_localappdata"),
            ("Local Settings/Application Data/", "prefix_localappdata"),
        ];
        for (folder, base) in FOLDERS {
            if let Some(rel) = rest.strip_prefix(folder) {
                let base = match (user, base) {
                    ("Public", "prefix_documents") => "prefix_public_documents",
                    _ => base,
                };
                return (format!("{base}:{rel}"), "");
            }
        }
    }
    if !exe.is_empty() {
        if let Some(rel) = path
            .ancestors()
            .skip(1)
            .find(|dir| dir.join(exe).is_file())
            .and_then(|dir| path.strip_prefix(dir).ok())
        {
            return (format!("game_exe:{}", rel.to_string_lossy()), "");
        }
    }
    if let Some((_, rest)) = full.split_once("/steamapps/common/") {
        if let Some((_, rel)) = rest.split_once('/') {
            return (format!("game_root:{rel}"), "");
        }
    }
    (
        format!("game_exe:{name}"),
        "The app couldn't tell where the game keeps this file, so check Where to look.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_format_recognises_the_schemas_own_example() {
        let schema: serde_json::Value =
            serde_json::from_str(include_str!("../../../data/schema.json")).unwrap();
        let format = &schema["$defs"]["config_file"]["properties"]["format"];
        for name in format["enum"].as_array().unwrap() {
            let name = name.as_str().unwrap();
            assert!(format["x-labels"][name].is_string(), "{name} has no label");
            let example = format["x-examples"][name].as_str().expect(name);
            if !name.starts_with("binary") && name != "registry" {
                assert_eq!(contents(example.as_bytes()).0, Some(name), "{example}");
            }
        }
    }

    #[test]
    fn binary_utf16_and_unclear_files() {
        assert_eq!(contents(b"GADB\0\0").0, Some("binary_switches"));
        assert_eq!(contents(b"ab\0cd").0, Some("binary_offset"));
        assert_eq!(contents(&[0xFF, 0xFE, b'a', 0]).0, None);
        assert_eq!(contents(b"one two three\nand four more words\n").0, None);
    }

    #[test]
    fn a_file_is_placed_from_the_folder_it_sits_in() {
        let at = |p: &str| place(Path::new(p), "a.ini", "").0;
        let user = "/p/drive_c/users/steamuser";
        assert_eq!(
            at(&format!("{user}/Documents/G/a.ini")),
            "prefix_documents:G/a.ini"
        );
        assert_eq!(
            at(&format!("{user}/AppData/Roaming/a.ini")),
            "prefix_appdata:a.ini"
        );
        assert_eq!(
            at(&format!("{user}/AppData/Local/a.ini")),
            "prefix_localappdata:a.ini"
        );
        assert_eq!(
            at("/p/drive_c/users/Public/Documents/a.ini"),
            "prefix_public_documents:a.ini"
        );
        assert_eq!(
            at("/s/steamapps/common/G/System/a.ini"),
            "game_root:System/a.ini"
        );
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir(t.path().join("cfg")).unwrap();
        std::fs::write(t.path().join("g.exe"), "").unwrap();
        let file = t.path().join("cfg/a.ini");
        std::fs::write(&file, "[A]\nb=1\n").unwrap();
        let found = sniff(&file, "g.exe").unwrap();
        assert_eq!(
            (found.format, found.location.as_str()),
            (Some("ini"), "game_exe:cfg/a.ini")
        );
        assert!(found.note.is_empty());
    }
}
