//! Closing a launcher before its settings file is changed, and starting it
//! again after. Steam and Heroic keep these files in memory and write them
//! back themselves, so an edit made while one runs is lost. Ports of
//! `launcher_native_pids`, `launcher_running`, `launcher_launch_cmd`,
//! `launcher_game_running`, `_close_launcher_and_wait` and
//! `reopen_launchers` in `src/launcher-config.sh`. Whether to close it is
//! the caller's question to ask; nothing here asks.

use super::target::{Launcher, Target};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

/// One process, read from `/proc`.
#[derive(Debug, Clone)]
struct Proc {
    pid: u32,
    ppid: u32,
    /// The executable's name (`comm`).
    name: String,
    /// The arguments joined by spaces.
    args: String,
    flatpak: bool,
}

fn processes(proc_root: &Path) -> Vec<Proc> {
    let Ok(entries) = std::fs::read_dir(proc_root) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|e| {
            let pid: u32 = e.file_name().to_str()?.parse().ok()?;
            let dir = e.path();
            let stat = std::fs::read_to_string(dir.join("stat")).ok()?;
            let open = stat.find('(')?;
            let close = stat.rfind(')')?;
            let name = stat[open + 1..close].to_string();
            let ppid = stat[close + 1..].split_whitespace().nth(1)?.parse().ok()?;
            let raw = std::fs::read(dir.join("cmdline")).unwrap_or_default();
            let args = String::from_utf8_lossy(&raw)
                .trim_end_matches('\0')
                .replace('\0', " ");
            let flatpak = std::fs::read_to_string(dir.join("cgroup"))
                .is_ok_and(|c| c.contains("app-flatpak-"));
            Some(Proc {
                pid,
                ppid,
                name,
                args,
                flatpak,
            })
        })
        .collect()
}

/// `heroic-games-launcher|com\.heroicgameslauncher\.hgl|/heroic/heroic|Heroic[^/]*\.AppImage`
fn is_heroic(args: &str) -> bool {
    // Heroic's comet helper (GOG's overlay and achievements) stays on after
    // its window is closed for as long as a game runs.
    let program = args.split(' ').next().unwrap_or_default();
    // Electron's helpers (--type=…) can outlive Heroic itself, which never has the flag.
    if program.rsplit('/').next() == Some("comet") || args.contains(" --type=") {
        return false;
    }
    if args.contains("heroic-games-launcher")
        || args.contains("com.heroicgameslauncher.hgl")
        || args.contains("/heroic/heroic")
    {
        return true;
    }
    args.match_indices("Heroic").any(|(at, _)| {
        let rest = &args[at + "Heroic".len()..];
        let stop = rest.find('/').unwrap_or(rest.len());
        rest[..stop].contains(".AppImage")
    })
}

/// What a Faugus game's process looks like: `python3 -m faugus.runner --game
/// <id>` (older builds: `faugus-run`). It plays one game and stays for as long
/// as it runs.
fn is_faugus_run(args: &str) -> bool {
    args.contains("faugus.runner") || args.contains("faugus-run")
}

/// Faugus's own window and tray: `python3 -m faugus.launcher`, or the
/// `faugus-launcher` script (and the Flatpak's) on older builds.
fn is_faugus(args: &str) -> bool {
    !is_faugus_run(args)
        && (args.contains("faugus.launcher")
            || args.contains("faugus-launcher")
            || args.contains("io.github.Faugus.faugus-launcher"))
}

/// Irori's own process, like Heroic's. The Flatpak's main process, or the
/// AppImage and native binary on a normal install.
fn is_irori(p: &Proc) -> bool {
    // Check the executable name first
    if p.name == "irori" || p.name == "Irori" {
        return true;
    }
    is_irori_args(&p.args)
}

fn is_irori_args(args: &str) -> bool {
    // Check for Flatpak app ID in args
    if args.split([' ', '=']).any(|a| a == "app.irori.Irori") {
        return true;
    }
    // Check for AppImage pattern
    let program = args.split(' ').next().unwrap_or_default();
    let base = program.rsplit('/').next().unwrap_or_default();
    base.starts_with("Irori") && base.ends_with(".AppImage")
}

fn is_launcher(p: &Proc, l: Launcher) -> bool {
    match l {
        Launcher::Steam => p.name == "steam",
        Launcher::Heroic => is_heroic(&p.args),
        Launcher::Faugus => is_faugus(&p.args),
        Launcher::Irori => is_irori(p),
        // Lutris reads a game's settings each time it starts the game, so
        // there's nothing to close.
        Launcher::Lutris => false,
    }
}

/// The launcher's processes outside any Flatpak sandbox: a sandboxed Steam
/// is also called "steam", but its cgroup tells them apart.
fn native_pids(procs: &[Proc], l: Launcher) -> Vec<u32> {
    procs
        .iter()
        .filter(|p| is_launcher(p, l) && !p.flatpak)
        .map(|p| p.pid)
        .collect()
}

fn on_path(cmd: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|d| d.join(cmd))
            .find(|p| p.is_file())
    })
}

/// The copy of a launcher a target belongs to.
pub struct Control {
    pub launcher: Launcher,
    pub flatpak: bool,
    proc_root: PathBuf,
}

impl Control {
    pub fn for_target(t: &Target, home: &Path) -> Self {
        Control {
            launcher: t.launcher,
            flatpak: t.is_flatpak(home),
            // Tests point this at an empty folder, so a launcher really
            // running on the machine is never seen, closed or reopened.
            proc_root: std::env::var_os("EAX_RESTORE_PROC_ROOT")
                .map_or_else(|| PathBuf::from("/proc"), PathBuf::from),
        }
    }

    /// A native launcher among the processes under `proc_root`.
    #[cfg(test)]
    pub(crate) fn watching(launcher: Launcher, proc_root: &Path) -> Self {
        Control {
            launcher,
            flatpak: false,
            proc_root: proc_root.to_path_buf(),
        }
    }

    pub fn running(&self) -> bool {
        if self.flatpak {
            return crate::host_env::command("flatpak")
                .args(["ps", "--columns=application"])
                .stderr(Stdio::null())
                .output()
                .is_ok_and(|o| {
                    String::from_utf8_lossy(&o.stdout)
                        .lines()
                        .any(|l| l == self.launcher.flatpak_id())
                });
        }
        !native_pids(&processes(&self.proc_root), self.launcher).is_empty()
    }

    /// How to start it again the way it runs now: `flatpak run <id>`, the
    /// AppImage it was started from, or the command on PATH. `None` when
    /// there's no telling, and then it shouldn't be closed for the player.
    pub fn launch_command(&self) -> Option<Vec<String>> {
        if self.flatpak {
            return on_path("flatpak").map(|_| {
                vec![
                    "flatpak".into(),
                    "run".into(),
                    self.launcher.flatpak_id().into(),
                ]
            });
        }
        for pid in native_pids(&processes(&self.proc_root), self.launcher) {
            let environ = std::fs::read(self.proc_root.join(pid.to_string()).join("environ"))
                .unwrap_or_default();
            let appimage = environ
                .split(|&b| b == 0)
                .find_map(|v| v.strip_prefix(b"APPIMAGE="))
                .map(|v| PathBuf::from(String::from_utf8_lossy(v).into_owned()));
            if let Some(a) = appimage {
                use std::os::unix::fs::PermissionsExt;
                if std::fs::metadata(&a)
                    .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                {
                    return Some(vec![a.display().to_string()]);
                }
            }
        }
        let name = match self.launcher {
            Launcher::Steam => "steam",
            Launcher::Heroic => "heroic",
            Launcher::Faugus => "faugus-launcher",
            Launcher::Irori => "irori",
            Launcher::Lutris => return None,
        };
        on_path(name).map(|_| vec![name.to_string()])
    }

    /// True while a game started from the launcher runs, since closing the
    /// launcher would quit it. Steam starts every game through its "reaper
    /// SteamLaunch" process; Heroic's run as Wine/Proton children of it.
    pub fn game_running(&self) -> bool {
        game_running_in(
            &processes(&self.proc_root),
            self.launcher,
            std::process::id(),
        )
    }

    /// Asks the launcher to quit, then waits up to `timeout` for it to go.
    /// Steam's -shutdown has the running Steam save and exit; Heroic has no
    /// such switch, but saves a game's settings as soon as they change.
    pub fn close_and_wait(&self, timeout: Duration) -> bool {
        match (self.launcher, self.flatpak) {
            (Launcher::Steam, true) => spawn_detached(&[
                "timeout",
                "20",
                "flatpak",
                "run",
                Launcher::Steam.flatpak_id(),
                "-shutdown",
            ]),
            (Launcher::Steam, false) => spawn_detached(&["timeout", "20", "steam", "-shutdown"]),
            (Launcher::Lutris, _) => {}
            (Launcher::Heroic | Launcher::Faugus, true) => {
                let _ = crate::host_env::command("flatpak")
                    .args(["kill", self.launcher.flatpak_id()])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            (Launcher::Heroic | Launcher::Faugus, false) => {
                for p in processes(&self.proc_root) {
                    if is_launcher(&p, self.launcher) && !p.flatpak {
                        let _ = crate::host_env::command("kill")
                            .args(["-TERM", &p.pid.to_string()])
                            .stderr(Stdio::null())
                            .status();
                    }
                }
            }
            (Launcher::Irori, true) => {
                let _ = crate::host_env::command("flatpak")
                    .args(["kill", self.launcher.flatpak_id()])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            (Launcher::Irori, false) => {
                // Irori is a single native gpui process, not Electron with
                // a renderer child per window, so no "--type=" filter needed.
                for p in processes(&self.proc_root) {
                    if is_launcher(&p, self.launcher) && !p.flatpak {
                        let _ = crate::host_env::command("kill")
                            .args(["-TERM", &p.pid.to_string()])
                            .stderr(Stdio::null())
                            .status();
                    }
                }
            }
        }
        let start = Instant::now();
        while self.running() {
            if start.elapsed() >= timeout {
                return false;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        true
    }
}

fn spawn_detached(cmd: &[&str]) {
    let _ = crate::host_env::command(cmd[0])
        .args(&cmd[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

/// Starts a launcher again, detached from this program so it keeps running
/// after it ends.
pub fn reopen(cmd: &[String]) -> bool {
    crate::host_env::command("setsid")
        .arg("-f")
        .args(cmd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn game_running_in(procs: &[Proc], l: Launcher, me: u32) -> bool {
    let parent: HashMap<u32, u32> = procs.iter().map(|p| (p.pid, p.ppid)).collect();
    // This program's own processes are left out: a command line that
    // mentions the launcher, or this check, isn't a game.
    let ours = |mut p: u32| {
        while p > 1 {
            if p == me {
                return true;
            }
            p = parent.get(&p).copied().unwrap_or(1);
        }
        false
    };
    match l {
        Launcher::Steam => procs
            .iter()
            .any(|p| p.args.contains("reaper SteamLaunch") && !ours(p.pid)),
        Launcher::Lutris => false,
        // A launcher's own processes aren't a game: Heroic's window, or the
        // `faugus.runner` Faugus leaves behind after a game has closed. A game
        // is a Wine, Proton or .exe process somewhere under one of them.
        Launcher::Heroic | Launcher::Faugus | Launcher::Irori => {
            let is_root = |p: &Proc| match l {
                Launcher::Heroic => is_heroic(&p.args),
                Launcher::Irori => is_irori(p),
                _ => is_faugus(&p.args) || is_faugus_run(&p.args),
            };
            let roots: HashSet<u32> = procs
                .iter()
                .filter(|p| is_root(p) && !ours(p.pid))
                .map(|p| p.pid)
                .collect();
            procs.iter().any(|p| {
                if ours(p.pid) {
                    return false;
                }
                let a = p.args.to_lowercase();
                if !(a.contains("wine") || a.contains("proton") || p.args.contains(".exe")) {
                    return false;
                }
                let mut up = p.ppid;
                while up > 1 {
                    if roots.contains(&up) {
                        return true;
                    }
                    up = parent.get(&up).copied().unwrap_or(1);
                }
                false
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, ppid: u32, name: &str, args: &str, flatpak: bool) -> Proc {
        Proc {
            pid,
            ppid,
            name: name.into(),
            args: args.into(),
            flatpak,
        }
    }

    #[test]
    fn a_path_holding_the_irori_flatpak_id_is_not_irori() {
        assert!(!is_irori_args("dolphin /home/u/.var/app/app.irori.Irori"));
        assert!(!is_irori_args("dolphin /home/u/.config/irori"));
        assert!(is_irori_args("flatpak run app.irori.Irori"));
        assert!(is_irori_args("/app/bin/appirori --arg=app.irori.Irori"));
    }

    #[test]
    fn heroic_command_lines() {
        assert!(is_heroic("/opt/heroic/heroic"));
        // The pattern is case-sensitive, as pgrep -f has it.
        assert!(!is_heroic("/opt/Heroic/heroic"));
        assert!(is_heroic("/usr/bin/heroic-games-launcher --no-sandbox"));
        assert!(is_heroic("/home/u/Apps/Heroic-2.15.AppImage"));
        assert!(!is_heroic("/home/u/Heroic/x.AppImage"));
        assert!(!is_heroic("/usr/bin/steam"));
        // Heroic's helper stays on after the window closes, while a game runs.
        assert!(!is_heroic(
            "/usr/lib/heroic-games-launcher/app.asar.unpacked/build/bin/x64/linux/comet --from-heroic --quit"
        ));
    }

    #[test]
    fn a_helper_heroic_left_behind_is_not_heroic() {
        assert!(is_heroic(
            "/usr/lib/electron43/electron /usr/lib/heroic-games-launcher/app.asar"
        ));
        assert!(!is_heroic(
            "/usr/lib/electron43/electron --type=renderer --app-path=/usr/lib/heroic-games-launcher/app.asar"
        ));
    }

    #[test]
    fn faugus_command_lines() {
        // As `ps` shows them on a PC with Faugus open and a game running.
        assert!(is_faugus("/usr/bin/python3 -m faugus.launcher"));
        assert!(is_faugus("/usr/bin/python3 /usr/bin/faugus-launcher"));
        assert!(!is_faugus(
            "/usr/bin/python3 -m faugus.runner --game undying"
        ));
        assert!(!is_faugus("/usr/bin/faugus-run umu-run game.exe"));
        let procs = [
            p(
                5,
                1,
                "python3",
                "/usr/bin/python3 -m faugus.launcher",
                false,
            ),
            p(
                6,
                1,
                "python3",
                "/usr/bin/python3 -m faugus.runner --game undying",
                false,
            ),
        ];
        assert_eq!(native_pids(&procs, Launcher::Faugus), vec![5]);
        // A runner left behind with nothing under it isn't a game.
        assert!(!game_running_in(&procs, Launcher::Faugus, 999));
        let playing = [
            p(
                5,
                1,
                "python3",
                "/usr/bin/python3 -m faugus.launcher",
                false,
            ),
            p(
                6,
                1,
                "python3",
                "/usr/bin/python3 -m faugus.runner --game undying",
                false,
            ),
            p(7, 6, "python3", "umu-run /g/Undying.exe", false),
            p(8, 7, "wine64", "wine64 /g/Undying.exe", false),
        ];
        assert!(game_running_in(&playing, Launcher::Faugus, 999));
    }

    #[test]
    fn sandboxed_steam_is_not_the_native_one() {
        let procs = [
            p(10, 1, "steam", "/usr/bin/steam", false),
            p(20, 1, "steam", "/app/bin/steam", true),
        ];
        assert_eq!(native_pids(&procs, Launcher::Steam), vec![10]);
    }

    #[test]
    fn games_running_from_a_launcher() {
        let steam = [p(
            5,
            1,
            "reaper",
            "reaper SteamLaunch AppId=2210 -- x",
            false,
        )];
        assert!(game_running_in(&steam, Launcher::Steam, 999));
        let heroic = [
            p(10, 1, "heroic", "/opt/heroic/heroic", false),
            p(11, 10, "sh", "sh -c run", false),
            p(12, 11, "wine", "wine64 Z:\\games\\game.exe", false),
        ];
        assert!(game_running_in(&heroic, Launcher::Heroic, 999));
        // The same tree started by this program doesn't count.
        let ours = [
            p(999, 1, "eax", "eax-restore", false),
            p(10, 999, "heroic", "/opt/heroic/heroic", false),
            p(12, 10, "wine", "wine64 game.exe", false),
        ];
        assert!(!game_running_in(&ours, Launcher::Heroic, 999));
        assert!(!game_running_in(&heroic[..1], Launcher::Heroic, 999));
        // Irori's own window counts as a root even when its command line
        // doesn't show an AppImage or Flatpak ID — a native /usr/bin/irori.
        let irori = [
            p(20, 1, "irori", "/usr/bin/irori", false),
            p(21, 20, "wine", "wine64 /g/game.exe", false),
        ];
        assert!(game_running_in(&irori, Launcher::Irori, 999));
        // The Flatpak's processes are roots too: the flatpak CLI's own process
        // (comm "flatpak", the app ID in its arguments) and the app inside the
        // sandbox (comm "irori", in an app-flatpak- cgroup).
        let irori_flatpak = [
            p(30, 1, "flatpak", "flatpak run app.irori.Irori", false),
            p(31, 30, "irori", "/app/bin/irori", true),
            p(32, 31, "wine", "wine64 /g/game.exe", true),
        ];
        assert!(game_running_in(&irori_flatpak, Launcher::Irori, 999));
        // The app ID alone in the arguments is a root even when comm isn't
        // "irori" (the kernel truncates comm to 15 characters).
        let irori_flatpak_appid = [
            p(
                40,
                1,
                "appirori",
                "/app/bin/appirori --arg=app.irori.Irori",
                true,
            ),
            p(41, 40, "wine", "wine64 /g/game.exe", true),
        ];
        assert!(game_running_in(&irori_flatpak_appid, Launcher::Irori, 999));
    }
}
