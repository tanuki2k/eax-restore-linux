//! Everything detection finds about a game folder, in one place, and the
//! install [`Plan`] the script's defaults would make from it. A panel shows
//! the [`Facts`] and lets the player change the plan before installing.

use super::builds::Build;
use super::config::paths::game_install_root;
use super::detect::{self, Api, ApiEvidence, CompanionApp, HeroicGame};
use super::eax_unified;
use super::files;
use super::identify::{identify_game_dir_as, Identified, Store};
use super::install::{self, Engine, Override, Plan, Vcrun};
use super::irori::{self, IroriGame};
use super::launcher::target::Target;
use super::speakers::{Listening, Speakers};
use super::vcrun;
use super::wine::{self, Prefix, Runner};
use super::wine_launchers::{self, LauncherGame};
use crate::db::Game;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// What's known about the game before anything is installed.
#[derive(Debug, Clone)]
pub struct Facts {
    /// The launcher the game is set up through, kept so a re-read can't pick another.
    pub via: Option<String>,
    /// The launchers to choose between, when more than one has the folder and
    /// none was named.
    pub shared: Vec<&'static str>,
    /// The exe folder.
    pub game_dir: PathBuf,
    pub install_root: PathBuf,
    pub identified: Option<Identified>,
    /// The Steam AppID or GOG ID the database knows the game by.
    pub store: Option<Store>,
    pub id: String,
    pub heroic: Option<HeroicGame>,
    pub irori: Option<IroriGame>,
    /// The Lutris, Bottles or Faugus game, for one Heroic doesn't know.
    pub wine_launcher: Option<LauncherGame>,
    pub prefix: Option<PathBuf>,
    pub runner: Option<Runner>,
    /// A native Linux build, which this can't fix.
    pub linux_build: bool,
    /// The game's exe in `game_dir`, when there is one: the profile's, else
    /// the one that looks most like the game's.
    pub exe: Option<String>,
    /// The exe the game's profile names; empty without a profile.
    pub exe_hint: String,
    /// Other folders the game's exe might be in, best first.
    pub exe_folders: Vec<(PathBuf, String)>,
    pub extra_dirs: Vec<PathBuf>,
    /// The audio API the profile names (the store's own, else the game's).
    pub profile_api: Option<String>,
    /// What the game's files say.
    pub files_api: Option<ApiEvidence>,
    pub arch: Option<u8>,
    pub companions: Vec<CompanionApp>,
    /// Where a launcher keeps the game's launch options or variables.
    pub launcher: Option<Target>,
    /// The VC++ runtime is already genuine in the prefix.
    pub vcrun_present: bool,
    /// The profile asks for EAX Unified, and the game doesn't ship its own.
    pub wants_eax_unified: bool,
    /// The profile asks for DirectMusic.
    pub wants_directmusic: bool,
    /// The profile flags the CPU thread limit, and this PC has more than 8.
    pub wants_cpu_limit: bool,
    /// The profile's `install.dll_overrides`.
    pub dll_overrides: Vec<String>,
    /// Folders the install writes to that can't be written: the game's,
    /// its extra exe folders, the prefixes' system32.
    pub unwritable: Vec<PathBuf>,
    /// Programs the install runs that aren't on PATH, as the script's
    /// preflight checks them: curl and unzip always, winetricks for a game
    /// that runs on plain Wine (protontricks has its own check).
    pub missing_tools: Vec<&'static str>,
    /// The drive the game folder is on.
    pub game_mount: Option<files::Mount>,
    /// The Steam beta branch the game is on; empty for the default build.
    pub beta_branch: String,
    /// The GOG build installed (`goggame-<id>.info`); empty when unknown.
    pub gog_build: String,
}

/// An install the script asks about before going ahead (y/N).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EaxCaution {
    /// EAX already works without the fix.
    BuiltIn,
    /// A patch took EAX out of the current build, and the fix is another
    /// build of the same install (a beta branch) the game may not be on:
    /// its store doesn't say which build it has.
    RemovedByPatch,
    /// As `RemovedByPatch`, and the store says the game is on another build,
    /// so there's nothing to install until it's rolled back.
    NotRolledBack,
}

/// Whether an install is on the build its store's rollback leads to:
/// Steam's `beta_branch` against the appmanifest's branch, GOG's
/// `rollback_builds` against `goggame-<id>.info`'s build. `None` when the
/// store can't tell: no branch or builds in the database, or no build
/// recorded (some offline installers).
pub fn on_rollback_build(
    game: &Game,
    store: Option<Store>,
    beta_branch: &str,
    gog_build: &str,
) -> Option<bool> {
    match store? {
        Store::Steam => {
            let s = game.stores.steam.as_ref()?;
            (!s.beta_branch.is_empty()).then(|| beta_branch == s.beta_branch)
        }
        Store::Gog => {
            let s = game.stores.gog.as_ref()?;
            (!s.rollback_builds.is_empty() && !gog_build.is_empty())
                .then(|| s.rollback_builds.iter().any(|b| b == gog_build))
        }
        // A non-store copy has no rollback.
        Store::NonStore => None,
    }
}

/// The Wine to use for a game Heroic doesn't name one for: `wine` on PATH,
/// else the first in Heroic's own tools folder.
pub fn fallback_wine(home: &Path) -> Option<PathBuf> {
    if let Some(paths) = std::env::var_os("PATH") {
        if let Some(w) = std::env::split_paths(&paths)
            .map(|d| d.join("wine"))
            .find(|p| wine::is_executable(p))
        {
            return Some(w);
        }
    }
    for root in super::roots::heroic_dirs(home) {
        fn walk(dir: &Path) -> Option<PathBuf> {
            for e in std::fs::read_dir(dir).ok()?.flatten() {
                let p = e.path();
                let t = e.file_type().ok()?;
                if t.is_dir() {
                    if let Some(f) = walk(&p) {
                        return Some(f);
                    }
                } else if t.is_file() && p.ends_with("bin/wine") && wine::is_executable(&p) {
                    return Some(p);
                }
            }
            None
        }
        if let Some(w) = walk(&root.join("tools")) {
            return Some(w);
        }
    }
    None
}

/// Looks at the game folder (its exe folder) and everything around it.
/// `protontricks` is how to run it, for a Steam game's prefix.
/// This PC's logical CPUs, as `nproc` counts them.
pub fn cpu_threads() -> usize {
    std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
}

/// A non-Steam shortcut's game can be anywhere; its prefix is in the Steam
/// install that made it.
fn shortcut_prefix(home: &Path, app_id: &str) -> Option<PathBuf> {
    crate::engine::roots::steam_roots(home)
        .into_iter()
        .map(|r| r.join("steamapps/compatdata").join(app_id).join("pfx"))
        .find(|p| p.join("drive_c").is_dir())
}

pub fn gather(game_dir: &Path, game: Option<&Game>, home: &Path, protontricks: &[String]) -> Facts {
    gather_via(game_dir, game, home, protontricks, None)
}

/// `gather` for a library row that names the launcher running the game
/// (`Found::via`). A game two launchers run has a row for each, so the game is
/// set up through the launcher the row names even when another has it too, as
/// the script does with `SCANNED_LAUNCHER`. With no launcher, it asks the
/// launchers which one records the folder (`library::launcher_of_dir`).
pub fn gather_via(
    game_dir: &Path,
    game: Option<&Game>,
    home: &Path,
    protontricks: &[String],
    launcher: Option<&str>,
) -> Facts {
    let identified = identify_game_dir_as(
        game_dir,
        home,
        game.and_then(|g| g.stores.steam.as_ref()).map(|s| s.id),
    );
    let install_root = game_install_root(
        game_dir,
        identified.as_ref().map(|i| i.root.as_path()),
        &detect::heroic_install_paths(home),
    );
    // A row names its launcher; a folder typed by hand has none, so ask what
    // the launchers record for it. Everything below branches on the name.
    // With two that have it, picking one would write to it unasked.
    let mut shared = Vec::new();
    let launcher = launcher.or_else(|| {
        let known = crate::library::launchers_of_dir(home, game_dir);
        if known.len() > 1 {
            shared = known.clone();
        }
        known.first().copied()
    });
    let steam = launcher == Some("Steam");
    let mut f = Facts {
        // Not the guess: a re-read would take it for a choice.
        via: launcher.filter(|_| shared.is_empty()).map(String::from),
        shared,
        game_dir: game_dir.to_path_buf(),
        install_root: install_root.clone(),
        identified: identified.clone(),
        store: None,
        id: String::new(),
        heroic: None,
        irori: None,
        wine_launcher: None,
        prefix: None,
        runner: None,
        linux_build: detect::install_is_linux_build(&install_root),
        exe: None,
        exe_hint: String::new(),
        exe_folders: Vec::new(),
        extra_dirs: Vec::new(),
        profile_api: None,
        files_api: None,
        arch: wine::detect_architecture(game_dir),
        companions: Vec::new(),
        launcher: None,
        vcrun_present: false,
        wants_eax_unified: false,
        wants_directmusic: false,
        wants_cpu_limit: false,
        dll_overrides: Vec::new(),
        unwritable: Vec::new(),
        missing_tools: Vec::new(),
        game_mount: files::mount_of(game_dir),
        beta_branch: String::new(),
        gog_build: String::new(),
    };
    let exe = game.map_or("", |g| g.exe.as_str());
    let launcher_exe = wine_launchers::launcher_exe_for_root(home, &install_root);
    f.exe_folders = detect::exe_candidates_with(&install_root, exe, launcher_exe.as_deref());
    let (found_in, found) = detect::exe_folder_with(game_dir, exe, launcher_exe.as_deref());
    f.exe = found.filter(|_| found_in == game_dir);
    f.exe_hint = exe.to_string();

    if steam {
        let app_id = identified
            .as_ref()
            .filter(|i| i.store == Store::Steam)
            .map(|i| i.id.clone())
            .or_else(|| detect::steam_appid_for_dir(game_dir))
            .or_else(|| detect::steam_shortcut_in(home, game_dir).map(|s| s.app_id.to_string()))
            .unwrap_or_default();
        if !app_id.is_empty() {
            f.store = Some(Store::Steam);
            f.id = app_id.clone();
            f.prefix = wine::steam_prefix_for_appid(protontricks, &app_id, game_dir)
                .or_else(|| shortcut_prefix(home, &app_id));
            // No protontricks installed: nothing can run in the prefix.
            f.runner = (!protontricks.is_empty()).then(|| Runner::Protontricks {
                cmd: protontricks.to_vec(),
                app_id: app_id.clone(),
            });
            let dir = game_dir.to_string_lossy();
            if let Some((library, _)) = dir.split_once("/steamapps/common/") {
                f.beta_branch = detect::steam_beta_branch(Path::new(&format!(
                    "{library}/steamapps/appmanifest_{app_id}.acf"
                )));
            }
            f.launcher = Target::steam(home, None, &app_id);
            if let Some(g) = game {
                f.companions = detect::companion_apps(g, &app_id, game_dir, protontricks);
            }
        }
    } else {
        // Lutris, Bottles or Faugus run it: its DLL override goes in its own
        // settings (Faugus's launch arguments, Lutris's DLL overrides) or, for
        // Bottles, the registry.
        match launcher {
            Some("Heroic") => f.heroic = detect::heroic_game(game_dir, home),
            Some("Irori") => f.irori = irori::game(game_dir, home),
            Some(l) => f.wine_launcher = wine_launchers::for_dir_in(home, game_dir, l),
            None => {}
        }
        if let Some(w) = &f.wine_launcher {
            f.prefix = w.prefix.clone();
            f.launcher = w.config.as_ref().and_then(|(file, id)| match w.launcher {
                "Faugus" => Target::faugus(file, id),
                "Lutris" => Target::lutris(file),
                _ => None,
            });
            let gog = identified
                .as_ref()
                .filter(|i| i.store == Store::Gog)
                .map(|i| i.id.clone())
                .or_else(|| {
                    game.and_then(|g| g.stores.gog.as_ref())
                        .map(|s| s.id.to_string())
                });
            if let Some(id) = gog {
                f.store = Some(Store::Gog);
                f.id = id;
            }
        }
        if let Some(h) = &f.heroic {
            f.prefix = h.prefix.clone();
            if !h.gog_app.is_empty() {
                f.store = Some(Store::Gog);
                f.id = h.gog_app.clone();
            }
            f.launcher = Target::heroic(&h.root, &h.id);
        }
        if let Some(i) = &f.irori {
            f.prefix = i.prefix.clone();
            if !i.gog_app.is_empty() {
                f.store = Some(Store::Gog);
                f.id = i.gog_app.clone();
            }
            f.launcher = Target::irori(&i.root, i.library.key(), &i.id);
        }
        let prefix = f.prefix.clone().unwrap_or_default();
        let runner = if let Some(w) = &f.wine_launcher {
            w.wine.clone().map(|wine| {
                let server = wine.with_file_name("wineserver");
                wine::HeroicRunner {
                    wineserver: wine::is_executable(&server).then_some(server),
                    wine: Some(wine),
                    ..Default::default()
                }
            })
        } else if let Some(i) = &f.irori {
            let config = wine::irori_runner_config(&i.root, i.library.key(), &i.id);
            wine::irori_runner(&config)
        } else {
            wine::heroic_runner_config(
                home,
                f.heroic.as_ref().map(|h| h.root.as_path()),
                f.heroic.as_ref().map(|h| h.id.as_str()),
                &prefix,
            )
            .as_deref()
            .and_then(wine::heroic_runner)
        };
        let wine_bin = runner
            .as_ref()
            .and_then(|r| r.wine.clone())
            .or_else(|| fallback_wine(home));
        f.runner = wine_bin.map(|w| Runner::Wine {
            wine: w,
            wineserver: runner.as_ref().and_then(|r| r.wineserver.clone()),
        });
    }
    if f.store == Some(Store::Gog) {
        f.gog_build = detect::gog_build_id(&install_root, &f.id);
    }
    // A launcher names the prefix before the game's first run makes it, so a
    // path without drive_c isn't a prefix yet (the script's own check).
    // After the runner lookup, which finds Heroic's settings by that path.
    f.prefix = f.prefix.take().filter(|p| p.join("drive_c").is_dir());

    if let Some(g) = game {
        let store = match f.profile_store() {
            Some(Store::Steam) => g.stores.steam.as_ref(),
            Some(Store::Gog) => g.stores.gog.as_ref(),
            Some(Store::NonStore) | None => g.non_store.as_ref(),
        };
        f.profile_api = store
            .and_then(|s| s.api.clone())
            .or_else(|| (!g.eax.api.is_empty()).then(|| g.eax.api.clone()));
        if let Some(s) = store {
            f.extra_dirs = detect::extra_exe_folders(game_dir, &install_root, &s.extra_exe_folders);
        }
        f.wants_eax_unified = g.install.tweaks.iter().any(|t| t == "eax_unified")
            && !eax_unified::game_ships_eax_dll(game_dir);
        f.wants_directmusic = g.install.tweaks.iter().any(|t| t == "directmusic");
        // Names only: the database is downloaded, and these go into launch
        // options and a .reg file.
        f.dll_overrides = g
            .install
            .dll_overrides
            .iter()
            .filter(|d| is_dll_name(d))
            .cloned()
            .collect();
        f.wants_cpu_limit =
            g.install.tweaks.iter().any(|t| t == "limit_cpu_threads") && cpu_threads() > 8;
    }
    f.files_api = detect::detect_api(game_dir, exe);
    if let (Some(p), Some(arch)) = (&f.prefix, f.arch) {
        f.vcrun_present = vcrun::verify_files(p, arch).is_some_and(|(_, ok)| ok);
    }
    // check_target_writable's folders, checked before anything changes.
    let system32 = |p: &Path| p.join("drive_c/windows/system32");
    let mut dirs = vec![game_dir.to_path_buf()];
    dirs.extend(f.extra_dirs.iter().cloned());
    dirs.extend(f.prefix.as_deref().map(system32).filter(|d| d.is_dir()));
    dirs.extend(
        f.companions
            .iter()
            .filter_map(|c| c.prefix.as_deref())
            .map(system32),
    );
    f.unwritable = dirs.into_iter().filter(|d| !files::writable(d)).collect();
    f.missing_tools = needed_tools(f.runner.as_ref())
        .into_iter()
        .filter(|t| !on_path(t))
        .collect();
    f
}

/// The programs an install or uninstall runs for this game.
pub fn needed_tools(runner: Option<&Runner>) -> Vec<&'static str> {
    let mut t = vec!["curl", "unzip"];
    if matches!(runner, Some(Runner::Wine { .. })) {
        t.push("winetricks");
    }
    t
}

/// An executable of that name is in a folder on PATH.
pub fn on_path(prog: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|d| {
            std::fs::metadata(d.join(prog))
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    })
}

impl Facts {
    /// The store whose build this is, for the profile. Not always the
    /// launcher's: a GOG copy added to Steam as a shortcut is a GOG build.
    pub fn profile_store(&self) -> Option<Store> {
        self.identified.as_ref().map(|i| i.store).or(self.store)
    }

    /// The store this copy's profile is read from: its own, else the
    /// non-store block when the game has one, else Steam's as before.
    pub fn settings_store(&self, game: &Game) -> Store {
        self.profile_store().unwrap_or(if game.non_store.is_some() {
            Store::NonStore
        } else {
            Store::Steam
        })
    }

    /// The launcher the game runs from, as a database `rollback_steps` key.
    /// Steam's games take the store's own steps, so it has none.
    pub fn launcher_key(&self) -> Option<&'static str> {
        if self.irori.is_some() {
            return Some("irori");
        }
        if self.heroic.is_some() {
            return Some("heroic");
        }
        match self.wine_launcher.as_ref()?.launcher {
            "Lutris" => Some("lutris"),
            "Faugus" => Some("faugus"),
            "Bottles" => Some("bottles"),
            _ => None,
        }
    }

    /// Irori holds a GOG game on the rollback build only when it's pinned
    /// ("Stay on a specific version"); otherwise its next update undoes the
    /// rollback. True for an unpinned Irori game on that build.
    pub fn irori_rollback_unpinned(&self, game: &Game) -> bool {
        self.store == Some(Store::Gog)
            && self.irori.as_ref().is_some_and(|i| !i.pinned)
            && on_rollback_build(game, self.store, &self.beta_branch, &self.gog_build) == Some(true)
    }

    /// What `confirm_continue_if_eax_impossible` asks about for this game.
    /// (`none_to_restore` games don't get this far.)
    pub fn eax_caution(&self, game: &Game) -> Option<EaxCaution> {
        // As the script's game_eax_gate: a way back first, then built in.
        if game.has_rollback(self.store.map(Store::key)) {
            return match on_rollback_build(game, self.store, &self.beta_branch, &self.gog_build) {
                Some(true) => None,
                Some(false) => Some(EaxCaution::NotRolledBack),
                None => Some(EaxCaution::RemovedByPatch),
            };
        }
        game.eax.built_in.then_some(EaxCaution::BuiltIn)
    }

    /// The engine the audio API calls for: OpenAL Soft alone for an OpenAL
    /// game, DSOAL otherwise (the profile's word first, then the files').
    pub fn engine(&self) -> Engine {
        let api = self
            .profile_api
            .clone()
            .or_else(|| self.files_api.as_ref().map(|e| e.api.name().to_string()));
        match api.as_deref() {
            Some("openal") => Engine::OpenAlSoft,
            _ => Engine::Dsoal,
        }
    }

    /// The plan the script's defaults make: the files' architecture (32-bit
    /// when they can't tell), stable builds, stereo with HRTF left to OpenAL
    /// Soft, the override in the launcher when it has settings for the game
    /// (else the registry), no VC++ unless it's already there, EAX Unified
    /// when the profile asks for it, and no game settings (the panel adds
    /// the ones the player picks).
    pub fn default_plan(&self) -> Plan {
        let prefix = self.prefix.as_ref().map(|p| Prefix {
            path: p.clone(),
            runner: self.runner.clone(),
            log: None,
        });
        let over = match &self.launcher {
            Some(t) => Override::Launcher(t.clone()),
            None => Override::Registry,
        };
        Plan {
            game_dir: self.game_dir.clone(),
            extra_dirs: self.extra_dirs.clone(),
            prefix,
            arch: self.arch.unwrap_or(32),
            engine: self.engine(),
            dsoal_build: Build::Stable,
            openal_build: Build::Stable,
            dsoal_version: String::new(),
            openal_version: String::new(),
            speakers: Speakers::stereo(Listening::Auto, true),
            alsoft_overrides: Vec::new(),
            advanced_limits: false,
            com_routing: false,
            over,
            vcrun: if self.vcrun_present {
                Vcrun::OverridesOnly
            } else {
                Vcrun::Skip
            },
            eax_unified: self.wants_eax_unified,
            directmusic: self.wants_directmusic,
            cpu_limit: self.wants_cpu_limit,
            dll_overrides: self.dll_overrides.clone(),
            game_settings: Vec::new(),
            crash_markers: HashMap::new(),
            companions: self
                .companions
                .iter()
                .filter_map(|c| {
                    let path = c.prefix.clone()?;
                    let Some(Runner::Protontricks { cmd, .. }) = &self.runner else {
                        return None;
                    };
                    Some(install::Companion {
                        app_id: c.app_id.clone(),
                        name: c.name.clone(),
                        prefix: Prefix {
                            path,
                            runner: Some(Runner::Protontricks {
                                cmd: cmd.clone(),
                                app_id: c.app_id.clone(),
                            }),
                            log: None,
                        },
                        vcrun: Vcrun::Skip,
                        over: Override::Registry,
                    })
                })
                .collect(),
        }
    }

    /// The files point to a different API than the profile names, which the
    /// player should be told about.
    /// What was found around the game, one line each, for the page's Status
    /// box and `eax-restore status`: (fine, label, value). A line that isn't
    /// fine is a problem: no prefix yet, a Linux build, no store.
    pub fn summary(&self, home: &Path) -> Vec<(bool, &'static str, String)> {
        let tilde = |p: &Path| crate::library::tilde(p, home);
        let mut out = Vec::new();
        out.push(match (self.store, &self.heroic, &self.irori) {
            (Some(Store::Steam), _, _) => (true, "Store", format!("Steam (AppID {})", self.id)),
            (_, _, Some(_)) => (true, "Store", "GOG, through Irori".to_string()),
            (_, Some(_), _) => (true, "Store", "GOG, through Heroic".to_string()),
            _ if self.wine_launcher.is_some() => {
                let via = self.wine_launcher.as_ref().map_or("", |w| w.launcher);
                (true, "Store", format!("GOG, through {via}"))
            }
            _ => (
                false,
                "Store",
                "not found in Steam, or on GOG through Heroic, Irori, Lutris, Bottles or Faugus"
                    .to_string(),
            ),
        });
        out.push(match &self.prefix {
            Some(p) => (true, "Prefix", tilde(p)),
            None => (false, "Prefix", "not found yet".to_string()),
        });
        if self.prefix.is_some() {
            out.push(match &self.runner {
                Some(Runner::Protontricks { .. }) => (
                    true,
                    "Runs with",
                    "Proton, through protontricks".to_string(),
                ),
                Some(Runner::Wine { wine, .. }) => {
                    let launcher = if self.irori.is_some() {
                        "Irori's"
                    } else if self.heroic.is_some() {
                        "Heroic's"
                    } else {
                        ""
                    };
                    let text = if launcher.is_empty() {
                        format!("Wine, {}", tilde(wine))
                    } else {
                        format!("{launcher} Wine, {}", tilde(wine))
                    };
                    (true, "Runs with", text)
                }
                None => (
                    false,
                    "Runs with",
                    "no Wine found to run it with".to_string(),
                ),
            });
        }
        let files = if self.linux_build {
            (
                false,
                "the Linux version, which EAX can't be restored on".to_string(),
            )
        } else {
            let arch = self
                .arch
                .map_or("couldn't tell if 32 or 64-bit".to_string(), |a| {
                    format!("{a}-bit")
                });
            let api = match self.engine() {
                Engine::Dsoal => "DirectSound3D",
                Engine::OpenAlSoft => "OpenAL",
            };
            if let (true, Some(e)) = (self.api_disagrees(), &self.files_api) {
                // As the script says it: what the files point to, and that
                // the profile's answer is the one used.
                let (other, file) = match e.api {
                    Api::OpenAl => ("OpenAL", &e.openal_file),
                    _ => ("DirectSound3D", &e.ds_file),
                };
                (
                    false,
                    format!("{arch}, {api}, as its profile says, but {file} points to {other}."),
                )
            } else {
                // As the script's "Can't tell from the files": not a
                // problem, but the answer rests on the profile alone.
                // With no profile either, it's a guess, as the script's own
                // "almost every classic EAX title uses DirectSound3D".
                match (&self.files_api, &self.profile_api) {
                    (None, Some(_)) => (true, format!("{arch}, {api} (per its profile)")),
                    (None, None) => (
                        false,
                        format!("{arch}, {api} (a guess). Its files don't mention OpenAL or DirectSound3D."),
                    ),
                    _ => (true, format!("{arch}, {api}")),
                }
            }
        };
        out.push((files.0, "Game files", files.1));
        out
    }

    pub fn api_disagrees(&self) -> bool {
        match (&self.profile_api, &self.files_api) {
            (Some(p), Some(e)) => e.api != Api::Both && e.api.name() != p,
            _ => false,
        }
    }
}

fn is_dll_name(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// KOTOR II on GOG: rolling back to a build the database lists means
    /// the update's no-EAX warning no longer applies; any other build, or
    /// one GOG didn't record, keeps it.
    #[test]
    fn only_plain_names_count_as_dll_overrides() {
        assert!(is_dll_name("winmm"));
        assert!(!is_dll_name("x=n,b"));
        assert!(!is_dll_name("a\"b"));
        assert!(!is_dll_name(""));
    }

    #[test]
    fn a_gog_install_already_rolled_back_gets_no_eax_warning() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let game = home.join("Games/Heroic/Test Game");
        put(&game.join("game.exe"), "MZ");
        put(
            &home.join(".config/heroic/gog_store/installed.json"),
            &serde_json::json!({"installed": [
                {"appName": "100", "install_path": game, "platform": "windows"}
            ]})
            .to_string(),
        );
        let g = crate::db::Database::parse(
            r#"{"games":[{"id":"t","name":"Test Game",
                "stores":{"gog":{"id":100,"rollback_builds":["111","222"]}},
                "eax":{"status":"removed_by_patch","fix_in_place":true}}]}"#,
        )
        .unwrap()
        .games
        .remove(0);
        let info = game.join("goggame-100.info");
        let caution = |build: Option<&str>| {
            match build {
                Some(b) => put(
                    &info,
                    &format!("{{\n  \"buildId\": \"{b}\",\n  \"gameId\": \"100\"\n}}"),
                ),
                None => put(&info, r#"{"gameId": "100"}"#),
            }
            let f = gather(&game, Some(&g), home, &[]);
            assert_eq!(f.store, Some(Store::Gog));
            (f.gog_build.clone(), f.eax_caution(&g))
        };
        assert_eq!(caution(Some("222")), ("222".into(), None));
        assert_eq!(
            caution(Some("999")),
            ("999".into(), Some(EaxCaution::NotRolledBack))
        );
        assert_eq!(
            caution(None),
            (String::new(), Some(EaxCaution::RemovedByPatch))
        );
        std::fs::remove_file(&info).unwrap();
        assert_eq!(
            detect::gog_build_id(&game, "100"),
            "",
            "no file means unknown"
        );
    }

    #[test]
    fn a_gog_copy_run_by_a_steam_shortcut_keeps_the_gog_profile() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let game = home.join("Games/Test Game");
        put(&game.join("game.exe"), "MZ");
        put(&game.join("goggame-100.info"), r#"{"gameId": "100"}"#);
        std::fs::create_dir_all(home.join(".local/share/Steam/steamapps")).unwrap();
        let mut vdf = b"\0shortcuts\0\x000\0\x02appid\0\x0d\x00\x80\xdc\x01Exe\0".to_vec();
        vdf.extend(game.join("game.exe").display().to_string().bytes());
        vdf.extend(b"\0\x08\x08\x08");
        let file = home.join(".local/share/Steam/userdata/1/config/shortcuts.vdf");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, vdf).unwrap();
        let f = gather(&game, None, home, &[]);
        assert_eq!((f.store, f.id.as_str()), (Some(Store::Steam), "3699376141"));
        assert_eq!(f.profile_store(), Some(Store::Gog));
    }

    #[test]
    fn a_launcher_prefix_counts_once_the_game_has_made_it() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let game = home.join("Games/Heroic/Test Game");
        put(&game.join("game.exe"), "MZ");
        let heroic = home.join(".config/heroic");
        put(
            &heroic.join("gog_store/installed.json"),
            &serde_json::json!({"installed": [
                {"appName": "100", "install_path": game, "platform": "windows"}
            ]})
            .to_string(),
        );
        // Heroic writes the prefix's path when it installs the game.
        let pfx = home.join("Games/Heroic/Prefixes/Test Game");
        put(
            &heroic.join("GamesConfig/100.json"),
            &format!(
                "{{\n  \"100\": {{\n    \"winePrefix\": \"{}\",\n    \"wineVersion\": {{}}\n  }}\n}}",
                pfx.display()
            ),
        );
        let f = gather(&game, None, home, &[]);
        assert!(f.heroic.is_some(), "Heroic should know the game");
        assert_eq!(f.prefix, None);

        // The game's first run makes it.
        std::fs::create_dir_all(pfx.join("drive_c")).unwrap();
        let f = gather(&game, None, home, &[]);
        assert_eq!(f.prefix.as_deref(), Some(pfx.as_path()));
    }

    #[test]
    fn the_launcher_a_row_names_sets_the_game_up_whatever_else_has_it() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let game = home.join("Games/Heroic/Test Game");
        put(&game.join("game.exe"), "MZ");
        // Heroic and Lutris both have the game, each with a prefix of its own.
        put(
            &home.join(".config/heroic/gog_store/installed.json"),
            &serde_json::json!({"installed": [
                {"appName": "100", "install_path": game, "platform": "windows"}
            ]})
            .to_string(),
        );
        let heroic_pfx = home.join("Games/Heroic/Prefixes/Test Game");
        put(
            &home.join(".config/heroic/GamesConfig/100.json"),
            &format!(
                "{{\n  \"100\": {{\n    \"winePrefix\": \"{}\"\n  }}\n}}",
                heroic_pfx.display()
            ),
        );
        std::fs::create_dir_all(heroic_pfx.join("drive_c")).unwrap();
        let lutris_pfx = home.join("pfx/lutris");
        std::fs::create_dir_all(lutris_pfx.join("drive_c")).unwrap();
        put(
            &home.join(".local/share/lutris/games/test-1.yml"),
            &format!(
                "game:\n  exe: \"{}\"\n  prefix: \"{}\"\n",
                game.join("game.exe").display(),
                lutris_pfx.display()
            ),
        );

        // No row, or Heroic's: Heroic first, as before.
        for launcher in [None, Some("Heroic")] {
            let f = gather_via(&game, None, home, &[], launcher);
            assert!(
                f.heroic.is_some() && f.wine_launcher.is_none(),
                "{launcher:?}"
            );
            assert_eq!(f.prefix.as_deref(), Some(heroic_pfx.as_path()));
        }
        // Lutris's row: Lutris, and Heroic isn't asked.
        let f = gather_via(&game, None, home, &[], Some("Lutris"));
        assert!(f.heroic.is_none());
        assert_eq!(f.wine_launcher.as_ref().map(|w| w.launcher), Some("Lutris"));
        assert_eq!(f.prefix.as_deref(), Some(lutris_pfx.as_path()));
        // A launcher that doesn't run the game finds nothing, not another one's.
        let f = gather_via(&game, None, home, &[], Some("Faugus"));
        assert!(f.heroic.is_none() && f.wine_launcher.is_none());
        // Every launcher but Steam is shown as a GOG launcher, and a game one runs is found.
        let store = |f: &Facts| {
            f.summary(home)
                .into_iter()
                .find(|l| l.1 == "Store")
                .unwrap()
        };
        assert_eq!(
            store(&gather_via(&game, None, home, &[], Some("Lutris"))),
            (true, "Store", "GOG, through Lutris".to_string())
        );
        assert!(!store(&f).0);
    }

    /// An Irori GOG game on a rollback build is only safe when Irori pins it;
    /// the check reads the build from the install folder, as for any launcher.
    #[test]
    fn an_unpinned_irori_game_on_the_rollback_build_is_flagged() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let game = home.join("Games/Irori/Test Game");
        put(&game.join("game.exe"), "MZ");
        let g = crate::db::Database::parse(
            r#"{"games":[{"id":"t","name":"Test Game",
                "stores":{"gog":{"id":100,"rollback_builds":["111"],
                  "rollback_steps":"Use your launcher.",
                  "rollback_steps_by_launcher":{"irori":"Pin it in Irori."}}},
                "eax":{"status":"removed_by_patch","fix_in_place":true}}]}"#,
        )
        .unwrap()
        .games
        .remove(0);
        let check = |pinned: bool, build: &str| {
            put(
                &home.join(".config/irori/stores/gog/installed.json"),
                &serde_json::json!({"installed": [
                    {"appName": "100", "install_path": game, "pinnedVersion": pinned}
                ]})
                .to_string(),
            );
            put(
                &game.join("goggame-100.info"),
                &format!("{{\"buildId\": \"{build}\"}}"),
            );
            let f = gather(&game, Some(&g), home, &[]);
            assert_eq!(f.launcher_key(), Some("irori"));
            assert_eq!(g.fix(Some("gog"), f.launcher_key()), "Pin it in Irori.");
            f.irori_rollback_unpinned(&g)
        };
        assert!(check(false, "111"), "right build, not pinned");
        assert!(!check(true, "111"), "right build, pinned");
        assert!(
            !check(false, "999"),
            "wrong build: the rollback gate speaks instead"
        );
    }

    #[test]
    fn an_irori_game_uses_its_own_wine_version() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let game = home.join("Games/Irori/Test Game");
        let prefix = home.join("Prefixes/Test");
        let irori = home.join(".config/irori");
        let wine = home.join("runners/custom/bin/wine");
        let wineserver = home.join("runners/custom/bin/wineserver");
        put(&game.join("game.exe"), "MZ");
        std::fs::create_dir_all(prefix.join("drive_c")).unwrap();
        for path in [&wine, &wineserver] {
            put(path, "#!/bin/sh\nexit 0\n");
            let mut permissions = std::fs::metadata(path).unwrap().permissions();
            use std::os::unix::fs::PermissionsExt;
            permissions.set_mode(0o755);
            std::fs::set_permissions(path, permissions).unwrap();
        }
        put(
            &irori.join("stores/gog/installed.json"),
            &serde_json::json!({"installed": [
                {"appName": "100", "install_path": game}
            ]})
            .to_string(),
        );
        put(
            &irori.join("games/gog/100.json"),
            &serde_json::json!({
                "winePrefix": prefix,
                "wineVersion": {
                    "type": "wine",
                    "name": "Custom",
                    "bin": wine,
                    "wineserver": wineserver
                }
            })
            .to_string(),
        );

        let f = gather(&game, None, home, &[]);
        assert_eq!(
            f.runner,
            Some(Runner::Wine {
                wine: home.join("runners/custom/bin/wine"),
                wineserver: Some(home.join("runners/custom/bin/wineserver")),
            })
        );
        assert_eq!(
            f.summary(home)[0],
            (true, "Store", "GOG, through Irori".into())
        );
    }

    #[test]
    fn an_irori_game_uses_its_own_proton_version() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let game = home.join("Games/Irori/Test Game");
        let prefix = home.join("Prefixes/Test");
        let irori = home.join(".config/irori");
        let proton = home.join("runners/custom/proton");
        let wine = home.join("runners/custom/files/bin/wine");
        let wineserver = home.join("runners/custom/files/bin/wineserver");
        put(&game.join("game.exe"), "MZ");
        std::fs::create_dir_all(prefix.join("drive_c")).unwrap();
        for path in [&proton, &wine, &wineserver] {
            put(path, "#!/bin/sh\nexit 0\n");
            let mut permissions = std::fs::metadata(path).unwrap().permissions();
            use std::os::unix::fs::PermissionsExt;
            permissions.set_mode(0o755);
            std::fs::set_permissions(path, permissions).unwrap();
        }
        put(
            &irori.join("stores/gog/installed.json"),
            &serde_json::json!({"installed": [
                {"appName": "100", "install_path": game}
            ]})
            .to_string(),
        );
        put(
            &irori.join("games/gog/100.json"),
            &serde_json::json!({
                "winePrefix": prefix,
                "wineVersion": {
                    "type": "proton",
                    "name": "Custom Proton",
                    "bin": proton
                }
            })
            .to_string(),
        );

        let f = gather(&game, None, home, &[]);
        assert_eq!(
            f.runner,
            Some(Runner::Wine {
                wine: home.join("runners/custom/files/bin/wine"),
                wineserver: Some(home.join("runners/custom/files/bin/wineserver")),
            })
        );
    }

    #[test]
    fn an_irori_game_without_its_own_wine_version_uses_iroris_global_runner() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let game = home.join("Games/Irori/Test Game");
        let prefix = home.join("Prefixes/Test");
        let irori = home.join(".config/irori");
        let wine = home.join("runners/global/bin/wine");
        put(&game.join("game.exe"), "MZ");
        std::fs::create_dir_all(prefix.join("drive_c")).unwrap();
        put(&wine, "#!/bin/sh\nexit 0\n");
        let mut permissions = std::fs::metadata(&wine).unwrap().permissions();
        use std::os::unix::fs::PermissionsExt;
        permissions.set_mode(0o755);
        std::fs::set_permissions(&wine, permissions).unwrap();
        put(
            &irori.join("stores/gog/installed.json"),
            &serde_json::json!({"installed": [
                {"appName": "100", "install_path": game}
            ]})
            .to_string(),
        );
        put(
            &irori.join("games/gog/100.json"),
            &serde_json::json!({"winePrefix": prefix, "wineVersion": {}}).to_string(),
        );
        put(
            &irori.join("settings.json"),
            &serde_json::json!({
                "wineVersion": {"type": "wine", "bin": wine}
            })
            .to_string(),
        );

        let f = gather(&game, None, home, &[]);
        assert_eq!(
            f.runner,
            Some(Runner::Wine {
                wine: home.join("runners/global/bin/wine"),
                wineserver: None,
            })
        );
    }

    #[test]
    fn games_sharing_a_steam_folder_keep_their_own_app_id() {
        let tmp = tempfile::tempdir().unwrap();
        let apps = tmp.path().join(".local/share/Steam/steamapps");
        let dir = apps.join("common/Shared/XP");
        std::fs::create_dir_all(&dir).unwrap();
        for id in [1, 2] {
            std::fs::write(
                apps.join(format!("appmanifest_{id}.acf")),
                format!("\"name\" \"Game {id}\"\n\"installdir\" \"shared\"\n"),
            )
            .unwrap();
        }
        let game = crate::db::Database::parse(
            r#"{"games":[{"name":"XP","exe":"xp.exe","stores":{"steam":{"id":2}}}]}"#,
        )
        .unwrap()
        .games
        .remove(0);
        let f = gather(&dir, Some(&game), tmp.path(), &[]);
        assert_eq!(f.id, "2");
        assert_eq!(f.identified.unwrap().name, "Game 2");
    }
}
