# GUI foundation and library: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Tauri 2 + Svelte desktop app in `gui/` that shows the user's game library (grid and list, real cover art, ratings, status, favourites), a read-only game page and the Settings screen, all backed by the existing Rust engine.

**Architecture:** `gui/src-tauri` is a separate Cargo package (own `Cargo.lock` and `target/`) that depends on the existing `eax-restore` library in `tui/` by path, so `cd tui && cargo ...` and the oracle tests keep working untouched. Tauri commands return serde DTOs built from `games::Entry`; the Svelte frontend only renders them and runs pure filter and sort functions.

**Tech Stack:** Tauri 2, Svelte 5, Vite, TypeScript, Vitest, `@fontsource/ibm-plex-sans` and `-mono` (bundled, so the app makes no outside requests).

**Spec:** `docs/superpowers/specs/2026-12-05-gui-design.md` (this plan covers its milestone 1 up to, not including, install, uninstall, Tools and extras, and Add a game; those are plans 2 and 3).

## Global Constraints

- Stack: Tauri 2 + Svelte, plain TypeScript, no CSS framework; design tokens are CSS variables.
- Tokens: graphite `#0F1317`, panel `#161C22`, line `#25303A`, text `#E4E9ED`, brass `#C8A24A` (primary action), signal teal `#3FB8A6` (installed). Verified blue `#6FA8FF`, unsupported red `#E0705A`. IBM Plex Sans for UI, IBM Plex Mono for logs and JSON.
- Sentence case everywhere; no all-caps labels. Australian spelling in player text ("Favourites", "colour").
- Every player-visible string lives in `gui/src/lib/strings.ts` so `player-text`, `humanizer` and the `copy-editor` agent can review them in one place.
- No per-game or per-engine code in the GUI. Game specifics come from `game-database.json`.
- The GUI calls the existing engine; it never runs the Bash script. Engine behaviour changes go in both `src/` and `tui/src/engine/` as `.claude/context/tui.md` says.
- The GUI reads and writes the TUI's preferences file (`tui/src/prefs.rs`, `~/.config/eax-restore-linux/tui.json`), so favourites and settings are shared.
- The app makes no outside requests in this plan. Cover art comes from local Steam and Heroic caches only.
- Rust gates, run in `gui/src-tauri`: `cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`. Add a test with each bug fix.
- Work lands on `dev`. Commit only the paths you changed (`git commit -- <paths>`); the user keeps their own staged `data/` work in the same index. Commit only when the user asks.
- Script and TUI must not need Node or a browser.

## Review Focus

- A library entry with no database record (a manual install, `Entry.game == None`): card shows Unknown rating, no crash; its favourite key is its folder.
- Database file missing, unreadable or empty: the window shows an explanatory empty state, not a blank screen.
- A cover file that is missing, empty, corrupt or unreadable: the card falls back to the gradient with no error shown.
- The same game found on two stores (two entries): both cards render with distinct keys; starring one follows `App::favorite_key` exactly as the TUI does.
- The TUI writes `tui.json` while the GUI is open: a GUI save must re-read the file first, change only its own field and keep fields it doesn't know.

## Decisions that differ from the mockups or spec (flag to the user)

- **No shared engine crate yet.** The spec says the engine "moves into a shared crate". `tui/` is already a library, so `gui` depends on it by path. Extraction is deferred until it is needed (YAGNI) and does not change this plan's interfaces.
- **No developer line.** The database has no `developer` field, so cards show the release year and store instead, and the list's Developer column becomes Year.
- **Status wording follows the engine's `games::Status`:** `Installed` and `Manual` are "Enabled"; `OnThisPc` is "Ready to install"; `NotOnThisPc` is "Not on this PC"; an Unsupported game that isn't installed is "Can't install".
- **The Advanced "Profile editor" switch is left out** of Settings until milestone 2 has an editor to switch on.
- **Prerequisites missing on this machine:** `npm` (Arch: `sudo pacman -S npm`) and `tauri-cli`. `webkit2gtk-4.1` is already installed.

## File structure

```
gui/
  package.json, vite.config.ts, svelte.config.js, tsconfig.json, index.html
  src/
    main.ts, App.svelte
    lib/tokens.css, strings.ts, api.ts, filter.ts, filter.test.ts
    components/Rating.svelte, StatusBadge.svelte, Cover.svelte, GameCard.svelte, Sidebar.svelte
    screens/Library.svelte, GameDetail.svelte, Settings.svelte
  src-tauri/
    Cargo.toml, tauri.conf.json, build.rs, capabilities/default.json
    src/main.rs, lib.rs, state.rs, model.rs, art.rs, commands.rs
.github/workflows/gui.yml
.claude/context/gui.md
```

---

### Task 1: Scaffold `gui/` and prove the engine links

**Files:**
- Create: `gui/package.json`, `gui/vite.config.ts`, `gui/svelte.config.js`, `gui/tsconfig.json`, `gui/index.html`, `gui/src/main.ts`, `gui/src/App.svelte`
- Create: `gui/src-tauri/Cargo.toml`, `tauri.conf.json`, `build.rs`, `capabilities/default.json`, `src/main.rs`, `src/lib.rs`
- Create: `.github/workflows/gui.yml`
- Modify: `.gitignore` (add `gui/node_modules/`, `gui/dist/`, `gui/src-tauri/target/`, `gui/src-tauri/gen/`)

**Interfaces:**
- Produces: package `eax-restore-gui` (lib name `eax_restore_gui`) with `pub fn run()`; `eax_restore` available as a path dependency (`../../tui`).

- [ ] **Step 1: Install prerequisites.** Run `sudo pacman -S npm` and `cargo install tauri-cli --locked --version "^2"`. Verify: `npm --version` prints a version and `cargo tauri --version` prints `tauri-cli 2.x`.
- [ ] **Step 2: Write the failing test** in `gui/src-tauri/src/lib.rs`: `#[test] fn the_engine_links()` calls `eax_restore::db::Database::parse(r#"{"games":[]}"#)` and asserts `.unwrap().games.is_empty()`.
- [ ] **Step 3: Run it to see it fail.** `cd gui/src-tauri && cargo test --locked` → fails to compile (unresolved crate `eax_restore`).
- [ ] **Step 4: Create the package.** `Cargo.toml` depends on `eax-restore = { path = "../../tui" }`, `tauri = "2"`, `serde`, `serde_json`, `sha2`, `anyhow`; build-dependency `tauri-build = "2"`; dev-dependency `tempfile`. Copy `[profile.dev.package."*"] opt-level = 3` from `tui/Cargo.toml` with its comment. `tauri.conf.json`: `productName` "EAX Restore", `identifier` `io.github.tanuki2k.eax-restore`, `build.frontendDist` `../dist`, `devUrl` `http://localhost:1420`, `beforeDevCommand` `npm run dev`, `beforeBuildCommand` `npm run build`, and `app.security.assetProtocol` enabled with scope `$HOME/.steam/**`, `$HOME/.local/share/Steam/**`, `$HOME/.config/heroic/**`. `package.json` scripts: `dev`, `build`, `test` (`vitest run`), `check` (`svelte-check`); dependencies as in Tech Stack. `App.svelte` renders the text "EAX Restore". Run `cargo generate-lockfile` and `npm install`.
- [ ] **Step 5: Run the test to see it pass.** `cd gui/src-tauri && cargo test --locked` → `the_engine_links ... ok`.
- [ ] **Step 6: Open the window.** `cd gui && cargo tauri dev` shows a window titled "EAX Restore" with the text. Close it.
- [ ] **Step 7: Add `.github/workflows/gui.yml`.** Triggers on `gui/**`, `tui/**` and itself. Ubuntu job: `apt-get install libwebkit2gtk-4.1-dev libsoup-3.0-dev librsvg2-dev libayatana-appindicator3-dev`, Rust stable with clippy and rustfmt, Node LTS; then the Rust gates in `gui/src-tauri` and, in `gui`, `npm ci && npm run check && npm test && npm run build`.
- [ ] **Step 8: Commit** `gui/`, `.gitignore`, the workflow: `git commit -m "Scaffold the GUI" -- gui .gitignore .github/workflows/gui.yml`.

### Task 2: Library data model

**Files:**
- Create: `gui/src-tauri/src/model.rs`
- Modify: `gui/src-tauri/src/lib.rs` (`mod model;`)

**Interfaces:**
- Consumes: `eax_restore::games::{Entry, Status}`, `eax_restore::filters::entry_compat`, `eax_restore::db::Compat`, `eax_restore::app::App::favorite_key(&Entry) -> Option<String>`, `eax_restore::library::StoreKind::key`.
- Produces:
  - `#[derive(Serialize, PartialEq, Debug)] #[serde(rename_all = "lowercase")] pub enum Rating { Verified, Playable, Unsupported, Unknown }`
  - `#[serde(rename_all = "snake_case")] pub enum StatusKind { Enabled, Ready, NotOnPc, CantInstall }`
  - `pub struct GameCard { pub key: String, pub favourite_key: Option<String>, pub name: String, pub year: String, pub store: Option<String>, pub via: Option<String>, pub rating: Rating, pub status: StatusKind, pub favourite: bool, pub art: Option<String> }`
  - `pub fn card(e: &Entry, favourites: &BTreeSet<String>, art: Option<PathBuf>) -> GameCard`

- [ ] **Step 1: Write failing tests** in `model.rs`, building entries with `Entry::database_only(Database::parse(..).games[0].clone())` and setting `status`/`store` by hand:
  - `installed_and_manual_are_enabled`: `Status::Installed` and `Status::Manual` → `StatusKind::Enabled`.
  - `on_this_pc_is_ready`: `OnThisPc` → `Ready`; `NotOnThisPc` → `NotOnPc`.
  - `an_unsupported_game_that_is_not_installed_cannot_install`: rating `unsupported` + `OnThisPc` → `CantInstall`; the same game `Installed` → `Enabled`.
  - `a_manual_game_with_no_record_is_unknown`: `game: None` → `Rating::Unknown`, `year == ""`, `favourite_key` equals the folder per `App::favorite_key`.
  - `the_same_game_on_two_stores_has_two_keys`: two entries, `store` Steam and GOG → `card.key` differs, `favourite_key` equals what the TUI computes.
  - `favourite_follows_the_prefs_set`: key in the set → `favourite == true`.
  - `year_is_the_first_four_characters_of_released`.
- [ ] **Step 2: Run to see failure.** `cargo test --locked model::` → compile errors.
- [ ] **Step 3: Implement** `card`. `key` is `format!("{}|{}", e.game.id or the folder, store key or "")`; `year` from `Game.released`; rating from `entry_compat`.
- [ ] **Step 4: Run to see pass.** `cargo test --locked model::` → all pass.
- [ ] **Step 5: Commit** `git commit -m "Library card model" -- gui/src-tauri/src/model.rs gui/src-tauri/src/lib.rs`.

### Task 3: Cover art lookup

**Files:**
- Create: `gui/src-tauri/src/art.rs`
- Modify: `gui/src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `eax_restore::games::Entry`, `eax_restore::db::Game` (`stores.steam.id`).
- Produces: `pub fn cover_for(e: &Entry, home: &Path) -> Option<PathBuf>`; `fn steam_cover(home: &Path, app_id: u64) -> Option<PathBuf>`; `fn heroic_cover(home: &Path, game_folder: &Path) -> Option<PathBuf>`.

Rules from the spec (verified on the user's machine): Steam art is `<steam root>/appcache/librarycache/<appid>/library_600x900.jpg`, with `<steam root>` one of `~/.steam/steam` or `~/.local/share/Steam`; if that file is absent, search inside `<appid>/` one level down. Heroic keeps `~/.config/heroic/sideload_apps/library.json`; each game has `folder_name` (its folder) and `art_cover` (a URL); the cached image is `~/.config/heroic/images-cache/<sha256 hex of art_cover>`. Store-library Heroic games (GOG, Epic) are not covered in this plan.

- [ ] **Step 1: Write failing tests** with `tempfile`:
  - `steam_art_is_found_by_app_id`: file at `.steam/steam/appcache/librarycache/123/library_600x900.jpg`.
  - `steam_art_one_folder_down_is_found`.
  - `heroic_art_is_found_by_hashing_the_url`: `library.json` with `folder_name` and `art_cover`, cache file named `hex(sha256(art_cover))`.
  - `a_missing_file_gives_none`, `an_empty_file_gives_none`, `an_unparseable_library_json_gives_none`.
- [ ] **Step 2: Run to see failure.**
- [ ] **Step 3: Implement.** Treat a zero-length file as absent. Never return an error; every failure is `None`.
- [ ] **Step 4: Run to see pass.**
- [ ] **Step 5: Commit** `git commit -m "Find cover art in the Steam and Heroic caches" -- gui/src-tauri/src/art.rs gui/src-tauri/src/lib.rs`.

### Task 4: App state and commands

**Files:**
- Create: `gui/src-tauri/src/state.rs`, `gui/src-tauri/src/commands.rs`
- Modify: `gui/src-tauri/src/lib.rs` (register commands in `run()`)

**Interfaces:**
- Consumes: `model::card`, `art::cover_for`, `eax_restore::{fetch::ensure_database, db::Database, games::build, library::installed_games_file, prefs::Prefs}`.
- Produces (Tauri commands):
  - `list_games() -> Result<LibraryDto, String>` where `LibraryDto { games: Vec<GameCard> }`; the error string is player-readable (see Review Focus).
  - `set_favourite(favourite_key: String, on: bool) -> Result<(), String>`: re-reads `Prefs::load()`, changes only `favorites`, calls `save()`.
  - `get_prefs() -> PrefsDto` and `save_prefs(patch: PrefsPatch) -> Result<(), String>`; the patch carries only the fields the user changed and is applied to a freshly loaded `Prefs`.
  - `AppState { home: PathBuf, database: Option<PathBuf> }` built from `$HOME`, honouring `EAX_RESTORE_GAME_DATABASE_FILE`.

- [ ] **Step 1: Write failing tests** against plain functions the commands call (`library(home, db_path, prefs_path)`, `toggle_favourite(prefs_path, key, on)`, `apply_patch(prefs_path, patch)`):
  - `a_missing_database_gives_a_readable_error`.
  - `an_empty_database_gives_an_empty_list`.
  - `a_favourite_added_by_the_tui_in_between_is_kept`: write `tui.json` with `favorites: ["a"]`, toggle `"b"` on, assert both present.
  - `unknown_fields_in_tui_json_survive_a_save` (write an extra key, save, read the file as JSON, key still there).
  - `a_patch_changes_only_the_named_field`.
- [ ] **Step 2: Run to see failure.**
- [ ] **Step 3: Implement.** `Prefs` has `#[serde(default)]` but no catch-all; to keep unknown keys, round-trip through `serde_json::Value`: load the file as a `Value`, set the one key, write atomically the way `Prefs::save_to` does (temp file then rename).
- [ ] **Step 4: Run to see pass.** Then `cd gui && cargo tauri dev`, and from the devtools console run `await window.__TAURI__.core.invoke('list_games')` and see a list.
- [ ] **Step 5: Commit** the new files: `git commit -m "Library and preferences commands" -- gui/src-tauri/src`.

### Task 5: Frontend foundation

**Files:**
- Create: `gui/src/lib/tokens.css`, `strings.ts`, `api.ts`; `gui/src/components/Rating.svelte`, `StatusBadge.svelte`, `Cover.svelte`, `Sidebar.svelte`
- Modify: `gui/src/App.svelte`, `gui/src/main.ts` (import tokens and the two `@fontsource` packages)

**Interfaces:**
- Produces: `api.ts` types `Rating = 'verified'|'playable'|'unsupported'|'unknown'`, `StatusKind = 'enabled'|'ready'|'not_on_pc'|'cant_install'`, `GameCard` (same fields as the Rust struct, camelCase not used: keep snake_case keys as serialised), and `listGames(): Promise<{games: GameCard[]}>`, `setFavourite(key: string, on: boolean)`, `getPrefs()`, `savePrefs(patch)`. Components: `<Rating rating={Rating}/>`, `<StatusBadge status={StatusKind}/>`, `<Cover art={string|null} name={string}/>`, `<Sidebar active={'library'|'settings'} on:navigate/>`.
- Visuals follow the Library mockups in the scratchpad's `v3_library_off.png` look: one rating component used everywhere, rating icons and colours from the spec; Cover uses `convertFileSrc(art)` and, with no art, a gradient chosen by hashing the name, with the game's name printed on it only in that case.

- [ ] **Step 1: Write failing component-free tests** in `gui/src/lib/api.test.ts`: `statusLabel('enabled') === 'Enabled'`, `'ready' → 'Ready to install'`, `'not_on_pc' → 'Not on this PC'`, `'cant_install' → "Can't install"`, and `ratingLabel` for all four. Labels come from `strings.ts`.
- [ ] **Step 2: Run to see failure.** `cd gui && npm test` → fails (module missing).
- [ ] **Step 3: Implement** `strings.ts`, `api.ts`, tokens and components. Sidebar has Library and Settings only; Installed and Tools come in plans 2 and 3, since an entry with nothing behind it is not allowed. Keyboard focus rings visible; `prefers-reduced-motion` respected.
- [ ] **Step 4: Run to see pass.** `npm test`, `npm run check`.
- [ ] **Step 5: Commit** `git commit -m "GUI design tokens, components and API wrappers" -- gui/src`.

### Task 6: Library screen

**Files:**
- Create: `gui/src/lib/filter.ts`, `filter.test.ts`, `gui/src/components/GameCard.svelte`, `gui/src/screens/Library.svelte`
- Modify: `gui/src/App.svelte`

**Interfaces:**
- Produces in `filter.ts`: `type View = 'all'|'mine'|'patched'|'favourites'`; `type SortKey = 'name'|'rating'|'store'|'status'|'year'`; `applyFilters(games: GameCard[], f: {view: View; query: string; ratings: Rating[]; stores: string[]}): GameCard[]`; `sortGames(games: GameCard[], key: SortKey, desc: boolean): GameCard[]`. `mine` = status `enabled|ready`; `patched` = `enabled`.

- [ ] **Step 1: Write failing tests** in `filter.test.ts`: each view; `query` matches words in any order and ignores case; rating and store groups OR within a group and AND across; empty groups mean no filter; `sortGames` by rating orders Verified, Playable, Unknown, Unsupported (same order as `filters::rating_rank`), is stable, and reverses with `desc`; sort by name ignores case.
- [ ] **Step 2: Run to see failure.**
- [ ] **Step 3: Implement** `filter.ts`, then `GameCard.svelte` (cover, star button on the cover, name, `year · store`, rating line, status badge; the title on the cover only for the gradient fallback), then `Library.svelte`: search box, view chips with counts, rating and store dropdowns, grid and list toggle (the list adds Year, Store, Rating, Status columns), sort by column heading in list view, empty state when `games` is empty and an error state when `listGames` rejects. Star toggles call `setFavourite(favourite_key, on)` and update locally. The chosen layout and view persist through `savePrefs` (view only; layout kept in `localStorage`).
- [ ] **Step 4: Run to see pass.** `npm test`, `npm run check`; then `cargo tauri dev` and confirm, with the user's real library: cards render with art, star a game in the GUI and see it starred in `eax-restore --list`, and the reverse.
- [ ] **Step 5: Commit** `git commit -m "Library screen with grid, list, filters and favourites" -- gui/src`.

### Task 7: Game page (read-only)

**Files:**
- Create: `gui/src-tauri/src/detail.rs`, `gui/src/screens/GameDetail.svelte`
- Modify: `gui/src-tauri/src/commands.rs`, `lib.rs`, `gui/src/lib/api.ts`, `gui/src/App.svelte`

**Interfaces:**
- Produces: command `get_game(key: String) -> Result<GameDetail, String>` with `GameDetail { name, description, released, notes, eax_api: Option<String>, eax_versions: Vec<String>, rating: Rating, problem: String, stores: Vec<StoreInfo>, status: StatusKind, folder: Option<String> }` and `StoreInfo { store: String, id: String, compatibility: Rating, store_details: String, patches: String, rollback: bool, delisted: bool }`. Content mirrors what `tui/src/profile.rs::database_lines` shows; read that function for the exact fields.

- [ ] **Step 1: Write failing tests** in `detail.rs`: a database game with two stores gives two `StoreInfo` rows with their own ratings; `problem` is the store's text when it has one, else the game's (`Game::problem(store)`); a game with no record gives a `GameDetail` with the folder and empty description.
- [ ] **Step 2: Run to see failure.**
- [ ] **Step 3: Implement** `detail.rs` and the command. Screen: hero with cover, rating and status; description and notes; EAX api and versions; one block per store; a Back to library button. No install buttons yet.
- [ ] **Step 4: Run to see pass.** Rust tests, `npm run check`; open a game in the running app and compare it with `eax-restore --profile "<name>"`.
- [ ] **Step 5: Commit** `git commit -m "Read-only game page" -- gui`.

### Task 8: Settings screen

**Files:**
- Create: `gui/src/screens/Settings.svelte`
- Modify: `gui/src-tauri/src/commands.rs` (build options command), `gui/src/lib/api.ts`, `gui/src/App.svelte`

**Interfaces:**
- Produces: `build_options(component: "dsoal"|"openal") -> Vec<BuildOptDto>` wrapping `eax_restore::build_choice::options(comp, info, also)`, with `BuildOptDto { key: String, label: String }`; the screen groups: Library (start with: All games, My library, Patched, Favourites), Builds (DSOAL, OpenAL Soft, each "Latest" or a numbered build with "currently X" when known), Installs (DLL override, Speakers, VC++ runtime). Option wording is copied from `tui/src/prefs_screen.rs`.

- [ ] **Step 1: Write failing tests**: Rust `build_options_start_with_latest`; TS `settingsPatch` helper builds a patch containing only the changed field.
- [ ] **Step 2: Run to see failure.**
- [ ] **Step 3: Implement.** Build info loads with `build_choice::spawn(home)`; until it arrives, show only the saved choice. Each control saves immediately through `save_prefs`; "Reset to defaults" asks first.
- [ ] **Step 4: Run to see pass; then** change a setting in the GUI and confirm the TUI (`F2`) shows the same value, and the reverse.
- [ ] **Step 5: Commit** `git commit -m "Settings screen" -- gui`.

### Task 9: Text review, docs and context

**Files:**
- Modify: `README.md`, `docs/Home.md`, `CLAUDE.md` (add the GUI row to the "Read these" table and the Commands list)
- Create: `docs/gui.md`, `.claude/context/gui.md`

- [ ] **Step 1: Review every string.** Load the `player-text` skill, run `humanizer` over `gui/src/lib/strings.ts`, then give the strings as rendered to the `copy-editor` agent; apply its rewrites.
- [ ] **Step 2: Write `.claude/context/gui.md`.** Layout, how to run (`cd gui && cargo tauri dev`), the gates, the dependency on `tui/` by path, and the rule that engine changes go in bash and Rust.
- [ ] **Step 3: Write `docs/gui.md` and the README section.** What the GUI is, that it is a preview in this milestone, how to run it, and what's not in it yet (install, Tools, editor).
- [ ] **Step 4: Run all gates.** `cd gui/src-tauri && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`; `cd gui && npm run check && npm test && npm run build`; `cd tui && cargo test --locked` still passes.
- [ ] **Step 5: Commit** the docs: `git commit -m "Document the GUI" -- README.md docs CLAUDE.md .claude/context/gui.md`.

---

## Self-review notes

- **Spec coverage (this plan's slice):** Library grid and list, status, rating, favourites, filters, sort, cover art (Task 3, 6); game page (7); Settings (8); tokens and fonts (5); shared prefs (4). Left to later plans: install flow, Tools and extras, Add a game, mode switch, editor (milestones 2 and 3), packaging.
- **Next plans:** Plan 2 (install, change and uninstall; the engine's `execute` needs a progress channel, study `tui/src/panel/run.rs` first). Plan 3 (Tools, per-game extras, Add a game, AppImage on the nightly release).
- **Type consistency:** `GameCard` fields are the same in `model.rs` and `api.ts`; `StatusKind` snake_case values are used identically by `statusLabel`.
