# The GUI

Moved out of CLAUDE.md so it isn't loaded into every session; CLAUDE.md says when to read it.

- **What it is:** a Tauri 2 window (`gui/`) with a Svelte 5 front end. A grid or list library of games.
- **Layout:** `gui/src-tauri/` is the Rust side (its own Cargo package and `Cargo.lock`,
  not part of a workspace, so `core/` builds and tests on its own).
  `gui/src/` is the Svelte side: `lib/` (strings, api, filter, tokens), `components/`,
  `screens/`.
- **The backend crate:** `gui-backend/` (repo root, lib `eax_restore_gui_backend`) holds every Rust
  module below except `commands.rs`, `lib.rs` and `webview.rs`, which stay in `gui/src-tauri` with the
  Tauri commands and the web view setup. Anything the window does besides drawing goes there, so a second
  front end can use it. `gui-native/` is that second front end, in Slint (`gui-native/PARITY.md` lists
  what is rebuilt and what differs). Their gates are the same three Rust ones as `core/`, run in each
  directory; the repo's tests that find the repo from a crate's folder use `CARGO_MANIFEST_DIR/..`.
- **The engine is shared:** `gui/src-tauri` depends on the `eax-restore-core` crate in
  `core/` by path. The GUI never reimplements the engine, and it never runs the Bash
  script. A change to engine behaviour goes in bash and Rust as CLAUDE.md says, and the
  GUI picks it up.
- **Rust side:** `model.rs` (a game as a card), `artwork.rs` (a game's cover: Steam's and
  Heroic's own art on this PC, then one downloaded by Steam or GOG id with `curl` into
  `~/.local/share/eax-restore-linux/covers`; the downloader is passed in so tests never use the network;
  the Library and the Profile Editor share its one `needs_cover` decision), `heroic.rs` (Heroic's library
  entries, cached art and icons, found by install folder), `icons.rs` (the small icons beside a name), `detail.rs` (the game page's database half, for this copy's store only; file places and setting
  filtering are `core`'s `describe.rs`), `status.rs` (its this-PC half: builds a `Panel`, reads the
  checks and drops it, so looking at a game opens no install session; `lib/gamePage.ts` turns both into
  the status box), `settings.rs`
  (the settings rows, served from `core`'s `prefs_fields`), `state.rs` (plain
  functions over paths, where the tests are), `commands.rs` (thin wrappers the window calls).
- **Kept scan:** `state::Scan` holds the last library scan, and the game page and its checks
  read it so they draw at once. `list_games` replaces it; a finished run and "Check again"
  forget it. New code that changes what a scan finds without reloading the list must call
  `forget`.
- **The game page** (`screens/GameDetail.svelte`, logic in `lib/gamePage.ts`; mockup `game-page-v12`): one page for looking and choosing. A header card (`components/GameHero.svelte`, also the first card of the Editor's form view, fed there by `lib/editorCard.ts` from the profile being edited and through the same `facts()`; the poster, the facts in the script's order), the status bar with its "N checks passed" link, tabs (Overview, Restore EAX, Game settings, Optional, Sources, Checks, Files) and a "Your install" card on the right that lists each choice the button will use and opens its tab. **It opens the install session when it loads** (a game on this PC that isn't unsupported, and not a `folder:` key), read-only until the player presses Restore EAX and confirms on the Review screen; `App.leave()` closes it on the way out, but not when going on to review or run. The Restore EAX tab draws `Setup.sections` as Selects, the two settings tabs draw `Setup.settings` as switches (`SettingList`'s `live`), and a Tools tile lands here on the right tab (`tabOfRow`, then scroll and mark `data-row`). The facts, the EAX qualifier (`eaxNote`: unsupported, then rollback, then built in), the check link and the rail rows are all in `gamePage.ts` with tests. `InstallSetup` is left only for a folder added by hand, which has no game page. The Checks tab starts with a ✓ row for each file a retail copy (no store id) was found by: `status::identified` lists the profile's `marker_files` that are in the folder (`library::markers_found`, the same test the match uses), else its exe name. The game page is a `Dialog` with `animate`, closed by an X; `App` holds the open game in a `{@const}` so it stays whole while the close animation plays. Review, Uninstall and the run screen opened from it (`popup: true` on the view) render inside the same pop-up; Back on each, the run summary included, returns to the game page in the pop-up. Tools' Remove and a hand-added folder keep the full-page screens.
- **Install flow:** `install.rs` keeps one `Session { panel, pending }` per open game, in
  `AppState.sessions`; the panel is `core`'s `panel::Panel`, which owns the choices, checks and
  gates. `review.rs` turns `Panel::review_install`/`review_apply`/
  `uninstall_view` into what the window shows and parks the reviewed jobs in `pending`;
  any change to the choices drops them. The review page is a read-only summary. `screens/InstallReviewEditable.svelte`
  is an unused version that edits in place: it draws `components/SetupRows.svelte` (shared with `InstallSetup`)
  from `get_setup` (`install::current_setup`, which keeps the choices made) and asks for the review again
  after each change. Kept for later; a summary-first mock-up with per-line Edit buttons was also drawn. `runner.rs` starts the `panel::run` worker
  and sends the window a `RunSnapshot` (`run-update` event) every 100 ms; an install's snapshot also lists the
  steps still to come (`pending`, from `install::planned_steps`, which a test in `install_oracle.rs` holds to what
  `execute` announces, so a new step goes in both) and the bar counts against them. The countdown
  question answers itself in the backend. One run at a time (`AppState.run`); closing the
  window mid-run is blocked and the window is told (`close-blocked`). **A change to what
  the panel does goes in `core/src/panel/` only**; the GUI never adds its own install logic.
  The frontend side is `lib/run.ts` and `screens/Install*.svelte`, `Uninstall.svelte`.
- **Settings file:** `~/.config/eax-restore-linux/gui.json` (an old `tui.json` is moved to it the first time).
  `state::update_prefs` re-reads it, changes one field and writes it back, so anything else
  that wrote to it is kept. A file it can't parse is left alone.
- **Library sources:** `library::SOURCES` (Steam, Heroic, Lutris, Bottles, Faugus) is the list; `Prefs::skipped_sources` holds what's off, so a new source starts on. `games::build_from` skips a scan for each; `Scan::library` reads the choice at every list load, and `set_source` forgets the kept scan. A game with a live install still lists, found by its manifest. The Settings page is a section list beside the selected section (`screens/Settings.svelte`: Library, Installs, Appearance, Cache, Advanced), which becomes a row of buttons under 700px. Reset stays in the header.
- **Cache** (`cache.rs`, `components/CacheSettings.svelte`): lists, opens and empties what the app downloads under `~/.local/share/eax-restore-linux` (covers, build files, build lists, the app's database copy). It never touches `editor/` or the script's `game-database.v3.json`; a new cached thing goes in `cache::parts`. Clearing is refused during a run. Advanced's Files card opens the logs and settings folders through `open_place`.
- **Shared components** (`gui/src/components/ui/`): build a screen from these, don't hand-write the markup or CSS again. Lists: `ToolSplit` (main content plus side cards, also the install screens' two columns with `stack`), `ListToolbar` (search, filter, refresh), `PinnedBar` (filter bar plus column headers as one sticky block, so nothing measures another's height), `ListHead` with `SortButton`, `RowList` (`as="div"` for rows that aren't `li`), `ToolFooter`. Controls: `IconButton`, `ViewToggle`, `SearchBox`, `TextLink`, `BottomBar`. Layout: `Card` (any boxed block), `Tile` (a Tools tile), `Section` (a titled settings block). Messages: `Banner` (full-width or `inline` strip, by tone), `Dialog` (every modal; Escape closes it when `onclose` is given; `animate` fades and lifts it, off unless asked), `TypedConfirm` (the three-step type-the-name delete), `Notice`. A list's column grid is `--cols` on an ancestor, so a page can change it with its own media or container query. Page padding is 24px above and 28px beside; `ListToolbar` cancels it with negative margins so it doesn't slide up when scrolling starts.
- **Words:** every string a player reads is in `gui/src/lib/strings.ts`, except what the
  Rust side returns as errors and what comes from `core`'s settings rows. Run the
  `player-text` skill and the `copy-editor` agent on all three.
- **Run:** `cd gui && cargo tauri dev` (needs `cargo install tauri-cli --version '^2'`
  and Node). The database is fetched on start, `EAX_RESTORE_GAME_DATABASE_FILE`
  names a file instead.
- **Gates, as `.github/workflows/gui.yml` runs them** (frontend first, because the Rust build
  embeds `gui/dist`): `cd gui && npm ci && npm run check && npm test && npm run build`, then
  `cd gui/src-tauri && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings
  && cargo test --locked`.
- **Starting programs:** use `eax_restore::host_env::command`, never `Command::new`. The
  AppImage sets `PYTHONHOME`, `LD_LIBRARY_PATH` and more, which stop protontricks and would
  follow a reopened Steam into every game; a test in `core` fails on a raw `Command::new`.
- **Nvidia:** `webview.rs` sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` at startup when `/proc/driver/nvidia/version` exists, unless the
  player set it: with Nvidia's driver the DMABUF renderer made the grid and posters flicker (AppImage, 2026-12-09).
- **Pins:** `svelte-check` crashes on TypeScript 7, so `typescript` stays on `^5`.
- **Tools and extras:** `folder.rs` (`folder_of` picks the path and every error sentence; `open`
  spawns `xdg-open`), `review::queue_sound_log` (parks `Panel::sound_log_job()`, so the job is the panel's own). The Tools page (`screens/Tools.svelte`,
  `lib/tools.ts`): each tile (`Tool.table`) opens a table that runs its games one at a time
  (`queue_*`, then `start_run`, with `guard.sending` locking navigation); `components/BulkTable.svelte` is the shared table and
  each tool gives it its strings, a survey and a queue. **DirectMusic** (`music.rs`, `DirectMusic.svelte`) lists every game on this PC
  whose profile asks for it, with or without the fix. **VC++, EAX Unified and the sound log** (`bulk.rs`, `ToolTable.svelte`) list games
  that have the fix, built from `Panel::vcrun_job`, `eax_unified_job` and `sound_log_job_at` so the table and the setup page can't
  disagree; EAX Unified only for a profile that asks.
  Every table is a list of rows with a status pill. Sound log and VC++ have a switch per game and one Apply (`BulkText.apply`); VC++ can
  switch off too (`Job::VcrunRemove`, `ops::remove_vcrun`, which also drops its manifest lines). `keep` marks an add-only tool (EAX Unified,
  DirectMusic): no switch, but a button (`BulkText.addOne`) on a game that lacks it and one in the bar for all of them. `BulkTable` still has the older tick-box table
  (no `apply`), which no tool uses now. The sound log also has a Basic/Full picker per game (`sound_log_job_at`, never flips a game already at the asked
  level, unlike the setup page's toggle, which starts at Basic) and deletes `dsoal.log` and `openal.log` (`bulk::delete_logs`, via
  `changes::remove_log_files`, after an inline confirm). **Update and Verify were left out on purpose**: the engine has
  neither (they were only in the mockup); Apply already reinstalls where it needs to.
- **Update builds** (`Tool::UpdateBuilds` in `bulk.rs`, `updateBuildsTable`, and the status box on the game page): swaps only the DSOAL and OpenAL Soft DLLs of an installed game for the newest builds, with no reinstall (`Job::UpdateBuilds`, `install::update_builds`, `manifest::set_versions` rewriting just the two `# DSOAL:` / `# OpenAL Soft:` lines). "Newest" is `build_choice::newest` from the window's build lists (`App` calls `load_builds` at start) or the saved lookup; `update_wanted` compares against the recorded versions, and a game with none recorded is always offered it. The game page gets `StatusDto.update` and a button that queues the same job through `queue_update_builds` and runs it with no review. (The game page's sound log switch is different: it stages `Panel::sound_log_want`, shows as a "Sound log" line in `changes()` with a `Job::SoundLog`, and `SetupDto.changed` greys out Change settings until something differs.) The script has no counterpart (it never records versions), so nothing is ported to `src/`.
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
  functions in `editor_commands.rs` that `commands.rs` wraps. Editor mode is off by default.
- **IGDB (backend only):** `gui-backend/src/editor/igdb.rs`, the `igdb_*` commands and the IGDB slot in `artkey.rs` are kept and tested, but nothing in
  the UI uses them: it added almost nothing a finished profile lacked and needs a Twitch application per contributor. `git show 110abbf` has
  the Settings group and the Fill panel. The Fill action uses PCGamingWiki instead.
- **Fill from PCGamingWiki** (`gui-backend/src/editor/pcgw.rs`, `components/form/PcgwFill.svelte`, `lib/form/pcgw.ts`): no key. A page's wikitext is
  public (`action=parse`); the wiki refuses arbitrary Cargo queries, so the infobox and Audio box are read straight from the markup. The page
  title comes from the profile's own PCGamingWiki source link (`pageTitle`), else the game's name. It offers `released` (earliest Windows row,
  as precise as the wiki is), a `description` built from the infobox's modes, first perspective, genres and series, and the Steam and GOG
  ids; the EAX flag and notes are shown, never saved (the wiki's text is CC BY-NC-SA, so only facts are taken). The pop-up never ticks a
  description over one the profile already has (hand-written lines like Quake 4's "fourth in the Quake series" are better than the pattern).
- **Editor forms** (`src/components/form/`, `src/lib/form/`): the logic is pure
  TypeScript with tests — `layout.ts` (which tab and section holds each field; its test walks
  `data/schema.json`, so a new schema field fails until it's placed), `paths.ts` (a path is an array
  of keys, never a dotted string; `prune` drops empty values except inside a setting's `changes`;
  `parseProblem` turns a validator line into a path), `settings.ts` (change rows and their grouping,
  move, rename, the Verified rule), `schema.ts` (which control a schema node gets), `marks.ts` and
  `unsaved.ts` (what differs from the saved file), `visible.ts`, `highlight.ts` (JSON colours). The
  Svelte files are layout over those: `Form` holds the six tabs and one `*Tab` component each.
  - A field with a value, an unsaved change or a problem is never hidden or folded (`keeps`).
  - Every field carries a `data-path` so a problem can find it.
  - Game settings stays mounted once opened, so half-typed rows survive switching tabs.
  - The profile page (`screens/EditorGame.svelte`) is two columns that scroll on their own: the form, and `SidePanel`
    beside it, which shows the Library's page for the profile (`GameHero`, the known issue and the About card, from
    `lib/editorCard.ts` so the labels come from the Library's own `facts()`) or the file as it will be written. The panel
    can be hidden; the view and the hidden state are kept in `localStorage` (`editor-side-view`, `editor-side-hidden`).
    At 1000px of page width or less it's one column, picked from an Edit | Preview | File bar. The preview is the form's
    object, so the JSON view has no panel.
  - The page and the form column are size containers (`@container page`; the nearest wins, so the form's rules follow its
    column). Draw dialogs outside them (`onask`), or they're boxed in instead of covering the window.
  - `form.css` classes are global (`.two`, `.plain`, `.addlink`…): a new wrapper class under the form must not reuse
    them, or its layout silently changes (`.two` sets `align-items: start`).
  `lib/guard.svelte.ts` tells `App` there are unwritten changes.
- **Text, tags and filters:** sizes are tokens in `tokens.css` (`--fs-tiny` 11.5, `--fs-small` 12.5, `--fs-code` mono 12.5,
  `--fs-medium` 13, `--fs-head` 14, `--fs-section` 15, `--fs-dialog` 16, `--fs-title` 20, `--fs-name` 22, `--fs-hero` 26); don't write a raw
  px size, and `.mute` / `.error` colours are global. A small tag is `ui/Badge` (tones mute, blue, warn, red, teal, brass), never a hand-made
  span. The Library page and the Editor's preview share `AboutCard` and `KnownIssue`, so change them there. A list page's filter row is
  `ui/FilterBar`: pills left, a Filters button (its panel holds the dropdowns, each in a `ui/FilterField`) and the view switch right,
  always one row; Sort lives in the panel in grid view only, since list headers sort. Under a 1100px window the sidebar is a 68px icon
  rail (`--rail-w` on `.shell`), so a page is never under about 890px wide.
- **Icons:** every icon is a path in `lib/icons.ts`, drawn by `ui/Icon` (24px grid, 1.7 stroke, `currentColor`). Don't paste an `<svg>`;
  add the path there. `Tabs`, `form/SubTabs` and `Segmented` take an optional `icon` per tab, and an active tab's icon turns brass.
- **Shared UI parts** (`src/components/ui/`, tokens in `src/lib/tokens.css`): `Button`, `Pill`, `Chip`, `Toggle`, `Segmented`,
  `Tabs`, `Stepper`, `PageHeader` (62px by default via `--head-h`), `ScrollPage`, `Card`, `Row`, `Field`. **Every screen is a `ScrollPage`**: the header (and a footer) sit outside the scrolling part, so the scrollbar runs between them, and `main` itself never scrolls. Sticky things inside (a filter bar, a tab bar) pin at `top: 0` of that part, not under the header; `ScrollPage` publishes its visible height as `--scroll-h` for a sticky panel that needs it (the form's side file panel). The file panel's bottom dock is `EditorGame`'s footer slot, so `EditorGame` owns the dock choice and the file text and passes them down to `Form`. The
  mockup CSS in `~/Pictures/scratchpad/` is the spec. A screen uses these; it doesn't define its own
  buttons, cards or header bars. In Editor mode the Editor page is `screens/EditorHome.svelte`: the Library's `GameCard`s
  (its optional `tags` snippet replaces the star and install status) over `EditorRow`s, with the helpers in
  `lib/editor.ts` (`editorChips`, `filterEditorRows`, `sortEditorRows`, `editorTags`) and the kept state in
  `ed` (`lib/editorList.svelte.ts`). `EditorRow.art` follows the Library's cover order through `art::cover_for_ids` (Steam's real art, a kept cover, Steam's stand-in), and `editor_commands::fetch_covers` downloads the missing ones. `lib/coverCheck.ts` runs each screen's check once per run, the same for both.
  A profile's page has a Back button, and the unsaved and problems counts sit beside Save.
- **Covers** (`artwork.rs`): a game's
  cover is Heroic's poster, then Steam's tall cover, then GOG's, then SteamGridDB's, and last Steam's wide
  header. SteamGridDB is opt-in: the player's own key is in the desktop wallet via the `keyring` crate (`artkey.rs`; `gui.json` just says so, and holds it only when no wallet runs), is only passed to curl
  on stdin, and never goes to the window (`get_art_key` returns a bool). It looks up by Steam id, and by
  exact name only for games with no Steam id. A header kept as the cover gets a `<stem>.wide` marker so a key
  set later can replace it; an empty answer waits a week. A tall store-id cover under 600px wide (`is_low_res`) gets one more
  lookup with a key, asking only for the 600+ sizes, and is replaced only by a bigger grid that `looks_alike` the old cover (grey-level correlation at 32×48, `ALIKE` 0.45,
  top `COMPARED` grids by votes; the top vote is often fan art); `<stem>.sharp` marks the try for a
  week, and a pinned or Heroic cover is never touched. List mode shows Steam's own 32×32 icon
  (`art::icon_for`) beside the name, else the cover.
- **Themes** (`lib/themes.ts` is the data, `lib/themes.css` one `:root[data-theme]` block per theme, `lib/theme.ts` the
  rules, `lib/theme.svelte.ts` the state, `components/ThemeSettings.svelte` the picker): a theme is a value for each token
  in `tokens.css`, which is the default (Brass, no attribute). The choice is in `localStorage` and `index.html` applies it
  before the first paint. A screen uses only tokens: no hex colours in components (tints come from `color-mix` off the
  tokens, e.g. `--brass-bg`). `themes.test.ts` checks `themes.css` against `themes.ts` and text contrast; change both together.
- **Update banner** (`update.rs`, `components/UpdateBanner.svelte`): compares `EAX_GUI_BUILD`, set at compile time by the
  nightly build, with `eax-restore-linux-gui-x86_64.build` on the nightly release. A build with no number never checks, so
  one built from source stays quiet. The page address is fixed in Rust.
- **Welcome dialog** (`components/WelcomeDialog.svelte`, `lib/welcome.ts`, `lib/notes.ts`, `update::identity`): shows when the build's key isn't the one in `localStorage`
  (`eax-welcome-seen`), so on first launch and after every update. The key comes from `app_identity`: `build:<n>` for a numbered
  nightly, else `v:<version>` (Tauri's version, so bump `tauri.conf.json` for a release). Only a version can name notes: a Vite glob
  bundles `.github/release-notes/gui-v<version>.md` (`vite.config.ts` lets the dev server read outside `gui/`), and no file means no
  Changelog card. `notes.ts` draws paragraphs, bullets, bold and GitHub links only; never use `{@html}` for notes.
- **Submit** (`gui-backend/src/submit/`, `screens/Submit.svelte`, `components/submit/`, `lib/submit.ts`): the
  port of the old Python editor's submit. `gh.rs` is the GitHub CLI behind an injected `Run` (tests never reach GitHub), `send.rs` makes one
  pull request (fork, branch, game file, database entry, pull request; the entry is built with upstream's own
  `tools/game-database.jq` fetched at send time, so an app older than the project still builds what upstream's CI expects, which is why Submit still needs `jq`), `privacy.rs` is the personal-data check,
  `prepare.rs` finds the changed profiles (own copy: hash against `baseline.json`; clone: build state) and checks each, `browser.rs`
  is the fallback address. `submit_send` sends one saved profile and emits `submit-update` per phase; the window loops over the
  ticked ones. Rust re-checks the profile and the personal-data tick at send, and only one send runs at a time.
  The note is checked as well as the profile. `sent.rs` keeps `submitted.json` beside `gui.json` so a sent profile isn't offered
  again until edited (never in the game files: an update would mistake it for upstream's). A clone's "changed" is a hash compare with a
  fresh download of the project (`files::upstream_hashes`). `EAX_PROFILER_UPSTREAM` and `EAX_PROFILER_BASE` aim it elsewhere (use a throwaway fork to try it).
- **Not built yet:** in milestone 3 AI and Manage installs. Add a game is built: `components/AddToLibrary.svelte`,
  a popup over the Library with two choices. Launcher games the Library doesn't list come from
  `install::launcher_games` (`library::hand_added`, icons read out of each `.exe` by `art::exe_icon`);
  both choices end in `install::open_folder`, session key `folder:<canonical path>` (`open_install`
  reopens one). The panel's own no-prefix gate stops a folder without a Wine prefix.
  There is no Uninstall everything tool: the script doesn't have one.
