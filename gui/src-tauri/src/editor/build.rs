//! A copy's build status: how each game file stands against the built
//! `game-database.json`, and rebuilding it. The build itself is `database.rs`.

use super::database;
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

/// A folder with game files to build from. A clone has them, and so does the app's own copy once it's downloaded.
pub fn available(home: &Home) -> bool {
    home.root().join("data/games").is_dir()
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

/// What the build makes of each game. One it can't build is left out, so only
/// that game reads as changed.
fn built_forms(games: Vec<(String, Value)>) -> HashMap<String, Value> {
    games
        .into_iter()
        .filter_map(|(id, g)| Some((id.clone(), database::built_entry(&id, &g).ok()?)))
        .collect()
}

/// Every game file's state, by id.
pub fn states(home: &Home) -> HashMap<String, BuildState> {
    if !available(home) {
        return HashMap::new();
    }
    let root = home.root();
    let built = built_entries(root);
    let games = read_folder(root, "games");
    let wants = built_forms(games.clone());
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

/// Rebuilds `game-database.json`; the error is what the build refused over.
pub fn rebuild(home: &Home) -> Result<String, String> {
    database::rebuild(home.root())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
        let (_t, home) = clone_with(&[("alpha", &game("Alpha"))], &[]);
        assert_eq!(states(&home)["alpha"].state, "new");
    }

    #[test]
    fn no_clone_means_unavailable() {
        assert!(!available(&Home::Own("/nowhere".into())));
        let (_t, home) = clone_with(&[], &[]);
        assert!(available(&home));
        assert!(states(&Home::Own("/nowhere".into())).is_empty());
    }

    #[test]
    fn stale_lists_built_entries_whose_file_is_gone() {
        let (t, home) = clone_with(&[("alpha", &game("Alpha")), ("beta", &game("Beta"))], &[]);
        rebuild(&home).unwrap();
        std::fs::remove_file(t.path().join("data/games/beta.json")).unwrap();
        assert_eq!(stale(&home), vec!["beta".to_string()]);
    }

    #[test]
    fn rebuild_reports_why_it_refused() {
        let (t, home) = clone_with(&[("alpha", &game("Alpha"))], &[]);
        std::fs::create_dir_all(t.path().join("data/games/tested")).unwrap();
        std::fs::write(t.path().join("data/games/tested/old.json"), "{}").unwrap();
        let err = rebuild(&home).unwrap_err();
        assert!(err.contains("aren't used any more"), "{err}");
    }

    #[test]
    fn one_malformed_game_doesnt_mark_the_others() {
        let bad =
            json!({"name": "Bad", "stores": {"steam": "123"}, "eax": {"api": "directsound3d"}});
        let (_t, home) = clone_with(&[("alpha", &game("Alpha")), ("bad", &bad)], &[]);
        let s = states(&home);
        assert_eq!(s["alpha"].state, "new");
        assert_eq!(s["bad"].state, "changed");
    }

    #[test]
    fn a_game_with_no_store_reads_current_after_a_rebuild() {
        // A game with only a non-store copy is built with an empty stores block, so it matches.
        let retail = json!({"name": "Retail", "exe": "a.exe", "marker_files": ["a.dat"], "stores": {"non_store": {}}, "eax": {"api": "directsound3d"}});
        let (_t, home) = clone_with(&[("retail", &retail)], &[]);
        rebuild(&home).unwrap();
        assert_eq!(states(&home)["retail"].state, "current");
    }

    #[test]
    fn rebuild_returns_the_owned_list_warning_and_writes_the_file() {
        let (t, home) = clone_with(&[("alpha", &game("Alpha"))], &[]);
        std::fs::write(t.path().join("data/owned.json"), r#"["gone"]"#).unwrap();
        assert!(rebuild(&home).unwrap().contains("gone"));
        assert!(t.path().join("game-database.json").is_file());
    }
}
