# The GUI

Moved out of CLAUDE.md so it isn't loaded into every session; CLAUDE.md says when to read it.

- **What it is:** a native Slint app. `gui-native/` draws the window (`src/`, `ui/*.slint`); `gui-backend/` (lib
  `eax_restore_gui_backend`) is everything it does besides drawing. Each is its own Cargo package with its own
  `Cargo.lock`. `gui-native/HANDOVER.md` has the history, how the interface is meant to behave and how to check a
  change; `gui-native/PARITY.md` has what differs from the old web app and what's still open.
- **The engine is shared:** `gui-backend` depends on `eax-restore-core` in `core/` by path. The GUI never
  reimplements the engine, and it never runs the Bash script. A change to engine behaviour goes in bash and Rust
  as CLAUDE.md says, and the GUI picks it up.
- **Gates:** `cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`, in
  both `gui-backend/` and `gui-native/`.
- **Words:** every string a user reads is in `gui-native/`, except what the backend returns as errors and what
  comes from `core`'s settings rows. Run the `player-text` skill and the `copy-editor` agent on all three.
- **Backend modules:** `model.rs` (a game as a card), `detail.rs` (the game page's database half), `status.rs`
  (its this-PC half: reads the checks without opening an install session), `settings.rs` (the settings rows),
  `state.rs` (plain functions over paths, where the tests are), `heroic.rs` and `icons.rs`.
- **Kept scan:** `state::Scan` holds the last library scan, and the game page and its checks
  read it so they draw at once. `list_games` replaces it; a finished run and "Check again"
  forget it. New code that changes what a scan finds without reloading the list must call
  `forget`.
- **Install flow:** `install.rs` keeps one `Session { panel, pending }` per open game, in
  `AppState.sessions`; the panel is `core`'s `panel::Panel`, which owns the choices, checks and
  gates. `review.rs` turns `Panel::review_install`/`review_apply`/
  `uninstall_view` into what the window shows and parks the reviewed jobs in `pending`;
  any change to the choices drops them. The review page is a read-only summary.
  `install::current_setup` (the open session's setup, choices kept) has no caller yet; it's kept for a review
  page that edits in place. `runner.rs` starts the `panel::run` worker
  and hands the window `RunSnapshot`s through `runner::pump`; an install's snapshot also lists the
  steps still to come (`pending`, from `install::planned_steps`, which a test in `install_oracle.rs` holds to what
  `execute` announces, so a new step goes in both) and the bar counts against them. The countdown
  question answers itself in the backend. One run at a time (`AppState.run`); closing the
  window mid-run asks first. **A change to what
  the panel does goes in `core/src/panel/` only**; the GUI never adds its own install logic.
- **Step walkthroughs:** the "Show steps" dialog plays an animation beside a rollback or Linux-build gate.
  `status.rs` (`how_to`) picks the scene and passes the branch or version from the database; `howto.rs` draws it
  as boxes and click lists, `ui/howto.slint` paints them. A scene's step numbers follow the database's
  `rollback_steps` lines; a list of another length plays without a highlight. The editor's preview has none.
- **Unverified settings** (Settings → Developer): `Prefs::unverified_settings`, which the panel ORs with `EAX_RESTORE_UNVERIFIED_SETTINGS`. Toggling it clears `CHECKS` and `SETUPS`, which were read with the old value.
- **Settings file:** `~/.config/eax-restore-linux/gui.json`.
- **AppImage folders:** the AppImage alone keeps its files under `~/.var/app/io.github.tanuki2k.eax-restore/` (`roots::use_own_dirs`, turned on in `main`), starting empty. Build any new app path with `roots::data_base` or `roots::own_dir`, never `home.join(".local/share…")`; never set `XDG_*` for it, as launchers are found through those.
  `state::update_prefs` re-reads it, changes one field and writes it back, so anything else
  that wrote to it is kept. A file it can't parse is left alone.
- **Library sources:** `library::SOURCES` (Steam, Heroic, Lutris, Bottles, Faugus) is the list; `Prefs::skipped_sources` holds what's off, so a new source starts on. `games::build_from` skips a scan for each; `Scan::library` reads the choice at every list load, and `set_source` forgets the kept scan. A game with a live install still lists, found by its manifest.
- **Cache** (`cache.rs`): lists, opens and empties what the app downloads under `~/.local/share/eax-restore-linux` (covers, build files, build lists, the app's database copy). It never touches `editor/` or the script's `game-database.v3.json`; a new cached thing goes in `cache::parts`. Clearing is refused during a run. The Files card opens the logs and settings folders.
- **Starting programs:** use `eax_restore::host_env::command`, never `Command::new`. The
  AppImage sets `PYTHONHOME`, `LD_LIBRARY_PATH` and more, which stop protontricks and would
  follow a reopened Steam into every game; a test in `core` fails on a raw `Command::new`.
- **Tools and extras:** `folder.rs` (`folder_of` picks the path and every error sentence; `open`
  spawns `xdg-open`), The Tools page (`gui-native/src/bulk_page.rs`, `ui/tools.slint`): each tool
  opens a table that runs its games one at a time through the same runner as an install. **DirectMusic** (`music.rs`) lists every game on this PC
  whose profile asks for it, with or without the fix. **VC++, EAX Unified and the sound log** (`bulk.rs`) list games
  that have the fix, built from `Panel::vcrun_job`, `eax_unified_job` and `sound_log_job_at` so the table and the setup page can't
  disagree; EAX Unified only for a profile that asks.
  Sound log and VC++ have a switch per game and one Apply; VC++ can switch off too (`Job::VcrunRemove`,
  `ops::remove_vcrun`, which also drops its manifest lines). EAX Unified and DirectMusic only add. The sound log also has a Basic/Full picker per game (`sound_log_job_at`, never flips a game already at the asked
  level, unlike the setup page's toggle, which starts at Basic) and deletes `dsoal.log` and `openal.log` (`bulk::delete_logs`, via
  `changes::remove_log_files`, after a confirm). **Update and Verify were left out on purpose**: the engine has
  neither (they were only in the mockup); Apply already reinstalls where it needs to.
- **Update builds** (`Tool::UpdateBuilds` in `bulk.rs`, and the status box on the game page): swaps only the DSOAL and OpenAL Soft DLLs of an installed game for the newest builds, with no reinstall (`Job::UpdateBuilds`, `install::update_builds`, `manifest::set_versions` rewriting just the two `# DSOAL:` / `# OpenAL Soft:` lines). "Newest" is `build_choice::newest` from the window's build lists (looked up at start) or the saved lookup; `update_wanted` compares against the recorded versions, and a game with none recorded is always offered it. The game page gets `StatusDto.update` and a button that queues the same job through `queue_update_builds` and runs it with no review. (The sound log choice in the install steps is different: it stages `Panel::sound_log_want`, shows as a "Sound log" line in `changes()` with a `Job::SoundLog`, and `SetupDto.changed` greys out Next in Change setup, and "Apply changes" on the game page, until something differs.) The script has no counterpart (it never records versions), so nothing is ported to `src/`.
- **Editor mode** (`gui-backend/src/editor/`, `editor_commands.rs`):
  `format.rs` is a port of the
  formatter in `tools/game-database.jq` and is tested byte for byte against every game file and
  against `jq` itself, so change them together. `files.rs` owns the games folder: the app's own
  copy under `~/.local/share/eax-restore-linux/editor/` (downloaded once, `baseline.json` records
  each file's hash so an edited file is never overwritten) or a clone named in `gui.json`
  (`config.rs`, beside `gui.json`, which it never touches). `store.rs` lists, previews and saves
  one file at a time; `validate.rs` uses the `jsonschema` crate. `database.rs` is a port of
  `tools/build-game-database.sh` and `built_entry` in `tools/game-database.jq`, so the app needs neither
  `jq` nor the script to rebuild; the script stays for CI and contributors, and the tests run it beside
  the port and compare the bytes, so change them together. `build.rs` compares each game file with the
  built database and writes the rebuild through `database.rs`. Commands are plain
  functions in `editor_commands.rs`. Editor mode is off by default.
- **IGDB (backend only):** `gui-backend/src/editor/igdb.rs`, the `igdb_*` commands and the IGDB slot in `artkey.rs` are kept and tested, but nothing in
  the UI uses them: it added almost nothing a finished profile lacked and needs a Twitch application per contributor. `git show 110abbf` has
  the Settings group and the Fill panel. The Fill action uses PCGamingWiki instead.
- **Fill from PCGamingWiki** (`gui-backend/src/editor/pcgw.rs`, `gui-native/src/ed_pcgw.rs`): no key. A page's wikitext is
  public (`action=parse`); the wiki refuses arbitrary Cargo queries, so the infobox and Audio box are read straight from the markup. The page
  title comes from the profile's own PCGamingWiki source link (`pageTitle`), else the game's name. It offers `released` (earliest Windows row,
  as precise as the wiki is), a `description` built from the infobox's modes, first perspective, genres and series, and the Steam and GOG
  ids; the EAX flag and notes are shown, never saved (the wiki's text is CC BY-NC-SA, so only facts are taken). The pop-up never ticks a
  description over one the profile already has (hand-written lines like Quake 4's "fourth in the Quake series" are better than the pattern).
- **Covers** (`artwork.rs`): always downloaded, never read from a launcher's saved art, so every PC matches.
  A game's cover is Steam's tall one (the fixed address, then `IStoreBrowseService/GetItems`), then GOG's, then
  SteamGridDB's, and last Steam's wide
  header. SteamGridDB is opt-in: the player's own key is in the desktop wallet via the `keyring` crate (`artkey.rs`; `gui.json` just says so, and holds it only when no wallet runs), is only passed to curl
  on stdin, and never goes to the window (the window only learns whether one is saved). It looks up by Steam id, and by
  exact name only for games with no Steam id. A header kept as the cover gets a `cover-<storeid>.wide` marker so a key
  set later can replace it; an empty answer waits a week. List mode shows Steam's own 32×32 icon
  (`art::icon_for`) beside the name, else the cover.
  Files are `<type>-<location>-<storeid>`: type `cover`, `hero`, `icon`; location `steam`, `gog`, `steamgriddb` or
  `exe` (where it came from, written once when it is the id's own store: `cover-steam-13500.jpg`); storeid
  `steam-<id>`, `gog-<id>` or a short hash of the name. Markers (`.none`, `.nosgdb`, `.wide`, `.pinned`) have no location.
  **The SteamGridDB switch only stops new SteamGridDB downloads.** It never hides a cover, icon or hero already saved.
  A game's first downloaded cover fades in when its card is first in view (`artwork::fade_progress`, kept in memory, so cached covers appear at once).
  Art shows as it is saved: a 1s timer (`refresh_art`) watches `artwork::saved()` and updates only what changed.
- **Submit** (`gui-backend/src/submit/`, `gui-native/ui/submit.slint`): the
  port of the old Python editor's submit. `gh.rs` is the GitHub CLI behind an injected `Run` (tests never reach GitHub), `send.rs` makes one
  pull request (fork, branch, game file, database entry, pull request; the entry is built with upstream's own
  `tools/game-database.jq` fetched at send time, so an app older than the project still builds what upstream's CI expects, which is why Submit still needs `jq`), `privacy.rs` is the personal-data check,
  `prepare.rs` finds the changed profiles (own copy: hash against `baseline.json`; clone: build state) and checks each, `browser.rs`
  is the fallback address. `submit_send` sends one saved profile and reports each phase; the window loops over the
  ticked ones. Rust re-checks the profile and the personal-data tick at send, and only one send runs at a time.
  The note is checked as well as the profile. `sent.rs` keeps `submitted.json` beside `gui.json` so a sent profile isn't offered
  again until edited (never in the game files: an update would mistake it for upstream's). A clone's "changed" is a hash compare with a
  fresh download of the project (`files::upstream_hashes`). `EAX_PROFILER_UPSTREAM` and `EAX_PROFILER_BASE` aim it elsewhere (use a throwaway fork to try it).
- **Update banner and Welcome** (`update.rs`, `update_flow.rs`, `welcome.rs`): a nightly's number is `EAX_GUI_BUILD`, set at
  compile time, and is compared with the `.build` file on the nightly release; a build with no number never checks. The
  Welcome dialog shows when `update::identity`'s key (`build:<n>`, else `v:<version>`) isn't the acknowledged one.
- **Add a game** (`lib_add.rs`): lists launcher games the Library doesn't (`install::launcher_games`); picking one opens
  `install::open_folder`, session key `folder:<canonical path>`.
