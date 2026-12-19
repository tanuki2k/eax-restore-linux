//! Running things in a game's Wine prefix: through protontricks for a Steam
//! game (Proton's own Wine, inside the Steam Runtime), or the Wine build
//! Heroic runs the game with. Ports of `apply_registry_patch`,
//! `flush_wine_registry`, `install_openal_runtime`,
//! `steam_prefix_for_appid`, `resolve_heroic_runner`, `resolve_irori_runner`
//! and the architecture check in `select_architecture`.

use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// How to run Wine in a game's prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Runner {
    /// A Steam game: protontricks with its AppID. `cmd` is how to run
    /// protontricks (`protontricks`, or the Flatpak's `flatpak run …`).
    Protontricks { cmd: Vec<String>, app_id: String },
    /// A Heroic (or plain Wine) game.
    Wine {
        wine: PathBuf,
        /// Heroic's own wineserver, when it names one that exists.
        wineserver: Option<PathBuf>,
    },
}

/// One prefix, how to reach it, and where to log what runs in it.
#[derive(Debug, Clone)]
pub struct Prefix {
    pub path: PathBuf,
    pub runner: Option<Runner>,
    /// The run log; commands' output is appended there.
    pub log: Option<PathBuf>,
}

/// The way the script quotes an argument for `sh -c` (protontricks -c runs
/// its argument through sh).
pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

impl Prefix {
    fn log_line(&self, text: &str) {
        if let Some(log) = &self.log {
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(log)
            {
                let _ = writeln!(f, "{text}");
            }
        }
    }

    /// Runs a command with its output in the log; its exit code, or `None`
    /// when it couldn't start.
    fn run(&self, mut cmd: Command) -> Option<i32> {
        let out = match &self.log {
            Some(log) => std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(log)
                .map(Stdio::from)
                .unwrap_or_else(|_| Stdio::null()),
            None => Stdio::null(),
        };
        let err = match &self.log {
            Some(log) => std::fs::OpenOptions::new()
                .append(true)
                .open(log)
                .map(Stdio::from)
                .unwrap_or_else(|_| Stdio::null()),
            None => Stdio::null(),
        };
        let code = cmd
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(err)
            .status()
            .ok()?
            .code();
        let code = code.unwrap_or(1);
        self.log_line(&format!("[exit {code}]"));
        Some(code)
    }

    fn protontricks(cmd: &[String]) -> Command {
        let mut c = crate::host_env::command(&cmd[0]);
        c.args(&cmd[1..]);
        c
    }

    /// The wineserver to wait on for a plain Wine runner: Heroic's own, or
    /// the one beside the wine binary, or the one on PATH.
    fn wineserver(wine: &Path, own: Option<&Path>) -> PathBuf {
        if let Some(s) = own {
            return s.to_path_buf();
        }
        let beside = wine.parent().unwrap_or(Path::new("")).join("wineserver");
        if is_executable(&beside) {
            beside
        } else {
            PathBuf::from("wineserver")
        }
    }

    /// Imports a .reg file into the prefix. `None` when there's nothing to
    /// run it with (no AppID, Wine binary or prefix) or the file is empty.
    pub fn regedit(&self, reg: &Path) -> Option<i32> {
        if std::fs::metadata(reg).map_or(true, |m| m.len() == 0) {
            self.log_line(&format!(
                "regedit skipped: {} is missing or empty",
                reg.display()
            ));
            return None;
        }
        match &self.runner {
            Some(Runner::Protontricks { cmd, app_id }) => {
                self.log_line(&format!(
                    "protontricks regedit {} (AppID {app_id})",
                    reg.display()
                ));
                let mut c = Self::protontricks(cmd);
                c.arg("-c")
                    .arg(format!("regedit {}", shell_quote(&reg.to_string_lossy())))
                    .arg(app_id);
                self.run(c)
            }
            Some(Runner::Wine { wine, .. }) if self.path.join("drive_c").is_dir() => {
                self.log_line(&format!("{} regedit {}", wine.display(), reg.display()));
                let mut c = crate::host_env::command(wine);
                c.env("WINEPREFIX", &self.path).arg("regedit").arg(reg);
                self.run(c)
            }
            _ => {
                self.log_line(&format!(
                    "regedit skipped: no AppID, Wine binary, or prefix to apply {} to",
                    reg.display()
                ));
                None
            }
        }
    }

    /// Waits (up to a minute) for wineserver to save the registry and exit:
    /// Wine keeps it in memory and writes user.reg / system.reg back only
    /// then. Best effort.
    pub fn wait_for_wineserver(&self) {
        match &self.runner {
            Some(Runner::Protontricks { cmd, app_id }) => {
                let mut c = Self::protontricks(cmd);
                c.arg("-c").arg("timeout 60 wineserver -w").arg(app_id);
                self.run(c);
            }
            Some(Runner::Wine { wine, wineserver }) => {
                let server = Self::wineserver(wine, wineserver.as_deref());
                let mut c = crate::host_env::command("timeout");
                c.env("WINEPREFIX", &self.path)
                    .arg("60")
                    .arg(server)
                    .arg("-w");
                self.run(c);
            }
            None => {}
        }
    }

    /// Creative's OpenAL runtime, through protontricks or winetricks. Its
    /// exit code, or `None` when there's no Wine to run it with.
    pub fn install_openal_runtime(&self) -> Option<i32> {
        self.winetricks(&["openal"])
    }

    /// Winetricks verbs, through protontricks or winetricks. The exit code,
    /// or `None` when there's no Wine to run them with.
    pub fn winetricks(&self, verbs: &[&str]) -> Option<i32> {
        match &self.runner {
            Some(Runner::Protontricks { cmd, app_id }) => {
                let mut c = Self::protontricks(cmd);
                c.arg(app_id).arg("-q").args(verbs);
                self.run(c)
            }
            Some(Runner::Wine { wine, wineserver }) => {
                // --force gets past winetricks' safety blocks in Heroic's prefixes.
                let mut c = crate::host_env::command("winetricks");
                c.env("WINEPREFIX", &self.path)
                    .env("WINE", wine)
                    .env(
                        "WINESERVER",
                        wineserver
                            .as_deref()
                            .map(Path::as_os_str)
                            .unwrap_or_default(),
                    )
                    .args(["--force", "-q"])
                    .args(verbs);
                self.run(c)
            }
            None => None,
        }
    }
}

impl Prefix {
    /// `protontricks -c "<line>" <appid>`: a shell line run in the prefix.
    fn protontricks_line(&self, cmd: &[String], app_id: &str, line: &str) -> Command {
        let mut c = Self::protontricks(cmd);
        c.arg("-c").arg(line).arg(app_id);
        c
    }

    /// Runs a Windows program in the prefix (`run_in_prefix`): through
    /// protontricks with each argument in double quotes, or the game's Wine.
    /// `None` when there's nothing to run it with.
    pub fn run_program(&self, args: &[String]) -> Option<i32> {
        match &self.runner {
            Some(Runner::Protontricks { cmd, app_id }) => {
                let line: String = args.iter().map(|a| format!(" \"{a}\"")).collect();
                self.run(self.protontricks_line(cmd, app_id, &format!("wine{line}")))
            }
            Some(Runner::Wine { wine, .. }) if !self.path.as_os_str().is_empty() => {
                let mut c = crate::host_env::command(wine);
                c.env("WINEPREFIX", &self.path).args(args);
                self.run(c)
            }
            _ => None,
        }
    }

    /// Microsoft's VC++ installer with its flags (`/q`, `/repair /quiet`,
    /// `/uninstall /q`), then `/norestart`.
    pub fn run_vc_installer(&self, exe: &Path, flags: &[&str]) -> Option<i32> {
        match &self.runner {
            Some(Runner::Protontricks { cmd, app_id }) => {
                let line = format!("wine \"{}\" {} /norestart", exe.display(), flags.join(" "));
                self.run(self.protontricks_line(cmd, app_id, &line))
            }
            Some(Runner::Wine { wine, .. }) => {
                let mut c = crate::host_env::command(wine);
                c.env("WINEPREFIX", &self.path)
                    .arg(exe)
                    .args(flags)
                    .arg("/norestart");
                self.run(c)
            }
            None => None,
        }
    }

    /// A winetricks verb (`vcrun2022`), forced: Microsoft updates its
    /// installer in place, so winetricks' own stored checksum goes stale and
    /// it would stop for a confirmation nobody answers.
    pub fn install_verb(&self, verb: &str) -> Option<i32> {
        match &self.runner {
            Some(Runner::Protontricks { cmd, app_id }) => {
                let mut c = Self::protontricks(cmd);
                c.arg(app_id).args(["--force", "-q", verb]);
                self.run(c)
            }
            Some(Runner::Wine { wine, wineserver }) => {
                let mut c = crate::host_env::command("winetricks");
                c.env("WINEPREFIX", &self.path)
                    .env("WINE", wine)
                    .env(
                        "WINESERVER",
                        wineserver
                            .as_deref()
                            .map(Path::as_os_str)
                            .unwrap_or_default(),
                    )
                    .args(["--force", "-q", verb]);
                self.run(c)
            }
            None => None,
        }
    }

    /// `wine reg query <hive> /s /f "Visual C++" /d`'s output.
    pub fn reg_query_visual_cpp(&self, hive: &str) -> Option<String> {
        let mut c = match &self.runner {
            Some(Runner::Protontricks { cmd, app_id }) => self.protontricks_line(
                cmd,
                app_id,
                &format!("wine reg query \"{hive}\" /s /f \"Visual C++\" /d"),
            ),
            Some(Runner::Wine { wine, .. }) => {
                let mut c = crate::host_env::command(wine);
                c.env("WINEPREFIX", &self.path).args([
                    "reg",
                    "query",
                    hive,
                    "/s",
                    "/f",
                    "Visual C++",
                    "/d",
                ]);
                c
            }
            None => return None,
        };
        let out = c.stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    pub fn reg_delete(&self, key: &str) {
        let c = match &self.runner {
            Some(Runner::Protontricks { cmd, app_id }) => {
                self.protontricks_line(cmd, app_id, &format!("wine reg delete \"{key}\" /f"))
            }
            Some(Runner::Wine { wine, .. }) => {
                let mut c = crate::host_env::command(wine);
                c.env("WINEPREFIX", &self.path)
                    .args(["reg", "delete", key, "/f"]);
                c
            }
            None => return,
        };
        self.run(c);
    }
}

pub fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// A Steam app's Proton prefix, or `None` when it has none yet (never
/// launched) or protontricks can't see it. Steam keeps it in compatdata in the
/// game's own library, so that's looked at first; protontricks, which starts
/// Python and reads all of Steam's app data to print one path, is only asked
/// when it isn't there.
pub fn steam_prefix_for_appid(
    protontricks: &[String],
    app_id: &str,
    game_dir: &Path,
) -> Option<PathBuf> {
    steam_compatdata_prefix(game_dir, app_id)
        .or_else(|| steam_prefix_from_protontricks(protontricks, app_id))
}

/// `<library>/steamapps/compatdata/<app_id>/pfx` for the library `game_dir`
/// is in, when Proton has made it.
fn steam_compatdata_prefix(game_dir: &Path, app_id: &str) -> Option<PathBuf> {
    let text = game_dir.to_str()?;
    let at = text.find("/steamapps/common/")?;
    let p = PathBuf::from(format!("{}/steamapps/compatdata/{app_id}/pfx", &text[..at]));
    p.join("drive_c").is_dir().then_some(p)
}

/// protontricks reports `prefix` as `app_id`'s. The prefix can be found in
/// compatdata without it, but every Wine step for a Steam game runs through
/// it, so a Flatpak protontricks that hasn't been given the library can't
/// change anything there.
pub fn protontricks_sees(protontricks: &[String], app_id: &str, prefix: &Path) -> bool {
    let same = |a: &Path, b: &Path| match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    };
    steam_prefix_from_protontricks(protontricks, app_id).is_some_and(|p| same(&p, prefix))
}

/// The last line protontricks wrote to stderr when asked for the prefix, so a
/// crash can be shown as what it said instead of "can't find the prefix".
pub fn protontricks_last_error(protontricks: &[String], app_id: &str) -> Option<String> {
    let (program, args) = protontricks.split_first()?;
    let out = crate::host_env::command(program)
        .args(args)
        .arg("-c")
        .arg("echo $WINEPREFIX")
        .arg(app_id)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stderr);
    text.lines()
        .rfind(|l| !l.trim().is_empty())
        .map(|l| l.trim().to_string())
}

fn steam_prefix_from_protontricks(protontricks: &[String], app_id: &str) -> Option<PathBuf> {
    let (program, args) = protontricks.split_first()?;
    let out = crate::host_env::command(program)
        .args(args)
        .arg("-c")
        .arg("echo $WINEPREFIX")
        .arg(app_id)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text
        .lines()
        .rfind(|l| l.contains("/pfx"))?
        .replace('\r', "");
    let p = PathBuf::from(line);
    (!p.as_os_str().is_empty() && p.join("drive_c").is_dir()).then_some(p)
}

/// The Wine build a launcher runs a game with, from the settings file that
/// names it: Heroic's GamesConfig or an Irori settings file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeroicRunner {
    /// `wine` or `proton`, as the launcher records it.
    pub kind: String,
    /// The name the launcher's Wine Version list shows.
    pub name: String,
    /// The binary the launcher records.
    pub bin: String,
    /// The wine binary to use, when it was found.
    pub wine: Option<PathBuf>,
    pub wineserver: Option<PathBuf>,
}

/// Every GamesConfig file (native, then Flatpak Heroic) whose winePrefix is
/// exactly this prefix, with or without a trailing slash.
pub fn heroic_configs_for_prefix(home: &Path, prefix: &Path) -> Vec<PathBuf> {
    let p = prefix.to_string_lossy();
    let p = p.strip_suffix('/').unwrap_or(&p);
    let wanted = [
        format!("\"winePrefix\": \"{p}\""),
        format!("\"winePrefix\": \"{p}/\""),
    ];
    let mut out = Vec::new();
    for root in super::roots::heroic_dirs(home) {
        let Ok(entries) = std::fs::read_dir(root.join("GamesConfig")) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .collect();
        files.sort();
        out.extend(files.into_iter().filter(|f| {
            std::fs::read_to_string(f).is_ok_and(|t| wanted.iter().any(|w| t.contains(w.as_str())))
        }));
    }
    out
}

/// Reads the runner from `json` (the game's GamesConfig file, or one that
/// claims its prefix). `None` when the file names none.
pub fn heroic_runner(json: &Path) -> Option<HeroicRunner> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(json).ok()?).ok()?;
    let wv = v
        .as_object()?
        .values()
        .filter_map(Value::as_object)
        .find_map(|o| {
            o.get("wineVersion")
                .filter(|w| !w.is_null() && *w != &Value::Bool(false))
        })?;
    let text = |k: &str| match wv.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | Some(Value::Bool(false)) | None => String::new(),
        Some(other) => other.to_string(),
    };
    let (kind, bin, name, server) = (text("type"), text("bin"), text("name"), text("wineserver"));
    let (wine, wineserver) = wine_pair(&kind, &bin, &server);
    Some(HeroicRunner {
        kind,
        name,
        bin,
        wine,
        wineserver,
    })
}

/// The wine and wineserver binaries a launcher's `wineVersion` names: a Proton
/// build keeps them under files/bin or dist/bin, a Wine build's wineserver sits
/// next to its wine. Both are `None` when the recorded wine isn't there, so a
/// game never runs on a Wine the launcher doesn't have.
fn wine_pair(kind: &str, bin: &str, server: &str) -> (Option<PathBuf>, Option<PathBuf>) {
    let mut wine = None;
    let mut wineserver = PathBuf::from(server);
    match kind {
        "proton" => {
            let dir = Path::new(bin).parent().unwrap_or(Path::new(""));
            for d in ["files/bin", "dist/bin"] {
                let w = dir.join(d).join("wine");
                if is_executable(&w) {
                    wineserver = dir.join(d).join("wineserver");
                    wine = Some(w);
                    break;
                }
            }
        }
        "wine" => {
            if is_executable(Path::new(bin)) {
                wine = Some(PathBuf::from(bin));
            }
            if server.is_empty() {
                wineserver = Path::new(bin)
                    .parent()
                    .unwrap_or(Path::new(""))
                    .join("wineserver");
            }
        }
        _ => {}
    }
    let wineserver = (wine.is_some() && is_executable(&wineserver)).then_some(wineserver);
    (wine, wineserver)
}

/// Which GamesConfig file to read a Heroic game's runner from: its own when
/// that names a Wine version, else the first that claims the prefix.
pub fn heroic_runner_config(
    home: &Path,
    heroic_root: Option<&Path>,
    app_name: Option<&str>,
    prefix: &Path,
) -> Option<PathBuf> {
    if let (Some(root), Some(app)) = (heroic_root, app_name) {
        let own = root.join("GamesConfig").join(format!("{app}.json"));
        if std::fs::read_to_string(&own).is_ok_and(|t| t.contains("\"wineVersion\"")) {
            return Some(own);
        }
    }
    heroic_configs_for_prefix(home, prefix).into_iter().next()
}

/// Which settings file to read an Irori game's runner from: its own when that
/// names a Wine binary, else Irori's global one, which is where a game without
/// its own settings takes its Wine version from.
pub fn irori_runner_config(root: &Path, runner: &str, id: &str) -> PathBuf {
    let own = root
        .join("games")
        .join(runner)
        .join(format!("{}.json", super::launcher::irori::sanitize(id)));
    if irori_names_a_wine(&own) {
        own
    } else {
        root.join("settings.json")
    }
}

/// Whether an Irori settings file's `wineVersion` names a Wine binary, the way
/// `resolve_irori_runner`'s `jq -e '(.wineVersion // {}) | (.bin // "") != ""'`
/// decides it: an entry without one counts as unset.
fn irori_names_a_wine(json: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(json) else {
        return false;
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return false;
    };
    match v
        .get("wineVersion")
        .and_then(Value::as_object)
        .and_then(|o| o.get("bin"))
    {
        // jq's `// ""` reads null and false as absent, and the comparison
        // that follows only ever looks for the empty string.
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// Reads the runner from an Irori settings file, whose `wineVersion` sits flat
/// at the top level rather than nested in a config object.
pub fn irori_runner(json: &Path) -> Option<HeroicRunner> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(json).ok()?).ok()?;
    let wv = v.get("wineVersion")?.as_object()?;
    let text = |k: &str| match wv.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | Some(Value::Bool(false)) | None => String::new(),
        Some(other) => other.to_string(),
    };
    let (kind, bin, name, server) = (text("type"), text("bin"), text("name"), text("wineserver"));
    let (wine, wineserver) = wine_pair(&kind, &bin, &server);
    Some(HeroicRunner {
        kind,
        name,
        bin,
        wine,
        wineserver,
    })
}

/// A Windows executable's kind, the way `file` tells PE32 from PE32+.
fn is_pe32_plus(path: &Path) -> bool {
    let Ok(data) = std::fs::read(path) else {
        return false;
    };
    let u32_at = |at: usize| -> Option<usize> {
        let b = data.get(at..at + 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    };
    if !data.starts_with(b"MZ") {
        return false;
    }
    let Some(pe) = u32_at(0x3c) else { return false };
    data.get(pe..pe + 4) == Some(b"PE\0\0") && data.get(pe + 24..pe + 26) == Some(&[0x0b, 0x02][..])
}

/// How many `.exe` files in the game folder (and the folders right under
/// it) are 32-bit and how many 64-bit. Anything that isn't a 64-bit PE
/// counts as 32-bit, as in the script.
pub fn count_exe_bitness(game_dir: &Path) -> (usize, usize) {
    fn walk(dir: &Path, depth: usize, out: &mut (usize, usize)) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let Ok(t) = e.file_type() else { continue };
            let p = e.path();
            if t.is_dir() && depth < 2 {
                walk(&p, depth + 1, out);
            } else if t.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) {
                if is_pe32_plus(&p) {
                    out.1 += 1;
                } else {
                    out.0 += 1;
                }
            }
        }
    }
    let mut out = (0, 0);
    walk(game_dir, 1, &mut out);
    out
}

/// The game's architecture from its exes: the majority, since an
/// uninstaller or patcher of the other kind often sits beside the game.
/// `None` on a tie or with no exes.
pub fn detect_architecture(game_dir: &Path) -> Option<u8> {
    let (a32, a64) = count_exe_bitness(game_dir);
    match a64.cmp(&a32) {
        std::cmp::Ordering::Greater => Some(64),
        std::cmp::Ordering::Less => Some(32),
        std::cmp::Ordering::Equal => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_steam_prefix_in_the_games_library_needs_no_protontricks() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = tmp.path().join("Games/SteamLibrary/steamapps");
        let game = lib.join("common/Quake 4");
        std::fs::create_dir_all(&game).unwrap();
        // A command that can't run: only the folder can answer.
        let none = vec![tmp.path().join("no-protontricks").display().to_string()];
        assert_eq!(steam_prefix_for_appid(&none, "2210", &game), None);
        let pfx = lib.join("compatdata/2210/pfx");
        std::fs::create_dir_all(pfx.join("drive_c")).unwrap();
        assert_eq!(steam_prefix_for_appid(&none, "2210", &game), Some(pfx));
        // Outside a Steam library there's nothing to look in.
        assert_eq!(steam_prefix_for_appid(&none, "2210", tmp.path()), None);
    }
}
