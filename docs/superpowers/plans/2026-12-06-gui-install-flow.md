# GUI Install, Change and Uninstall Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** From the GUI, install the EAX fix into a game, change an installed game's choices, and uninstall it, with the same choices, checks and results as the terminal app.

**Architecture:** The TUI's `panel::Panel` already holds every row, tick, check, `plan()`, `changes()` and the uninstall survey, and `panel::run` already runs the work on a worker thread. The GUI does not reimplement any of it. Task 1 makes the few private pieces public in `tui/` (no behaviour change, the TUI's tests guard it). The GUI keeps one `Panel` per open game in `AppState`, turns it into plain data for the window, and forwards the worker's progress to the window as events.

**Tech Stack:** Rust (Tauri 2 commands and events, the `eax-restore` crate by path), Svelte 5, TypeScript, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-05-gui-design.md` (Install flow, Game detail). Plan 1 (`2026-12-06-gui-foundation-and-library.md`) is done: library, game page, settings.

## Global Constraints

- **Design rule:** nothing specific to a game or engine in the GUI's code. What a game needs comes from the database through the engine.
- **Navigation is the GUI's own:** only the choices, the checks and the results match the terminal app. Screens, order, Change links and what happens on Back follow the design doc, not the TUI's page, focus order or keys.
- **The TUI is likely to be dropped** (the user's roadmap decision, 2026-12-06). Everything the GUI calls must be free of terminal-library types (`ratatui`, `crossterm`, key events), so removing the TUI later is deleting files, not rewriting the GUI. New public methods take and return plain data.
- **No second engine:** the GUI calls `eax_restore::panel` and `eax_restore::engine`. It never runs the Bash script and never copies a rule the engine already has.
- **Bash and Rust stay in step:** Task 1 is a visibility and extraction change with no change in behaviour, so no `src/*.sh` change. If any task changes behaviour, it goes in both (`.claude/context/tui.md`).
- **Player text:** load the `player-text` skill before writing a string, run the `copy-editor` agent on every new string, Australian spelling. Words that come from the engine (row titles, option help, steps, next steps) are shown as the engine gives them. The TUI's wording rules for preflight lines (badge, short label) don't apply in the window, which shows them as a checklist.
- **Commits:** one commit per task on `dev`, `git commit -- <paths>` with only this task's paths. Never stage `data/` or `CLAUDE.md`. Nothing is pushed.
- **Gates:** `cd tui && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked` (run `./build.sh` first, the oracle tests need `dist/`); `cd gui/src-tauri && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`; `cd gui && npm run check && npm test && npm run build`.
- **TDD:** every behaviour has a test that failed first. The run itself needs Wine, so the end-to-end check is manual (Task 9), and everything around it is tested with plain data.

## Review Focus

1. **A launcher is running** (Steam or Heroic) when the install needs to change its launch options: the worker asks a yes/no question, sometimes with a 25-second countdown, sometimes waits for the player to close the launcher. The window must show it, let the player answer, and treat a timed-out countdown as Yes.
2. **The window is closed mid-install.** An install half-done must not be cut off silently. The window asks first and the run is allowed to finish if the player says no.
3. **A game that can't be set up yet:** no Wine prefix (`Gate::NoPrefix`), a Linux build (`Gate::LinuxBuild`), or a build an update took EAX out of (`Gate::NotRolledBack`). The page says why and offers "Check again", with no Install button.
4. **Two pages for one game, or the player leaves a page and returns** while a run is going: only one run at a time, and a returning player sees the run, not a fresh page.
5. **The game folder is gone** (drive unmounted, game uninstalled between the library scan and Install): a readable error, no panic, no half-open session.

---

## File structure

- Modify `tui/src/panel/mod.rs`, `tui/src/panel/run.rs`, `tui/src/prefs_screen.rs`, `tui/src/lib.rs`; create `tui/src/prefs_fields.rs`: the public pieces (Task 1).
- Create `gui/src-tauri/src/install.rs`: the session store, setup and review data (Tasks 2, 3).
- Create `gui/src-tauri/src/runner.rs`: starting a run, snapshots, answers, the close guard (Task 4).
- Modify `gui/src-tauri/src/state.rs` (`AppState` gains `sessions` and `run`), `commands.rs`, `lib.rs`.
- Create `gui/src/lib/run.ts` (+ test): progress from a snapshot (Task 5).
- Modify `gui/src/lib/api.ts`, `strings.ts`.
- Create `gui/src/screens/InstallSetup.svelte`, `InstallReview.svelte`, `InstallRun.svelte`, `Uninstall.svelte`, `gui/src/components/QuestionDialog.svelte`.
- Modify `gui/src/screens/GameDetail.svelte`, `Library.svelte`, `gui/src/App.svelte`.
- Create `docs/gui.md` updates and `.claude/context/gui.md` updates (Task 9).

---

### Task 1: Make the panel drivable without keys

**Files:**
- Modify: `tui/src/panel/mod.rs`, `tui/src/panel/run.rs`
- Test: the `tests` module in `tui/src/panel/mod.rs` (use its `steam_game`, `key`, `pick` helpers)

**Interfaces:**
- Produces (all `pub` on `Panel` unless noted):
  - `struct Review { pub title: &'static str, pub heading: String, pub lines: Vec<(String, String)>, pub caution: bool, pub jobs: Vec<Job> }` and `Panel::review_install(&self) -> Review`, `Panel::review_apply(&self) -> Review`. These are the bodies of `Button::Install` and `Button::Apply`, moved out; `button()` calls them and builds `Screen::Confirm` from the result.
  - `Panel::uninstall_view(&self) -> Option<UninstallView>`: the body of `open_uninstall` that builds the survey (`None` when nothing is found). `open_uninstall` calls it.
  - `UninstallView::job(&self) -> Job`: the `Choices` building now inside `Button::Confirm`'s `Screen::Uninstall` arm. The arm calls it.
  - `Panel::start_run(&self, jobs: Vec<Job>) -> run::RunView`: the `run::start(...)` call now in `Panel::start`, which uses it.
  - `run::Msg` and `RunView::poll` become `pub` (they are `pub(super)` now).
  - `Panel::untested(&self) -> bool`.
  - `prefs_screen::{Field, FIELDS}` and their `title`, `options`, `get`, `set` move to a new `tui/src/prefs_fields.rs` with no terminal types (`prefs_screen.rs` imports them back, so the TUI is unchanged), and the GUI's `settings.rs` imports from there. Test: the existing `prefs_screen` tests keep passing.
  - `Panel::set_row(&mut self, kind: RowKind, index: usize) -> bool` and `Panel::set_ticked(&mut self, title: &str, on: bool) -> bool`: what choosing an option or pressing a game setting's tick does today, including whatever other rows the engine changes in response (the DSOAL build row hiding while the engine is OpenAL Soft). They return `false` for an index or title that isn't there. Test: `set_row_does_what_picking_it_with_keys_does` (use the existing `pick` helper for the keyed result and compare `plan()`), `set_row_ignores_an_index_that_isnt_there`.

- [ ] **Step 1: Write the failing tests** in `panel/mod.rs`'s tests: `review_install_gives_what_the_install_button_shows` (open the panel on `steam_game`, press the Install button the way existing tests do, read the `Screen::Confirm` lines and jobs, and assert `review_install()` returns equal `lines` and one `Job::Install`); `review_apply_matches_the_apply_button`; `uninstall_view_is_none_for_a_game_with_nothing_installed`; `start_run_is_what_start_uses` is covered by the existing run tests, so add no test for it.
- [ ] **Step 2: Run to see failure.** `cd tui && cargo test --locked review_install` → does not compile (`review_install` missing).
- [ ] **Step 3: Extract.** Move the bodies as described above. No logic changes: `button()`, `open_uninstall`, `start` and the Confirm arm call the new functions. Make `Msg` and `poll` public.
- [ ] **Step 4: Run to see pass.** The whole TUI suite, including the existing panel and oracle tests, must still pass: `./build.sh && cd tui && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`.
- [ ] **Step 5: Commit** `git commit -m "Let a front end drive the panel without key presses" -- tui/src gui/src-tauri/src/settings.rs`.

---

### Task 2: An install session and its setup data

**Files:**
- Create: `gui/src-tauri/src/install.rs`
- Modify: `gui/src-tauri/src/state.rs` (`AppState.sessions: Mutex<HashMap<String, Panel>>`), `commands.rs`, `lib.rs`

**Interfaces:**
- Consumes: Task 1; plan 1's `state::entries(home, own_db)`, `model::card(..).key`, `AppState.builds` (fed to `Panel::set_build_info`).
- Produces:
  - `SetupDto { key: String, name: String, installed: bool, gate: Option<String>, problem: Option<String>, verdict: String, checks: Vec<CheckDto>, sections: Vec<SectionDto>, settings: Vec<SettingRowDto> }`
  - `CheckDto { level: "ok"|"warn"|"fail"|"unknown", label: String, value: String }` (from `Panel::status_lines`)
  - `SectionDto { title: String, rows: Vec<RowDto> }`, `RowDto { kind: String, title: String, options: Vec<OptionDto>, chosen: usize, original: usize, detected: bool }` (from `Panel::sections`; `kind` is the `RowKind` name in snake_case)
  - `SettingRowDto { title: String, category: "audio"|"optional", reason: String, follow_up: String, ticked: bool, tickable: bool }` (from `Panel::fixes`, `ticked`, `Panel::tickable`)
  - `fn open_install(home: &Path, own_db: Option<&Path>, sessions: &Sessions, key: &str) -> Result<SetupDto, String>` (builds the entry, opens a `Panel` on its folder and game, stores it under `key`, returns the setup), `fn set_choice(sessions, key, kind: &str, index: usize) -> Result<SetupDto, String>`, `fn set_tick(sessions, key, title: &str, on: bool) -> Result<SetupDto, String>`, `fn close_install(sessions, key)`, `fn check_again(sessions, key) -> Result<SetupDto, String>` (`Panel::reload`).
  - Commands: `open_install`, `set_choice`, `set_tick`, `check_again`, `close_install`.

- [ ] **Step 1: Write failing tests** in `install.rs` over a temp home built like the panel tests' `steam_game`, with a database file naming that game: `opening_gives_the_rows_in_the_scripts_order`; `a_game_with_no_prefix_has_a_gate_and_no_choices_to_install`; `setting_a_choice_changes_the_plan` (`set_choice(.., "speakers", 1)` returns `chosen == 1` for that row and the stored panel's `plan().speakers` differs from the default); `an_unknown_row_or_index_is_an_error_not_a_panic`; `ticking_a_game_setting_returns_it_ticked`; `a_vanished_folder_is_a_readable_error`; `opening_twice_replaces_the_session` (Review Focus 4, 5).
- [ ] **Step 2: Run to see failure.** `cd gui/src-tauri && cargo test --locked install::`.
- [ ] **Step 3: Implement.** Row changes set `Row::chosen` through `Panel::sections` (a `&mut` accessor if none exists, added in Task 1's files if needed). A build row's `keys` are what the frontend sends back, so `set_choice` takes the index. Errors are sentences a player can read.
- [ ] **Step 4: Run to see pass,** then the GUI Rust gates.
- [ ] **Step 5: Commit** `git commit -m "Add the GUI's install session and setup data" -- gui/src-tauri/src`.

---

### Task 3: Review before changing anything

**Files:**
- Modify: `gui/src-tauri/src/install.rs`, `commands.rs`, `lib.rs`

**Interfaces:**
- Consumes: Task 1 (`review_install`, `review_apply`, `uninstall_view`, `UninstallView::job`), Task 2 sessions.
- Produces:
  - `ReviewDto { title: String, heading: String, lines: Vec<LineDto { label, value }>, caution: bool, nothing_to_do: bool }`; the jobs stay in the session (`Job` isn't sent to the window).
  - `UninstallDto { files: Vec<String>, settings: Vec<String>, launcher: Vec<String>, put_back_settings: bool, keep_override: bool, turn_off_sound_log: bool, remove_vcrun: bool }` (from the survey).
  - Commands: `review_install(key)`, `review_apply(key)`, `review_uninstall(key)`, `set_uninstall_option(key, option: "put_back_settings"|"keep_override"|"turn_off_sound_log"|"remove_vcrun", on: bool)`.

- [ ] **Step 1: Write failing tests:** `review_install_lists_the_plan_summary` (a line "Folder" is there); `a_caution_is_flagged` (a game whose profile has `eax_caution`, as the existing `eax_caution` tests build one); `apply_with_no_changes_has_nothing_to_do`; `apply_after_a_choice_change_lists_it_and_a_reinstall`; `uninstall_review_for_a_game_with_no_manifest_is_a_readable_error`; `uninstall_options_are_kept_in_the_session`.
- [ ] **Step 2: Run to see failure.**
- [ ] **Step 3: Implement.** The pending jobs and the `UninstallView` are held on a `Pending` value in the session beside the `Panel`, replaced by each review and cleared on `close_install`.
- [ ] **Step 4: Run to see pass.**
- [ ] **Step 5: Commit** `git commit -m "Add the install, change and uninstall reviews" -- gui/src-tauri/src`.

---

### Task 4: Run the work and report it

**Files:**
- Create: `gui/src-tauri/src/runner.rs`
- Modify: `gui/src-tauri/src/state.rs` (`AppState.run: Mutex<Option<ActiveRun>>`), `commands.rs`, `lib.rs`

**Interfaces:**
- Consumes: Task 1 (`start_run`, `RunView`, `Msg`, `Answer`), Task 3 pending jobs.
- Produces:
  - `RunSnapshot { steps: Vec<StepDto { title: String, details: Vec<String>, warned: bool }>, notes: Vec<String>, question: Option<QuestionDto { text: String, ask: String, countdown_secs: Option<u64>, waiting: bool }>, result: Option<ResultDto { ok: bool, title: String, next: Vec<String>, settings: Vec<SettingNoteDto { title, follow_up }>, lines: Vec<String>, log: Option<String> }> }`
  - `fn snapshot(steps: &[(String, Vec<String>)], warned: &BTreeSet<usize>, notes: &[String], question: Option<&Question>, result: Option<&Finish>) -> RunSnapshot` (plain data in, plain data out, so it is testable without a worker).
  - Commands: `start_run(key) -> Result<(), String>` (refuses a second run: "Something is already being installed or removed."), `answer_question(answer: "yes"|"no"|"timed_out")`, `run_snapshot() -> Option<RunSnapshot>` (so a returning page can pick the run up).
  - Event `run-update` carrying a `RunSnapshot`, emitted by a forwarding thread that polls the `RunView` every 100 ms until `result` is set. A window close request while a run is active is prevented, and the window gets event `close-blocked` (Review Focus 2).

- [ ] **Step 1: Write failing tests:** `a_step_that_warned_is_marked`; `details_go_under_their_step`; `a_countdown_question_carries_its_seconds`; `a_waiting_question_has_no_countdown`; `the_result_carries_next_steps_and_setting_follow_ups`; `a_second_run_is_refused` (with `ActiveRun` set by hand); `a_finished_run_can_be_followed_by_another`.
- [ ] **Step 2: Run to see failure.**
- [ ] **Step 3: Implement.** The forwarding thread owns the `RunView`; it calls `poll`, builds a snapshot and emits it. The pending question is kept so `answer_question` can answer it (`RunView::answer`). After `result` is set it emits once more, clears `ActiveRun` and marks the library stale (`library-stale` event) so the window reloads the games.
- [ ] **Step 4: Run to see pass.**
- [ ] **Step 5: Commit** `git commit -m "Run installs and report their progress to the window" -- gui/src-tauri/src`.

---

### Task 5: Progress on the frontend

**Files:**
- Create: `gui/src/lib/run.ts`, `gui/src/lib/run.test.ts`
- Modify: `gui/src/lib/api.ts`, `gui/src/lib/strings.ts`

**Interfaces:**
- Consumes: Task 2 to 4 commands and the `run-update` event.
- Produces: TypeScript types matching the DTOs above (`Setup`, `Review`, `UninstallReview`, `RunSnapshot`); wrappers `openInstall`, `setChoice`, `setTick`, `checkAgain`, `closeInstall`, `reviewInstall`, `reviewApply`, `reviewUninstall`, `setUninstallOption`, `startRun`, `answerQuestion`, `runSnapshot`, and `onRunUpdate(cb)` (wraps `listen("run-update")` and returns the unlisten function); in `run.ts`: `stepStates(s: RunSnapshot): ("done"|"running"|"warned")[]` and `progress(s: RunSnapshot): number` (0 to 1, from steps finished; 1 once `result` is set).

- [ ] **Step 1: Write failing tests** in `run.test.ts`: `the_last_step_is_running_until_there_is_a_result`; `a_warned_step_is_not_ticked_done`; `progress_is_one_when_finished_and_never_goes_down` (call with growing snapshots).
- [ ] **Step 2: Run to see failure.** `cd gui && npm test`.
- [ ] **Step 3: Implement** `run.ts` and the wrappers.
- [ ] **Step 4: Run to see pass,** `npm run check`.
- [ ] **Step 5: Commit** `git commit -m "Add the GUI's install progress helpers" -- gui/src`.

---

### Task 6: Choose and review

**Files:**
- Create: `gui/src/screens/InstallSetup.svelte`, `gui/src/screens/InstallReview.svelte`
- Modify: `gui/src/screens/GameDetail.svelte` (Install or Change button by status; Uninstall for an installed game), `gui/src/App.svelte`, `gui/src/lib/strings.ts`

**Interfaces:**
- Consumes: Task 5 wrappers.
- Produces: screen flow `GameDetail → InstallSetup → InstallReview → InstallRun`. `InstallSetup` shows the checks as a "Before you start" list, the sections as rows (each a dropdown with its help line, "detected" marked), and the game's settings as ticks; a gate shows its reason with Check again and no Install button. `InstallReview` shows the `ReviewDto` lines with a Change link per line that goes back to `InstallSetup` focused on that row, the caution above the lines when `caution`, and Install (or Apply changes) / Back.

- [ ] **Step 1: Write the failing check.** There is no logic to unit test beyond what Tasks 2 and 3 cover; the failing check is `npm run check` after adding the new `Screen` values to `App.svelte` and the screens not existing.
- [ ] **Step 2: Run to see failure.**
- [ ] **Step 3: Implement** the two screens and the buttons. A row's dropdown calls `setChoice` and replaces the whole setup with the answer (the engine can change other rows in response). Closing either screen calls `closeInstall`.
- [ ] **Step 4: Run to see pass;** open the GUI on a test game and compare rows and review lines with the TUI's page for the same game.
- [ ] **Step 5: Commit** `git commit -m "Add the install setup and review screens" -- gui/src`.

---

### Task 7: Watch the install, answer its questions, finish

**Files:**
- Create: `gui/src/screens/InstallRun.svelte`, `gui/src/components/QuestionDialog.svelte`
- Modify: `gui/src/App.svelte`, `Library.svelte` (reload on `library-stale`), `gui/src/lib/strings.ts`

**Interfaces:**
- Consumes: Task 5 (`onRunUpdate`, `stepStates`, `progress`, `answerQuestion`, `runSnapshot`).
- Produces: `InstallRun` with a progress bar, the step list (running, done, warned) with each step's details, the notes, the question dialog (Yes and No; a countdown shows its seconds and answers `timed_out` at zero; a waiting question shows only Skip), and, once `result` is there, the Done view: the title, the numbered next steps, the game-settings follow-ups, the log path, and Back to library, Open game folder and Uninstall. On start the screen asks `runSnapshot()` first, so a returning player sees the run (Review Focus 4). A `close-blocked` event shows a short notice that an install is running.

- [ ] **Step 1: Write the failing check:** `npm run check` with `InstallRun` imported in `App.svelte`.
- [ ] **Step 2: Run to see failure.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run to see pass.** Manual: install into a scratch game folder (Task 9 steps).
- [ ] **Step 5: Commit** `git commit -m "Add the install progress and finish screens" -- gui/src`.

---

### Task 8: Uninstall

**Files:**
- Create: `gui/src/screens/Uninstall.svelte`
- Modify: `gui/src/screens/GameDetail.svelte`, `gui/src/App.svelte`, `gui/src/lib/strings.ts`

**Interfaces:**
- Consumes: Task 3 (`reviewUninstall`, `setUninstallOption`), Task 4 run commands, `InstallRun` for progress.
- Produces: an `Uninstall` screen listing the files, the settings to put back and the launcher lines, four toggles from `UninstallDto` (the TUI's wording for each, taken from `tui/src/panel/view.rs`), and Uninstall / Back. Uninstall goes to `InstallRun`.

- [ ] **Step 1: Write the failing check** (`npm run check` with the screen referenced).
- [ ] **Step 2: Run to see failure.**
- [ ] **Step 3: Implement.** A game with nothing to uninstall shows the readable error from Task 3 on the page, not a blank screen.
- [ ] **Step 4: Run to see pass.**
- [ ] **Step 5: Commit** `git commit -m "Add the uninstall screen" -- gui/src`.

---

### Task 9: Words, docs and the whole run

**Files:**
- Modify: `docs/gui.md`, `.claude/context/gui.md`, `gui/src/lib/strings.ts`; `CLAUDE.md` only if the user has committed theirs.

- [ ] **Step 1: Review every new string.** Load `player-text`, run `humanizer` over `strings.ts`, then give the strings as rendered (including the Rust error sentences from `install.rs` and `runner.rs`) to the `copy-editor` agent; apply its rewrites.
- [ ] **Step 2: Update the docs.** `docs/gui.md`: what it can do now (install, change, uninstall), what's still missing (Tools, extras, Add a game, the profile editor). `.claude/context/gui.md`: the session store, the run forwarding, the rule that panel behaviour changes in `tui/` only.
- [ ] **Step 3: Run all gates** (the three in Global Constraints) and the TUI suite.
- [ ] **Step 4: Check by hand on a scratch game** (not a real install): a folder with `tests/fixtures/pe32.exe` and a prefix, as the panel tests' `steam_game` makes. Install, confirm the files and the manifest appear exactly as the TUI's install of the same folder makes them, uninstall, confirm they are gone. Then with Steam open, confirm the question dialog appears and "No" leaves the launch options alone.
- [ ] **Step 5: Commit** `git commit -m "Document the GUI install flow" -- docs/gui.md .claude/context/gui.md gui/src`.

---

## Self-review notes

- **Spec coverage:** Install flow (Review, Install, Done) in Tasks 6 and 7; Change links in 6; the engine's `Plan::summary` and `next_steps` through Tasks 1 and 4; uninstall in 3 and 8; Update and Verify buttons on the game page are not in this plan (they are the same `review_apply` with a reinstall, added when a user asks, and left to plan 3 with Tools).
- **Not here:** Tools page, per-game extras (DirectMusic, VC++ on their own, sound logging), Add a game, the mode switch and the profile editor. They are plan 3 and milestones 2 and 3.
- **Type consistency:** `SetupDto`, `ReviewDto`, `UninstallDto` and `RunSnapshot` are named the same in Tasks 2 to 5; commands are named the same in `api.ts` and `lib.rs`.
- **Risk:** Task 1 touches the TUI's panel, the largest file in the crate. It's an extraction with the existing 368 tests as the guard; if any panel test changes, stop and rule on it.
