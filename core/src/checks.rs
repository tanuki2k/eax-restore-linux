//! What stands between a game and its install, in the words a player reads,
//! and where the tools an install needs are.

use crate::db::Game;
use crate::engine::eax_unified::Installer;
use crate::engine::identify::Store;
use crate::engine::prepare::{self, Facts};
use crate::engine::wine;
use crate::{fetch, library};
use std::path::{Path, PathBuf};

/// How to run protontricks: the program on PATH, or the Flatpak; empty when
/// neither is installed. Unit tests get the test stub, whatever this PC has.
pub fn protontricks() -> Vec<String> {
    if cfg!(test) {
        let stub = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/bin/protontricks");
        return vec![stub.display().to_string()];
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    protontricks_in(
        std::env::var_os("PATH"),
        &home,
        Path::new("/var/lib/flatpak"),
    )
}

const PROTONTRICKS_FLATPAK: &str = "com.github.Matoking.protontricks";

/// The version the database says to go back to, as a sentence to follow
/// another; empty when it names none.
pub fn rollback_version_sentence(facts: &Facts, game: &Game) -> String {
    match game.rollback_version(facts.store.map(Store::key)) {
        "" => String::new(),
        v => format!(" The version to go back to is {v}."),
    }
}

/// The store's steps for this launcher, one action a line so the page can
/// number them (the database writes one per line).
pub fn rollback_lines(facts: &Facts, game: &Game) -> Vec<String> {
    game.fix(facts.store.map(Store::key), facts.launcher_key())
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect()
}

/// What the script says before its "Install anyway? (y/N)" for a game whose
/// EAX already works, or that a patch took EAX out of.
pub fn eax_caution_text(facts: &Facts, game: &Game, name: &str) -> Option<String> {
    Some(match facts.eax_caution(game)? {
        prepare::EaxCaution::BuiltIn => built_in_text(name),
        prepare::EaxCaution::RemovedByPatch | prepare::EaxCaution::NotRolledBack => removed_text(
            game,
            facts.store.map(Store::key),
            facts.launcher_key(),
            name,
        ),
    })
}

pub fn built_in_text(name: &str) -> String {
    format!("{name} already has working EAX reverb through its own OpenAL Soft, so installing is optional: it swaps in a newer OpenAL Soft and adds speaker and headphone settings.")
}

/// For a copy an update may have taken EAX out of, when its build can't be told.
pub fn removed_text(
    game: &Game,
    store: Option<&str>,
    launcher: Option<&str>,
    name: &str,
) -> String {
    let version = match game.rollback_version(store) {
        "" => String::new(),
        v => format!(" The version to go back to is {v}."),
    };
    let steps: Vec<&str> = game
        .fix(store, launcher)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let fix = match steps.join(" ") {
        f if f.is_empty() => String::new(),
        f => format!(" {f}"),
    };
    format!("An update removed EAX from the current build of {name}, but you can get it back.{version}{fix}")
}

/// Why the install waits for a rollback, a paragraph per line: the store says
/// the game is on a build an update took EAX out of. `again` ends it: "check
/// again" on the page, "try again" here.
pub fn not_rolled_back_lines(
    facts: &Facts,
    game: &Game,
    name: &str,
    again: &str,
) -> Option<Vec<String>> {
    if facts.eax_caution(game)? != prepare::EaxCaution::NotRolledBack {
        return None;
    }
    let store = facts.store.map(Store::key);
    Some(rollback_gate_lines(
        game,
        store,
        facts.launcher_key(),
        name,
        again,
    ))
}

/// The lines themselves, for a store and launcher, so the Profile editor can
/// show them without an install to read.
pub fn rollback_gate_lines(
    game: &Game,
    store: Option<&str>,
    launcher: Option<&str>,
    name: &str,
    again: &str,
) -> Vec<String> {
    let version = match game.rollback_version(store) {
        "" => String::new(),
        v => format!(" The version to go back to is {v}."),
    };
    let mut lines = vec![format!(
        "The current build of {name} has no EAX, because an update removed it.{version}"
    )];
    lines.extend(
        game.fix(store, launcher)
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string),
    );
    lines.push(format!("Then {again}."));
    lines
}

pub fn no_prefix_line(name: &str) -> String {
    format!("{name} doesn't have a Wine prefix yet.\nPlease launch the game at least once, close it, and check again.")
}

/// Why a Linux install blocks, and the way to the Windows one
/// (`print_linux_build_note`). A database beta branch wins on Steam: it's the
/// build with EAX, where forcing Proton would fetch the current one without it.
pub fn linux_build_lines(
    game: Option<&Game>,
    name: &str,
    store: Option<Store>,
    launcher: Option<&str>,
) -> Vec<String> {
    let mut lines = vec![format!(
        "{name} is installed as its Linux version, and EAX can only be restored on the Windows version."
    )];
    let branch = game
        .and_then(|g| g.stores.steam.as_ref())
        .map_or("", |s| s.beta_branch.as_str());
    // One action a line, so the page can number them.
    match store {
        Some(Store::Steam) if !branch.is_empty() => lines.extend([
            format!("Right-click {name} in Steam and open Properties."),
            // Steam won't switch branches while the game runs on the Linux runtime.
            "Under Compatibility, tick \"Force the use of a specific Steam Play compatibility tool\" and pick a Proton version.".into(),
            format!("Under Game Versions & Betas, pick the '{branch}' branch and let Steam download it."),
        ]),
        Some(Store::Steam) => lines.extend([
            format!("Right-click {name} in Steam and open Properties."),
            "Under Compatibility, tick \"Force the use of a specific Steam Play compatibility tool\".".into(),
            "Pick a Proton version and let Steam download it.".into(),
        ]),
        Some(Store::Gog) => {
            let launcher = if launcher == Some("irori") { "Irori" } else { "Heroic" };
            lines.extend([
                format!("Uninstall {name} in {launcher}."),
                "Install it again with Windows as the platform.".into(),
            ]);
        }
        Some(Store::NonStore) | None => {
            lines.push(format!("Switch {name} to the Windows version in its launcher."));
        }
    }
    // The Windows build has never run, so it has no prefix yet either.
    lines.push(format!("Launch {name} once, close it, and check again."));
    lines
}

/// A folder the install writes to can't be written, and why, as the
/// script's `check_target_writable` says it. `again` ends the advice: "check
/// again" on the page, "try again" here.
pub fn unwritable_problem(facts: &Facts, home: &Path, again: &str) -> Option<String> {
    let dir = facts.unwritable.first()?;
    let why = match crate::engine::files::mount_of(dir) {
        Some(m) if m.is_ntfs() && m.read_only => {
            "Windows didn't fully shut down (Fast Startup or hibernation), so Linux mounted this drive read-only.".to_string()
        }
        Some(m) if m.is_ntfs() => {
            "This NTFS drive is mounted without write access for your user.".to_string()
        }
        Some(m) if m.read_only => {
            format!("This drive is mounted read-only.\nRemount it read-write, then {again}.")
        }
        _ => format!("Your user doesn't have permission to write there.\nFix the folder's permissions, then {again}."),
    };
    Some(format!(
        "{} can't be written to, so EAX can't be restored. {why}",
        library::tilde(dir, home)
    ))
}

/// The programs restoring EAX needs that aren't installed, and what for, as
/// the script's preflight says it. `again` ends the advice, as for
/// `unwritable_problem`.
pub fn tools_problem(facts: &Facts, name: &str, again: &str) -> Option<String> {
    let missing = &facts.missing_tools;
    if missing.is_empty() {
        return None;
    }
    let has = |t: &str| missing.contains(&t);
    let join = |items: &[String]| match items {
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
        [] => String::new(),
    };
    let mut uses = Vec::new();
    match (has("curl"), has("unzip")) {
        (true, true) => uses.push("download and unpack its files".to_string()),
        (true, false) => uses.push("download its files".to_string()),
        (false, true) => uses.push("unpack its files".to_string()),
        (false, false) => {}
    }
    if has("winetricks") {
        uses.push(format!("make changes in {name}'s Wine prefix"));
    }
    let names: Vec<String> = missing.iter().map(|t| t.to_string()).collect();
    let (verb, it) = if missing.len() == 1 {
        ("isn't", "it")
    } else {
        ("aren't", "them")
    };
    Some(format!(
        "{} {verb} installed, and restoring EAX needs {it} to {}.\nInstall {it} with your distro's package manager, then {again}.",
        join(&names),
        join(&uses)
    ))
}

/// Why a Steam game's install can't start: protontricks isn't installed, or
/// it can't see the game's prefix, which the page finds without it. Checked
/// when the install starts, before anything is downloaded or changed, as the
/// script checks it before it changes anything.
pub fn protontricks_problem(facts: &Facts, name: &str) -> Option<String> {
    if facts.store != Some(Store::Steam) {
        return None;
    }
    let Some(wine::Runner::Protontricks { cmd, app_id }) = &facts.runner else {
        return Some(format!("protontricks isn't installed, so nothing was installed. {name} needs it to make changes in its Proton prefix, so install protontricks and try again."));
    };
    let prefix = facts.prefix.as_deref()?;
    if wine::protontricks_sees(cmd, app_id, prefix) {
        return None;
    }
    let mut text =
        format!("protontricks can't find {name}'s Proton prefix, so nothing was installed.");
    // A crash looks the same as a missing prefix from here, so say what it printed.
    if let Some(err) = wine::protontricks_last_error(cmd, app_id) {
        if prefix.join("drive_c").is_dir() {
            text = format!(
                "protontricks crashed for {name}, so nothing was installed. It said: {err}"
            );
            if err.contains("appinfo.vdf") {
                text.push_str("\nSteam has split its game data into several files, which protontricks can't read yet.");
            }
        }
    }
    if cmd.first().is_some_and(|c| c == "flatpak") {
        let game = facts.game_dir.to_string_lossy();
        let library = game.split("/steamapps/common/").next().unwrap_or(&game);
        text.push_str(&format!(" Flatpak protontricks can only see folders it has been given access to, so allow it to read {library} by running the command below, then try again:\n\n  flatpak override --user --filesystem=\"{library}\" {PROTONTRICKS_FLATPAK}"));
    }
    Some(text)
}

/// `protontricks` for a PATH, a home folder and the system Flatpak folder.
/// The Flatpak is looked for in its install folders, as `flatpak info` would
/// find it, without starting flatpak for every game page.
fn protontricks_in(
    path: Option<std::ffi::OsString>,
    home: &Path,
    system_flatpak: &Path,
) -> Vec<String> {
    let on_path = path.is_some_and(|p| {
        std::env::split_paths(&p).any(|d| wine::is_executable(&d.join("protontricks")))
    });
    let flatpak = [
        home.join(".local/share/flatpak"),
        system_flatpak.to_path_buf(),
    ]
    .iter()
    .any(|d| d.join("app").join(PROTONTRICKS_FLATPAK).is_dir());
    if on_path {
        vec!["protontricks".into()]
    } else if flatpak {
        ["flatpak", "run", PROTONTRICKS_FLATPAK]
            .map(String::from)
            .to_vec()
    } else {
        Vec::new()
    }
}

pub fn eax_installer() -> Installer {
    Installer::for_branch(if fetch::CHANNEL == "dev" {
        "dev"
    } else {
        "main"
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn missing_tools_say_what_each_is_for() {
        let tmp = tempfile::tempdir().unwrap();
        let mut f = prepare::gather(tmp.path(), None, tmp.path(), &[]);
        f.missing_tools = Vec::new();
        assert_eq!(tools_problem(&f, "Thief", "try again"), None);
        f.missing_tools = vec!["unzip"];
        assert_eq!(
            tools_problem(&f, "Thief", "try again").unwrap(),
            "unzip isn't installed, and restoring EAX needs it to unpack its files.\nInstall it with your distro's package manager, then try again."
        );
        f.missing_tools = vec!["curl", "unzip", "winetricks"];
        assert_eq!(
            tools_problem(&f, "Thief", "try again").unwrap(),
            "curl, unzip and winetricks aren't installed, and restoring EAX needs them to download and unpack its files and make changes in Thief's Wine prefix.\nInstall them with your distro's package manager, then try again."
        );
    }

    #[test]
    fn tools_are_looked_for_on_path() {
        assert!(prepare::on_path("sh"));
        assert!(!prepare::on_path("no-such-program-eax-restore"));
        let wine = wine::Runner::Wine {
            wine: "/usr/bin/wine".into(),
            wineserver: None,
        };
        assert_eq!(prepare::needed_tools(None), ["curl", "unzip"]);
        assert_eq!(
            prepare::needed_tools(Some(&wine)),
            ["curl", "unzip", "winetricks"]
        );
    }

    fn script(path: &Path, body: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn protontricks_is_the_program_the_flatpak_or_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let (bin, home, system) = (
            tmp.path().join("bin"),
            tmp.path().join("home"),
            tmp.path().join("system"),
        );
        std::fs::create_dir_all(&bin).unwrap();
        let path = || Some(bin.clone().into_os_string());
        assert!(protontricks_in(path(), &home, &system).is_empty());
        std::fs::create_dir_all(system.join("app").join(PROTONTRICKS_FLATPAK)).unwrap();
        assert_eq!(
            protontricks_in(path(), &home, &system)[..2],
            ["flatpak", "run"]
        );
        script(&bin.join("protontricks"), "exit 0");
        assert_eq!(protontricks_in(path(), &home, &system), ["protontricks"]);
    }

    /// A Steam game whose prefix is in compatdata.
    fn steam_facts(home: &Path) -> Facts {
        let steam = home.join("Steam/steamapps");
        let game = steam.join("common/Test Game");
        std::fs::create_dir_all(steam.join("compatdata/424242/pfx/drive_c")).unwrap();
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(
            steam.join("appmanifest_424242.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"424242\"\n\t\"installdir\"\t\t\"Test Game\"\n}\n",
        )
        .unwrap();
        let pt = home.join("pt");
        script(&pt, "exit 0");
        let f = prepare::gather(&game, None, home, &[pt.display().to_string()]);
        assert_eq!(f.store, Some(Store::Steam));
        f
    }

    #[test]
    fn an_install_needs_protontricks_to_see_the_prefix() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let mut f = steam_facts(home);
        let pfx = f.prefix.clone().unwrap();
        // A protontricks that can't see the library prints no prefix.
        let why = protontricks_problem(&f, "Test Game").unwrap();
        assert!(
            why.starts_with("protontricks can't find Test Game's Proton prefix"),
            "{why}"
        );
        // One that crashes says so instead of claiming the prefix is missing.
        script(
            &home.join("pt"),
            "echo \"FileNotFoundError: no such file: '/x/appinfo.vdf'\" >&2; exit 1",
        );
        let why = protontricks_problem(&f, "Test Game").unwrap();
        assert!(
            why.starts_with("protontricks crashed for Test Game"),
            "{why}"
        );
        assert!(
            why.contains("appinfo.vdf'") && why.contains("split its game data"),
            "{why}"
        );
        // One that can, can.
        script(&home.join("pt"), &format!("echo '{}'", pfx.display()));
        assert_eq!(protontricks_problem(&f, "Test Game"), None);
        // The Flatpak's way out is the override for this library.
        if let Some(wine::Runner::Protontricks { cmd, .. }) = &mut f.runner {
            *cmd = vec!["flatpak".into(), "--no-such-option".into()];
        }
        let why = protontricks_problem(&f, "Test Game").unwrap();
        let library = home.join("Steam");
        assert!(
            why.contains(&format!("--filesystem=\"{}\"", library.display())),
            "{why}"
        );
        f.runner = None;
        let why = protontricks_problem(&f, "Test Game").unwrap();
        assert!(why.starts_with("protontricks isn't installed"), "{why}");
    }
}
