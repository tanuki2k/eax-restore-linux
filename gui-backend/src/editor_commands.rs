//! The editor's commands as plain functions over paths, so tests can aim them
//! at a temporary home. `commands.rs` wraps each one for the window.

use crate::editor::build;
use crate::editor::config::{self, EditorConfig};
use crate::editor::dates;
use crate::editor::files::{self, FetchReport, Home};
use crate::editor::store::{self, Preview, Row, Saved};
use eax_restore::library::StoreKind;
use serde::Serialize;
use serde_json::Value;
use std::path::Path;

pub type Get<'a> = &'a dyn Fn(&str) -> Result<Vec<u8>, String>;

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct EditorDto {
    pub enabled: bool,
    pub clone: Option<String>,
    /// The game files are there to edit.
    pub ready: bool,
    /// A clone with `jq`: build tags, Rebuild database and Move are on offer.
    pub tools: bool,
    /// The clone's checked-out branch, for the editor's footer.
    pub branch: Option<String>,
    /// The Library reads the database rebuilt here.
    pub in_library: bool,
}

/// The branch a clone has checked out, read from `.git/HEAD`; None for a
/// detached head or a folder that isn't a clone.
fn branch_of(root: &Path) -> Option<String> {
    let head = std::fs::read_to_string(root.join(".git/HEAD")).ok()?;
    head.trim()
        .strip_prefix("ref: refs/heads/")
        .map(String::from)
}

fn dto(cfg: &EditorConfig, home: &Path) -> EditorDto {
    let h = config::home(cfg, home);
    let ready = match &h {
        Home::Own(p) => files::is_ready(p),
        Home::Clone(p) => files::check_clone(p).is_ok(),
    };
    EditorDto {
        enabled: cfg.enabled,
        clone: cfg.clone.as_ref().map(|c| c.to_string_lossy().into_owned()),
        ready,
        tools: ready && build::available(&h),
        branch: cfg.clone.as_deref().and_then(branch_of),
        in_library: cfg.in_library,
    }
}

pub fn get_editor(cfg: &Path, home: &Path) -> EditorDto {
    dto(&config::load(cfg), home)
}

/// Turns Editor mode on or off and names the clone to edit, if any. A folder
/// that doesn't look like the eax-restore-linux repository is refused and nothing is saved.
pub fn set_editor(
    cfg: &Path,
    home: &Path,
    enabled: bool,
    clone: Option<String>,
) -> Result<EditorDto, String> {
    let clone = clone
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
        .map(std::path::PathBuf::from);
    // Turning the editor off never needs the folder: it may have moved since.
    if let (Some(c), true) = (&clone, enabled) {
        files::check_clone(c)?;
    }
    let new = EditorConfig {
        enabled,
        clone,
        ..config::load(cfg)
    };
    config::save(cfg, &new)?;
    Ok(dto(&new, home))
}

/// Saves whether the Library reads the editor's rebuilt database.
pub fn set_in_library(cfg: &Path, home: &Path, on: bool) -> Result<EditorDto, String> {
    let new = EditorConfig {
        in_library: on,
        ..config::load(cfg)
    };
    config::save(cfg, &new)?;
    Ok(dto(&new, home))
}

/// The folder to work in, when Editor mode is on and its files are there.
pub fn open(cfg: &Path, home: &Path) -> Result<Home, String> {
    let c = config::load(cfg);
    if !c.enabled {
        return Err("Editor mode is off. Turn it on in Settings.".to_string());
    }
    let h = config::home(&c, home);
    match &h {
        Home::Own(p) if !files::is_ready(p) => {
            return Err("The game files haven't been downloaded yet.".to_string())
        }
        Home::Clone(p) => files::check_clone(p)?,
        Home::Own(_) => {}
    }
    Ok(h)
}

/// Downloads the game files the first time; true when it did.
pub fn prepare(cfg: &Path, home: &Path, get: Get) -> Result<bool, String> {
    let c = config::load(cfg);
    match config::home(&c, home) {
        Home::Clone(p) => files::check_clone(&p).map(|()| false),
        Home::Own(p) => {
            let fresh = if files::is_ready(&p) {
                false
            } else {
                files::fetch(&p, get).map(|_| true)?
            };
            Ok(fresh)
        }
    }
}

/// Fetches newer game files into the app's own copy, leaving edited ones.
pub fn update_files(cfg: &Path, home: &Path, get: Get) -> Result<FetchReport, String> {
    let c = config::load(cfg);
    match config::home(&c, home) {
        Home::Clone(_) => Err(
            "This is your own local repository, so the app has nothing to update. Update it with git instead."
                .to_string(),
        ),
        Home::Own(p) => files::fetch(&p, get),
    }
}

pub fn games(cfg: &Path, home: &Path) -> Result<Vec<Row>, String> {
    let h = open(cfg, home)?;
    let mut rows = store::list(&h);
    dates::fill(&h, &mut rows);
    let titles = eax_restore::library::installed_titles(home);
    for r in &mut rows {
        let (want, folder) = row_want(r).installed(home, &titles);
        r.art = crate::artwork::cover_for_want(home, &want, folder)
            .map(|p| p.to_string_lossy().into_owned());
    }
    if build::available(&h) {
        let states = build::states(&h);
        for r in &mut rows {
            // A game and a draft can share an id; each gets its own kind of state.
            r.build = states
                .get(&r.id)
                .filter(|b| (b.state == "draft") == (r.folder == "drafts"))
                .cloned();
        }
    }
    Ok(rows)
}

/// Downloads covers for the profiles that have none, the way the Library does
/// for its games, so a profile that isn't in the built database gets one too.
/// Returns how many it saved, so the window knows whether to reload the list.
pub fn fetch_covers(
    cfg: &Path,
    home: &Path,
    get: crate::artwork::Get,
    sgdb: Option<(&str, crate::artwork::GetAuth)>,
) -> Result<usize, String> {
    let rows = games(cfg, home)?;
    let titles = eax_restore::library::installed_titles(home);
    let wants: Vec<_> = rows
        .iter()
        .filter_map(|r| {
            let (w, folder) = row_want(r).installed(home, &titles);
            let shown = crate::artwork::poster_for_want(home, &w, folder);
            crate::artwork::needs_cover(home, shown.as_deref(), &w, sgdb.is_some()).then_some(w)
        })
        .collect();
    let covers = crate::artwork::fetch(home, &wants, get, sgdb);
    // The list view's small icons, for the profiles no launcher has an icon for.
    let icons: Vec<_> = rows
        .iter()
        .map(row_want)
        .filter(|w| {
            crate::icons::icon_for_profile(home, w.steam, w.gog, w.name.as_deref()).is_none()
        })
        .collect();
    Ok(covers + crate::artwork::fetch_icons(home, &icons, get, sgdb))
}

fn row_want(r: &Row) -> crate::artwork::Want {
    crate::artwork::Want {
        steam: r.steam,
        gog: r.gog,
        url: None,
        name: Some(r.name.clone()),
        year: r.year.parse().ok(),
    }
}

/// What a profile's cover is looked up by.
fn want_of(
    cfg: &Path,
    home: &Path,
    folder: &str,
    id: &str,
) -> Result<crate::artwork::Want, String> {
    let r = games(cfg, home)?
        .into_iter()
        .find(|r| r.folder == folder && r.id == id)
        .ok_or("That profile isn't in the list any more. Refresh the list and try again.")?;
    let titles = eax_restore::library::installed_titles(home);
    Ok(row_want(&r).installed(home, &titles).0)
}

/// The grids SteamGridDB rates best for a profile, previews already saved.
pub fn cover_candidates(
    cfg: &Path,
    home: &Path,
    folder: &str,
    id: &str,
    get: crate::artwork::Get,
    sgdb: (&str, crate::artwork::GetAuth),
) -> Result<Vec<crate::artwork::Candidate>, String> {
    let w = want_of(cfg, home, folder, id)?;
    crate::artwork::candidates(home, &w, get, sgdb).ok_or_else(|| {
        "SteamGridDB has no covers for this game, or couldn't be reached.".to_string()
    })
}

/// Keeps the chosen grid as the profile's cover.
pub fn pick_cover(
    cfg: &Path,
    home: &Path,
    folder: &str,
    id: &str,
    url: &str,
    get: crate::artwork::Get,
) -> Result<(), String> {
    crate::artwork::pick(home, &want_of(cfg, home, folder, id)?, url, get)
}

/// Goes back to the automatic cover.
pub fn reset_cover(cfg: &Path, home: &Path, folder: &str, id: &str) -> Result<(), String> {
    crate::artwork::reset(home, &want_of(cfg, home, folder, id)?);
    Ok(())
}

pub fn game(cfg: &Path, home: &Path, folder: &str, id: &str) -> Result<Value, String> {
    store::load(&open(cfg, home)?, folder, id)
}

pub fn preview(
    cfg: &Path,
    home: &Path,
    folder: &str,
    id: &str,
    game: &Value,
) -> Result<Preview, String> {
    store::preview(&open(cfg, home)?, folder, id, game)
}

pub fn save(
    cfg: &Path,
    home: &Path,
    folder: &str,
    id: &str,
    game: &Value,
) -> Result<Saved, String> {
    store::save(&open(cfg, home)?, folder, id, game)
}

/// Rebuilds `game-database.json`; why it refused, when it did.
#[cfg(test)]
pub fn rebuild(cfg: &Path, home: &Path) -> Result<(), String> {
    build::rebuild(&open(cfg, home)?)
}

/// [`rebuild`] for the window: a refusal comes back as one plain item for each profile it names.
pub fn rebuild_explained(
    cfg: &Path,
    home: &Path,
) -> Result<(), Vec<crate::editor::database::Problem>> {
    use crate::editor::database::{explain, Problem};
    let h = open(cfg, home).map_err(|e| vec![Problem::plain(e)])?;
    build::rebuild(&h).map_err(|e| explain(h.root(), &e))
}

/// Built entries whose game file is gone: the next build drops them.
pub fn stale(cfg: &Path, home: &Path) -> Result<Vec<String>, String> {
    let h = open(cfg, home)?;
    Ok(if build::available(&h) {
        build::stale(&h)
    } else {
        vec![]
    })
}

/// Moves a game between the database and drafts.
pub fn move_game(cfg: &Path, home: &Path, id: &str, from: &str, to: &str) -> Result<(), String> {
    store::promote(&open(cfg, home)?, id, from, to)
}

/// Deletes a profile's file.
pub fn delete_game(cfg: &Path, home: &Path, folder: &str, id: &str) -> Result<(), String> {
    store::remove(&open(cfg, home)?, folder, id)
}

/// Marker file paths for the files a player picked: each as the path from the folder that holds `exe`, found by walking up from the
/// file. With no exe named there is no folder to measure from, so a file counts by its own name.
pub fn marker_paths(picked: &[String], exe: &str) -> Result<Vec<String>, String> {
    picked
        .iter()
        .map(|p| {
            let path = Path::new(p);
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or(p);
            if exe.is_empty() {
                return Ok(name.to_string());
            }
            path.ancestors()
                .skip(1)
                .find(|dir| dir.join(exe).is_file())
                .and_then(|dir| path.strip_prefix(dir).ok())
                .map(|rel| {
                    rel.components()
                        .map(|c| c.as_os_str().to_string_lossy())
                        .collect::<Vec<_>>()
                        .join("/")
                })
                .ok_or_else(|| {
                    format!(
                        "{name} isn't in the folder that holds {exe}, or in a folder inside it."
                    )
                })
        })
        .collect()
}

/// The games folder's `data/schema.json`, for the forms to be built from.
pub fn schema(cfg: &Path, home: &Path) -> Result<Value, String> {
    store::schema(&open(cfg, home)?)
}

/// What's wrong with this game, as `path/with/slashes: message`. Writes nothing.
pub fn validate(
    cfg: &Path,
    home: &Path,
    folder: &str,
    game: &Value,
) -> Result<Vec<String>, String> {
    let h = open(cfg, home)?;
    Ok(crate::editor::validate::errors_for(
        &store::schema(&h)?,
        game,
        folder == "drafts",
    ))
}

/// An installed game a new profile can be started from.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub store: &'static str,
    pub id: u64,
    pub name: String,
    /// The launcher's icon, else a cover, as a file path.
    pub icon: Option<String>,
}

pub fn installed(home: &Path) -> Vec<Installed> {
    eax_restore::library::installed_titles(home)
        .into_iter()
        .map(|t| {
            let (steam, gog) = match t.store {
                StoreKind::Steam => (Some(t.id), None),
                StoreKind::Gog => (None, Some(t.id)),
                // A launcher title always comes from a store.
                StoreKind::NonStore => (None, None),
            };
            let icon = crate::icons::icon_for_ids(home, steam, gog)
                .or_else(|| crate::artwork::cover_for_ids(home, steam, gog, None))
                .or_else(|| crate::heroic::heroic_picture(home, &t.path));
            Installed {
                store: t.store.key(),
                id: t.id,
                name: t.name,
                icon: icon.map(|p| p.to_string_lossy().into_owned()),
            }
        })
        .collect()
}

pub fn new_game(
    cfg: &Path,
    home: &Path,
    id: &str,
    name: &str,
    store: Option<(String, u64)>,
) -> Result<Saved, String> {
    let seen = store.as_ref().map(|(s, n)| (s.as_str(), *n));
    store::new_stub(&open(cfg, home)?, id, name, seen)
}

#[cfg(test)]
mod tests {
    #[test]
    fn marker_paths_are_measured_from_the_folder_holding_the_exe() {
        let t = tempfile::tempdir().unwrap();
        let game = t.path().join("Halo");
        std::fs::create_dir_all(game.join("maps")).unwrap();
        std::fs::write(game.join("halo.exe"), b"").unwrap();
        std::fs::write(game.join("maps/bloodgulch.map"), b"").unwrap();
        std::fs::write(game.join("haloce.dll"), b"").unwrap();
        let pick = |f: &str| game.join(f).to_string_lossy().to_string();
        assert_eq!(
            marker_paths(
                &[pick("maps/bloodgulch.map"), pick("haloce.dll")],
                "halo.exe"
            )
            .unwrap(),
            ["maps/bloodgulch.map", "haloce.dll"]
        );
        // Without an exe there is nothing to measure from, so a file counts by its own name.
        assert_eq!(
            marker_paths(&[pick("maps/bloodgulch.map")], "").unwrap(),
            ["bloodgulch.map"]
        );
        // A file outside the exe's folder is refused, by name.
        let elsewhere = t.path().join("other.txt");
        std::fs::write(&elsewhere, b"").unwrap();
        let err = marker_paths(&[elsewhere.to_string_lossy().to_string()], "halo.exe").unwrap_err();
        assert_eq!(
            err,
            "other.txt isn't in the folder that holds halo.exe, or in a folder inside it."
        );
    }

    use super::*;
    use std::cell::Cell;

    fn tgz(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut b = tar::Builder::new(Vec::new());
        for (path, data) in entries {
            let mut h = tar::Header::new_gnu();
            h.set_path(path).unwrap();
            h.set_size(data.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            b.append(&h, data.as_bytes()).unwrap();
        }
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        std::io::Write::write_all(&mut gz, &b.into_inner().unwrap()).unwrap();
        gz.finish().unwrap()
    }

    fn download() -> Vec<u8> {
        let schema = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/schema.json"),
        )
        .unwrap();
        tgz(&[
            ("repo-dev/data/schema.json", &schema),
            ("repo-dev/data/games/alpha.json", r#"{"name": "Alpha"}"#),
        ])
    }

    fn setup() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let (cfg, home) = (tmp.path().join("cfg/gui.json"), tmp.path().join("home"));
        std::fs::create_dir_all(&home).unwrap();
        (tmp, cfg, home)
    }

    fn a_clone(dir: &Path) {
        std::fs::create_dir_all(dir.join("data/games")).unwrap();
        std::fs::write(dir.join("data/schema.json"), "{}").unwrap();
        std::fs::write(
            dir.join("data/games/clone-game.json"),
            r#"{"name": "In the clone"}"#,
        )
        .unwrap();
    }

    #[test]
    fn a_profile_with_a_kept_cover_carries_its_path() {
        let (t, cfg, home) = setup();
        let clone = t.path().join("clone");
        a_clone(&clone);
        std::fs::write(
            clone.join("data/games/seven.json"),
            r#"{"name": "Seven", "stores": {"steam": {"id": 7}}}"#,
        )
        .unwrap();
        std::fs::write(clone.join("data/games/plain.json"), r#"{"name": "Plain"}"#).unwrap();
        set_editor(
            &cfg,
            &home,
            true,
            Some(clone.to_string_lossy().into_owned()),
        )
        .unwrap();
        let cover = home.join(".local/share/eax-restore-linux/covers/steam-7.jpg");
        std::fs::create_dir_all(cover.parent().unwrap()).unwrap();
        std::fs::write(&cover, b"jpg").unwrap();
        let rows = games(&cfg, &home).unwrap();
        let art = |id: &str| rows.iter().find(|r| r.id == id).unwrap().art.clone();
        assert_eq!(art("seven"), Some(cover.to_string_lossy().into_owned()));
        assert_eq!(art("plain"), None);
    }

    #[test]
    fn only_profiles_without_a_cover_are_looked_up() {
        let (t, cfg, home) = setup();
        let clone = t.path().join("clone");
        a_clone(&clone);
        for (id, n) in [("has-steam-art", 7), ("needs-one", 8)] {
            std::fs::write(
                clone.join(format!("data/games/{id}.json")),
                format!(r#"{{"name": "{id}", "stores": {{"steam": {{"id": {n}}}}}}}"#),
            )
            .unwrap();
        }
        set_editor(
            &cfg,
            &home,
            true,
            Some(clone.to_string_lossy().into_owned()),
        )
        .unwrap();
        let art = home.join(".steam/steam/appcache/librarycache/7/library_600x900.jpg");
        std::fs::create_dir_all(art.parent().unwrap()).unwrap();
        std::fs::write(&art, b"jpg").unwrap();
        let asked = std::sync::Mutex::new(Vec::new());
        let get = |url: &str| {
            asked.lock().unwrap().push(url.to_string());
            Err(crate::artwork::Lost::Gone)
        };
        fetch_covers(&cfg, &home, &get, None).unwrap();
        let asked = asked.into_inner().unwrap();
        assert!(asked.iter().any(|u| u.contains("/8/")), "{asked:?}");
        assert!(!asked.iter().any(|u| u.contains("/7/")), "{asked:?}");
    }

    #[test]
    fn an_installed_gog_copy_takes_the_librarys_cover() {
        use sha2::{Digest, Sha256};
        let (t, cfg, home) = setup();
        let clone = t.path().join("clone");
        a_clone(&clone);
        std::fs::write(
            clone.join("data/games/both.json"),
            r#"{"name": "Both", "stores": {"steam": {"id": 7}, "gog": {"id": 42}}}"#,
        )
        .unwrap();
        set_editor(
            &cfg,
            &home,
            true,
            Some(clone.to_string_lossy().into_owned()),
        )
        .unwrap();
        let put = |p: std::path::PathBuf, b: &str| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b).unwrap();
        };
        let covers = home.join(".local/share/eax-restore-linux/covers");
        let steam = covers.join("steam-7.jpg");
        put(steam.clone(), "jpg");
        let art = || {
            let rows = games(&cfg, &home).unwrap();
            let row = rows.iter().find(|r| r.id == "both").unwrap();
            std::path::PathBuf::from(row.art.clone().unwrap())
        };
        assert_eq!(art(), steam);

        let heroic = home.join(".config/heroic");
        let game = home.join("Games/Both");
        std::fs::create_dir_all(&game).unwrap();
        put(
            heroic.join("gog_store/installed.json"),
            &format!(
                r#"{{"installed":[{{"appName":"42","install_path":"{}"}}]}}"#,
                game.display()
            ),
        );
        put(
            heroic.join("store_cache/gog_library.json"),
            r#"{"games":[{"app_name":"42","title":"Both","art_square":"https://x/poster"}]}"#,
        );
        let hash: String = Sha256::digest(b"https://x/poster")
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let poster = heroic.join("images-cache").join(hash);
        put(poster.clone(), "jpg");
        assert_eq!(art(), poster);

        // A chosen cover is kept where the card reads it, and reset gives the poster back.
        let pick = |_: &str| Ok(b"\xFF\xD8\xFFpicked".to_vec());
        pick_cover(
            &cfg,
            &home,
            "games",
            "both",
            "https://cdn.steamgriddb.com/grid/a.jpg",
            &pick,
        )
        .unwrap();
        assert!(art().starts_with(&covers) && art() != steam, "{:?}", art());
        reset_cover(&cfg, &home, "games", "both").unwrap();
        assert_eq!(art(), poster);

        // A saved banner is shown, but the poster is still downloaded and replaces it.
        std::fs::remove_file(&poster).unwrap();
        let library = r#"{"games":[{"app_name":"42","title":"Both","art_square":"https://x/poster","art_cover":"https://x/banner"}]}"#;
        put(heroic.join("store_cache/gog_library.json"), library);
        let hash: String = Sha256::digest(b"https://x/banner")
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let banner = heroic.join("images-cache").join(hash);
        put(banner.clone(), "jpg");
        assert_eq!(art(), banner);
        let get = |url: &str| {
            if url == "https://x/poster" {
                Ok(b"\xFF\xD8\xFFposter".to_vec())
            } else {
                Err(crate::artwork::Lost::Gone)
            }
        };
        fetch_covers(&cfg, &home, &get, None).unwrap();
        assert!(art().starts_with(&covers) && art() != steam, "{:?}", art());

        // With the Steam copy installed too, the profile keeps Steam's.
        let apps = home.join(".steam/steam/steamapps");
        put(
            apps.join("appmanifest_7.acf"),
            "\"name\"\t\t\"Both\"\n\"installdir\"\t\t\"Both\"\n",
        );
        put(apps.join("common/Both/both.exe"), "MZ");
        assert_eq!(art(), steam);
        std::fs::remove_file(apps.join("appmanifest_7.acf")).unwrap();

        // One chosen before, under the Steam id, still counts.
        put(covers.join("steam-7.pinned"), "");
        assert_eq!(art(), steam);
    }

    #[test]
    fn the_editor_is_off_by_default_and_says_so() {
        let (_t, cfg, home) = setup();
        assert_eq!(
            get_editor(&cfg, &home),
            EditorDto {
                in_library: false,
                enabled: false,
                clone: None,
                ready: false,
                tools: false,
                branch: None
            }
        );
        assert_eq!(
            games(&cfg, &home).unwrap_err(),
            "Editor mode is off. Turn it on in Settings."
        );
    }

    #[test]
    fn the_branch_comes_from_the_clones_head_file() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(branch_of(t.path()), None);
        std::fs::create_dir_all(t.path().join(".git")).unwrap();
        std::fs::write(t.path().join(".git/HEAD"), "ref: refs/heads/feature/x\n").unwrap();
        assert_eq!(branch_of(t.path()).as_deref(), Some("feature/x"));
        std::fs::write(t.path().join(".git/HEAD"), "0123456789abcdef\n").unwrap();
        assert_eq!(branch_of(t.path()), None);
    }

    #[test]
    fn a_bad_clone_is_refused_and_nothing_is_saved() {
        let (t, cfg, home) = setup();
        let empty = t.path().join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let err = set_editor(
            &cfg,
            &home,
            true,
            Some(empty.to_string_lossy().into_owned()),
        )
        .unwrap_err();
        assert!(
            err.contains("doesn't look like the eax-restore-linux repository"),
            "{err}"
        );
        assert!(!cfg.exists());
    }

    #[test]
    fn prepare_fetches_once_then_reuses() {
        let (_t, cfg, home) = setup();
        set_editor(&cfg, &home, true, None).unwrap();
        assert!(!get_editor(&cfg, &home).ready);
        let calls = Cell::new(0);
        // Only the project's files count; the build files are asked for separately and fail here.
        let get = |url: &str| {
            if url.contains("/tools/") {
                return Err("not here".to_string());
            }
            calls.set(calls.get() + 1);
            Ok(download())
        };
        assert_eq!(prepare(&cfg, &home, &get), Ok(true));
        assert_eq!(prepare(&cfg, &home, &get), Ok(false));
        assert_eq!(calls.get(), 1);
        assert!(get_editor(&cfg, &home).ready);
        let rows = games(&cfg, &home).unwrap();
        assert_eq!(
            rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            ["alpha"]
        );
    }

    #[test]
    fn an_offline_first_open_says_so_and_stays_not_ready() {
        let (_t, cfg, home) = setup();
        set_editor(&cfg, &home, true, None).unwrap();
        assert_eq!(
            prepare(&cfg, &home, &|_| Err("no route".into())),
            Err(files::OFFLINE.to_string())
        );
        assert!(!get_editor(&cfg, &home).ready);
        assert!(games(&cfg, &home).is_err());
    }

    #[test]
    fn commands_work_on_a_clone_without_fetching() {
        let (t, cfg, home) = setup();
        let clone = t.path().join("clone");
        a_clone(&clone);
        let dto = set_editor(
            &cfg,
            &home,
            true,
            Some(clone.to_string_lossy().into_owned()),
        )
        .unwrap();
        assert!(dto.ready && dto.enabled);
        assert_eq!(
            prepare(&cfg, &home, &|_| panic!("must not download")),
            Ok(false)
        );
        let rows = games(&cfg, &home).unwrap();
        assert_eq!(rows[0].name, "In the clone");
        assert_eq!(
            update_files(&cfg, &home, &|_| panic!("must not download")).unwrap_err(),
            "This is your own local repository, so the app has nothing to update. Update it with git instead."
        );
    }

    #[test]
    fn save_and_new_go_to_the_chosen_home() {
        let (_t, cfg, home) = setup();
        set_editor(&cfg, &home, true, None).unwrap();
        prepare(&cfg, &home, &|_| Ok(download())).unwrap();
        let g = serde_json::json!({"name": "Gamma", "stores": {}, "eax": {"api": "directsound3d"}});
        assert!(preview(&cfg, &home, "games", "gamma", &g).unwrap().new_file);
        save(&cfg, &home, "games", "gamma", &g).unwrap();
        new_game(&cfg, &home, "delta", "Delta", None).unwrap();
        let own = files::own_dir(&home);
        assert!(
            own.join("data/games/gamma.json").is_file()
                && own.join("data/games/delta.json").is_file()
        );
        assert_eq!(
            game(&cfg, &home, "games", "gamma").unwrap()["name"],
            "Gamma"
        );
    }

    #[test]
    fn the_clone_is_checked_again_if_it_has_gone() {
        let (t, cfg, home) = setup();
        let clone = t.path().join("clone");
        a_clone(&clone);
        set_editor(
            &cfg,
            &home,
            true,
            Some(clone.to_string_lossy().into_owned()),
        )
        .unwrap();
        std::fs::remove_dir_all(&clone).unwrap();
        assert!(games(&cfg, &home)
            .unwrap_err()
            .contains("doesn't look like the eax-restore-linux repository"));
        assert!(!get_editor(&cfg, &home).ready);
    }

    #[test]
    fn a_clone_shows_build_state_and_can_rebuild_and_move() {
        let (t, cfg, home) = setup();
        let clone = t.path().join("clone");
        let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        std::fs::create_dir_all(clone.join("data/games")).unwrap();
        std::fs::copy(
            repo.join("data/schema.json"),
            clone.join("data/schema.json"),
        )
        .unwrap();
        std::fs::write(
            clone.join("data/games/alpha.json"),
            r#"{"name": "Alpha", "stores": {"steam": {"id": 1}}, "eax": {"api": "directsound3d"}}"#,
        )
        .unwrap();
        let dto = set_editor(
            &cfg,
            &home,
            true,
            Some(clone.to_string_lossy().into_owned()),
        )
        .unwrap();
        assert!(dto.tools);
        assert_eq!(
            games(&cfg, &home).unwrap()[0].build.as_ref().unwrap().state,
            "new"
        );
        rebuild(&cfg, &home).unwrap();
        assert_eq!(
            games(&cfg, &home).unwrap()[0].build.as_ref().unwrap().state,
            "current"
        );
        move_game(&cfg, &home, "alpha", "games", "drafts").unwrap();
        let row = &games(&cfg, &home).unwrap()[0];
        assert_eq!(
            (
                row.folder.as_str(),
                row.build.as_ref().unwrap().state.as_str()
            ),
            ("drafts", "draft")
        );
        assert_eq!(stale(&cfg, &home).unwrap(), vec!["alpha".to_string()]);
    }

    #[test]
    fn an_own_copy_with_no_game_files_has_nothing_to_rebuild() {
        let (_t, cfg, home) = setup();
        set_editor(&cfg, &home, true, None).unwrap();
        assert!(!get_editor(&cfg, &home).tools);
        let said = "The game files haven't been downloaded yet.";
        assert_eq!(rebuild(&cfg, &home).unwrap_err(), said);
        assert_eq!(
            move_game(&cfg, &home, "a", "games", "drafts").unwrap_err(),
            said
        );
        assert!(stale(&cfg, &home).is_err());
    }

    #[test]
    fn turning_the_editor_off_works_when_the_saved_clone_has_gone() {
        let (t, cfg, home) = setup();
        let clone = t.path().join("clone");
        a_clone(&clone);
        let path = clone.to_string_lossy().into_owned();
        set_editor(&cfg, &home, true, Some(path.clone())).unwrap();
        std::fs::remove_dir_all(&clone).unwrap();
        let dto = set_editor(&cfg, &home, false, Some(path.clone())).unwrap();
        assert!(!dto.enabled);
        // Turning it on again with the gone folder is still refused.
        assert!(set_editor(&cfg, &home, true, Some(path)).is_err());
    }

    #[test]
    fn schema_comes_from_the_games_folder() {
        let (_t, cfg, home) = setup();
        set_editor(&cfg, &home, true, None).unwrap();
        prepare(&cfg, &home, &|_| Ok(download())).unwrap();
        let s = schema(&cfg, &home).unwrap();
        assert!(s["$schema"].as_str().unwrap().contains("2020-12"));
        assert!(s["properties"]["name"].is_object());
    }

    #[test]
    fn validate_reports_problems_without_writing() {
        let (_t, cfg, home) = setup();
        set_editor(&cfg, &home, true, None).unwrap();
        prepare(&cfg, &home, &|_| Ok(download())).unwrap();
        let errs = validate(&cfg, &home, "games", &serde_json::json!({"name": "x"})).unwrap();
        assert!(errs.iter().any(|e| e.starts_with("(root): ")), "{errs:?}");
        let ok = serde_json::json!({"name": "x", "stores": {"steam": {"id": 1}}, "eax": {"api": "directsound3d"}});
        assert!(validate(&cfg, &home, "games", &ok).unwrap().is_empty());
        assert!(!files::own_dir(&home).join("data/games/x.json").exists());
    }

    #[test]
    fn validate_with_the_editor_off_is_refused() {
        let (_t, cfg, home) = setup();
        let msg = "Editor mode is off. Turn it on in Settings.";
        assert_eq!(
            validate(&cfg, &home, "games", &serde_json::json!({})).unwrap_err(),
            msg
        );
        assert_eq!(schema(&cfg, &home).unwrap_err(), msg);
    }

    #[test]
    fn new_game_with_a_store_marks_it_as_seen_on_this_pc() {
        let (_t, cfg, home) = setup();
        set_editor(&cfg, &home, true, None).unwrap();
        prepare(&cfg, &home, &|_| Ok(download())).unwrap();
        let saved = new_game(
            &cfg,
            &home,
            "quake-4",
            "Quake 4",
            Some(("steam".into(), 2210)),
        )
        .unwrap();
        assert_eq!(
            saved.json.matches("\"local_install_verified\"").count(),
            1,
            "{}",
            saved.json
        );
        assert!(saved.json.contains("2210"));
        let plain = new_game(&cfg, &home, "other", "Other", None).unwrap();
        assert!(!plain.json.contains("local_install_verified"));
    }

    #[test]
    fn the_own_copy_gets_the_rebuild_button_once_the_game_files_arrive() {
        let (_t, cfg, home) = setup();
        set_editor(&cfg, &home, true, None).unwrap();
        assert!(!get_editor(&cfg, &home).tools);
        prepare(&cfg, &home, &|_| Ok(download())).unwrap();
        assert!(get_editor(&cfg, &home).tools);
    }
}
