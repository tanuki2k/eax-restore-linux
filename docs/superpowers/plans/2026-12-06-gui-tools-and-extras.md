# GUI Tools and Extras Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Finish milestone 1's per-game extras in the GUI: sound logging on or off, an Open game folder button, an Installed view, and a Tools page that takes you to the right row for a game.

**Architecture:** Everything runs through plan 2's install session. Sound logging is one more job the panel already knows (`Job::SoundLog`), queued and started like a reviewed install. Open game folder is one Rust command. The Tools page and the Installed view are front-end only: tiles that pick a game and open its setup page at the row the tile is about.

**Tech Stack:** Tauri 2, Rust (`gui/src-tauri`, the `eax-restore` crate in `tui/`), Svelte 5, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-05-gui-design.md` (Tools, Extras on the game screen, Milestone 1). Plan 2: `docs/superpowers/plans/2026-12-06-gui-install-flow.md`.

## Global Constraints

- **Design rule:** nothing specific to a game or engine in code; the database drives it.
- **No second engine.** Behaviour comes from `eax_restore::panel`. A change to what the panel does goes in `tui/src/panel/` only, with a test there.
- **The GUI's navigation is its own.** Only choices, checks and results must match the TUI. GUI code must not use ratatui or crossterm types, because the TUI is likely to be dropped.
- **No Update or Verify buttons.** The TUI has neither (they appear only in the mockup). Changing choices and pressing Apply already reinstalls where needed. Ledger this as a ruling; do not build them.
- **Player text:** load the `player-text` skill before writing any string, run `humanizer`, then the `copy-editor` agent. Australian spelling. Error sentences from Rust count.
- **Commits:** one per task with `git commit -- <paths>`; never `data/` or `CLAUDE.md`.
- **Gates:** `cd gui && npm run check && npm test && npm run build`; `cd gui/src-tauri && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`; for `tui/` changes `cd tui && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`.
- **TDD:** every test is written first and seen failing before its code.

## Review Focus

1. A game with no launcher (a manual folder, Lutris) has no sound-logging switch at all, not a switch that fails.
2. Open game folder on a folder that has gone says so in a sentence, and never opens the wrong place.
3. A Tools tile on a PC with no installed games says there's nothing to show yet, with a way to the Library.
4. Turning sound logging on or off during another run is refused with the existing "already being installed or removed" sentence.
5. A game that is in the library twice (two stores) gets its own entry in a tile's list, named with its store.

---

### Task 1: Sound logging

**Files:**
- Modify: `tui/src/panel/mod.rs`, `gui/src-tauri/src/install.rs`, `gui/src-tauri/src/review.rs`, `gui/src-tauri/src/commands.rs`, `gui/src-tauri/src/lib.rs`
- Test: `tui/src/panel/mod.rs` (its tests), `gui/src-tauri/src/review.rs` (its tests)

**Interfaces:**
- Consumes: `Panel::sound_log_on: bool`, `Panel.facts.launcher`, `Panel.installed`, `Job::SoundLog(Option<LogLevel>)`, `Panel::start_run`.
- Produces: `Panel::sound_log_job(&self) -> Option<Job>`, which is `None` unless the game has the fix and a launcher, and otherwise turns the log on (`Full`) when it's off and off when it's on, exactly as `Button::SoundLog` does. `SetupDto.sound_log: Option<bool>` (`Some(on)` only when the job exists). `review::queue_sound_log(sessions, key) -> Result<(), String>`, which parks `Pending::Jobs(vec![job])`, and a `queue_sound_log` command. The front end follows it with `startRun`.

- [ ] **Step 1: Write the failing tests.** In `tui/src/panel/mod.rs` tests: `sound_log_job_is_none_without_a_launcher`, `sound_log_job_turns_it_on_when_off_and_off_when_on`, `sound_log_job_is_none_before_install`, built on the fixture the existing `Button::SoundLog` tests use. In `review.rs` tests: `queue_sound_log_parks_the_job` (assert `Pending::Jobs` of length 1) and `queue_sound_log_without_a_launcher_is_a_readable_error` ("{name} has no launcher settings to add the log to.").
- [ ] **Step 2: Run them.** `cd tui && cargo test --locked sound_log_job` and `cd gui/src-tauri && cargo test --locked review::`. Expected: FAIL (not defined).
- [ ] **Step 3: Implement** `Panel::sound_log_job` in `tui/src/panel/mod.rs` and make `Button::SoundLog` call it, so the two cannot differ. Add `sound_log` to `SetupDto` in `install.rs`. Add `queue_sound_log` in `review.rs`, its command in `commands.rs`, and register it in `lib.rs`.
- [ ] **Step 4: Run all gates for `tui/` and `gui/src-tauri`.** Expected: PASS, TUI tests unchanged in number apart from the new ones.
- [ ] **Step 5: Commit** `git commit -m "Add sound logging to the GUI's install session" -- tui/src gui/src-tauri/src`.

---

### Task 2: Open game folder

**Files:**
- Create: `gui/src-tauri/src/folder.rs`
- Modify: `gui/src-tauri/src/commands.rs`, `gui/src-tauri/src/lib.rs`
- Test: `gui/src-tauri/src/folder.rs`

**Interfaces:**
- Consumes: `state::entries(home, own_db)` (pub(crate)), `model::card(..).key`, `Entry.path`.
- Produces: `folder::folder_of(home: &Path, own_db: Option<&Path>, key: &str) -> Result<PathBuf, String>` (readable errors: "That game isn't in your library any more. Go back to the library and pick another." and "{name}'s folder isn't there any more."), and `open_folder(key)` command that runs `xdg-open` on it without waiting.

- [ ] **Step 1: Write the failing tests** using `testing::world()`: `folder_of_finds_the_games_folder`, `folder_of_a_vanished_folder_names_the_game`, `folder_of_an_unknown_key_is_the_library_sentence`.
- [ ] **Step 2: Run** `cargo test --locked folder::`. Expected: FAIL.
- [ ] **Step 3: Implement** `folder_of` in `folder.rs`; the command spawns `xdg-open` with the path as an argument (never through a shell) and returns an error sentence if it can't start ("Couldn't open the folder. Is xdg-open installed?").
- [ ] **Step 4: Run all gates for `gui/src-tauri`.** Expected: PASS.
- [ ] **Step 5: Commit** `git commit -m "Add the GUI's open game folder command" -- gui/src-tauri/src`.

---

### Task 3: Sound logging row and Open folder buttons

**Files:**
- Modify: `gui/src/lib/api.ts`, `gui/src/lib/strings.ts`, `gui/src/screens/InstallSetup.svelte`, `gui/src/screens/GameDetail.svelte`, `gui/src/screens/InstallRun.svelte`, `gui/src/App.svelte`

**Interfaces:**
- Consumes: Task 1 (`Setup.sound_log`, `queueSoundLog`), Task 2 (`openFolder`), plan 2's `startRun`.
- Produces: `InstallSetup` shows a "Sound logging" row only when `setup.sound_log !== null`, with one button (turn on / turn off) that calls `queueSoundLog` then `startRun` and moves to the run view; an "Open game folder" button on `GameDetail` (games on this PC) and on `InstallRun`'s Done view; both show the command's error sentence in place if it fails. `api.ts` gains `queueSoundLog(key)` and `openFolder(key)`.

- [ ] **Step 1: Write the failing check:** reference `queueSoundLog` and `openFolder` in the screens. `cd gui && npm run check`. Expected: FAIL (not exported).
- [ ] **Step 2: Implement** the wrappers, the row, the buttons and the strings. The row's wording says what the switch does ("Write DSOAL's log to the game's folder" with the buttons "Turn on" / "Turn off"), checked against `docs/script/troubleshooting.md#dsoal-logging`.
- [ ] **Step 3: Run** `npm run check && npm test && npm run build`. Expected: PASS.
- [ ] **Step 4: Commit** `git commit -m "Add sound logging and open folder to the GUI" -- gui/src`.

---

### Task 4: The Installed view and the Tools page

**Files:**
- Create: `gui/src/screens/Tools.svelte`, `gui/src/lib/tools.ts`, `gui/src/lib/tools.test.ts`
- Modify: `gui/src/components/Sidebar.svelte`, `gui/src/App.svelte`, `gui/src/screens/Library.svelte`, `gui/src/screens/InstallSetup.svelte`, `gui/src/lib/strings.ts`

**Interfaces:**
- Consumes: `listGames`, `GameCard.status`, plan 2's `InstallSetup`.
- Produces: `tools.ts` with `TOOLS: { id, title, blurb, row: string }[]` (tiles: Game settings, Speakers, VC++ runtime, EAX Unified, Music (DirectMusic), Sound logging; `row` is a `RowKind` snake_case name from plan 2 or `"game_settings"` or `"sound_log"`) and `installedGames(games: GameCard[]): GameCard[]` (status `enabled`, sorted by name, a game in two stores kept twice with `via`/`store` in its label). `Sidebar`'s `Screen` gains `"installed"` and `"tools"`. `Library` takes an optional `preset: View` prop. `InstallSetup` takes an optional `focus: string` prop and scrolls to and highlights that row.

- [ ] **Step 1: Write the failing test** `tools.test.ts`: `installedGames` keeps only enabled games and sorts them; two copies of one game both stay and the labels differ; `TOOLS` has unique ids and every `row` is a known name; an empty library gives an empty list.
- [ ] **Step 2: Run** `cd gui && npm test`. Expected: FAIL (module not found).
- [ ] **Step 3: Implement** `tools.ts`, `Tools.svelte` (tiles; choosing one lists the installed games to pick from, or the "nothing installed yet" sentence and a Library button), the sidebar entries, the `preset` prop (Installed opens the Library on the existing "patched" view), and the `focus` prop.
- [ ] **Step 4: Run** `npm run check && npm test && npm run build`. Expected: PASS.
- [ ] **Step 5: Commit** `git commit -m "Add the GUI's Installed view and Tools page" -- gui/src`.

---

### Task 5: Words, docs and the whole run

**Files:**
- Modify: `docs/gui.md`, `.claude/context/gui.md`, `docs/roadmap.md`, `gui/src/lib/strings.ts`, Rust error sentences from Tasks 1 and 2

- [ ] **Step 1: Review every new string.** Load `player-text`, run `humanizer`, then give the strings as rendered (including the Rust sentences) to the `copy-editor` agent; apply its rewrites.
- [ ] **Step 2: Update the docs.** `docs/gui.md`: what it does now (sound logging, open folder, Installed, Tools) and what's missing (Add a game, update banner, the profile editor). `.claude/context/gui.md`: `folder.rs`, `queue_sound_log`, and the rule that Update and Verify were left out on purpose.
- [ ] **Step 3: Run every gate,** including the TUI suite.
- [ ] **Step 4: Check by hand** on a scratch game: turn sound logging on, confirm the launch options change, turn it off; open the folder; walk each Tools tile with no games installed and with one.
- [ ] **Step 5: Commit** `git commit -m "Document the GUI's tools and extras" -- docs/gui.md .claude/context/gui.md docs/roadmap.md gui/src`.

---

## Self-review notes

- **Spec coverage:** Tools tile grid, Extras for this game, Installed in the sidebar and Open game folder are Tasks 1 to 4. VC++, EAX Unified, DirectMusic and speakers already live on plan 2's setup page, so the Tools tiles reuse them rather than add a second path (the spec's "same engine functions" rule).
- **Left out on purpose:** Update and Verify (not in the TUI); "Uninstall everything" tile (no engine support in the panel; plan 4 with the engine work); Add a game (needs a folder picker, so the Tauri dialog plugin and a CSP and permissions review: plan 4); the update banner and theme (milestone 3).
- **Type consistency:** `Setup.sound_log`, `queueSoundLog`, `openFolder` and `TOOLS[].row` are named the same in Tasks 1 to 4.
- **Risk:** Task 1 touches the TUI's panel; `Button::SoundLog` must call the new method so behaviour cannot drift, and all existing panel tests must pass unchanged.
