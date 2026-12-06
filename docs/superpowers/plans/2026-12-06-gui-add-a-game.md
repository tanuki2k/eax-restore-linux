# GUI Add a Game Implementation Plan

> **Deferred to milestone 3 (2026-12-06).** Manually added games moved to a later milestone, so this plan is kept for then and isn't the next job. Check it against the code before running it.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let a player pick any game folder, one the libraries don't list, and install the EAX fix into it from the GUI.

**Architecture:** The panel already opens a folder as a game the database doesn't know (`Panel::open_with(name, dir, None, ...)`). A new session key, `folder:<path>`, holds that panel beside the library games' sessions, so the whole setup, review, run and uninstall flow from plan 2 works on it unchanged. The window adds an "Add a game" button to the Library, a screen with a Browse button and a path box, and the Tauri dialog plugin for the folder picker.

**Tech Stack:** Tauri 2 with `tauri-plugin-dialog`, Rust (`gui/src-tauri`, the `eax-restore` crate in `tui/`), Svelte 5.

**Spec:** `docs/superpowers/specs/2026-12-05-gui-design.md` (Milestone 1: "Add a game that isn't in the list (pick its folder)"). Plans 2 and 3 in the same folder.

## Global Constraints

- **Design rule:** nothing specific to a game or engine in code. An unlisted game is just `game: None`.
- **No second engine.** Behaviour comes from `eax_restore::panel`. A change to what the panel does goes in `tui/src/panel/` only, with a test there.
- **GUI code uses no ratatui or crossterm types.**
- **No "Uninstall everything" tool.** Neither the script nor the TUI has one (it appears only in the mockup, like Update and Verify). Ledger this as a ruling; do not build it.
- **Player text:** load the `player-text` skill before writing any string, run `humanizer`, then the `copy-editor` agent. Australian spelling. Rust error sentences count.
- **Commits:** one per task with `git commit -- <paths>`; never `data/` or `CLAUDE.md`.
- **Gates:** `cd gui && npm run check && npm test && npm run build`; `cd gui/src-tauri && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`; for `tui/` changes `cd tui && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`.
- **TDD:** every test is written first and seen failing before its code.
- **A new dependency** (`tauri-plugin-dialog`) is added once, with its capability, and `Cargo.lock` is committed with it.

## Review Focus

1. A path that doesn't exist, is a file, or is empty gives a sentence naming what's wrong, not a blank page or a stack trace.
2. A folder that is one of the libraries' games (already listed) opens that game's own page instead of a second, unlisted copy.
3. A folder the player cancelled out of the picker with leaves the screen as it was.
4. Two folders with the same name get two separate sessions (the key is the full path).
5. After an install into an added folder, the game shows in the Library as installed (the engine records the folder), and a later Uninstall works from its page.

---

### Task 1: Open a folder as a game

**Files:**
- Modify: `gui/src-tauri/src/install.rs`, `gui/src-tauri/src/commands.rs`, `gui/src-tauri/src/lib.rs`
- Test: `gui/src-tauri/src/install.rs` (its tests)

**Interfaces:**
- Consumes: `Panel::open_with`, `state::entries`, `model::card(..).key`, `with_session`, `setup(key, &mut Panel) -> SetupDto`.
- Produces: `install::open_folder(home, own_db, prefs, builds, sessions, path: &str) -> Result<OpenedFolder, String>` where `OpenedFolder` is `Listed { key: String }` (the folder belongs to a game the libraries list: the window opens that game's page) or `Unlisted(SetupDto)` (the session key is `folder:<canonical path>`). A `open_folder_game(path)` command wraps it. Errors: "Choose the game's folder first.", "That folder isn't there.", "That's a file, not a folder."

- [ ] **Step 1: Write the failing tests** using `testing::world()`: `a_folder_nobody_lists_opens_as_a_game_of_its_own` (a temp folder with `tests/fixtures/pe32.exe` copied in; assert `Unlisted`, `dto.name` is the folder's name, `dto.key` starts `folder:`), `a_listed_games_folder_opens_that_game` (the world's game folder returns `Listed` with its card key), `an_empty_path_is_a_sentence`, `a_missing_path_is_a_sentence`, `a_file_is_a_sentence`, `two_folders_with_one_name_get_two_sessions`.
- [ ] **Step 2: Run** `cd gui/src-tauri && cargo test --locked install::`. Expected: FAIL (not defined).
- [ ] **Step 3: Implement** `open_folder` in `install.rs`, name from the folder as `games::folder_name` does (make that function `pub` in `tui/src/games.rs` if it isn't), and the command in `commands.rs`, registered in `lib.rs`.
- [ ] **Step 4: Run all gates for `gui/src-tauri`** (and `tui/` if `games.rs` changed). Expected: PASS.
- [ ] **Step 5: Commit** `git commit -m "Open a folder as a game in the GUI's install session" -- gui/src-tauri/src tui/src`.

---

### Task 2: The Add a game screen

**Files:**
- Create: `gui/src/screens/AddGame.svelte`
- Modify: `gui/src-tauri/Cargo.toml`, `gui/src-tauri/Cargo.lock`, `gui/src-tauri/src/lib.rs`, `gui/src-tauri/capabilities/default.json`, `gui/package.json`, `gui/package-lock.json`, `gui/src/lib/api.ts`, `gui/src/lib/strings.ts`, `gui/src/screens/Library.svelte`, `gui/src/screens/InstallSetup.svelte`, `gui/src/App.svelte`

**Interfaces:**
- Consumes: Task 1's `open_folder_game`, plan 2's `InstallSetup` and its session key (`Setup.key`).
- Produces: an "Add a game" button in the Library header; `AddGame` with a path box, a Browse button (the dialog plugin's folder picker, `directory: true`) and a Continue button that calls `openFolderGame(path)`: a `Listed` result goes to that game's page, an `Unlisted` result to `InstallSetup`, which takes its game from the `Setup` it gets (`name`, `key`) so it needs no library card. `GameCard`-shaped data for an unlisted game is built in the window from `Setup` (name, key, no art).

- [ ] **Step 1: Write the failing check:** reference `AddGame` in `App.svelte`. `cd gui && npm run check`. Expected: FAIL (module not found).
- [ ] **Step 2: Add the plugin:** `cargo add tauri-plugin-dialog` in `gui/src-tauri`, `npm install @tauri-apps/plugin-dialog` in `gui`, register `.plugin(tauri_plugin_dialog::init())` in `lib.rs`, and allow `dialog:allow-open` in `capabilities/default.json`.
- [ ] **Step 3: Implement** the screen, the strings, the Library button and the App wiring. Cancelling the picker changes nothing.
- [ ] **Step 4: Run** `npm run check && npm test && npm run build` and the `gui/src-tauri` gates. Expected: PASS.
- [ ] **Step 5: Commit** `git commit -m "Add a game by its folder in the GUI" -- gui/src gui/src-tauri/src gui/src-tauri/Cargo.toml gui/src-tauri/Cargo.lock gui/src-tauri/capabilities gui/package.json gui/package-lock.json`.

---

### Task 3: Words, docs and the whole run

**Files:**
- Modify: `docs/gui.md`, `.claude/context/gui.md`, `docs/roadmap.md`, `gui/src/lib/strings.ts`, Rust error sentences from Task 1

- [ ] **Step 1: Review every new string.** Load `player-text`, run `humanizer`, then give the strings as rendered (including the Rust sentences) to the `copy-editor` agent; apply its rewrites.
- [ ] **Step 2: Update the docs.** `docs/gui.md`: Add a game now works; still missing are the update banner and the profile editor. `.claude/context/gui.md`: the `folder:<path>` session key and the dialog plugin; note that Uninstall everything was left out on purpose.
- [ ] **Step 3: Run every gate,** including the TUI suite.
- [ ] **Step 4: Check by hand** with a scratch folder holding `tests/fixtures/pe32.exe`: add it, review, install, confirm it shows in the Library, uninstall it.
- [ ] **Step 5: Commit** `git commit -m "Document the GUI's Add a game" -- docs/gui.md .claude/context/gui.md docs/roadmap.md gui/src`.

---

## Self-review notes

- **Spec coverage:** "Add a game that isn't in the list (pick its folder)" is Tasks 1 and 2. The picker needs the dialog plugin, which is why it's called out as a dependency.
- **Left out on purpose:** an Uninstall everything tool (not in the script or TUI); the self-update banner and theme (milestone 3); the profile editor (milestones 2 and 3).
- **Type consistency:** `OpenedFolder`, `open_folder_game` and `openFolderGame` are named the same in Tasks 1 and 2.
- **Risk:** the plugin adds a dependency, so `cargo` and `npm` need network on first build. If the `GameCard`-less setup path turns out to need more of `InstallSetup` than its `Setup` provides, rule on the smallest change (a synthetic card) and ledger it.
