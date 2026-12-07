//! A clone's build status: how each game file stands against the built
//! `game-database.json`, and rebuilding it. The build stays in `jq` and
//! `tools/build-game-database.sh`; this only calls them.

use super::files::Home;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct BuildState {
    /// `current`, `changed`, `new` or `draft`.
    pub state: String,
    /// The top-level fields that differ, when `changed`.
    pub fields: Vec<String>,
}

pub(crate) fn jq_on_path() -> bool {
    eax_restore::host_env::command("jq")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// A folder with `jq` and the build's files. A clone has them; the app's own copy gets them from `ensure_tools`.
pub fn available(home: &Home) -> bool {
    let r = home.root();
    r.join("tools/game-database.jq").is_file()
        && r.join("tools/build-game-database.sh").is_file()
        && jq_on_path()
}

/// The app's own copy has no `tools/`, so the project's two build files are fetched into it, which
/// lets the same rebuild and build-state code work there. Needs `jq`; a failed download leaves it as it was.
/// Returns whether the tools are there afterwards.
pub fn ensure_tools(
    home: &Home,
    get: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    from: &str,
) -> bool {
    let Home::Own(root) = home else {
        return available(home);
    };
    if !jq_on_path() {
        return false;
    }
    let names = ["game-database.jq", "build-game-database.sh"];
    if names.iter().all(|n| root.join("tools").join(n).is_file()) {
        return true;
    }
    // Both or neither: a half-fetched set would pass the file check and then fail to build.
    let mut got = Vec::new();
    for n in names {
        match get(&format!("{from}/tools/{n}")) {
            Ok(b) => got.push((n, b)),
            Err(_) => return false,
        }
    }
    if std::fs::create_dir_all(root.join("tools")).is_err() {
        return false;
    }
    got.into_iter()
        .all(|(n, b)| std::fs::write(root.join("tools").join(n), b).is_ok())
}

fn read_folder(root: &Path, folder: &str) -> Vec<(String, Value)> {
    let Ok(rd) = std::fs::read_dir(root.join("data").join(folder)) else {
        return vec![];
    };
    let mut out: Vec<(String, Value)> = rd
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_str()?.strip_suffix(".json")?.to_string();
            let g = std::fs::read(e.path())
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or(Value::Null);
            Some((id, g))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// The entries in the built `game-database.json`, by id.
fn built_entries(root: &Path) -> HashMap<String, Value> {
    let Some(db) = std::fs::read(root.join("game-database.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    else {
        return HashMap::new();
    };
    db.get("games")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|g| Some((g.get("id")?.as_str()?.to_string(), g.clone())))
        .collect()
}

/// What the build makes of each game, by the build's own `jq`. One run for
/// all of them; if that fails (one game it can't build), one run each, so
/// only the broken game goes without.
fn built_forms(root: &Path, games: serde_json::Map<String, Value>) -> HashMap<String, Value> {
    if games.is_empty() {
        return HashMap::new();
    }
    if let Some(all) = run_jq(root, games.clone()) {
        return all;
    }
    if games.len() < 2 {
        return HashMap::new();
    }
    games
        .into_iter()
        .filter_map(|(id, g)| {
            let mut one = serde_json::Map::new();
            one.insert(id, g);
            run_jq(root, one)
        })
        .flatten()
        .collect()
}

/// One `jq` run over these games; None when it fails.
fn run_jq(root: &Path, games: serde_json::Map<String, Value>) -> Option<HashMap<String, Value>> {
    let mut child = eax_restore::host_env::command("jq")
        .args(["-c", "-L"])
        .arg(root.join("tools"))
        .arg(r#"include "game-database"; with_entries(.key as $id | .value |= built_entry($id))"#)
        .current_dir(root)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        // A thread keeps a big input from deadlocking against jq's output.
        let text = Value::Object(games).to_string();
        std::thread::spawn(move || {
            let _ = stdin.write_all(text.as_bytes());
        });
    }
    let out = child.wait_with_output().ok()?;
    if !out.status.success() {
        return None;
    }
    serde_json::from_slice::<serde_json::Map<String, Value>>(&out.stdout)
        .ok()
        .map(|m| m.into_iter().collect())
}

/// Every game file's state, by id.
pub fn states(home: &Home) -> HashMap<String, BuildState> {
    if !available(home) {
        return HashMap::new();
    }
    let root = home.root();
    let built = built_entries(root);
    let games = read_folder(root, "games");
    let with_stores = games
        .iter()
        .filter(|(_, g)| {
            g.get("stores")
                .and_then(Value::as_object)
                .is_some_and(|s| !s.is_empty())
        })
        .map(|(id, g)| (id.clone(), g.clone()))
        .collect();
    let wants = built_forms(root, with_stores);
    let mut out = HashMap::new();
    for (id, _) in &games {
        let state = match (wants.get(id), built.get(id)) {
            (None, _) => BuildState {
                state: "changed".into(),
                fields: vec![],
            },
            (Some(_), None) => BuildState {
                state: "new".into(),
                fields: vec![],
            },
            (Some(w), Some(h)) if w == h => BuildState {
                state: "current".into(),
                fields: vec![],
            },
            (Some(w), Some(h)) => {
                let (w, h) = (
                    w.as_object().cloned().unwrap_or_default(),
                    h.as_object().cloned().unwrap_or_default(),
                );
                let mut fields: Vec<String> = w
                    .keys()
                    .chain(h.keys())
                    .filter(|k| w.get(*k) != h.get(*k))
                    .cloned()
                    .collect::<std::collections::BTreeSet<_>>()
                    .into_iter()
                    .collect();
                fields.sort();
                BuildState {
                    state: "changed".into(),
                    fields,
                }
            }
        };
        out.insert(id.clone(), state);
    }
    for (id, _) in read_folder(root, "drafts") {
        out.insert(
            id,
            BuildState {
                state: "draft".into(),
                fields: vec![],
            },
        );
    }
    out
}

/// Ids in `game-database.json` whose game file is gone (or in drafts): the
/// next build drops them.
pub fn stale(home: &Home) -> Vec<String> {
    let root = home.root();
    let have: std::collections::HashSet<String> = read_folder(root, "games")
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let mut out: Vec<String> = built_entries(root)
        .into_keys()
        .filter(|id| !have.contains(id))
        .collect();
    out.sort();
    out
}

/// Runs `tools/build-game-database.sh`; the error is what it printed.
pub fn rebuild(home: &Home) -> Result<String, String> {
    let root = home.root();
    let out = eax_restore::host_env::command("bash")
        .arg(root.join("tools/build-game-database.sh"))
        .current_dir(root)
        .output()
        .map_err(|e| e.to_string())?;
    let said = |o: &[u8]| String::from_utf8_lossy(o).trim().to_string();
    if out.status.success() {
        Ok(said(&out.stderr))
    } else {
        let err = said(&out.stderr);
        Err(if err.is_empty() {
            said(&out.stdout)
        } else {
            err
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn have_jq() -> bool {
        std::process::Command::new("jq")
            .arg("--version")
            .output()
            .is_ok()
    }

    fn game(name: &str) -> Value {
        json!({"name": name, "stores": {"steam": {"id": 1}}, "eax": {"api": "directsound3d"}})
    }

    /// A clone: the repo's own build tools, the schema, and these games.
    fn clone_with(
        games: &[(&str, &Value)],
        drafts: &[(&str, &Value)],
    ) -> (tempfile::TempDir, Home) {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let tmp = tempfile::tempdir().unwrap();
        let r = tmp.path().to_path_buf();
        std::fs::create_dir_all(r.join("tools")).unwrap();
        for f in ["game-database.jq", "build-game-database.sh"] {
            std::fs::copy(repo.join("tools").join(f), r.join("tools").join(f)).unwrap();
        }
        std::fs::create_dir_all(r.join("data/games")).unwrap();
        std::fs::create_dir_all(r.join("data/drafts")).unwrap();
        std::fs::copy(repo.join("data/schema.json"), r.join("data/schema.json")).unwrap();
        for (id, g) in games {
            std::fs::write(
                r.join(format!("data/games/{id}.json")),
                serde_json::to_string(g).unwrap(),
            )
            .unwrap();
        }
        for (id, g) in drafts {
            std::fs::write(
                r.join(format!("data/drafts/{id}.json")),
                serde_json::to_string(g).unwrap(),
            )
            .unwrap();
        }
        (tmp, Home::Clone(r))
    }

    #[test]
    fn a_matching_entry_is_current() {
        if !have_jq() {
            return;
        }
        let (_t, home) = clone_with(&[("alpha", &game("Alpha"))], &[]);
        rebuild(&home).unwrap();
        assert_eq!(
            states(&home)["alpha"],
            BuildState {
                state: "current".into(),
                fields: vec![]
            }
        );
    }

    #[test]
    fn an_edited_game_is_changed_and_names_the_fields() {
        if !have_jq() {
            return;
        }
        let (t, home) = clone_with(&[("alpha", &game("Alpha"))], &[]);
        rebuild(&home).unwrap();
        std::fs::write(
            t.path().join("data/games/alpha.json"),
            serde_json::to_string(&game("Alpha 2")).unwrap(),
        )
        .unwrap();
        let s = &states(&home)["alpha"];
        assert_eq!(s.state, "changed");
        assert_eq!(s.fields, vec!["name".to_string()]);
    }

    #[test]
    fn an_unbuilt_game_is_new() {
        if !have_jq() {
            return;
        }
        let (t, home) = clone_with(&[("alpha", &game("Alpha"))], &[]);
        rebuild(&home).unwrap();
        std::fs::write(
            t.path().join("data/games/beta.json"),
            serde_json::to_string(&game("Beta")).unwrap(),
        )
        .unwrap();
        assert_eq!(states(&home)["beta"].state, "new");
    }

    #[test]
    fn drafts_are_never_built() {
        if !have_jq() {
            return;
        }
        let (_t, home) = clone_with(&[("alpha", &game("Alpha"))], &[("wip", &game("Wip"))]);
        assert_eq!(
            states(&home)["wip"],
            BuildState {
                state: "draft".into(),
                fields: vec![]
            }
        );
    }

    #[test]
    fn a_game_with_no_built_database_is_new() {
        if !have_jq() {
            return;
        }
        let (_t, home) = clone_with(&[("alpha", &game("Alpha"))], &[]);
        assert_eq!(states(&home)["alpha"].state, "new");
    }

    #[test]
    fn no_clone_means_unavailable() {
        assert!(!available(&Home::Own("/nowhere".into())));
        let (_t, home) = clone_with(&[], &[]);
        assert_eq!(available(&home), have_jq());
        assert!(states(&Home::Own("/nowhere".into())).is_empty());
    }

    #[test]
    fn stale_lists_built_entries_whose_file_is_gone() {
        if !have_jq() {
            return;
        }
        let (t, home) = clone_with(&[("alpha", &game("Alpha")), ("beta", &game("Beta"))], &[]);
        rebuild(&home).unwrap();
        std::fs::remove_file(t.path().join("data/games/beta.json")).unwrap();
        assert_eq!(stale(&home), vec!["beta".to_string()]);
    }

    #[test]
    fn rebuild_reports_the_scripts_failure_text() {
        if !have_jq() {
            return;
        }
        let (t, home) = clone_with(&[("alpha", &game("Alpha"))], &[]);
        std::fs::create_dir_all(t.path().join("data/games/tested")).unwrap();
        std::fs::write(t.path().join("data/games/tested/old.json"), "{}").unwrap();
        let err = rebuild(&home).unwrap_err();
        assert!(err.contains("aren't used any more"), "{err}");
    }

    #[test]
    fn one_malformed_game_doesnt_mark_the_others() {
        if !have_jq() {
            return;
        }
        let bad =
            json!({"name": "Bad", "stores": {"steam": "123"}, "eax": {"api": "directsound3d"}});
        let (_t, home) = clone_with(&[("alpha", &game("Alpha")), ("bad", &bad)], &[]);
        let s = states(&home);
        assert_eq!(s["alpha"].state, "new");
        assert_eq!(s["bad"].state, "changed");
    }

    fn serve(url: &str) -> Result<Vec<u8>, String> {
        if url.ends_with("tools/game-database.jq") {
            Ok(b"# jq".to_vec())
        } else if url.ends_with("tools/build-game-database.sh") {
            Ok(b"#!/usr/bin/env bash".to_vec())
        } else {
            Err("not found".into())
        }
    }

    #[test]
    fn the_own_copy_fetches_the_build_files_when_jq_is_there() {
        let t = tempfile::tempdir().unwrap();
        let home = Home::Own(t.path().to_path_buf());
        let got = ensure_tools(&home, &serve, "https://example.test/raw");
        assert_eq!(got, have_jq());
        assert_eq!(t.path().join("tools/game-database.jq").is_file(), have_jq());
        assert_eq!(
            t.path().join("tools/build-game-database.sh").is_file(),
            have_jq()
        );
    }

    #[test]
    fn a_failed_download_leaves_the_own_copy_without_tools() {
        let t = tempfile::tempdir().unwrap();
        let home = Home::Own(t.path().to_path_buf());
        assert!(!ensure_tools(
            &home,
            &|_| Err("offline".into()),
            "https://example.test/raw"
        ));
        assert!(!t.path().join("tools").exists() || !available(&home));
    }

    #[test]
    fn a_clone_is_left_alone() {
        let (_t, home) = clone_with(&[], &[]);
        let before = available(&home);
        assert_eq!(
            ensure_tools(&home, &serve, "https://example.test/raw"),
            before
        );
    }
}
