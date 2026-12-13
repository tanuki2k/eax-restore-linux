# The shared Rust crate and the engine port

Moved out of CLAUDE.md so it isn't loaded into every session; CLAUDE.md says when to read it.

`core/` (package `eax-restore-core`, library `eax_restore`) holds the engine, database, library
scan, preferences, the game panel's state (`panel/`) and the shared wording of database values
(`describe.rs`). The GUI is built on it and draws everything itself, so nothing here draws. It
never runs the Bash script; the oracle tests do, to compare the two. Checks, as
`.github/workflows/core.yml` runs them, in `core/`: `cargo fmt --check && cargo clippy --locked
--all-targets -- -D warnings && cargo test --locked`.

The terminal app that used to sit on this crate is archived at
https://github.com/tanuki2k/eax-restore-tui. Nothing on disk or on screen is named for it any more. It
used to leave `tui.json`, `tui-logs/`, `eax-restore-tui-*.log` and `game-database.tui.v3.json`,
which are now `gui.json`, `gui-logs/`, `eax-restore-gui-*.log` and `game-database.gui.v3.json`; the
first run moves an old one across (`roots::move_old`, which never replaces a file already there).

## The engine

The engine is a port of `src/` under `core/src/engine/`, done in stages. Stage 1: `engine/config/` is
  `config_get_key` / `config_set_key`, `config_values_equal`, `config_row_is_safe` and
  `resolve_config_file` for the eleven formats. Stage 2: `engine/files.rs` is the
  name, scope and content checks, the backups and `swap_in` from `src/common.sh`;
  `engine/manifest.rs` reads a manifest for an uninstall (`read`, the guard against a
  forged one), parses `CONFIG:` lines and has the writers (`start`, `append`,
  `dedupe`, `forget`); `engine/config/revert.rs` puts one recorded setting back.
  `core/tests/config_oracle.rs` and `core/tests/manifest_oracle.rs` run each case
  through the Bash functions and the Rust ones and compare the answers and the files
  byte for byte (the bats tests' own cases, a generated corpus, every setting in the
  database), so a change to one of those functions in `src/` needs the same change in
  `engine/`. The uninstall's manifest reader is inline in `src/uninstall-flow.sh`, so
  `manifest::read` is checked by its own tests instead.
  Stage 3:
  `engine/speakers.rs` (the speaker setup, its alsoft.ini values and label, reading it
  back, `only_if.speakers` matching), `engine/identify.rs` (`identify_game_dir`),
  `engine/game_settings.rs` (`rows` = `load_game_config_rows`; `survey` = `_gs_build_plan`
  without its prompts, a file the game hasn't written yet comes back as `Missing`),
  `engine/apply.rs` (`apply` = `apply_game_settings`, `update_in_manifest` =
  `update_game_settings_in_manifest`; what happened comes back in a `Report`, and the
  game-running and wineserver waits come from a `Host` the caller supplies),
  `engine/installed.rs` (an install's alsoft.ini files, prefix and recorded settings,
  the start of `src/settings-flow.sh`) and `engine/process.rs` (`game_exe_running`).
  Checked by `core/tests/speakers_oracle.rs` and `core/tests/game_settings_oracle.rs`;
  `installed.rs` copies inline flow code, so it has unit tests only.
  Stage 4: `engine/launcher/` is `src/launcher-config.sh` plus the change
  half of `src/dsoal-log-flow.sh`. `options.rs` is the launch-option string functions
  (Bash's regex quirks kept: the longest value wins at the leftmost match, a tie goes to
  the quoted one, and results lose trailing line breaks as `$(...)` does); `vdf.rs`
  Steam's localconfig.vdf; `heroic.rs` Heroic's GamesConfig JSON, written the way jq
  prints it; `faugus.rs` the `NAME=value` lines in a Faugus game's `launch_arguments` in
  games.json (four-space JSON, as Faugus writes it); `lutris.rs` the `wine: overrides:` table
  in a Lutris game's YAML, edited in place as text (bash does it in awk); `target.rs` finds the settings file (`steam_localconfig_for_app`);
  `changes.rs` writes and reverts the DLL override and turns the sound logs on and off;
  `control.rs` sees, closes and reopens a launcher from `/proc`. Asking the player
  whether to close a launcher is the caller's. Checked by `core/tests/launcher_oracle.rs`.
  Stage 5: `engine/uninstall.rs` is `src/uninstall-flow.sh` without its
  questions (both also look in the game's launcher settings for what no manifest line
  covers: the sound log, turned off unless the player keeps it, and the install's own override
  when its record is missing): `survey` (Phase 1's findings: the manifest's files and their oldest
  backups, or the scan when there's no manifest, a prefix shared with another install,
  the VC++ runtime), `Choices` (its answers) and `execute` (Phase 2, then the manifest
  rewrite or the "uninstalled" marker). The registry keys, VC++, EAX Unified, companion
  prefixes and closing a launcher go through an `UninstallHost`, until Stage 7 ports the
  Wine side. `core/tests/uninstall_oracle.rs` builds the script (`./build.sh`), installs
  the same game twice in the integration tests' fake world, uninstalls one copy with the
  script and the other with the engine, and compares the home folders file for file.
  Stage 6: `engine/builds.rs` is the download half of `src/cache.sh` and
  `src/verify.sh`: `lookup` (the build labels, without downloading), `ensure_dsoal` /
  `ensure_openal` (fetch when missing or out of date, `unzip -t`, the pinned SHA256 or
  GitHub's published digest, swap in only once unpacked), `dsoal_source_dir` and
  `openal_source_dll`. The network is the `Net` trait (`Curl` runs curl with the
  script's options); unpacking still shells out to `unzip`, which the script needs too.
  Installing a build with no published checksum is a callback, not a prompt.
  `core/tests/builds_oracle.rs` serves a fake GitHub through a stub curl to both sides.
  Stage 7a: `engine/wine.rs` runs things in a prefix (`Runner`:
  protontricks with the AppID for Steam, Heroic's own Wine build otherwise): `regedit`,
  waiting for wineserver, Creative's OpenAL runtime, `steam_prefix_for_appid`, Heroic's
  runner (`heroic_runner`, `heroic_runner_config`) and the exes' 32/64-bit count read
  from their PE headers. `engine/prefix.rs` is the registry patches (with the override
  read back from user.reg), their removal and the DLL copy into system32/syswow64;
  `engine/deploy.rs` is `handle_conflict` and `deploy_copy`. Checked by
  `core/tests/prefix_oracle.rs` (the protontricks stub for Steam, a fake wine for Heroic).
  Stage 7b: `engine/vcrun.rs` is `src/vcrun.sh` (genuine-DLL check, the
  package manager then Microsoft's installer, in repair mode when it's registered, the
  DLL overrides, the uninstall with its Programs and Features clean-up);
  `engine/eax_unified.rs` is EAX Unified's install and removal; `engine/host.rs` is
  `SystemHost`, the real `Host` / `UninstallHost` (the game running from `/proc`,
  wineserver, the Wine side above, a companion app's own prefix), with closing a
  launcher left to a callback. Checked by `core/tests/vcrun_oracle.rs` (a fake
  protontricks and wine that act as the Windows installers). Finding a Heroic game's
  prefix is detection, so it comes with Stage 8.
  Stage 8a: `engine/install.rs` is Phase 4 of `src/install-flow.sh`, run
  from a finished `Plan` (game and extra exe folders, prefix, architecture, engine,
  builds, speakers, alsoft.ini values, override method, VC++, EAX Unified, game
  settings, companion apps) through an `InstallHost`, with the last install's records
  carried over on a reinstall. `engine/alsoft_template.rs` is the alsoft.ini text,
  copied out of `install-flow.sh` by a script, so keep the two in step.
  `core/tests/install_oracle.rs` installs the same game in two copies of the fake world,
  one with the script and one with the engine, and compares the home folders.
  Stage 8b: `engine/detect.rs` is the detection in `src/detection.sh`
  without its questions (name matching with the `regex` crate, the ranked exe folders,
  Linux builds, extra exe folders, the audio API from the game's files, the Steam AppID,
  companion apps, a Heroic game's prefix); `engine/prepare.rs` gathers it into `Facts`
  and the `Plan` the script's defaults make. Checked by `core/tests/detect_oracle.rs`, and
  end to end by `install_oracle.rs`, which installs with a detected plan too. Every
  oracle test puts `tests/fixtures/bin` first on PATH for the Rust side as well, so the
  machine's own winetricks or Wine never runs.
  `engine/roots.rs` is the one list of Steam (native, Flatpak, Snap) and Heroic
  folders (`xdg_home` reads `XDG_*` only for the real home, so tests get the
  defaults). `engine/wine_launchers.rs` is `wine_launcher_records`,
  `launcher_exe_for_root` and the prefix step's lookup for Lutris, Bottles and
  Faugus (it runs `sqlite3` as the script does); `prepare::gather` uses it when
  Heroic doesn't know the game, and `gather_via` follows a library row's `via`
  instead (the script's `SCANNED_LAUNCHER`: a row skips every other launcher's
  lookup and matches only its own), `library::scan_wine_launchers` lists them with
  `Found::via`, and such a copy goes to the script by folder. Checked by
  `detect_oracle.rs`'s `wine_launchers_match`.
  **Every copy carries its launcher** ("Steam", "Heroic", "Lutris", "Bottles",
  "Faugus") in `Found::via` and `Entry::via`, and code branches on that name,
  never on "has a `via`". `library::launchers_of_dir` answers it for a folder with no
  row (Steam by path; Heroic only with a record; each Wine launcher by exe), as the
  script's `launchers_for_dir` does; more than one means the player is asked
  (`_pick_typed_launcher`, the GUI's `Choose`), and `launcher_of_dir` is the first,
  for callers that can't ask. `detect_oracle.rs`'s
  `the_launcher_a_row_names_decides_the_same_in_both` compares the two sides.

## The game panel (`panel/`)

`Panel` holds one game's choices, checks and gates. It starts a game without the fix on the
player's saved defaults, and an installed game on what it has (`engine/installed.rs`'s
`InstalledState`). It works on the folder holding the profile's exe (`detect::exe_folder`).
DSOAL and OpenAL Soft each have a build row (`build_choice.rs`; the lookup is kept in
`~/.local/share/eax-restore-linux/build-lists.json` for an hour, since GitHub allows 60 API
requests an hour without a login). `builds::Build` has `Numbered` (resolved to the newest at
install time) and `Exact(version)`; installs record the versions as `# DSOAL:` /
`# OpenAL Soft:` manifest comments, as the script does.

The checks before an install (`Panel::status_lines`): `Panel::blocked` is true while a fresh install should be stopped (a
FAIL line, a gate or a problem), which the GUI's game page and install page both obey; a prefix counts only with `drive_c`; the folders the install
writes to must be writable (`Facts::unwritable`, `checks::unwritable_problem`); `built_in` and a
`removed_by_patch` game off its EAX beta branch (`Facts::eax_caution`) get a WARN line and the
script's "Install anyway?". `checks::protontricks()` is empty when neither protontricks nor its
Flatpak is installed, and because a Steam prefix is found in compatdata without protontricks,
the install job first checks protontricks sees it (`checks::protontricks_problem`).
`Facts::missing_tools` (curl and unzip, winetricks for a plain-Wine runner) gives a `Tools` FAIL
line and `checks::tools_problem`'s sentence.

`panel/run.rs` runs the jobs on a worker thread: steps,
details and warnings come back over a channel (`Host::step`/`detail`/`warning`, which the
install, uninstall and `ops` call as the script prints its phase tasks and results), questions
(closing a launcher, a build with no checksum) go to the window and the answer comes back over
a second channel. Closing a launcher works as the script's `offer_close_launcher` / `wait_for_launcher_closed`
do: the question answers Yes after `panel::COUNTDOWN` (25 s) unless the player answers, and when the launcher can't be
closed for the player (a game running from it, no way to reopen it, or it didn't close in 30 s) a question with only
Skip waits, looking every second, and goes once it's closed. A step that raised a warning shows ! rather than ✓
(`RunView::warned`), so a skipped override isn't ticked off. An uninstall asks about a launcher left open only once. `comet`, Heroic's
GOG helper, doesn't count as Heroic. `manifest::recover_set_aside` merges back a
`.prev` manifest left by an install that was cut short (the script does it on exit, and `recover_set_aside` before
its next install or uninstall), before an install, uninstall or
installed-game read. A running install holds a lock on its `.prev` (`manifest::hold`; the script's `flock` in
`start_manifest`), and a locked one is left alone. A reinstall keeps the last install's `LAUNCHER:` lines it didn't replace while their value is
still there (`changes::carried_over`; the script's `carry_launcher_lines`). The run ends with a `Finish`: a title, numbered next steps
(`install::next_steps`), the settings changed with their follow-ups, and
every warning recapped. `Plan::summary` is what's shown for review before an install starts. On an installed game Apply lists the changes first and only
reinstalls for engine, builds, override, architecture, COM routing or limits, or for taking VC++
or EAX Unified out; speakers and settings change in place (`engine/ops.rs`), and so does adding VC++ or EAX Unified (`Job::Vcrun` / `Job::EaxUnified`,
`ops::add_vcrun` / `ops::add_eax_unified`, which record `VCRUN` / `VCRUN\t<appid>` /
`EAXUNIFIED` as the script's Tools do, starting a new manifest over an "uninstalled" one). An
installed game's EAX Unified row starts on what its manifest records. A DirectMusic row sits beside VC++
for every game (`engine/directmusic.rs`: winetricks' ten `dm*` parts, plus `dsound` on an OpenAL Soft install, where no DSOAL replaces it); a profile listing `directmusic`
only starts it on Install it, and a prefix with a real `dmusic.dll` shows Already there. It records nothing and
uninstall leaves it, so an installed game opens on Skip, and picking Install it reinstalls. The GUI's DirectMusic tool adds it on
its own (`Job::DirectMusic`, `directmusic::standalone_engine`), picking the parts as `src/directmusic-flow.sh` does: `dsound` comes
too unless DSOAL is already in the game or prefix.

Engine code stays prompt-free: read state, take choices, plan, apply. A game whose profile has no
EAX to restore (`Eax::none_to_restore`) gets no page.

## Run log (`runlog.rs`)

Every panel run that changes something writes `eax-restore-gui-<stamp>.log` in
`~/.local/state/eax-restore-linux/gui-logs/`, kept apart from the script's `logs/` so neither
rotates the other's out, newest 10. The header has the bug report template's system details, the
body every step, detail, warning and answer, and the prefixes' `log` points at it so Wine,
winetricks and protontricks output lands there (`Plan::log_to`). `EAX_RESTORE_NO_LOG` turns it
off; the integration world sets it. `EAX_RESTORE_PROC_ROOT` (tests only) points the launcher and
game checks at an empty folder instead of `/proc`.
