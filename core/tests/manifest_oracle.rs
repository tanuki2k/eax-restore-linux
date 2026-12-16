//! Parity with the Bash script for the manifest and file-safety helpers:
//! each case runs through the function in `src/*.sh` and through its Rust
//! port, and the answers (and the files left behind) must match.
//!
//! The uninstall's manifest reader is inline in `src/uninstall-flow.sh`, not
//! a function, so `manifest::read` is covered by its own unit tests and by
//! the checks here on each rule it applies.

use eax_restore::engine::config::{self, Reverted};
use eax_restore::engine::{files, manifest};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("core/ sits in the repository")
        .to_path_buf()
}

/// Runs a snippet with the script's functions loaded and returns what it
/// printed. `$1` is the folder the test works in.
fn bash(script: &str, dir: &Path) -> String {
    let full = format!(
        "for f in globals ui common cache game-config; do source \"$SRC/$f.sh\"; done\n{script}"
    );
    let out = Command::new("bash")
        .arg("-c")
        .arg(full)
        .arg("oracle")
        .arg(dir)
        .env("SRC", repo_root().join("src"))
        .env("HOME", dir)
        // The engine only reads these for the real home, so a fake one gets
        // the default folders on both sides.
        .env_remove("XDG_DATA_HOME")
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("IRORI_HOME")
        .env("LC_ALL", "C.UTF-8")
        .output()
        .expect("bash runs");
    assert!(
        out.status.success(),
        "the Bash snippet failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Runs `test` (a shell condition on `$line`) for every line of a list and
/// returns one yes/no per line.
fn bash_each(dir: &Path, lines: &[String], test: &str) -> Vec<bool> {
    std::fs::write(dir.join("cases"), lines.join("\n") + "\n").unwrap();
    let script = format!(
        "while IFS= read -r line; do if {test}; then echo 1; else echo 0; fi; done < \"$1/cases\""
    );
    bash(&script, dir).lines().map(|l| l == "1").collect()
}

fn assert_same(what: &str, cases: &[String], bash: &[bool], rust: &[bool]) {
    assert_eq!(bash.len(), cases.len(), "{what}: Bash answered every case");
    for ((case, b), r) in cases.iter().zip(bash).zip(rust) {
        assert_eq!(b, r, "{what} {case:?}: bash says {b}, rust says {r}");
    }
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn name_checks_match() {
    let tmp = tempfile::tempdir().unwrap();
    let names = strings(&[
        "/g/dsound.dll",
        "/g/DSOUND.DLL",
        "/g/DSound.Vxd",
        "/g/dsoal-aldrv.dll",
        "/g/DSOAL-ALDRV.DLL",
        "/g/OpenAL32.dll",
        "/g/openal32.DLL",
        "/g/eax.dll",
        "/g/EaxUnified.dll",
        "/g/alsoft.ini",
        "/g/ALSOFT.INI",
        "/g/game.exe",
        "/g/dsound.dll.bak",
        "/g/xdsound.dll",
        "/home/u/Documents",
        "dsound.dll",
        "/g/dsound.dll/",
        "/g/OpenAL",
        "/g/OpenAL/HRTF",
        "/g/openal",
        "/g/OpenAL/HRTF/x",
        "/g/MyOpenAL",
        "OpenAL",
        "",
    ]);
    let bash = bash_each(tmp.path(), &names, "manifest_file_is_ours \"$line\"");
    let rust: Vec<bool> = names
        .iter()
        .map(|n| files::file_is_ours(Path::new(n)))
        .collect();
    assert_same("manifest_file_is_ours", &names, &bash, &rust);

    let bash = bash_each(tmp.path(), &names, "manifest_is_legacy_hrtf_dir \"$line\"");
    let rust: Vec<bool> = names
        .iter()
        .map(|n| files::is_legacy_hrtf_dir(n.as_bytes()))
        .collect();
    assert_same("manifest_is_legacy_hrtf_dir", &names, &bash, &rust);

    let paths = strings(&[
        "/g/Game/dsound.dll",
        "/g/Game/sub/dsound.dll",
        "/g/Game",
        "/g/Game2/dsound.dll",
        "/g/Other/dsound.dll",
        "/h/pfx/drive_c/windows/system32/OpenAL32.dll",
        "/h/pfx/drive_c",
        "/h/drive_c2/x",
        "drive_c/x",
        "/g/Game/../Other/dsound.dll",
        "",
    ]);
    let bash = bash_each(
        tmp.path(),
        &paths,
        "manifest_path_in_scope \"$line\" /g/Game",
    );
    let rust: Vec<bool> = paths
        .iter()
        .map(|p| files::path_in_scope(p.as_bytes(), b"/g/Game"))
        .collect();
    assert_same("manifest_path_in_scope", &paths, &bash, &rust);
}

#[test]
fn content_checks_match() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let contents: [(&str, &[u8]); 9] = [
        ("dsoal", b"MZ\x90\0 some DSOAL build \0"),
        ("soft", b"MZ\0OpenAL Soft 1.23\0"),
        ("soft-env", b"MZ\0ALSOFT_LOGLEVEL\0"),
        ("creative", b"MZ\0Creative Labs router\0"),
        ("builtin", b"MZ\0Wine builtin DLL\0"),
        ("placeholder", b"MZ\0Wine placeholder DLL\0"),
        (
            "generated",
            b"# Auto-generated by EAX Restore Script\n[general]\n",
        ),
        ("handmade", b"[general]\nhrtf=true\n"),
        ("empty", b""),
    ];
    let names = [
        "dsound.dll",
        "DSOUND.DLL",
        "dsoal-aldrv.dll",
        "OpenAL32.dll",
        "eax.dll",
        "EAXUnified.dll",
        "alsoft.ini",
        "other.dll",
    ];
    let mut paths = Vec::new();
    for (kind, bytes) in contents {
        for name in names {
            let path = d.join(kind).join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, bytes).unwrap();
            paths.push(path.display().to_string());
        }
    }
    // A link to one of ours, a folder with the name, and nothing at all.
    std::fs::create_dir_all(d.join("odd/dir/dsound.dll")).unwrap();
    symlink(d.join("dsoal/dsound.dll"), d.join("odd/dsound.dll")).unwrap();
    for odd in [
        "odd/dsound.dll",
        "odd/dir/dsound.dll",
        "odd/missing/eax.dll",
    ] {
        paths.push(d.join(odd).display().to_string());
    }

    type Check = fn(&Path) -> bool;
    let checks: [(&str, Check); 3] = [
        ("looks_like_our_file", files::looks_like_our_file),
        ("is_genuine_dll", files::is_genuine_dll),
        ("is_openal_soft_dll", files::is_openal_soft_dll),
    ];
    for (function, rust_fn) in checks {
        // The script's is_genuine_dll takes a folder with a DLL's name for a
        // genuine DLL (a folder is "not empty" to the shell); Rust doesn't.
        let paths: Vec<String> = paths
            .iter()
            .filter(|p| function != "is_genuine_dll" || !Path::new(p).is_dir())
            .cloned()
            .collect();
        let bash = bash_each(d, &paths, &format!("{function} \"$line\""));
        let rust: Vec<bool> = paths.iter().map(|p| rust_fn(Path::new(p))).collect();
        assert_same(function, &paths, &bash, &rust);
    }
}

#[test]
fn original_backup_matches() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    for name in [
        "a.dll.bak.20240101_120000",
        "a.dll.bak.20230101_000000",
        "a.dll.bak.20230101_000000x",
        "a.dll.bak.old",
        "a.dll.bak",
        "a.dll.bak.2023",
        "a.dll.eax-restore.bak",
        "b.dll.bak.x_1",
        "b.dll.bak.9_9",
        "c.dll.bak.notours",
        "With Space.dll.bak.20200202_020202",
    ] {
        std::fs::write(d.join(name), b"x").unwrap();
    }
    // Which one is restored goes by content too: ours, theirs, ours.
    for (stamp, text) in [
        ("20230101_000000", "theirs"),
        ("20240101_000000", "DSOAL"),
        ("20250101_000000", "theirs, updated"),
        ("20260101_000000", "DSOAL"),
    ] {
        std::fs::write(d.join(format!("dsound.dll.bak.{stamp}")), text).unwrap();
    }
    // Only a dangling link: no backup at all.
    symlink(d.join("nowhere"), d.join("d.dll.bak.20200101_000000")).unwrap();
    let targets: Vec<String> = [
        "a.dll",
        "b.dll",
        "c.dll",
        "d.dll",
        "e.dll",
        "With Space.dll",
        "dsound.dll",
    ]
    .iter()
    .map(|n| d.join(n).display().to_string())
    .collect();
    std::fs::write(d.join("cases"), targets.join("\n") + "\n").unwrap();
    let out = bash(
        "while IFS= read -r line; do original_backup \"$line\" || printf none; echo; done < \"$1/cases\"",
        d,
    );
    let bash: Vec<&str> = out.lines().collect();
    assert_eq!(bash.len(), targets.len());
    for (target, bash) in targets.iter().zip(bash) {
        let rust = files::original_backup(Path::new(target))
            .map_or("none".to_string(), |p| p.display().to_string());
        assert_eq!(bash, rust, "original_backup {target}");
    }
}

/// Builds the same set of folders under `root`, one per case.
fn hrtf_cases(root: &Path) -> Vec<String> {
    let dir = |name: &str, files: &[&str]| {
        for f in files {
            let path = root.join(name).join(f);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"x").unwrap();
        }
        std::fs::create_dir_all(root.join(name)).unwrap();
    };
    dir(
        "clean",
        &[
            "HRTF/a.mhr",
            "HRTF/B.MHR",
            "HRTF/credits.txt",
            "x.json",
            "y.ini",
        ],
    );
    dir("empty", &[]);
    dir("dotfile", &[".mhr"]);
    dir("mod", &["HRTF/a.mhr", "HRTF/mod.dll"]);
    dir("noext", &["README"]);
    dir(
        "nested-mod",
        &["HRTF/deep/er/a.mhr", "HRTF/deep/er/save.dat"],
    );
    dir("has-link", &["a.mhr"]);
    symlink(root.join("clean"), root.join("has-link/link.mhr")).unwrap();
    symlink(root.join("clean"), root.join("is-link")).unwrap();
    std::fs::write(root.join("is-file"), b"x").unwrap();
    [
        "clean",
        "empty",
        "dotfile",
        "mod",
        "noext",
        "nested-mod",
        "has-link",
        "is-link",
        "is-file",
        "missing",
    ]
    .iter()
    .map(|n| root.join(n).display().to_string())
    .collect()
}

#[test]
fn remove_legacy_hrtf_dir_matches() {
    let tmp = tempfile::tempdir().unwrap();
    let (b, r) = (tmp.path().join("bash"), tmp.path().join("rust"));
    std::fs::create_dir_all(&b).unwrap();
    std::fs::create_dir_all(&r).unwrap();
    let bash_cases = hrtf_cases(&b);
    let rust_cases = hrtf_cases(&r);
    let bash = bash_each(tmp.path(), &bash_cases, "remove_legacy_hrtf_dir \"$line\"");
    let rust: Vec<bool> = rust_cases
        .iter()
        .map(|p| files::remove_legacy_hrtf_dir(Path::new(p)))
        .collect();
    assert_same("remove_legacy_hrtf_dir", &bash_cases, &bash, &rust);
    for (bp, rp) in bash_cases.iter().zip(&rust_cases) {
        assert_eq!(
            Path::new(bp).symlink_metadata().is_ok(),
            Path::new(rp).symlink_metadata().is_ok(),
            "{bp} is left or removed alike"
        );
    }
    // The link's target was never touched.
    assert!(b.join("clean").exists() == r.join("clean").exists());
}

const MANIFEST: &str = "# EAX Restore manifest, format 2\n\
/g/Game/dsound.dll\n\
/g/Game/dsoal-aldrv.dll\n\
VCRUN\n\
/g/Game/dsound.dll\n\
REGISTRY:OVERRIDE:dsound\n\
\n\
/g/Game/a [1].dll\n\
/g/Game/a.1..dll\n\
VCRUN\n\
VCRUN\t9070\n\
\n\
CONFIG:audio\tT\t/g/Game/a.ini\tini\tS\tk\t0\t1\n\
/g/Game/dsound.dll.extra\n";

#[test]
fn manifest_writers_match() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let variants = [
        ("plain", MANIFEST.to_string()),
        ("no-newline", MANIFEST.trim_end().to_string()),
        ("empty", String::new()),
        (
            "marker",
            manifest::uninstalled_marker("2026-11-13T00:00:00Z"),
        ),
    ];
    let forget = [
        "/g/Game/dsound.dll",
        "/g/Game/a [1].dll",
        // A pattern character must not match another line.
        "/g/Game/a.1.*dll",
        "VCRUN",
        "not in the file",
    ];
    for (name, text) in &variants {
        for side in ["bash", "rust"] {
            for op in ["dedupe", "forget", "forget-blank", "start", "start-keep"] {
                std::fs::write(d.join(format!("{side}-{op}-{name}")), text).unwrap();
            }
        }
        let args: Vec<String> = forget.iter().map(|f| format!("'{f}'")).collect();
        bash(
            &format!(
                "INSTALL_MANIFEST=\"$1/bash-dedupe-{name}\"; manifest_dedupe\n\
                 INSTALL_MANIFEST=\"$1/bash-forget-{name}\"; manifest_forget_paths {}\n\
                 INSTALL_MANIFEST=\"$1/bash-forget-blank-{name}\"; manifest_forget_paths ''\n\
                 start_manifest \"$1/bash-start-{name}\"; echo \"[$MANIFEST_PREV]\" > \"$1/bash-prev-{name}\"\n\
                 start_manifest \"$1/bash-start-keep-{name}\" keep; echo \"[${{MANIFEST_PREV#\"$1/bash-\"}}]\" > \"$1/bash-prevkeep-{name}\"\n\
                 if manifest_is_uninstalled \"$1/bash-dedupe-{name}\"; then echo 1; else echo 0; fi > \"$1/bash-marker-{name}\"",
                args.join(" ")
            ),
            d,
        );
        let path = |op: &str| d.join(format!("rust-{op}-{name}"));
        manifest::dedupe(&path("dedupe")).unwrap();
        let gone: Vec<Vec<u8>> = forget.iter().map(|f| f.as_bytes().to_vec()).collect();
        manifest::forget(&path("forget"), &gone).unwrap();
        manifest::forget(&path("forget-blank"), &[Vec::new()]).unwrap();
        let prev = manifest::start(&path("start"), false).unwrap();
        let prev_keep = manifest::start(&path("start-keep"), true).unwrap();

        for op in ["dedupe", "forget", "forget-blank", "start", "start-keep"] {
            let read = |side: &str| std::fs::read(d.join(format!("{side}-{op}-{name}"))).unwrap();
            assert_eq!(
                String::from_utf8_lossy(&read("bash")),
                String::from_utf8_lossy(&read("rust")),
                "{op} on the {name} manifest"
            );
            for side in ["bash", "rust"] {
                assert!(
                    !d.join(format!("{side}-{op}-{name}.tmp")).exists(),
                    "{side} left a temp file after {op}"
                );
            }
        }
        assert_eq!(prev, None);
        let bash_prev = std::fs::read_to_string(d.join(format!("bash-prev-{name}"))).unwrap();
        assert_eq!(bash_prev.trim(), "[]");
        let bash_keep = std::fs::read_to_string(d.join(format!("bash-prevkeep-{name}"))).unwrap();
        let rust_keep = prev_keep.as_ref().map_or(String::new(), |p| {
            p.file_name().unwrap().to_string_lossy()["rust-".len()..].to_string()
        });
        assert_eq!(
            bash_keep.trim(),
            format!("[{rust_keep}]"),
            "{name}: what was set aside"
        );
        if let Some(p) = &prev_keep {
            let bash_copy = d.join(format!("bash-start-keep-{name}.prev"));
            assert_eq!(std::fs::read(p).unwrap(), std::fs::read(bash_copy).unwrap());
        }
        let bash_marker = std::fs::read_to_string(d.join(format!("bash-marker-{name}"))).unwrap();
        assert_eq!(
            bash_marker.trim() == "1",
            manifest::is_uninstalled(&path("dedupe")),
            "{name}: is it the uninstalled marker"
        );
    }
}

#[test]
fn config_lines_match() {
    let tmp = tempfile::tempdir().unwrap();
    let old_names = [
        "flat_ini",
        "gas_cfg",
        "idtech_cfg",
        "dark_cfg",
        "ltx",
        "brace_cfg",
        "quoted_cfg",
        "byte_cfg",
        "lenstr_cfg",
        "gadb",
        "wine_reg",
        "ini",
        "registry",
        "toml",
        "",
    ];
    let mut lines: Vec<String> = old_names
        .iter()
        .map(|n| format!("CONFIG:audio\tEnable EAX\t/g/a b.cfg\t{n}\tSec\tkey\t__ABSENT__\tgadb"))
        .collect();
    lines.extend(strings(&[
        "CONFIG:audio\tT\t/g/a\tgadb",
        "CONFIG:audio\tT\t/g/a",
        "CONFIG:audio\tT\t/g/a\tltx\t\tk\t\t",
        "CONFIG:optional\tT\t/g/a\tini\t\tk\told value\t",
        "LAUNCHER:steam\t/f\t1\tgadb\tnew",
        "/g/Game/dsound.dll",
        "CONFIG:",
    ]));
    std::fs::write(tmp.path().join("cases"), lines.join("\n") + "\n").unwrap();
    let out = bash(
        "while IFS= read -r line; do
             upgrade_config_line \"$line\"; printf '%s\\n' \"$UPGRADED_LINE\"
             parse_config_line \"$UPGRADED_LINE\" f
             printf '<%s>' \"${f[0]-}\" \"${f[1]-}\" \"${f[2]-}\" \"${f[3]-}\" \"${f[4]-}\" \"${f[5]-}\" \"${f[6]-}\" \"${f[7]-}\"; echo
             if config_format_unreadable \"${f[3]-}\"; then echo unreadable; else echo ok; fi
         done < \"$1/cases\"",
        tmp.path(),
    );
    let mut bash = out.lines();
    for line in &lines {
        let upgraded = manifest::upgrade_config_line(line.as_bytes());
        assert_eq!(
            bash.next().unwrap().as_bytes(),
            upgraded,
            "upgrading {line:?}"
        );
        let fields = bash.next().unwrap();
        let unreadable = bash.next().unwrap() == "unreadable";
        // parse_config_line splits any line; the Rust parser only takes CONFIG: ones.
        let Some(r) = manifest::ConfigRecord::parse(&upgraded) else {
            assert!(!line.starts_with("CONFIG:"));
            continue;
        };
        let rust = format!(
            "<{}><{}><{}><{}><{}><{}><{}><{}>",
            r.category,
            r.title,
            r.path.display(),
            r.format,
            r.section,
            r.key,
            String::from_utf8_lossy(r.old.as_bytes()),
            String::from_utf8_lossy(r.new.as_bytes()),
        );
        assert_eq!(fields, rust, "the fields of {line:?}");
        assert_eq!(unreadable, r.format_unreadable(), "is {line:?} unreadable");
    }
}

/// (name, the file or none, format, section, key, old, new)
type RevertCase = (
    &'static str,
    Option<&'static str>,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

#[test]
fn reverting_a_setting_matches() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let cases: [RevertCase; 12] = [
        (
            "restores",
            Some("[S]\r\nk=1\r\n"),
            "ini",
            "S",
            "k",
            "0",
            "1",
        ),
        (
            "case",
            Some("[S]\nk=TRUE\n"),
            "ini",
            "s",
            "K",
            "false",
            "true",
        ),
        (
            "removes",
            Some("[S]\nk=1\nj=2\n"),
            "ini",
            "S",
            "k",
            "__ABSENT__",
            "1",
        ),
        ("changed", Some("[S]\nk=5\n"), "ini", "S", "k", "0", "1"),
        ("gone-key", Some("[S]\nj=2\n"), "ini", "S", "k", "0", "1"),
        (
            "deleted",
            Some("[S]\nj=2\n"),
            "ini",
            "S",
            "k",
            "old",
            "__DELETE__",
        ),
        ("missing", None, "ini", "S", "k", "0", "1"),
        ("newer", Some("k=1\n"), "toml", "", "k", "0", "1"),
        ("damaged", Some("k=1\n"), "", "", "k", "0", "1"),
        (
            "flag",
            Some("; eax\neax\n"),
            "key_value",
            "",
            "eax",
            "__FALSE__",
            "__TRUE__",
        ),
        (
            "no-tag",
            Some("<A/>\n"),
            "xml_attributes",
            "Sound",
            "k",
            "0",
            "__ABSENT__",
        ),
        (
            "backslash",
            Some("[S]\nk=1\n"),
            "ini",
            "S",
            "k",
            "C:\\old\\new",
            "1",
        ),
    ];
    let mut script = String::from(
        "wine_registry_quiet() { return 0; }\nprint_status() { :; }\nprint_warning_arrow() { :; }\nprint_error_arrow() { :; }\n",
    );
    let mut rust = Vec::new();
    for (name, file, format, sec, key, old, new) in cases {
        let (bf, rf) = (
            d.join(format!("bash-{name}")),
            d.join(format!("rust-{name}")),
        );
        if let Some(text) = file {
            std::fs::write(&bf, text).unwrap();
            std::fs::write(&rf, text).unwrap();
        }
        let line = |f: &Path| {
            format!(
                "CONFIG:audio\tTitle\t{}\t{format}\t{sec}\t{key}\t{old}\t{new}",
                f.display()
            )
        };
        std::fs::write(d.join(format!("line-{name}")), line(&bf)).unwrap();
        script.push_str(&format!(
            "GAME_SETTINGS_KEPT=(); GAME_SETTINGS_REVERT_GROUPS=(\"audio\"$'\\x1f'\"Title\"$'\\x1f'\"$(cat \"$1/line-{name}\")\")\n\
             revert_game_settings; echo \"${{#GAME_SETTINGS_KEPT[@]}}\"\n"
        ));
        let record = manifest::ConfigRecord::parse(line(&rf).as_bytes()).unwrap();
        rust.push((name, config::revert(&record, &mut || true)));
    }
    let out = bash(&script, d);
    let kept: Vec<&str> = out.lines().collect();
    assert_eq!(kept.len(), cases.len(), "{out}");
    for ((name, outcome), kept) in rust.iter().zip(kept) {
        assert_eq!(
            kept == "1",
            outcome.keeps_record(),
            "{name}: Bash kept {kept} record(s), Rust said {outcome:?}"
        );
        let read = |side: &str| std::fs::read(d.join(format!("{side}-{name}"))).ok();
        assert_eq!(read("bash"), read("rust"), "{name}: the file afterwards");
    }
    let outcome = |name: &str| rust.iter().find(|(n, _)| *n == name).unwrap().1;
    assert_eq!(outcome("restores"), Reverted::Restored);
    assert_eq!(outcome("changed"), Reverted::ChangedSince);
    assert_eq!(outcome("missing"), Reverted::Nothing);
    assert_eq!(outcome("newer"), Reverted::Unreadable);
    assert_eq!(outcome("no-tag"), Reverted::Failed);
}
