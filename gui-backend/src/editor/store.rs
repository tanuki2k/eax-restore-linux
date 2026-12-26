//! Reads and writes the game files in a games folder: listing, loading, the
//! change preview and saving in canonical form.

use super::files::Home;
use super::format::canonical;
use super::plain;
use super::validate;
use serde::Serialize;
use serde_json::Value;
use std::path::PathBuf;

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub folder: String,
    pub name: String,
    pub compatibility: String,
    pub steam: Option<u64>,
    pub gog: Option<u64>,
    pub has_config: bool,
    pub settings: usize,
    pub unverified: usize,
    /// What the card's badges show, read from the same file.
    pub badges: Badges,
    /// The release year and audio API, as the file has them; empty when it doesn't.
    pub year: String,
    pub api: String,
    /// Seconds since 1970, where `dates` can tell.
    pub created: Option<u64>,
    pub edited: Option<u64>,
    /// Where the file stands against the built database; a clone with `jq` only.
    pub build: Option<super::build::BuildState>,
    /// The cover kept for this game's store id, if one is already downloaded.
    pub art: Option<String>,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub diff: String,
    pub same: bool,
    pub new_file: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub errors: Vec<String>,
    pub json: String,
}

const BAD_ID: &str = "That isn't a valid file name. Use lowercase letters, numbers and dashes.";

/// Only the two folders, and ids that can't be a path.
pub fn check_id(folder: &str, id: &str) -> Result<(), String> {
    let mut chars = id.chars();
    let first_ok = chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    let rest_ok = chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if matches!(folder, "games" | "drafts") && first_ok && rest_ok {
        Ok(())
    } else {
        Err(BAD_ID.to_string())
    }
}

fn path(home: &Home, folder: &str, id: &str) -> Result<PathBuf, String> {
    check_id(folder, id)?;
    Ok(home
        .root()
        .join("data")
        .join(folder)
        .join(format!("{id}.json")))
}

pub fn schema(home: &Home) -> Result<Value, String> {
    let p = home.root().join("data/schema.json");
    let bytes = std::fs::read(&p)
        .map_err(|_| "The game files have no data/schema.json file.".to_string())?;
    serde_json::from_slice(&bytes).map_err(|_| {
        "The game files couldn't be read, so update them in Settings, then try again.".to_string()
    })
}

fn count_settings(g: &Value) -> (usize, usize) {
    let gc = g.get("game_config");
    let all: Vec<&Value> = ["audio_settings", "optional_settings"]
        .iter()
        .filter_map(|k| gc.and_then(|c| c.get(*k)).and_then(Value::as_array))
        .flatten()
        .collect();
    let truthy =
        |v: Option<&Value>| !matches!(v, None | Some(Value::Null) | Some(Value::Bool(false)));
    let mut unverified = all.iter().filter(|s| !truthy(s.get("verified"))).count();
    // The alsoft.ini values are verified as one.
    let inst = g.get("install");
    if truthy(inst.and_then(|i| i.get("alsoft_ini")))
        && !truthy(inst.and_then(|i| i.get("alsoft_verified")))
    {
        unverified += 1;
    }
    (all.len(), unverified)
}

/// How many settings a list has, and how many of them still need checking.
#[derive(Serialize, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub total: usize,
    pub unverified: usize,
}

/// The five slots on a card: audio settings, optional settings, patches, rollback and how the game is found.
#[derive(Serialize, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Badges {
    pub audio: Tally,
    pub optional: Tally,
    /// Community patches (the game's list and each store's own) plus a non-store copy's official ones.
    pub patches: usize,
    /// Any store has a beta branch, builds or steps to get back to a version with EAX.
    pub rollback: bool,
    /// 0 nothing, 1 an exe, 2 marker files (which win over an exe when finding the game).
    pub finds: u8,
}

fn badges(g: &Value) -> Badges {
    let truthy =
        |v: Option<&Value>| !matches!(v, None | Some(Value::Null) | Some(Value::Bool(false)));
    let tally = |key: &str| {
        let list = g
            .get("game_config")
            .and_then(|c| c.get(key))
            .and_then(Value::as_array);
        Tally {
            total: list.map_or(0, Vec::len),
            unverified: list.map_or(0, |l| {
                l.iter().filter(|s| !truthy(s.get("verified"))).count()
            }),
        }
    };
    let mut audio = tally("audio_settings");
    // The alsoft.ini values are verified as one, and belong with the audio settings.
    let inst = g.get("install");
    if truthy(inst.and_then(|i| i.get("alsoft_ini")))
        && !truthy(inst.and_then(|i| i.get("alsoft_verified")))
    {
        audio.unverified += 1;
    }
    let len = |v: Option<&Value>| v.and_then(Value::as_array).map_or(0, Vec::len);
    let stores = g.get("stores").and_then(Value::as_object);
    let mut patches = len(g.get("patches"));
    let mut rollback = false;
    for (_, st) in stores.into_iter().flatten() {
        patches += len(st.get("patches")) + len(st.get("official_patches"));
        rollback |= truthy(st.get("beta_branch"))
            || len(st.get("rollback_builds")) > 0
            || len(st.get("rollback_steps")) > 0;
    }
    let finds = if len(g.get("marker_files")) > 0 {
        2
    } else {
        u8::from(truthy(g.get("exe")))
    };
    Badges {
        audio,
        optional: tally("optional_settings"),
        patches,
        rollback,
        finds,
    }
}

fn row(folder: &str, id: &str, g: &Value) -> Row {
    let store_id = |s: &str| {
        g.get("stores")
            .and_then(|x| x.get(s))
            .and_then(|x| x.get("id"))
            .and_then(Value::as_u64)
    };
    let (settings, unverified) = count_settings(g);
    Row {
        id: id.to_string(),
        folder: folder.to_string(),
        name: g
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(id)
            .to_string(),
        compatibility: g
            .get("compatibility")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string(),
        steam: store_id("steam"),
        gog: store_id("gog"),
        badges: badges(g),
        has_config: g
            .get("game_config")
            .is_some_and(|c| !c.is_null() && c != &Value::Object(Default::default())),
        settings,
        unverified,
        year: g
            .get("released")
            .and_then(Value::as_str)
            .map(|d| d.chars().take(4).collect())
            .unwrap_or_default(),
        api: g
            .pointer("/eax/api")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        created: None,
        edited: None,
        build: None,
        art: None,
    }
}

/// Every game file, games first and then drafts, each folder in name order.
/// A file that isn't valid JSON still lists, under its id.
pub fn list(home: &Home) -> Vec<Row> {
    let mut out = vec![];
    for folder in ["games", "drafts"] {
        let Ok(rd) = std::fs::read_dir(home.root().join("data").join(folder)) else {
            continue;
        };
        let mut names: Vec<String> = rd
            .flatten()
            .filter_map(|e| {
                e.file_name()
                    .to_str()
                    .and_then(|n| n.strip_suffix(".json"))
                    .map(str::to_string)
            })
            .filter(|id| check_id(folder, id).is_ok())
            .collect();
        names.sort();
        for id in names {
            let g = std::fs::read(
                home.root()
                    .join("data")
                    .join(folder)
                    .join(format!("{id}.json")),
            )
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(Value::is_object)
            .unwrap_or(Value::Null);
            out.push(row(folder, &id, &g));
        }
    }
    out
}

pub fn load(home: &Home, folder: &str, id: &str) -> Result<Value, String> {
    let p = path(home, folder, id)?;
    let bytes = std::fs::read(&p).map_err(|_| format!("There's no {id} profile."))?;
    serde_json::from_slice(&bytes).map_err(|e| {
        format!(
            "The file for {id} has a formatting error near line {}, column {}, so the editor can't open it.",
            e.line(),
            e.column()
        )
    })
}

/// The game as it will be written: no `id`, in canonical form.
pub fn rendered(game: &Value) -> String {
    let mut g = game.clone();
    if let Some(o) = g.as_object_mut() {
        o.shift_remove("id");
    }
    canonical(&g)
}

const NOT_OBJECT: &str = "A game profile has to be a JSON object.";

/// What a save would change on disk, as a unified diff.
pub fn preview(home: &Home, folder: &str, id: &str, game: &Value) -> Result<Preview, String> {
    let p = path(home, folder, id)?;
    if !game.is_object() {
        return Err(NOT_OBJECT.to_string());
    }
    let old = std::fs::read_to_string(&p).unwrap_or_default();
    let new = rendered(game);
    let name = format!("data/{folder}/{id}.json");
    let diff = similar::TextDiff::from_lines(&old, &new)
        .unified_diff()
        .context_radius(2)
        .header(&format!("{name} (on disk)"), &format!("{name} (new)"))
        .to_string();
    Ok(Preview {
        diff,
        same: old == new,
        new_file: !p.exists(),
    })
}

/// Writes the one file. A game that doesn't pass the schema still saves (it
/// may be a draft in progress); its problems come back with it.
pub fn save(home: &Home, folder: &str, id: &str, game: &Value) -> Result<Saved, String> {
    let p = path(home, folder, id)?;
    if !game.is_object() {
        return Err(NOT_OBJECT.to_string());
    }
    let json = rendered(game);
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| plain::io(&format!("Couldn't save {id}"), &e))?;
    }
    std::fs::write(&p, &json).map_err(|e| plain::io(&format!("Couldn't save {id}"), &e))?;
    let written: Value = serde_json::from_str(&json)
        .map_err(|_| plain::failed(&format!("Couldn't check {id} after saving it")))?;
    let errors = match schema(home) {
        Ok(s) => validate::errors_for(&s, &written, folder == "drafts"),
        Err(e) => vec![e],
    };
    Ok(Saved { errors, json })
}

/// A new, nearly empty game in `data/games`, with no compatibility until
/// someone checks it. A store and ID seen on a local install go in marked as
/// such.
pub fn new_stub(
    home: &Home,
    id: &str,
    name: &str,
    store: Option<(&str, u64)>,
) -> Result<Saved, String> {
    check_id("games", id)?;
    for folder in ["games", "drafts"] {
        if path(home, folder, id)?.exists() {
            return Err(format!("There's already a {id} profile."));
        }
    }
    let mut stores = serde_json::Map::new();
    if let Some((s @ ("steam" | "gog"), n)) = store {
        stores.insert(
            s.to_string(),
            serde_json::json!({"id": n, "id_source": "local_install_verified"}),
        );
    }
    let game = serde_json::json!({"name": name, "stores": stores, "eax": {"api": "directsound3d"}});
    save(home, "games", id, &game)
}

/// Deletes a game file. Nothing else refers to it by path, so it's the file alone;
/// a tracked one can be got back from git.
pub fn remove(home: &Home, folder: &str, id: &str) -> Result<(), String> {
    let p = path(home, folder, id)?;
    if !p.is_file() {
        return Err(format!("There's no {id} profile."));
    }
    std::fs::remove_file(p).map_err(|e| plain::io(&format!("Couldn't delete {id}"), &e))
}

/// Moves a game file between `games` and `drafts`. `git mv` when git tracks
/// it, so the move shows as a rename; a plain rename otherwise.
pub fn promote(home: &Home, id: &str, from: &str, to: &str) -> Result<(), String> {
    let (a, b) = (path(home, from, id)?, path(home, to, id)?);
    if !a.is_file() {
        return Err(format!("There's no {id} profile."));
    }
    if b.exists() {
        return Err(format!("There's already a {id} profile in {to}."));
    }
    if let Some(dir) = b.parent() {
        std::fs::create_dir_all(dir).map_err(|e| plain::io(&format!("Couldn't move {id}"), &e))?;
    }
    let git = |args: &[&std::ffi::OsStr]| {
        eax_restore::host_env::command("git")
            .args(args)
            .current_dir(home.root())
            .output()
    };
    let tracked = git(&[
        "ls-files".as_ref(),
        "--error-unmatch".as_ref(),
        a.as_os_str(),
    ])
    .is_ok_and(|o| o.status.success());
    if tracked {
        let out = git(&["mv".as_ref(), a.as_os_str(), b.as_os_str()]).map_err(|_| {
            plain::failed(&format!(
                "Couldn't move {id}, because git, which it uses for the move, couldn't be started"
            ))
        })?;
        if !out.status.success() {
            return Err(plain::git(&format!("Couldn't move {id}"), &out.stderr));
        }
        Ok(())
    } else {
        std::fs::rename(&a, &b).map_err(|e| plain::io(&format!("Couldn't move {id}"), &e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::Path;

    #[test]
    fn a_profile_can_be_deleted_once_and_only_by_a_valid_name() {
        let (_t, home) = world();
        assert!(remove(&home, "drafts", "beta").is_ok());
        assert!(remove(&home, "drafts", "beta")
            .unwrap_err()
            .contains("no beta profile"));
        assert!(remove(&home, "games", "../schema").is_err());
        assert!(path(&home, "games", "alpha").unwrap().is_file());
    }

    const BAD_ID: &str = "That isn't a valid file name. Use lowercase letters, numbers and dashes.";

    /// A games folder with the real schema, `alpha` and `broken` in games and
    /// `beta` in drafts.
    fn world() -> (tempfile::TempDir, Home) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_path_buf();
        let data = root.join("data");
        std::fs::create_dir_all(data.join("games")).unwrap();
        std::fs::create_dir_all(data.join("drafts")).unwrap();
        std::fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/schema.json"),
            data.join("schema.json"),
        )
        .unwrap();
        let alpha = json!({"name": "Alpha", "compatibility": "verified",
            "stores": {"steam": {"id": 10}, "gog": {"id": 20}}, "eax": {"api": "directsound3d"},
            "install": {"alsoft_ini": {"general": {"a": "b"}}},
            "game_config": {"audio_settings": [{"verified": true}, {}], "optional_settings": [{}]}});
        std::fs::write(
            data.join("games/alpha.json"),
            serde_json::to_string(&alpha).unwrap(),
        )
        .unwrap();
        std::fs::write(data.join("games/broken.json"), "{not json").unwrap();
        std::fs::write(data.join("drafts/beta.json"), r#"{"name": "Beta"}"#).unwrap();
        (tmp, Home::Own(root))
    }

    fn valid(name: &str) -> Value {
        json!({"name": name, "stores": {"steam": {"id": 1}}, "eax": {"api": "directsound3d"}})
    }

    #[test]
    fn list_reads_the_year_and_api() {
        let (_t, home) = world();
        std::fs::write(
            home.root().join("data/games/alpha.json"),
            r#"{"released": "2000-06-23", "eax": {"api": "openal"}}"#,
        )
        .unwrap();
        let rows = list(&home);
        let of = |id: &str| rows.iter().find(|r| r.id == id).unwrap();
        assert_eq!(
            (of("alpha").year.as_str(), of("alpha").api.as_str()),
            ("2000", "openal")
        );
        assert_eq!(
            (of("beta").year.as_str(), of("beta").api.as_str()),
            ("", "")
        );
    }

    #[test]
    fn list_counts_settings_and_unverified() {
        let (_t, home) = world();
        let rows = list(&home);
        let a = rows.iter().find(|r| r.id == "alpha").unwrap();
        assert_eq!(
            (a.folder.as_str(), a.name.as_str(), a.compatibility.as_str()),
            ("games", "Alpha", "verified")
        );
        assert_eq!((a.steam, a.gog, a.has_config), (Some(10), Some(20), true));
        // Three settings, one verified; the alsoft.ini values count as one more to check.
        assert_eq!((a.settings, a.unverified), (3, 3));
    }

    #[test]
    fn badges_split_the_settings_and_read_patches_rollback_and_how_the_game_is_found() {
        let g = serde_json::json!({
            "exe": "a.exe",
            "marker_files": ["A.dat"],
            "patches": [{"title": "p"}],
            "game_config": {
                "audio_settings": [{"verified": true}, {}],
                "optional_settings": [{"verified": true}]
            },
            "stores": {
                "steam": {"id": 1, "patches": [{"title": "q"}], "beta_branch": "old"},
                "non_store": {"official_patches": [{"title": "o"}]}
            }
        });
        let b = badges(&g);
        assert_eq!((b.audio.total, b.audio.unverified), (2, 1));
        assert_eq!((b.optional.total, b.optional.unverified), (1, 0));
        assert_eq!((b.patches, b.rollback, b.finds), (3, true, 2));
        // No marker files: the exe is what finds the game. Nothing at all: a gap.
        assert_eq!(badges(&serde_json::json!({"exe": "a.exe"})).finds, 1);
        assert_eq!(badges(&serde_json::json!({})), Badges::default());
    }

    #[test]
    fn a_broken_json_file_lists_with_its_id_as_name() {
        let (_t, home) = world();
        let b = list(&home).into_iter().find(|r| r.id == "broken").unwrap();
        assert_eq!(
            (b.name.as_str(), b.compatibility.as_str(), b.folder.as_str()),
            ("broken", "unknown", "games")
        );
    }

    #[test]
    fn drafts_list_under_their_folder() {
        let (_t, home) = world();
        let b = list(&home).into_iter().find(|r| r.id == "beta").unwrap();
        assert_eq!((b.folder.as_str(), b.name.as_str()), ("drafts", "Beta"));
    }

    #[test]
    fn load_reads_a_game() {
        let (_t, home) = world();
        assert_eq!(load(&home, "games", "alpha").unwrap()["name"], "Alpha");
        assert!(load(&home, "games", "nope").is_err());
    }

    #[test]
    fn save_writes_canonical_text_and_drops_id() {
        let (_t, home) = world();
        let mut g = valid("Gamma");
        g["id"] = json!("gamma");
        let s = save(&home, "games", "gamma", &g).unwrap();
        assert!(s.errors.is_empty(), "{:?}", s.errors);
        let on_disk = std::fs::read_to_string(home.root().join("data/games/gamma.json")).unwrap();
        assert_eq!(on_disk, s.json);
        assert_eq!(on_disk, canonical(&valid("Gamma")));
        assert!(serde_json::from_str::<Value>(&on_disk)
            .unwrap()
            .get("id")
            .is_none());
    }

    #[test]
    fn save_writes_one_file_only() {
        let (_t, home) = world();
        let alpha = home.root().join("data/games/alpha.json");
        let before = std::fs::read_to_string(&alpha).unwrap();
        save(&home, "games", "gamma", &valid("Gamma")).unwrap();
        assert_eq!(std::fs::read_to_string(&alpha).unwrap(), before);
    }

    #[test]
    fn an_invalid_game_still_saves_and_returns_errors() {
        let (_t, home) = world();
        let s = save(&home, "drafts", "wip", &json!({"name": "x"})).unwrap();
        assert!(!s.errors.is_empty());
        assert!(home.root().join("data/drafts/wip.json").is_file());
    }

    #[test]
    fn preview_shows_added_lines_for_a_new_file() {
        let (_t, home) = world();
        let p = preview(&home, "games", "gamma", &valid("Gamma")).unwrap();
        assert!(p.new_file && !p.same);
        assert!(
            p.diff.contains("--- data/games/gamma.json (on disk)"),
            "{}",
            p.diff
        );
        assert!(
            p.diff.contains("+++ data/games/gamma.json (new)"),
            "{}",
            p.diff
        );
        assert!(p.diff.contains("+  \"name\": \"Gamma\""), "{}", p.diff);
        assert!(!home.root().join("data/games/gamma.json").exists());
    }

    #[test]
    fn preview_is_same_for_an_untouched_file() {
        let (_t, home) = world();
        save(&home, "games", "gamma", &valid("Gamma")).unwrap();
        let p = preview(&home, "games", "gamma", &valid("Gamma")).unwrap();
        assert!(p.same && !p.new_file);
        assert_eq!(p.diff, "");
        let p = preview(&home, "games", "gamma", &valid("Gamma 2")).unwrap();
        assert!(!p.same);
        assert!(p.diff.contains("-  \"name\": \"Gamma\""), "{}", p.diff);
    }

    #[test]
    fn a_path_shaped_id_is_refused_before_writing() {
        let (t, home) = world();
        for id in ["../x", "a/b", "", "A", "-a", "a\n"] {
            assert_eq!(check_id("games", id), Err(BAD_ID.to_string()), "{id:?}");
            assert_eq!(save(&home, "games", id, &valid("x")).unwrap_err(), BAD_ID);
            assert_eq!(load(&home, "games", id).unwrap_err(), BAD_ID);
            assert_eq!(
                preview(&home, "games", id, &valid("x")).unwrap_err(),
                BAD_ID
            );
        }
        assert_eq!(check_id("elsewhere", "ok"), Err(BAD_ID.to_string()));
        assert_eq!(check_id("games", "a-1"), Ok(()));
        assert!(!t.path().join("x.json").exists());
        assert!(!t.path().join("data/x.json").exists());
    }

    #[test]
    fn new_stub_has_no_compatibility_and_a_store_marked_local_install_verified() {
        let (_t, home) = world();
        let s = new_stub(&home, "delta", "Delta", Some(("steam", 77))).unwrap();
        let v: Value = serde_json::from_str(&s.json).unwrap();
        assert!(v.get("compatibility").is_none());
        assert_eq!(
            v["stores"]["steam"],
            json!({"id": 77, "id_source": "local_install_verified"})
        );
        assert_eq!(v["eax"]["api"], "directsound3d");
        assert!(home.root().join("data/games/delta.json").is_file());
    }

    #[test]
    fn new_stub_refuses_a_duplicate_id() {
        let (_t, home) = world();
        assert_eq!(
            new_stub(&home, "alpha", "Alpha", None).unwrap_err(),
            "There's already a alpha profile."
        );
        assert_eq!(
            new_stub(&home, "beta", "Beta", None).unwrap_err(),
            "There's already a beta profile."
        );
    }

    #[test]
    fn promote_moves_a_file_and_refuses_a_duplicate() {
        let (_t, home) = world();
        promote(&home, "alpha", "games", "drafts").unwrap();
        assert!(!home.root().join("data/games/alpha.json").exists());
        assert!(home.root().join("data/drafts/alpha.json").is_file());
        std::fs::write(home.root().join("data/games/beta.json"), "{}").unwrap();
        assert_eq!(
            promote(&home, "beta", "games", "drafts").unwrap_err(),
            "There's already a beta profile in drafts."
        );
        assert!(home.root().join("data/games/beta.json").is_file());
        assert_eq!(
            promote(&home, "../x", "games", "drafts").unwrap_err(),
            BAD_ID
        );
        assert_eq!(
            promote(&home, "nope", "games", "drafts").unwrap_err(),
            "There's no nope profile."
        );
    }

    #[test]
    fn promote_uses_git_mv_for_a_tracked_file() {
        let (_t, home) = world();
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .current_dir(home.root())
                .output()
        };
        if git(&["init", "-q"]).is_err() {
            return;
        }
        git(&["add", "data/games/alpha.json"]).unwrap();
        // A rename only shows against a committed file.
        git(&[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "commit",
            "-qm",
            "x",
        ])
        .unwrap();
        promote(&home, "alpha", "games", "drafts").unwrap();
        let status = String::from_utf8(git(&["status", "--porcelain"]).unwrap().stdout).unwrap();
        assert!(
            status.contains("R  data/games/alpha.json -> data/drafts/alpha.json"),
            "{status}"
        );
    }

    #[test]
    fn a_game_that_isnt_an_object_is_refused_and_nothing_is_written() {
        let (_t, home) = world();
        let alpha = home.root().join("data/games/alpha.json");
        let before = std::fs::read_to_string(&alpha).unwrap();
        for bad in [json!(null), json!([]), json!("x"), json!(3)] {
            let msg = "A game profile has to be a JSON object.";
            assert_eq!(
                save(&home, "games", "alpha", &bad).unwrap_err(),
                msg,
                "{bad}"
            );
            assert_eq!(
                preview(&home, "games", "alpha", &bad).unwrap_err(),
                msg,
                "{bad}"
            );
        }
        assert_eq!(std::fs::read_to_string(&alpha).unwrap(), before);
    }
}
