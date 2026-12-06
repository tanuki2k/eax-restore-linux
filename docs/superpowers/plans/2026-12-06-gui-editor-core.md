# GUI Editor Core Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The desktop app can switch on Editor mode, get a set of game files (its own downloaded copy, or a clone), list them, and write an edited game file in the repo's canonical form after a "Write these changes?" preview. The schema-driven forms are the next plan.

**Architecture:** A new `editor/` module in `gui/src-tauri` (not the engine crate). `format` ports the jq formatter to Rust and is proven byte-for-byte against every game file and against `jq` itself. `files` owns the games folder (the app's copy, or a named clone). `store` lists, loads, validates, diffs and saves. `build` (clone only) calls the repo's own jq scripts. The window gets an Editor section in the sidebar, a game list and a raw-JSON edit-and-preview screen; the forms come in plan 6.

**Tech Stack:** Rust (`gui/src-tauri`), `serde_json` (already `preserve_order`), `jsonschema` (draft 2020-12), `flate2` + `tar`, `similar` (diff), Svelte 5.

**Spec:** `docs/superpowers/specs/2026-12-06-gui-editor-core-design.md`. Look and sidebar: `docs/superpowers/specs/2026-12-05-gui-design.md`. Reference behaviour: `tools/profiler/dbio.py` and its tests in `tools/profiler/tests/`; the formatter to port is `tools/game-database.jq` (`normalize_*`, `compact`, `render`, `render_game`).

## Global Constraints

- Each file is written in the formatter's canonical form: 2-space indent, an object/array kept on one line when its `compact` form fits in 100 columns at its position (`$indent` length + prefix length + compact length), `stores`, `install` and `game_config` always multi-line, the file ending in one newline, `"$schema": "../schema.json"` first.
- Lengths count characters, not bytes (jq's `length` on a string). Strings are escaped as jq's `tojson`: `"`, `\`, control characters and DEL (U+007F) escaped, everything else literal UTF-8.
- `drop_empty` removes null, `[]` and `{}` but never touches a fix's `changes` (null there means "delete this key").
- `id` is never written into a file. Invalid files still save (a draft in progress); the errors come back.
- Never write outside the games folder. Ids match `^[a-z0-9][a-z0-9-]*$`, folders are `games` or `drafts` only.
- First-contributor path needs no `jq`, Python, `gh` or git. Clone-only features hide when `jq` or the clone's scripts are missing.
- GUI code uses no ratatui or crossterm types. Editor mode is off by default.
- **Player text:** load the `player-text` skill before any string, run `humanizer`, then the `copy-editor` agent. Australian spelling. Rust error sentences count.
- **Commits:** one per task with `git commit -- <paths>` (new files `git add` first); never `data/` or `CLAUDE.md`. End messages with `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.
- **Gates:** `cd gui && npm run check && npm test && npm run build`; `cd gui/src-tauri && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`.
- **TDD:** every test is written first and seen failing before its code. New dependencies are added once, with `Cargo.lock` committed.

## Review Focus

1. A game name or note with non-ASCII text (accents, curly quotes, emoji) formats identically to `jq`, including the 100-column fit, which counts characters.
2. A file that fails validation still saves, and its errors come back; a file that's invalid JSON on disk lists as a game with an empty name instead of breaking the list.
3. A download that contains `../x`, an absolute path or a symlink writes nothing outside `data/`.
4. "Update game files" never overwrites a file the contributor edited, and says which it skipped; an offline first open says so plainly and offers Try again.
5. A path-shaped id (`../x`, `a/b`, an empty id) is refused before any file is touched.

---

### Task 1: The formatter

**Files:**
- Create: `gui/src-tauri/src/editor/mod.rs`, `gui/src-tauri/src/editor/format.rs`
- Modify: `gui/src-tauri/src/lib.rs` (`mod editor;`)
- Test: `gui/src-tauri/src/editor/format.rs` (its tests)

**Interfaces:**
- Produces: `format::canonical(game: &serde_json::Value) -> String` (sets `$schema` to `../schema.json`, normalises, renders, ends with `\n`); `format::normalize(game: &Value) -> Value`.

- [ ] **Step 1: Write the failing tests.** `every_game_file_formats_to_itself`: for each `data/games/*.json` and `data/drafts/*.json` (path from `CARGO_MANIFEST_DIR/../../data`), `canonical(parse(text)) == text`. `a_scrambled_file_formats_back`: for each file, shuffle every object's keys (reverse order), insert an empty `[]` and a `null` into every object that isn't a fix's `changes`, remove `$schema`; `canonical` returns the original. `matches_jq_on_the_scrambled_files`: when `jq` is on PATH, run `jq -r -L <repo>/tools --arg schema ../schema.json 'include "game-database"; .["$schema"] = $schema | normalize_game | render_game'` on each scrambled file and compare with `canonical` plus its newline; return early (print "skipped") when `jq` is missing. `counts_characters_not_bytes`: a store block whose compact form is 99 characters but 105 bytes stays on one line. `escapes_like_tojson`: a string holding `"`, `\`, a tab and U+007F renders with `\"`, `\\`, `\t` and `\u007f`. `changes_keep_their_nulls`: a setting's `changes` with a null value keeps it.
- [ ] **Step 2: Run** `cd gui/src-tauri && cargo test --locked editor::format`. Expected: FAIL (module missing).
- [ ] **Step 3: Implement** `normalize` and `canonical` in `format.rs`, a function per jq def (`order_keys`, `drop_empty`, `normalize_store/eax/install/fix/game_config/game`, `compact`, `render`, `render_game`), with the key orders copied from the jq. `render` takes `(value, indent: &str, prefix_len: usize, force: bool)`. String escaping is a small function of its own, not `serde_json::to_string`.
- [ ] **Step 4: Run the tests, then the gates.** Expected: PASS, including the jq comparison (jq is installed here).
- [ ] **Step 5: Commit** `git add gui/src-tauri/src/editor && git commit -m "Port the game file formatter to Rust" -- gui/src-tauri/src`.

---

### Task 2: The games folder

**Files:**
- Create: `gui/src-tauri/src/editor/files.rs`
- Modify: `gui/src-tauri/Cargo.toml`, `gui/src-tauri/Cargo.lock`, `gui/src-tauri/src/editor/mod.rs`
- Test: `gui/src-tauri/src/editor/files.rs`

**Interfaces:**
- Produces: `files::Home { Own(PathBuf), Clone(PathBuf) }` with `root(&self) -> &Path` (the folder holding `data/`); `files::own_dir(home: &Path) -> PathBuf` (`~/.local/share/eax-restore-linux/editor`); `files::check_clone(path: &Path) -> Result<(), String>` (needs `data/schema.json`, `data/games`, `tools/build-game-database.sh`); `files::fetch(own: &Path, get: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> Result<FetchReport, String>` where `FetchReport { added: usize, updated: usize, kept: Vec<String> }`; `files::curl(url: &str) -> Result<Vec<u8>, String>`; `files::is_ready(own: &Path) -> bool`.
- Errors (exact): "The game files need to be downloaded once, and there's no internet connection right now." (fetch failure); "That folder isn't a clone of the project: it has no data/games folder." style sentences for each missing piece in `check_clone`.

- [ ] **Step 1: Write the failing tests** with a fake `get` returning a small `.tar.gz` built in the test (add `flate2` and `tar` as dependencies first): `a_first_fetch_extracts_only_data`, `a_fetch_skips_dotdot_absolute_and_link_entries`, `a_second_fetch_updates_unedited_files_and_keeps_edited_ones` (edit one file, change upstream, `kept` names it), `the_baseline_records_each_file_hash`, `an_offline_fetch_gives_the_sentence_and_changes_nothing`, `a_clone_needs_its_schema_games_folder_and_build_script`, `is_ready_is_false_before_the_first_fetch`.
- [ ] **Step 2: Run** `cargo test --locked editor::files`. Expected: FAIL.
- [ ] **Step 3: Implement.** The tarball URL is `https://codeload.github.com/tanuki2k/eax-restore-linux/tar.gz/refs/heads/dev` (overridable with `EAX_RESTORE_EDITOR_TARBALL` for tests and forks). Entries are `<repo>-dev/data/...`; strip the first component, keep only regular files under `data/`, reject any other entry. `baseline.json` (sha256 per relative path, via the existing `sha2`) sits in `own`. Extract into temp files and rename.
- [ ] **Step 4: Run tests and gates.** Expected: PASS.
- [ ] **Step 5: Commit** `git commit -m "Fetch and keep the editor's own copy of the game files" -- gui/src-tauri`.

---

### Task 3: List, load, validate, diff, save

**Files:**
- Create: `gui/src-tauri/src/editor/store.rs`, `gui/src-tauri/src/editor/validate.rs`
- Modify: `gui/src-tauri/Cargo.toml`, `gui/src-tauri/Cargo.lock`, `gui/src-tauri/src/editor/mod.rs`
- Test: both files

**Interfaces:**
- Consumes: `format::canonical`, `files::Home`.
- Produces: `validate::errors(schema: &Value, game: &Value) -> Vec<String>` (`"<path>: <message>"`, `"(root)"` for the top; plus the `changes`-files rule); `store::list(home: &Home) -> Vec<Row>` with `Row { id, folder, name, compatibility, steam: Option<u64>, gog: Option<u64>, has_config: bool, settings: usize, unverified: usize }`; `store::load(home, folder, id) -> Result<Value, String>`; `store::preview(home, folder, id, game) -> Result<Preview, String>` with `Preview { diff: String, same: bool, new_file: bool }`; `store::save(home, folder, id, game) -> Result<Saved, String>` with `Saved { errors: Vec<String>, json: String }`; `store::new_stub(home, id, name, store: Option<(&str, u64)>) -> Result<Saved, String>`; `store::check_id(folder: &str, id: &str) -> Result<(), String>`.
- Errors (exact): "That isn't a valid game id." for a bad id or folder; "{id} already exists." for a duplicate.

- [ ] **Step 1: Write the failing tests** on a temp folder holding a copy of `data/schema.json` and two small games: `list_counts_settings_and_unverified` (alsoft.ini unverified counts as one more), `a_broken_json_file_lists_with_no_name`, `drafts_list_under_their_folder`, `validate_names_the_failing_path`, `validate_flags_a_change_to_an_undefined_file`, `an_invalid_game_still_saves_and_returns_errors`, `save_writes_canonical_text_and_drops_id`, `save_writes_one_file_only`, `preview_shows_added_lines_for_a_new_file`, `preview_is_same_for_an_untouched_file`, `a_path_shaped_id_is_refused_before_writing` (ids `../x`, `a/b`, ``, `A`), `new_stub_has_no_compatibility_and_a_store_marked_local_install_verified`, `new_stub_refuses_a_duplicate_id`. Diff headers read `data/games/<id>.json (on disk)` and `(new)`, 2 lines of context, as `dbio.preview` does.
- [ ] **Step 2: Run** `cargo test --locked editor::`. Expected: FAIL.
- [ ] **Step 3: Implement.** `jsonschema` with draft 2020-12 for `validate`; `similar::TextDiff::from_lines(..).unified_diff().context_radius(2)` for the diff. Messages are the crate's, trimmed to 200 characters.
- [ ] **Step 4: Run tests and gates.** Expected: PASS.
- [ ] **Step 5: Commit** `git commit -m "List, validate, preview and save game files" -- gui/src-tauri`.

---

### Task 4: Editor settings and commands

**Files:**
- Create: `gui/src-tauri/src/editor/config.rs`, `gui/src-tauri/src/editor_commands.rs`
- Modify: `gui/src-tauri/src/lib.rs`, `gui/src-tauri/src/state.rs` (path to the config file only)
- Test: `config.rs`, `editor_commands.rs`

**Interfaces:**
- Consumes: `files`, `store`.
- Produces: `config::EditorConfig { enabled: bool, clone: Option<PathBuf> }` loaded from and saved to `~/.config/eax-restore-linux/gui.json` (own file; the TUI's `tui.json` is not touched), unknown keys kept; `config::home(cfg, data_home) -> Home`. Commands: `get_editor`, `set_editor(enabled, clone)` (validates the clone with `check_clone`), `prepare_editor` (fetches when not ready), `update_game_files`, `editor_games`, `editor_game(folder, id)`, `editor_preview(folder, id, game)`, `editor_save(folder, id, game)`, `editor_new(id, name)`; every one returns `Result<_, String>` and runs blocking work in `spawn_blocking` as the other commands do.

- [ ] **Step 1: Write the failing tests:** `the_editor_is_off_by_default`, `config_round_trips_and_keeps_unknown_keys`, `a_bad_clone_is_refused_and_nothing_is_saved`, `prepare_fetches_once_then_reuses`, `commands_work_on_a_clone_without_fetching` (using `testing`-style temp homes and a fake downloader passed through an inner function, as `fetch_covers` does).
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement** the config, thin inner functions taking the downloader, and register the commands in `lib.rs`.
- [ ] **Step 4: Run tests and the Rust gates.** Expected: PASS.
- [ ] **Step 5: Commit** `git commit -m "Add the editor's settings and commands" -- gui/src-tauri`.

---

### Task 5: Editor mode in the window

**Files:**
- Create: `gui/src/screens/Editor.svelte`, `gui/src/screens/EditorGame.svelte`, `gui/src/lib/editor.ts`, `gui/src/lib/editor.test.ts`
- Modify: `gui/src/lib/api.ts`, `gui/src/lib/strings.ts`, `gui/src/components/Sidebar.svelte`, `gui/src/screens/Settings.svelte`, `gui/src/App.svelte`

**Interfaces:**
- Consumes: Task 4's commands.
- Produces: `lib/editor.ts` pure helpers `filterRows(rows, text, folder)` and `diffLines(diff) -> {kind: "add"|"del"|"ctx"|"head", text}[]` (tested); a Settings → Profile section with the Editor switch, the clone folder box and "Update game files"; an "Editor" sidebar item shown only when enabled; `Editor.svelte` (first-open download with progress/offline sentence and Try again, then a searchable list with Games/Drafts, Add game); `EditorGame.svelte` (the file's JSON in a text area, errors list, "Review changes" → the "Write these changes?" dialog with the coloured diff, Cancel and Write file).

- [ ] **Step 1: Write the failing tests** in `editor.test.ts`: `filterRows_matches_name_and_id_case_insensitively`, `filterRows_keeps_only_the_chosen_folder`, `diffLines_marks_added_removed_context_and_headers`.
- [ ] **Step 2: Run** `cd gui && npm test`. Expected: FAIL.
- [ ] **Step 3: Implement** the helpers, strings, screens and wiring; the dialog and list reuse the existing tokens and controls. Invalid JSON in the text area shows the parse message and blocks Review.
- [ ] **Step 4: Run** `npm run check && npm test && npm run build`. Expected: PASS.
- [ ] **Step 5: Commit** `git commit -m "Add Editor mode: game list, raw edit and write preview" -- gui/src`.

---

### Task 6: Clone tools

**Files:**
- Create: `gui/src-tauri/src/editor/build.rs`
- Modify: `gui/src-tauri/src/editor/mod.rs`, `gui/src-tauri/src/editor/store.rs` (`Row.build`), `gui/src-tauri/src/editor_commands.rs`, `gui/src-tauri/src/lib.rs`, `gui/src/screens/Editor.svelte`, `gui/src/screens/EditorGame.svelte`, `gui/src/lib/api.ts`, `gui/src/lib/strings.ts`
- Test: `build.rs`

**Interfaces:**
- Produces: `build::available(home: &Home) -> bool` (a clone with `jq` on PATH); `build::states(home) -> HashMap<String, BuildState>` with `BuildState { state: "current"|"changed"|"new"|"draft", fields: Vec<String> }`, from the clone's `tools/game-database.jq` `built_entry` against `game-database.json`; `build::rebuild(home) -> Result<String, String>` running `tools/build-game-database.sh`; `build::stale(home) -> Vec<String>`; `store::promote(home, id, from, to) -> Result<(), String>` (`git mv` only when the file is tracked, else rename; refuses an existing target with "{id} already exists in {to}."). The window shows the tags, Rebuild database, Move to drafts and Move to database only when `available`.

- [ ] **Step 1: Write the failing tests** with a temp clone that has the repo's real `tools/` copied in (skip when `jq` is missing): `a_matching_entry_is_current`, `an_edited_game_is_changed_and_names_the_fields`, `an_unbuilt_game_is_new`, `drafts_are_never_built`, `no_clone_means_unavailable`, `rebuild_reports_the_scripts_failure_text`, `promote_moves_a_file_and_refuses_a_duplicate`, `promote_uses_a_plain_rename_for_an_untracked_file`.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement** by running `jq` with `-L tools` and the same expression `dbio.built_forms` uses, once for all games; compare the way `dbio.build_state` does.
- [ ] **Step 4: Run all gates.** Expected: PASS.
- [ ] **Step 5: Commit** `git commit -m "Add the editor's clone tools: build status, rebuild and move" -- gui`.

---

### Task 7: Words and docs

**Files:**
- Modify: `docs/gui.md`, `.claude/context/gui.md`, `docs/roadmap.md`, `docs/superpowers/specs/2026-12-06-gui-editor-core-design.md` (record the plan split), strings from Tasks 2 to 6

- [ ] **Step 1: Review every new string** (Rust sentences included): `player-text`, `humanizer`, then the `copy-editor` agent with the strings as rendered; apply its rewrites.
- [ ] **Step 2: Update the docs.** `docs/gui.md`: Editor mode (off by default; the app's copy, or a clone) and what's still missing (forms, Submit, AI, Manage installs). `.claude/context/gui.md`: the `editor/` module layout, `gui.json`, that the jq stays the build's source of truth and `format.rs` is checked against it.
- [ ] **Step 3: Run every gate,** plus `shellcheck` is unaffected; `tools/format-game-database.sh --check` still passes.
- [ ] **Step 4: Check by hand** with the dev app: switch the editor on, let it download, open a game, change a note, review, write, and see the file in `~/.local/share/eax-restore-linux/editor/data/games/`; then point it at this clone, confirm tags and Rebuild show.
- [ ] **Step 5: Commit** `git commit -m "Document the GUI's editor core" -- docs .claude/context/gui.md`.

---

## Self-review notes

- **Spec coverage:** formatter + tests (Task 1); two homes, download, baseline, safe extraction, offline sentence (2); list, validate, preview, save, new stub (3); settings and clone naming (4); window flow (5); build tags, Rebuild, Move (6). **Plan 6, not here:** forms generated from the schema, the live JSON preview, Problems list that jumps to a field, Verified buttons with counts, reorder and move-between-lists, the full Add game form. Reason: they're about 1,000 lines of UI on their own and need this plan's commands first.
- **Types:** `Home`, `Row`, `Preview`, `Saved`, `BuildState` and the command names are used the same in every task.
- **Risk:** the `jsonschema` crate's message text differs from Python's, which the spec allows. `similar` and `tar` are new crates, so the first build needs the network. If the jq comparison in Task 1 disagrees on a real file, fix the port, never the test.
