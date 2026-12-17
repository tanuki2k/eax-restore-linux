//! Which launcher settings file holds a game's launch options or environment
//! variables, and reading and writing the DLL override there. Ports of
//! `steam_roots`, `steam_localconfig_for_app`, `launcher_override_target`,
//! `launcher_override_get` and `launcher_override_set`.

use super::vdf::{self, LaunchOptions};
use super::{faugus, lutris};
use super::{heroic, EnvValue};
use anyhow::Result;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launcher {
    Steam,
    Heroic,
    Faugus,
    Lutris,
    Irori,
}

impl Launcher {
    /// The name in a manifest's `LAUNCHER:` lines.
    pub fn key(self) -> &'static str {
        match self {
            Launcher::Steam => "steam",
            Launcher::Heroic => "heroic",
            Launcher::Irori => "irori",
            Launcher::Faugus => "faugus",
            Launcher::Lutris => "lutris",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Launcher::Steam => "Steam",
            Launcher::Heroic => "Heroic",
            Launcher::Irori => "Irori",
            Launcher::Faugus => "Faugus",
            Launcher::Lutris => "Lutris",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "steam" => Some(Launcher::Steam),
            "heroic" => Some(Launcher::Heroic),
            "irori" => Some(Launcher::Irori),
            "faugus" => Some(Launcher::Faugus),
            "lutris" => Some(Launcher::Lutris),
            _ => None,
        }
    }

    pub fn flatpak_id(self) -> &'static str {
        match self {
            Launcher::Steam => "com.valvesoftware.Steam",
            Launcher::Heroic => "com.heroicgameslauncher.hgl",
            Launcher::Irori => "app.irori.Irori",
            Launcher::Faugus => "io.github.Faugus.faugus-launcher",
            Launcher::Lutris => "net.lutris.Lutris",
        }
    }
}

/// One game's settings in one launcher's file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub launcher: Launcher,
    pub file: PathBuf,
    /// The Steam AppID, Heroic's appName, or Faugus's gameid. Lutris's file
    /// is the game's own, so its id is the file's name.
    pub id: String,
}

/// What the target holds: Steam's launch options, or the WINEDLLOVERRIDES
/// value (Heroic's variable, Faugus's launch-argument line, Lutris's table).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Held {
    NoApp,
    Absent,
    Set(String),
}

impl Held {
    /// The manifest's spelling: the value, or `__ABSENT__` / `__NOAPP__`.
    pub fn manifest_text(&self) -> String {
        match self {
            Held::NoApp => "__NOAPP__".into(),
            Held::Absent => "__ABSENT__".into(),
            Held::Set(s) => s.clone(),
        }
    }

    /// The value, with nothing there read as empty.
    pub fn or_empty(&self) -> String {
        match self {
            Held::Set(s) => s.clone(),
            _ => String::new(),
        }
    }
}

/// Every Steam install present: native, Flatpak, then Snap, each resolved
/// through links.
pub fn steam_roots(home: &Path) -> Vec<PathBuf> {
    crate::engine::roots::steam_roots(home)
}

/// The localconfig.vdf (across Steam installs and accounts) that has a
/// settings block for the game; if more than one does, the one changed most
/// recently. `extra_root` is a Steam folder found some other way.
pub fn steam_localconfig_for_app(
    home: &Path,
    extra_root: Option<&Path>,
    app_id: &str,
) -> Option<PathBuf> {
    // A non-Steam shortcut (its appid has the top bit set) keeps its launch
    // options in shortcuts.vdf.
    let name = if app_id.parse::<u32>().is_ok_and(|id| id > i32::MAX as u32) {
        "config/shortcuts.vdf"
    } else {
        "config/localconfig.vdf"
    };
    let mut roots: Vec<PathBuf> = extra_root.map(Path::to_path_buf).into_iter().collect();
    roots.extend(steam_roots(home));
    let mut best: Option<(PathBuf, std::time::SystemTime)> = None;
    for root in roots {
        let Ok(users) = std::fs::read_dir(root.join("userdata")) else {
            continue;
        };
        let mut users: Vec<PathBuf> = users.flatten().map(|e| e.path()).collect();
        users.sort();
        for user in users {
            let f = user.join(name);
            if !f.is_file() || vdf::get_file(&f, app_id) == LaunchOptions::NoApp {
                continue;
            }
            let t = std::fs::metadata(&f)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            // Whole seconds, as stat -c %Y compares them.
            let secs = |t: std::time::SystemTime| {
                t.duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs())
            };
            if best.as_ref().is_none_or(|(_, b)| secs(t) > secs(*b)) {
                best = Some((f, t));
            }
        }
    }
    best.map(|(f, _)| f)
}

impl Target {
    /// A Steam game's target, when Steam has settings for it.
    pub fn steam(home: &Path, extra_root: Option<&Path>, app_id: &str) -> Option<Self> {
        Some(Target {
            launcher: Launcher::Steam,
            file: steam_localconfig_for_app(home, extra_root, app_id)?,
            id: app_id.to_string(),
        })
    }

    /// A Heroic game's target in the Heroic config folder `root`, when its
    /// GamesConfig file has settings for it.
    pub fn heroic(root: &Path, app_name: &str) -> Option<Self> {
        let t = Target {
            launcher: Launcher::Heroic,
            file: root.join("GamesConfig").join(format!("{app_name}.json")),
            id: app_name.to_string(),
        };
        (t.get() != Held::NoApp).then_some(t)
    }

    /// A Faugus game's target in its `games.json`, when the file lists the game.
    pub fn faugus(file: &Path, gameid: &str) -> Option<Self> {
        let t = Target {
            launcher: Launcher::Faugus,
            file: file.to_path_buf(),
            id: gameid.to_string(),
        };
        (t.get() != Held::NoApp).then_some(t)
    }

    /// A Lutris game's target: its `games/<configpath>.yml`, when that exists.
    pub fn lutris(file: &Path) -> Option<Self> {
        file.is_file().then(|| Target {
            launcher: Launcher::Lutris,
            file: file.to_path_buf(),
            id: file
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        })
    }

    /// An Irori game's target in the Irori config folder `root`, for the game
    /// ID `id` in library `library`.
    pub fn irori(root: &Path, library: &str, id: &str) -> Option<Self> {
        Some(Target {
            launcher: Launcher::Irori,
            file: root
                .join("games")
                .join(library)
                .join(format!("{}.json", super::irori::sanitize(id))),
            id: id.to_string(),
        })
    }

    pub fn get(&self) -> Held {
        match self.launcher {
            Launcher::Steam => match vdf::get_file(&self.file, &self.id) {
                LaunchOptions::NoApp => Held::NoApp,
                LaunchOptions::Absent => Held::Absent,
                LaunchOptions::Set(s) => Held::Set(s),
            },
            Launcher::Heroic | Launcher::Faugus => self.env(super::OVERRIDE_VAR),
            Launcher::Irori => match super::irori::get_override(&self.file) {
                super::EnvValue::NoApp => Held::NoApp,
                super::EnvValue::Absent => Held::Absent,
                super::EnvValue::Set(s) => Held::Set(s),
            },
            Launcher::Lutris => match lutris::get_override(&self.file) {
                EnvValue::NoApp => Held::NoApp,
                EnvValue::Absent => Held::Absent,
                EnvValue::Set(s) => Held::Set(s),
            },
        }
    }

    /// `None` removes it.
    pub fn set(&self, value: Option<&str>) -> Result<()> {
        match self.launcher {
            Launcher::Steam => vdf::set_file(&self.file, &self.id, value),
            Launcher::Heroic | Launcher::Faugus => self.set_env(super::OVERRIDE_VAR, value),
            Launcher::Irori => super::irori::set_override_file(&self.file, value),
            Launcher::Lutris => lutris::set_override_file(&self.file, value),
        }
    }

    /// A Heroic, Irori or Faugus environment variable, a `NAME=value` line in a
    /// Faugus game's launch arguments, or an entry in a Lutris game's `env`
    /// table. Steam keeps them in its launch options instead.
    pub fn env(&self, var: &str) -> Held {
        match self.launcher {
            Launcher::Heroic => match heroic::get_env(&self.file, &self.id, var) {
                EnvValue::NoApp => Held::NoApp,
                EnvValue::Absent => Held::Absent,
                EnvValue::Set(s) => Held::Set(s),
            },
            Launcher::Irori => match super::irori::get_env(&self.file, var) {
                super::EnvValue::NoApp => Held::NoApp,
                super::EnvValue::Absent => Held::Absent,
                super::EnvValue::Set(s) => Held::Set(s),
            },
            Launcher::Faugus => match faugus::get_env(&self.file, &self.id, var) {
                EnvValue::NoApp => Held::NoApp,
                EnvValue::Absent => Held::Absent,
                EnvValue::Set(s) => Held::Set(s),
            },
            Launcher::Lutris => match lutris::get_env(&self.file, var) {
                EnvValue::NoApp => Held::NoApp,
                EnvValue::Absent => Held::Absent,
                EnvValue::Set(s) => Held::Set(s),
            },
            Launcher::Steam => Held::NoApp,
        }
    }

    pub fn set_env(&self, var: &str, value: Option<&str>) -> Result<()> {
        match self.launcher {
            Launcher::Heroic => heroic::set_env_file(&self.file, &self.id, var, value),
            Launcher::Irori => super::irori::set_env_file(&self.file, var, value),
            Launcher::Faugus => faugus::set_env_file(&self.file, &self.id, var, value),
            Launcher::Lutris => lutris::set_env_file(&self.file, var, value),
            Launcher::Steam => {
                anyhow::bail!(
                    "{} has no environment variables to set here",
                    self.launcher.label()
                )
            }
        }
    }

    /// Whether the file belongs to the Flatpak copy of the launcher: decided
    /// by the file, so a player with both copies only has the one that owns
    /// it closed.
    pub fn is_flatpak(&self, home: &Path) -> bool {
        self.file
            .starts_with(home.join(".var/app").join(self.launcher.flatpak_id()))
    }
}
