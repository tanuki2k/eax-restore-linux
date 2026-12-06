//! What the Choose and Check steps need to know.

use super::gh::Run;
use super::privacy::{findings, Finding};
use super::send::Target;
use crate::editor::files::Home;
use serde::Serialize;

#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct Needs {
    /// The GitHub CLI is installed.
    pub gh: bool,
    /// Who it's signed in as.
    pub login: Option<String>,
    pub jq: bool,
    pub upstream: String,
    pub base: String,
}

pub fn needs(run: Run, jq_on_path: bool, t: &Target) -> Needs {
    let gh = run(&["--version"], None).is_ok_and(|o| o.ok);
    Needs {
        gh,
        login: if gh { super::gh::login(run) } else { None },
        jq: jq_on_path,
        upstream: t.upstream.clone(),
        base: t.base.clone(),
    }
}

/// The profiles (in `data/games`) that differ from what the project has.
pub fn changed(
    home: &Home,
    sent: &std::collections::BTreeMap<String, String>,
    upstream: Option<&std::collections::BTreeMap<String, String>>,
) -> Vec<String> {
    use crate::editor::{build, files};
    let hash = |id: &str| {
        std::fs::read(home.root().join(format!("data/games/{id}.json")))
            .ok()
            .map(|b| files::sha(&b))
    };
    let mut ids: Vec<String> = match home {
        // What was downloaded is what the project had then; an edit shows as a different hash.
        Home::Own(root) => {
            let base: std::collections::BTreeMap<String, String> =
                std::fs::read(root.join("baseline.json"))
                    .ok()
                    .and_then(|b| serde_json::from_slice(&b).ok())
                    .unwrap_or_default();
            game_ids(home)
                .into_iter()
                .filter(|id| {
                    let now = hash(id);
                    now.is_some() && base.get(&format!("data/games/{id}.json")) != now.as_ref()
                })
                .collect()
        }
        // A clone is compared with the project's own copy, so a Rebuild
        // (which only brings its database level with its files) changes nothing.
        Home::Clone(_) => match upstream {
            Some(up) => game_ids(home)
                .into_iter()
                .filter(|id| {
                    let now = hash(id);
                    now.is_some() && up.get(&format!("data/games/{id}.json")) != now.as_ref()
                })
                .collect(),
            None => {
                let states = build::states(home);
                game_ids(home)
                    .into_iter()
                    .filter(|id| {
                        states
                            .get(id)
                            .is_some_and(|s| s.state == "changed" || s.state == "new")
                    })
                    .collect()
            }
        },
    };
    // Already sent, and not edited since.
    ids.retain(|id| sent.get(id) != hash(id).as_ref());
    ids.sort();
    ids
}

fn game_ids(home: &Home) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(home.root().join("data/games")) else {
        return vec![];
    };
    rd.flatten()
        .filter_map(|e| {
            e.file_name()
                .to_str()?
                .strip_suffix(".json")
                .map(String::from)
        })
        .collect()
}

#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct Check {
    pub id: String,
    pub name: String,
    /// Why it can't be sent yet.
    pub errors: Vec<String>,
    pub findings: Vec<Finding>,
}

pub const TODO: &str = "A setting still has a TODO title or reason. Write them before sending.";
pub const NO_STORE: &str =
    "Add at least one store with its ID, so the profile can be matched to a game.";

pub fn check(home: &Home, id: &str, user_home: &str, user: &str) -> Result<Check, String> {
    use crate::editor::{store, validate};
    let game = store::load(home, "games", id)?;
    let name = game
        .get("name")
        .and_then(|n| n.as_str())
        .unwrap_or(id)
        .to_string();
    let mut errors = match store::schema(home) {
        Ok(schema) => validate::errors(&schema, &game),
        Err(e) => vec![e],
    };
    if game
        .get("game_config")
        .is_some_and(|c| c.to_string().contains("TODO"))
    {
        errors.push(TODO.to_string());
    }
    if super::pr::store_ids(&game).is_empty() {
        errors.push(NO_STORE.to_string());
    }
    Ok(Check {
        id: id.into(),
        name,
        errors,
        findings: findings(&game, user_home, user),
    })
}

#[cfg(test)]
mod tests {
    use super::super::gh::Out;
    use super::*;
    use std::path::Path;

    fn put(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    /// An own copy with a schema that wants a name, and these game files.
    fn own(files: &[(&str, &str)]) -> (tempfile::TempDir, Home) {
        let tmp = tempfile::tempdir().unwrap();
        put(
            tmp.path(),
            "data/schema.json",
            r#"{"type":"object","required":["name"]}"#,
        );
        for (id, text) in files {
            put(tmp.path(), &format!("data/games/{id}.json"), text);
        }
        let home = Home::Own(tmp.path().to_path_buf());
        (tmp, home)
    }

    fn baseline(root: &Path, entries: &[(&str, &str)]) {
        let map: std::collections::BTreeMap<String, String> = entries
            .iter()
            .map(|(id, text)| {
                (
                    format!("data/games/{id}.json"),
                    crate::editor::files::sha(text.as_bytes()),
                )
            })
            .collect();
        put(root, "baseline.json", &serde_json::to_string(&map).unwrap());
    }

    const GOOD: &str = r#"{"name":"Quake 4","stores":{"steam":{"id":2210}}}"#;

    #[test]
    fn changed_is_every_file_whose_hash_differs_from_its_baseline() {
        let (tmp, home) = own(&[("a", GOOD), ("b", GOOD)]);
        baseline(tmp.path(), &[("a", GOOD), ("b", "{}")]);
        assert_eq!(changed(&home, &Default::default(), None), ["b"]);
    }

    #[test]
    fn a_file_with_no_baseline_entry_is_changed() {
        let (tmp, home) = own(&[("a", GOOD), ("new", GOOD)]);
        baseline(tmp.path(), &[("a", GOOD)]);
        assert_eq!(changed(&home, &Default::default(), None), ["new"]);
    }

    #[test]
    fn drafts_are_never_changed() {
        let (tmp, home) = own(&[("a", GOOD)]);
        baseline(tmp.path(), &[("a", GOOD)]);
        put(tmp.path(), "data/drafts/wip.json", GOOD);
        assert!(changed(&home, &Default::default(), None).is_empty());
    }

    #[test]
    fn a_clone_with_no_jq_tools_has_no_changed_profiles() {
        let (tmp, _) = own(&[("a", GOOD)]);
        let clone = Home::Clone(tmp.path().to_path_buf());
        assert!(changed(&clone, &Default::default(), None).is_empty());
    }

    fn hash_of(root: &Path, id: &str) -> String {
        crate::editor::files::sha(
            &std::fs::read(root.join(format!("data/games/{id}.json"))).unwrap(),
        )
    }

    #[test]
    fn a_sent_profile_is_not_changed_until_it_is_edited_again() {
        let (tmp, home) = own(&[("a", GOOD), ("b", GOOD)]);
        let sent = [("a".to_string(), hash_of(tmp.path(), "a"))]
            .into_iter()
            .collect();
        assert_eq!(changed(&home, &sent, None), ["b"]);
        put(
            tmp.path(),
            "data/games/a.json",
            r#"{"name":"Quake 4 again"}"#,
        );
        assert_eq!(changed(&home, &sent, None), ["a", "b"]);
    }

    #[test]
    fn a_clone_compares_with_the_projects_copy() {
        let (tmp, _) = own(&[("same", GOOD), ("edited", GOOD), ("new", GOOD)]);
        for f in ["tools/game-database.jq", "tools/build-game-database.sh"] {
            put(tmp.path(), f, "");
        }
        let clone = Home::Clone(tmp.path().to_path_buf());
        let up: std::collections::BTreeMap<String, String> = [
            (
                "data/games/same.json".to_string(),
                hash_of(tmp.path(), "same"),
            ),
            ("data/games/edited.json".to_string(), "old".to_string()),
        ]
        .into_iter()
        .collect();
        assert_eq!(
            changed(&clone, &Default::default(), Some(&up)),
            ["edited", "new"]
        );
    }

    #[test]
    fn a_clean_profile_has_no_errors() {
        let (_t, home) = own(&[("a", GOOD)]);
        let c = check(&home, "a", "/home/zed", "zed").unwrap();
        assert_eq!(c.name, "Quake 4");
        assert!(c.errors.is_empty(), "{:?}", c.errors);
        assert!(c.findings.is_empty());
    }

    #[test]
    fn a_schema_problem_is_an_error() {
        let (_t, home) = own(&[("a", r#"{"stores":{"steam":{"id":1}}}"#)]);
        assert!(!check(&home, "a", "/home/zed", "zed")
            .unwrap()
            .errors
            .is_empty());
    }

    #[test]
    fn a_todo_in_a_setting_is_an_error() {
        let g = r#"{"name":"Q","stores":{"steam":{"id":1}},"game_config":{"audio_settings":[{"title":"TODO"}]}}"#;
        let (_t, home) = own(&[("a", g)]);
        assert!(check(&home, "a", "/home/zed", "zed")
            .unwrap()
            .errors
            .contains(&TODO.to_string()));
    }

    #[test]
    fn a_profile_with_no_store_id_is_an_error() {
        let (_t, home) = own(&[("a", r#"{"name":"Q","stores":{"steam":{}}}"#)]);
        assert!(check(&home, "a", "/home/zed", "zed")
            .unwrap()
            .errors
            .contains(&NO_STORE.to_string()));
    }

    #[test]
    fn a_home_folder_in_the_notes_is_a_finding() {
        let g = r#"{"name":"Q","notes":["from /home/zed/q"],"stores":{"steam":{"id":1}}}"#;
        let (_t, home) = own(&[("a", g)]);
        let c = check(&home, "a", "/home/zed", "zed").unwrap();
        assert_eq!(c.findings.len(), 1);
        assert_eq!(c.findings[0].where_, "/notes/0");
    }

    fn out(ok: bool, s: &str) -> Result<Out, String> {
        Ok(Out {
            ok,
            stdout: s.into(),
            stderr: String::new(),
        })
    }

    #[test]
    fn needs_says_which_of_gh_login_and_jq_are_missing() {
        let t = Target {
            upstream: "a/b".into(),
            base: "dev".into(),
        };
        let no_gh = needs(&|_, _| Err("no".into()), false, &t);
        assert!(!no_gh.gh && no_gh.login.is_none() && !no_gh.jq);
        let signed_out = needs(
            &|a, _| {
                if a[0] == "--version" {
                    out(true, "gh 2")
                } else {
                    out(false, "")
                }
            },
            true,
            &t,
        );
        assert!(signed_out.gh && signed_out.login.is_none() && signed_out.jq);
        let all = needs(
            &|a, _| out(true, if a[0] == "--version" { "gh 2" } else { "sam\n" }),
            true,
            &t,
        );
        assert_eq!(all.login.as_deref(), Some("sam"));
        assert_eq!((all.upstream.as_str(), all.base.as_str()), ("a/b", "dev"));
    }
}
