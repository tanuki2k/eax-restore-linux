//! Deleting a game's Wine prefix so its launcher builds a fresh one. The window
//! only ever names a game: the folder is worked out here, and every check runs
//! again just before it is deleted.

use crate::status;
use eax_restore::engine::{detect, irori, manifest, roots, wine_launchers};
use eax_restore::games::Entry;
use eax_restore::library;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct PrefixPlan {
    /// The folder that would be deleted, `~` for the home folder.
    pub path: Option<String>,
    pub bytes: u64,
    /// "Steam", "Heroic", "Irori", "Lutris" or "Faugus": which of them makes the new one.
    pub launcher: &'static str,
    /// Why it can't be deleted; `None` when it can.
    pub blocked: Option<String>,
    /// An install is recorded, and its parts in the prefix go too.
    pub installed: bool,
    /// Other games in the library that run in this same prefix.
    pub shared_with: Vec<String>,
}

struct Target {
    root: PathBuf,
    launcher: &'static str,
    /// The Steam AppID, for spotting Steam running the game.
    app_id: Option<String>,
}

struct Refused {
    root: Option<PathBuf>,
    why: String,
}

fn refuse(root: Option<&Path>, why: String) -> Refused {
    Refused {
        root: root.map(Path::to_path_buf),
        why,
    }
}

/// "Quake 4's", but "Psychonauts'".
fn owned(name: &str) -> String {
    let s = if name.ends_with(['s', 'S']) { "" } else { "s" };
    format!("{name}'{s}")
}

fn canon(p: &Path) -> PathBuf {
    fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

fn json(p: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(p).ok()?).ok()
}

/// Compared without case, since two settings that differ only by case can be
/// one folder.
fn folded(p: &str, home: &Path) -> String {
    let p = match p.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(p),
    };
    canon(&p)
        .to_string_lossy()
        .trim_end_matches('/')
        .to_lowercase()
}

/// Where Heroic puts prefixes. Nothing outside these is deleted.
fn heroic_bases(home: &Path) -> Vec<PathBuf> {
    let mut out = vec![home.join("Games/Heroic/Prefixes")];
    for root in roots::heroic_dirs(home) {
        let config = json(&root.join("config.json"));
        let set = config
            .as_ref()
            .and_then(|c| c.pointer("/defaultSettings/winePrefix"))
            .and_then(Value::as_str);
        if let Some(p) = set.filter(|p| !p.is_empty()) {
            out.push(PathBuf::from(p));
        }
    }
    out.iter().map(|p| canon(p)).collect()
}

/// The prefixes Heroic gives every game that has none of its own.
fn heroic_shared(home: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for root in roots::heroic_dirs(home) {
        let Some(c) = json(&root.join("config.json")) else {
            continue;
        };
        let text = |at: &str| {
            c.pointer(at)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
        };
        if let Some(p) = text("/winePrefix").or_else(|| text("/defaultSettings/winePrefix")) {
            out.push(folded(p, home));
        }
        let base = text("/defaultWinePrefixDir")
            .or_else(|| text("/defaultWinePrefix"))
            .or_else(|| text("/defaultSettings/defaultWinePrefixDir"));
        if let Some(p) = base {
            out.push(folded(&format!("{}/shared", p.trim_end_matches('/')), home));
        }
    }
    out
}

/// How many Heroic games are set to this prefix or its `pfx`. Counted by
/// game: Proton's `pfx` is often a link back to the folder itself.
fn heroic_users(home: &Path, root: &Path) -> usize {
    let wanted = [root.to_path_buf(), root.join("pfx")].map(|p| folded(&p.to_string_lossy(), home));
    roots::heroic_dirs(home)
        .iter()
        .flat_map(|r| fs::read_dir(r.join("GamesConfig")).into_iter().flatten())
        .flatten()
        .filter_map(|f| json(&f.path()))
        .flat_map(|v| match v {
            Value::Object(m) => m.into_iter().collect(),
            _ => Vec::new(),
        })
        .filter(|(_, game)| {
            game.get("winePrefix")
                .and_then(Value::as_str)
                .is_some_and(|p| wanted.contains(&folded(p, home)))
        })
        .map(|(id, _)| id)
        .collect::<BTreeSet<_>>()
        .len()
}

/// Proton keeps the Wine side in `pfx`; the folder above is the whole prefix.
/// Only when that folder is Proton's: anyone can name a prefix `pfx`.
fn whole_prefix(prefix: PathBuf) -> PathBuf {
    match (prefix.file_name(), prefix.parent()) {
        (Some(n), Some(up))
            if n == "pfx"
                && (compat_id(up).is_some()
                    || up.join("pfx.lock").exists()
                    || up.join("config_info").exists()
                    || canon(&prefix) == canon(up)) =>
        {
            up.to_path_buf()
        }
        _ => prefix,
    }
}

/// How many Irori games launch with this prefix.
fn irori_users(home: &Path, root: &Path) -> usize {
    let real = canon(root);
    irori::roots(home)
        .iter()
        .flat_map(|r| irori::record_files(r))
        .flat_map(|(library, file)| irori::records(library, &file))
        .filter(|r| !r.install_path.as_os_str().is_empty())
        .filter_map(|r| irori::game(&r.install_path, home))
        .filter(|g| {
            g.prefix
                .clone()
                .is_some_and(|p| canon(&whole_prefix(p)) == real)
        })
        .map(|g| (g.library.key(), g.id))
        .collect::<BTreeSet<_>>()
        .len()
}

/// The AppID in `…/steamapps/compatdata/<AppID>`.
fn compat_id(root: &Path) -> Option<String> {
    let id = root.file_name()?.to_str()?;
    let compat = root.parent()?;
    (compat.file_name()? == "compatdata"
        && compat.parent()?.file_name()? == "steamapps"
        && !id.is_empty()
        && id.bytes().all(|b| b.is_ascii_digit()))
    .then(|| id.to_string())
}

/// The folder to delete for this game, when it is one that may be.
fn target(home: &Path, entry: &Entry) -> Result<Target, Refused> {
    let name = &entry.name;
    let none = || refuse(None, format!("{name} has no prefix to delete yet."));
    let dir = entry.path.as_deref().ok_or_else(none)?;

    // One branch per launcher, keyed by the name the row carries. A game two
    // launchers run has a row for each, so the prefix always comes from the
    // launcher the row names, never the first one that has the game.
    let (root, launcher, app_id) = match entry.via {
        Some("Steam") => {
            let root = whole_prefix(status::shown_prefix(entry, home).ok_or_else(none)?);
            let Some(id) = compat_id(&root) else {
                return Err(refuse(
                    None,
                    format!("{} Steam prefix isn't in a compatdata folder, so it can't be deleted here.", owned(name)),
                ));
            };
            (root, "Steam", Some(id))
        }
        Some("Heroic") => {
            let game = detect::heroic_game(dir, home).ok_or_else(none)?;
            let shown = status::shown_prefix(entry, home);
            let root = whole_prefix(shown.or(game.prefix).ok_or_else(none)?);
            if game.source == Some(detect::PrefixSource::Shared) {
                return Err(refuse(
                    Some(&root),
                    format!("{name} uses Heroic's shared prefix, which other games use too."),
                ));
            }
            (root, "Heroic", None)
        }
        Some(via @ ("Lutris" | "Faugus")) => {
            let prefix = wine_launchers::for_dir_in(home, dir, via)
                .and_then(|g| g.prefix)
                .ok_or_else(none)?;
            (whole_prefix(prefix), via, None)
        }
        Some("Irori") => {
            let game = irori::game(dir, home).ok_or_else(none)?;
            let shown = status::shown_prefix(entry, home);
            let root = whole_prefix(shown.or(game.prefix).ok_or_else(none)?);
            if game.source == Some(irori::PrefixSource::Global) {
                return Err(refuse(
                    Some(&root),
                    format!("{name} uses Irori's shared prefix, which other games use too."),
                ));
            }
            (root, "Irori", None)
        }
        Some(via) => {
            return Err(refuse(
                None,
                format!("{name} runs through {via}, so its prefix has to be deleted from {via}."),
            ))
        }
        None => {
            return Err(refuse(
                None,
                format!("No launcher runs {name}, so there's no prefix to delete here."),
            ))
        }
    };

    let meta = fs::symlink_metadata(&root).map_err(|_| none())?;
    let no = |why: String| Err(refuse(Some(&root), why));
    if meta.file_type().is_symlink() {
        return no(format!(
            "{} prefix folder is a link to somewhere else, so it can't be deleted here.",
            owned(name)
        ));
    }
    // Only a prefix itself, never a folder that holds several of them.
    let is_prefix = root.join("drive_c").is_dir() || root.join("pfx/drive_c").is_dir();
    if !meta.is_dir() || !root.is_absolute() {
        return Err(none());
    }
    if !is_prefix {
        return no(format!(
            "{} prefix folder doesn't look like a Wine prefix, so it can't be deleted here.",
            owned(name)
        ));
    }
    let real = canon(&root);
    // Where each launcher may keep a prefix, and who else may be using it.
    if launcher == "Steam" {
        let id = app_id.as_deref().unwrap_or_default();
        let expected = library::steam_library_dirs(home)
            .iter()
            .any(|lib| canon(lib).join("compatdata").join(id) == real);
        if !expected {
            return no(format!(
                "{} prefix isn't where Steam normally keeps it, so it can't be deleted here.",
                owned(name)
            ));
        }
    } else if launcher == "Lutris" || launcher == "Faugus" {
        // These keep a prefix wherever the player put it, so there's no folder
        // to hold it to. It mustn't be, or hold, the game's or the player's own
        // folder, and nothing else may run in it.
        let game = canon(dir);
        if real == canon(home) || home.starts_with(&real) || game.starts_with(&real) {
            return no(format!(
                "{} prefix folder holds the game or your home folder, so it can't be deleted here.",
                owned(name)
            ));
        }
        // shortcut: Faugus's shared prefix is found by its name, not its config; upgrade if Faugus renames it.
        if launcher == "Faugus" && real.file_name().is_some_and(|n| n == "default") {
            return no(format!(
                "{name} uses Faugus's shared prefix, which other games use too."
            ));
        }
        let users = wine_launchers::records(home)
            .iter()
            .filter(|g| {
                g.prefix
                    .as_deref()
                    .is_some_and(|p| canon(&whole_prefix(p.to_path_buf())) == real)
            })
            .count();
        if users > 1 {
            return no(format!(
                "Another game in {launcher} uses the same prefix as {name}, so deleting it would break that game too."
            ));
        }
    } else if launcher == "Irori" {
        let inside = irori::roots(home).iter().any(|r| {
            let base = irori::prefixes_root(&r.join("settings.json"), home);
            let base = canon(Path::new(&base));
            base.is_absolute() && real != base && real.starts_with(base)
        });
        if !inside {
            return no(format!(
                "{} prefix is outside Irori's prefix folder, so it can't be deleted here.",
                owned(name)
            ));
        }
        if irori_users(home, &root) > 1 {
            return no(format!(
                "Another game in Irori uses the same prefix as {name}, so deleting it would break that game too."
            ));
        }
    } else {
        let inside = heroic_bases(home)
            .iter()
            .any(|base| real != *base && real.starts_with(base));
        if !inside {
            return no(format!(
                "{} prefix is outside Heroic's prefix folder, so it can't be deleted here.",
                owned(name)
            ));
        }
        let folded_root = folded(&real.to_string_lossy(), home);
        if heroic_shared(home).contains(&folded_root) {
            return no(format!(
                "{name} uses Heroic's shared prefix, which other games use too."
            ));
        }
        if heroic_users(home, &root) > 1 {
            return no(format!(
                "Another game in Heroic uses the same prefix as {name}, so deleting it would break that game too."
            ));
        }
    }
    Ok(Target {
        root,
        launcher,
        app_id,
    })
}

/// Whether Wine or the game is still using the prefix.
fn in_use(proc_root: &Path, entry: &Entry, t: &Target) -> Option<String> {
    let name = &entry.name;
    let running = format!("{name} is running. Close it first.");
    let exe = entry
        .game
        .as_ref()
        .map(|g| g.exe.clone())
        .unwrap_or_default();
    if eax_restore::engine::process::exe_running_under(proc_root, &exe) {
        return Some(running);
    }
    let root = t.root.as_os_str().as_encoded_bytes();
    for process in fs::read_dir(proc_root).into_iter().flatten().flatten() {
        let Ok(raw) = fs::read(process.path().join("cmdline")) else {
            continue;
        };
        let cmdline = String::from_utf8_lossy(&raw).replace('\0', " ");
        if let Some(id) = &t.app_id {
            let launching = format!("AppId={id}");
            if cmdline.contains("SteamLaunch") && cmdline.split_whitespace().any(|w| w == launching)
            {
                return Some(running);
            }
        }
        if !cmdline.contains("wineserver") {
            continue;
        }
        let environ = fs::read(process.path().join("environ")).unwrap_or_default();
        let ours = environ.split(|&b| b == 0).any(|var| {
            var.strip_prefix(b"WINEPREFIX=").is_some_and(|p| {
                let p = p.strip_suffix(b"/").unwrap_or(p);
                p == root || p.strip_suffix(b"/pfx") == Some(root)
            })
        });
        if ours {
            return Some(format!(
                "Wine is still running in {} prefix. Close the game, wait a few seconds and try again.",
                owned(name)
            ));
        }
    }
    None
}

fn proc_root() -> PathBuf {
    std::env::var_os("EAX_RESTORE_PROC_ROOT").map_or_else(|| "/proc".into(), PathBuf::from)
}

/// `du` doesn't follow links, so a prefix's link to `/` costs nothing.
fn size(dir: &Path) -> u64 {
    eax_restore::host_env::command("du")
        .arg("-sb")
        .arg(dir)
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .split_whitespace()
                .next()?
                .parse()
                .ok()
        })
        .unwrap_or(0)
}

/// The whole folder the game's store installed, which expansions sold with
/// it share.
fn store_folder(home: &Path, entry: &Entry) -> Option<PathBuf> {
    let real = canon(entry.path.as_deref()?);
    let whole = library::steam_library_dirs(home)
        .iter()
        .find_map(|lib| {
            let common = canon(lib).join("common");
            let folder = real.strip_prefix(&common).ok()?.components().next()?;
            Some(common.join(folder))
        })
        .or_else(|| {
            detect::heroic_install_paths(home)
                .into_iter()
                .map(|p| canon(&p))
                .find(|p| real.starts_with(p))
        })
        .unwrap_or(real);
    Some(whole)
}

/// The folders recording an install that uses this game's prefix: expansions
/// keep theirs in folders beside the game's own.
fn installs(home: &Path, entry: &Entry) -> Vec<PathBuf> {
    store_folder(home, entry)
        .map(|f| library::live_installs_under(&f))
        .unwrap_or_default()
}

/// The names of other games in `all` that run in `entry`'s prefix. Only games
/// in the same store folder can, and working out a prefix is slow enough not
/// to do it for the whole library.
fn shared_with(home: &Path, entry: &Entry, all: &[Entry], root: &Path) -> Vec<String> {
    let folder = store_folder(home, entry);
    let names: BTreeSet<String> = all
        .iter()
        .filter(|other| other.name != entry.name && store_folder(home, other) == folder)
        .filter(|other| {
            status::shown_prefix(other, home)
                .is_some_and(|p| canon(&whole_prefix(p)) == canon(root))
        })
        .map(|other| other.name.clone())
        .collect();
    names.into_iter().collect()
}

/// What deleting this game's prefix would do, or why it can't be done.
pub fn plan(home: &Path, entry: &Entry, all: &[Entry]) -> PrefixPlan {
    let mut plan = plan_in(&proc_root(), home, entry);
    if plan.blocked.is_none() {
        if let Ok(t) = target(home, entry) {
            plan.shared_with = shared_with(home, entry, all, &t.root);
        }
    }
    plan
}

fn plan_in(proc_root: &Path, home: &Path, entry: &Entry) -> PrefixPlan {
    let shown = |p: &Path| library::tilde(p, home);
    let installed = !installs(home, entry).is_empty();
    match target(home, entry) {
        Ok(t) => PrefixPlan {
            path: Some(shown(&t.root)),
            bytes: size(&t.root),
            launcher: t.launcher,
            blocked: in_use(proc_root, entry, &t),
            installed,
            shared_with: Vec::new(),
        },
        Err(r) => PrefixPlan {
            path: r.root.as_deref().filter(|p| p.is_dir()).map(shown),
            bytes: 0,
            launcher: "",
            blocked: Some(r.why),
            installed,
            shared_with: Vec::new(),
        },
    }
}

/// Deletes the prefix and takes what was in it out of the install record.
pub fn delete(home: &Path, entry: &Entry) -> Result<(), String> {
    delete_in(&proc_root(), home, entry)
}

fn delete_in(proc_root: &Path, home: &Path, entry: &Entry) -> Result<(), String> {
    let t = target(home, entry).map_err(|r| r.why)?;
    if let Some(why) = in_use(proc_root, entry, &t) {
        return Err(why);
    }
    // Removes links as links: `dosdevices/z:` points at `/`, and a prefix's
    // Documents folder can point at the player's own.
    fs::remove_dir_all(&t.root).map_err(|e| {
        let path = library::tilde(&t.root, home);
        match e.kind() {
            ErrorKind::PermissionDenied => format!(
                "{path} couldn't be deleted completely, because you don't have permission to delete some of it."
            ),
            ErrorKind::ReadOnlyFilesystem => format!(
                "{path} couldn't be deleted, because it's on a drive that's read-only."
            ),
            _ => format!("{path} couldn't be deleted completely: {e}"),
        }
    })?;
    for dir in installs(home, entry) {
        manifest::forget_prefix(&manifest::path_in(&dir), &t.root).map_err(|e| {
            format!("The prefix was deleted, but the install record couldn't be updated: {e:#}")
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{touch, world, World};
    use std::os::unix::fs::symlink;

    fn entry(w: &World) -> Entry {
        crate::state::Scan::default()
            .entry(&w.home, Some(&w.db), &w.key)
            .unwrap()
    }

    fn quiet(w: &World) -> PathBuf {
        let p = w.tmp.path().join("proc");
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn process(w: &World, cmdline: &str, environ: &str) -> PathBuf {
        let root = quiet(w);
        touch(&root.join("4242/cmdline"), &cmdline.replace(' ', "\0"));
        touch(&root.join("4242/environ"), environ);
        root
    }

    fn assert_refused(w: &World, proc_root: &Path, entry: &Entry, says: &str) {
        let why = delete_in(proc_root, &w.home, entry).unwrap_err();
        assert!(why.contains(says), "{why}");
        assert_eq!(plan_in(proc_root, &w.home, entry).blocked, Some(why));
    }

    #[test]
    fn deletes_the_whole_compatdata_folder_and_nothing_a_link_points_at() {
        let w = world();
        w.mark_installed();
        let documents = w.tmp.path().join("Documents");
        touch(&documents.join("save.dat"), "mine");
        let drive = w.prefix().join("pfx/drive_c/users/me");
        fs::create_dir_all(&drive).unwrap();
        symlink(&documents, drive.join("Documents")).unwrap();
        fs::create_dir_all(w.prefix().join("pfx/dosdevices")).unwrap();
        symlink(w.tmp.path(), w.prefix().join("pfx/dosdevices/z:")).unwrap();

        let plan = plan_in(&quiet(&w), &w.home, &entry(&w));
        assert_eq!(plan.blocked, None);
        assert_eq!(plan.launcher, "Steam");
        assert!(plan.installed);
        assert!(plan.path.unwrap().ends_with("steamapps/compatdata/424242"));

        delete_in(&quiet(&w), &w.home, &entry(&w)).unwrap();
        assert!(!w.prefix().exists());
        assert!(documents.join("save.dat").exists());
        assert!(w.game_dir().join("game.exe").exists());
        let record = fs::read_to_string(manifest::path_in(&w.game_dir())).unwrap();
        assert!(!record.contains("VCRUN"));
        assert!(record.contains("alsoft.ini"));
    }

    #[test]
    fn a_prefix_that_is_a_link_is_left_alone() {
        let w = world();
        let elsewhere = w.tmp.path().join("elsewhere");
        fs::rename(w.prefix(), &elsewhere).unwrap();
        symlink(&elsewhere, w.prefix()).unwrap();
        assert_refused(&w, &quiet(&w), &entry(&w), "is a link");
        assert!(elsewhere.join("pfx").is_dir());
    }

    #[test]
    fn a_compatdata_folder_linked_elsewhere_is_left_alone() {
        let w = world();
        let compat = w.prefix().parent().unwrap().to_path_buf();
        let elsewhere = w.tmp.path().join("elsewhere");
        fs::rename(&compat, &elsewhere).unwrap();
        symlink(&elsewhere, &compat).unwrap();
        assert_refused(&w, &quiet(&w), &entry(&w), "where Steam normally keeps it");
        assert!(elsewhere.join("424242/pfx").is_dir());
    }

    #[test]
    fn a_running_game_or_wineserver_blocks_it() {
        let w = world();
        let e = entry(&w);
        let p = process(&w, "reaper SteamLaunch AppId=424242 -- game", "");
        assert_refused(&w, &p, &e, "is running");
        let p = process(&w, "Z:\\game\\game.exe", "");
        assert_refused(&w, &p, &e, "is running");
        let var = format!("WINEPREFIX={}/pfx/\0", w.prefix().display());
        let p = process(&w, "/usr/bin/wineserver", &var);
        assert_refused(&w, &p, &e, "Wine is still running");
        assert!(w.prefix().is_dir());

        // Another game's AppID that merely starts the same way.
        let p = process(&w, "reaper SteamLaunch AppId=4242421 -- game", "");
        assert_eq!(plan_in(&p, &w.home, &e).blocked, None);
    }

    #[test]
    fn a_bottles_game_is_left_alone() {
        let w = world();
        let mut e = entry(&w);
        e.via = Some("Bottles");
        assert_refused(&w, &quiet(&w), &e, "runs through Bottles");
        assert!(w.prefix().is_dir());
    }

    #[test]
    fn a_copy_no_launcher_runs_has_no_prefix_to_delete() {
        let w = world();
        let mut e = entry(&w);
        e.via = None;
        assert_refused(&w, &quiet(&w), &e, "No launcher runs");
        assert!(w.prefix().is_dir());
    }

    /// A game `launcher` runs from `Games/<name>`, with `prefix` as its prefix
    /// (a `drive_c` is made there). The launcher's own files say so.
    fn run_by(w: &World, launcher: &'static str, name: &str, prefix: &Path) -> Entry {
        let game = w.home.join("Games").join(name);
        touch(&game.join("game.exe"), "");
        fs::create_dir_all(prefix.join("drive_c")).unwrap();
        let exe = game.join("game.exe");
        if launcher == "Lutris" {
            touch(
                &w.home
                    .join(format!(".local/share/lutris/games/{name}-1.yml")),
                &format!(
                    "game:\n  exe: \"{}\"\n  prefix: \"{}\"\n",
                    exe.display(),
                    prefix.display()
                ),
            );
        } else {
            let list = w.home.join(".local/share/faugus-launcher/games.json");
            let mut games: Vec<Value> = json(&list)
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default();
            games.push(serde_json::json!({
                "gameid": name, "title": name, "path": exe,
                "prefix": prefix, "runner": "GE-Proton"
            }));
            touch(&list, &serde_json::to_string(&games).unwrap());
        }
        let mut e = entry(w);
        e.name = name.into();
        e.via = Some(launcher);
        e.path = Some(game);
        e
    }

    #[test]
    fn a_lutris_or_faugus_prefix_is_deleted_and_the_game_is_not() {
        for launcher in ["Lutris", "Faugus"] {
            let w = world();
            let prefix = w.home.join("Games/prefixes/quake");
            let e = run_by(&w, launcher, "quake", &prefix);
            let plan = plan_in(&quiet(&w), &w.home, &e);
            assert_eq!(plan.blocked, None, "{launcher}");
            assert_eq!(plan.launcher, launcher);
            delete_in(&quiet(&w), &w.home, &e).unwrap();
            assert!(!prefix.exists(), "{launcher}");
            assert!(w.home.join("Games/quake/game.exe").exists());
        }
    }

    #[test]
    fn the_row_picked_names_the_launcher_whose_prefix_goes() {
        let w = world();
        let lutris = w.home.join("Games/prefixes/lutris");
        let faugus = w.home.join("Games/prefixes/faugus");
        // Both launchers run the game in the same folder, with prefixes of their own.
        run_by(&w, "Lutris", "quake", &lutris);
        let e = run_by(&w, "Faugus", "quake", &faugus);
        delete_in(&quiet(&w), &w.home, &e).unwrap();
        assert!(!faugus.exists());
        assert!(lutris.join("drive_c").is_dir());
    }

    #[test]
    fn a_lutris_prefix_merely_named_pfx_is_not_protons() {
        let w = world();
        let prefix = w.home.join("Games/quake/pfx");
        let e = run_by(&w, "Lutris", "quake", &prefix);
        symlink(".", prefix.join("pfx")).unwrap();
        assert_eq!(plan_in(&quiet(&w), &w.home, &e).blocked, None);
        delete_in(&quiet(&w), &w.home, &e).unwrap();
        assert!(!prefix.exists());
        assert!(w.home.join("Games/quake/game.exe").exists());
    }

    /// A GOG game in Irori, with `extra` added to Irori's settings.
    fn irori(w: &World, prefix: &Path, extra: &str) -> Entry {
        let game = w.home.join("Games/Irori/Delta");
        fs::create_dir_all(&game).unwrap();
        fs::create_dir_all(prefix.join("drive_c")).unwrap();
        let config = w.home.join(".config/irori");
        touch(
            &config.join("settings.json"),
            &format!(
                r#"{{"defaultWinePrefixDir":"{}"{extra}}}"#,
                w.home.join("Games/Irori/Prefixes").display()
            ),
        );
        touch(
            &config.join("stores/gog/installed.json"),
            &format!(
                r#"{{"installed":[{{"appName":"777","install_path":"{}"}}]}}"#,
                game.display()
            ),
        );
        touch(
            &config.join("games/gog/777.json"),
            &format!(r#"{{"winePrefix":"{}"}}"#, prefix.display()),
        );
        let mut e = entry(w);
        e.name = "Delta".into();
        e.path = Some(game);
        e.game = None;
        e.via = Some("Irori");
        e
    }

    #[test]
    fn deletes_an_irori_games_own_prefix() {
        let w = world();
        let prefix = w.home.join("Games/Irori/Prefixes/Delta");
        let e = irori(&w, &prefix, "");
        let plan = plan_in(&quiet(&w), &w.home, &e);
        assert_eq!((plan.blocked, plan.launcher), (None, "Irori"));
        delete_in(&quiet(&w), &w.home, &e).unwrap();
        assert!(!prefix.exists());
        assert!(prefix.parent().unwrap().is_dir());
    }

    #[test]
    fn an_irori_prefix_outside_its_folder_or_shared_is_left_alone() {
        let w = world();
        let outside = w.home.join("Games/elsewhere");
        let e = irori(&w, &outside, "");
        assert_refused(&w, &quiet(&w), &e, "outside Irori's prefix folder");
        assert!(outside.join("drive_c").is_dir());

        let w = world();
        let prefix = w.home.join("Games/Irori/Prefixes/Delta");
        let e = irori(&w, &prefix, "");
        let other = w.home.join("Games/Irori/Echo");
        let config = w.home.join(".config/irori");
        touch(
            &config.join("stores/sideload/library.json"),
            &format!(
                r#"{{"apps":[{{"app_name":"e","install_folder":"{}"}}]}}"#,
                other.display()
            ),
        );
        touch(
            &config.join("games/sideload/e.json"),
            &format!(r#"{{"winePrefix":"{}"}}"#, prefix.display()),
        );
        assert_refused(&w, &quiet(&w), &e, "Another game in Irori");
        assert!(prefix.join("drive_c").is_dir());

        let w = world();
        let prefix = w.home.join("Games/Irori/Prefixes/Shared");
        let global = format!(r#","winePrefix":"{}""#, prefix.display());
        let e = irori(&w, &prefix, &global);
        fs::remove_file(w.home.join(".config/irori/games/gog/777.json")).unwrap();
        assert_refused(&w, &quiet(&w), &e, "Irori's shared prefix");
        assert!(prefix.join("drive_c").is_dir());
    }

    #[test]
    fn a_launcher_that_does_not_run_the_game_has_nothing_to_delete() {
        let w = world();
        let mut e = run_by(&w, "Lutris", "quake", &w.home.join("Games/prefixes/quake"));
        e.via = Some("Faugus");
        assert_refused(&w, &quiet(&w), &e, "has no prefix to delete yet");
    }

    #[test]
    fn a_prefix_two_launcher_games_share_is_left_alone() {
        let w = world();
        let prefix = w.home.join("Games/prefixes/shared");
        run_by(&w, "Lutris", "other", &prefix);
        let e = run_by(&w, "Lutris", "quake", &prefix);
        assert_refused(&w, &quiet(&w), &e, "Another game in Lutris");
        assert!(prefix.join("drive_c").is_dir());
    }

    #[test]
    fn faugus_shared_prefix_a_game_folder_and_home_are_left_alone() {
        let w = world();
        let shared = w.home.join("Faugus/default");
        let e = run_by(&w, "Faugus", "quake", &shared);
        assert_refused(&w, &quiet(&w), &e, "Faugus's shared prefix");
        // A prefix that is the game's own folder would delete the game.
        let game = w.home.join("Games/pong");
        let e = run_by(&w, "Lutris", "pong", &game);
        assert_refused(&w, &quiet(&w), &e, "holds the game or your home folder");
        assert!(game.join("game.exe").exists());
        let e = run_by(&w, "Lutris", "ping", &w.home);
        assert_refused(&w, &quiet(&w), &e, "holds the game or your home folder");
    }

    #[test]
    fn a_launcher_prefix_that_is_a_link_or_has_a_running_wineserver_is_left_alone() {
        let w = world();
        let real = w.tmp.path().join("elsewhere");
        fs::create_dir_all(real.join("drive_c")).unwrap();
        let link = w.home.join("Games/prefixes/link");
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        symlink(&real, &link).unwrap();
        let e = run_by(&w, "Lutris", "linked", &link);
        assert_refused(&w, &quiet(&w), &e, "is a link");
        let prefix = w.home.join("Games/prefixes/busy");
        let e = run_by(&w, "Faugus", "busy", &prefix);
        let var = format!("WINEPREFIX={}\0", prefix.display());
        let p = process(&w, "/usr/bin/wineserver", &var);
        assert_refused(&w, &p, &e, "Wine is still running");
    }

    /// A GOG game in Heroic whose own settings name `prefix`.
    fn heroic(w: &World, prefix: &Path) -> Entry {
        let game = w.home.join("Games/Heroic/Gamma");
        fs::create_dir_all(&game).unwrap();
        fs::create_dir_all(prefix.join("drive_c")).unwrap();
        let heroic = w.home.join(".config/heroic");
        touch(
            &heroic.join("gog_store/installed.json"),
            &format!(
                r#"{{"installed":[{{"appName":"555","install_path":"{}"}}]}}"#,
                game.display()
            ),
        );
        touch(
            &heroic.join("GamesConfig/555.json"),
            &format!(
                "{{\n  \"555\": {{\n    \"winePrefix\": \"{}\"\n  }}\n}}",
                prefix.display()
            ),
        );
        let mut e = entry(w);
        e.name = "Gamma".into();
        e.path = Some(game);
        e.game = None;
        e.via = Some("Heroic");
        e
    }

    #[test]
    fn deletes_a_heroic_games_own_prefix() {
        let w = world();
        let prefix = w.home.join("Games/Heroic/Prefixes/Gamma");
        let e = heroic(&w, &prefix);
        assert_eq!(plan_in(&quiet(&w), &w.home, &e).launcher, "Heroic");
        delete_in(&quiet(&w), &w.home, &e).unwrap();
        assert!(!prefix.exists());
        assert!(prefix.parent().unwrap().is_dir());
    }

    #[test]
    fn protons_pfx_link_back_to_the_prefix_is_not_a_second_game() {
        let w = world();
        let prefix = w.home.join("Games/Heroic/Prefixes/Gamma");
        let e = heroic(&w, &prefix);
        symlink(".", prefix.join("pfx")).unwrap();
        assert_eq!(plan_in(&quiet(&w), &w.home, &e).blocked, None);
    }

    #[test]
    fn an_expansions_delete_updates_the_base_games_record_too() {
        let w = world();
        w.mark_installed();
        let expansion = w.game_dir().join("Expansion");
        touch(
            &manifest::path_in(&expansion),
            &format!("{}\nVCRUN\n", manifest::HEADER),
        );
        let mut e = entry(&w);
        e.path = Some(expansion.clone());
        delete_in(&quiet(&w), &w.home, &e).unwrap();
        for dir in [w.game_dir(), expansion] {
            let record = fs::read_to_string(manifest::path_in(&dir)).unwrap();
            assert!(!record.contains("VCRUN"), "{record}");
        }
    }

    #[test]
    fn deletes_the_prefix_the_page_shows_when_two_apps_share_a_folder() {
        let w = world();
        let steam = w.home.join(".local/share/Steam/steamapps");
        for id in [1, 999_999] {
            touch(
                &steam.join(format!("appmanifest_{id}.acf")),
                &format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"installdir\"\t\t\"Test Game\"\n}}\n"),
            );
            fs::create_dir_all(steam.join(format!("compatdata/{id}/pfx/drive_c"))).unwrap();
        }
        let e = entry(&w);
        let shown = status::shown_prefix(&e, &w.home).unwrap();
        let root = whole_prefix(shown);
        delete_in(&quiet(&w), &w.home, &e).unwrap();
        assert!(!root.exists());
        let left = fs::read_dir(steam.join("compatdata")).unwrap().count();
        assert_eq!(left, 2);
    }

    #[test]
    fn a_folder_holding_other_prefixes_is_left_alone() {
        let w = world();
        let holder = w.home.join("Games/Heroic/Prefixes/default");
        for child in ["One", "Two"] {
            fs::create_dir_all(holder.join(child).join("drive_c")).unwrap();
        }
        let e = heroic(&w, &holder);
        // The helper makes a prefix of what it's given; this one isn't.
        fs::remove_dir_all(holder.join("drive_c")).unwrap();
        assert!(delete_in(&quiet(&w), &w.home, &e).is_err());
        assert!(holder.join("One/drive_c").is_dir() && holder.join("Two/drive_c").is_dir());
    }

    #[test]
    fn names_the_other_games_in_the_same_prefix() {
        let w = world();
        let e = entry(&w);
        let mut expansion = e.clone();
        expansion.name = "Test Game: Expansion".into();
        let plan = plan(&w.home, &e, &[e.clone(), expansion]);
        assert_eq!(plan.shared_with, ["Test Game: Expansion"]);
    }

    #[test]
    fn a_heroic_prefix_elsewhere_or_the_base_folder_itself_is_left_alone() {
        let w = world();
        let outside = w.home.join("my-wine");
        assert_refused(&w, &quiet(&w), &heroic(&w, &outside), "outside Heroic's");
        assert!(outside.is_dir());
        let base = w.home.join("Games/Heroic/Prefixes");
        assert_refused(&w, &quiet(&w), &heroic(&w, &base), "outside Heroic's");
        assert!(base.is_dir());
    }

    #[test]
    fn a_heroic_prefix_other_games_use_is_left_alone() {
        let w = world();
        let prefix = w.home.join("Games/Heroic/Prefixes/Gamma");
        let e = heroic(&w, &prefix);
        let other = prefix.display().to_string().to_uppercase();
        touch(
            &w.home.join(".config/heroic/GamesConfig/777.json"),
            &format!("{{\n  \"777\": {{\n    \"winePrefix\": \"{other}\"\n  }}\n}}"),
        );
        // The upper-case spelling only resolves to the same string once folded.
        assert_refused(&w, &quiet(&w), &e, "Another game");

        let shared = w.home.join("Games/Heroic/Prefixes/shared");
        let e = heroic(&w, &shared);
        touch(
            &w.home.join(".config/heroic/config.json"),
            &format!(
                "{{\n  \"defaultSettings\": {{\n    \"defaultWinePrefixDir\": \"{}\"\n  }}\n}}",
                shared.parent().unwrap().display()
            ),
        );
        assert_refused(&w, &quiet(&w), &e, "shared prefix");
        assert!(prefix.is_dir() && shared.is_dir());
    }
}
