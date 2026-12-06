# GUI Editor Forms Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Editor mode edits a game with forms generated from `data/schema.json`: validation as you type, a Problems list that jumps to the field, a live JSON preview, Verified buttons with counts, reordering, and a full Add game form. The raw-JSON text box stays as an "Advanced" view.

**Architecture:** Plan 5 (editor core) already loads, previews and saves a game as a JSON value. This plan puts a form in front of that value. The form's logic is pure TypeScript in `gui/src/lib/form/` (paths, pruning, the changes table, move and rename rules, problem mapping), tested with Vitest. Thin Svelte components render it: one recursive `SchemaField` for the generic cases, and small special components for the cases the schema can't describe. The only backend additions are two commands, `editor_schema` and `editor_validate`.

**Tech Stack:** Svelte 5 runes, TypeScript, Vitest; Rust (`gui/src-tauri`) for the two commands.

**Spec:** `docs/superpowers/specs/2026-12-06-gui-editor-core-design.md` ("Frontend" and "How the work is split"). Reference behaviour: `tools/profiler/web/app.js` (the schema walker `fieldNode`, `cards`, `fileCards`, `changesEditor`, `problemPath`/`goToProblem`, `markUnsaved`), `tools/profiler/web/index.html`, and `tools/profiler/tests/`. Plan 5: `docs/superpowers/plans/2026-12-06-gui-editor-core.md`.

## Global Constraints

- **The schema drives the forms.** Field types, enums, help text and limits come from `data/schema.json` at run time, so a new schema field shows up without a code change. Only layout (which fields sit in which section) and the special cases below are written out.
- **Paths are arrays of keys** (`type Path = (string | number)[]`), never dotted strings, so a config file called `options.ini` can't be misread.
- **A cleared field removes its key.** `prune` drops `undefined`, `""`, `[]` and `{}` everywhere, except inside a setting's `changes`, where `null`, `false` and `""` are real values (null means "remove this key from the game's file"). The JSON preview and the saved file never contain an empty value.
- **Verified rule:** editing a setting's `changes` or `only_if` clears its `verified` flag and says so; editing the alsoft.ini values clears `install.alsoft_verified`.
- **Sections, in this order:** Overview (`name`, `description`, `released`, `exe`, `compatibility`, `eax`, `sources`, `notes`), Stores (`stores`), "DSOAL settings" (`install`), "Game settings" (`game_config`). Long text fields (`description`, `notes`, `reason`, `problem`, `fix`, `store_details`, `patches`, `follow_up`) are text areas.
- **Label and choice tables** are ported from `app.js` as they are: `LABELS`, `BASES`, `BASE_HELP`, `ALSOFT_CHOICES`.
- **No new dependencies.** GUI code uses no ratatui or crossterm types.
- **Player text:** load the `player-text` skill before any string, run `humanizer`, then the `copy-editor` agent. Australian spelling. Every new string goes in `gui/src/lib/strings.ts` or is a Rust sentence.
- **Commits:** one per task with `git commit -- <paths>` (new files `git add` first); never `data/` or `CLAUDE.md`. End messages with `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.
- **Gates:** `cd gui && npm run check && npm test && npm run build`; `cd gui/src-tauri && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`.
- **TDD:** every pure function and command has its test written first and seen failing. Svelte components have no test harness here: they hold no logic that isn't in a tested function, and Task 8 is their hand check.

## Review Focus

1. Editing a verified setting's changes or conditions clears Verified and says so; editing text fields (title, reason) does not.
2. Renaming a config file renames it inside every setting's `changes`; removing one that settings use asks first and says how many.
3. `changes` values keep their meaning through the table: text, true, false and null round-trip, and a section-less file (key_value) never gets a section.
4. A problem inside a collapsed card or another section: clicking it switches to that section, opens the card and focuses the field. A "required property" problem points at the missing child field.
5. Leaving a game with unsaved edits asks first; a save that returns problems still saves and keeps the form as it was; Revert puts back the last saved text.

---

### Task 1: Schema and validate commands

**Files:**
- Modify: `gui/src-tauri/src/editor_commands.rs`, `gui/src-tauri/src/commands.rs`, `gui/src-tauri/src/lib.rs`, `gui/src/lib/api.ts`
- Test: `gui/src-tauri/src/editor_commands.rs`

**Interfaces:**
- Consumes: `open(cfg, home) -> Result<Home, String>`, `validate::errors(schema, game)`.
- Produces: `editor_commands::schema(cfg: &Path, home: &Path) -> Result<Value, String>` (the games folder's `data/schema.json`); `editor_commands::validate(cfg: &Path, home: &Path, game: &Value) -> Result<Vec<String>, String>` (problems as `path/with/slashes: message`, nothing written). Tauri commands `editor_schema`, `editor_validate(game)`. TS: `editorSchema(): Promise<Schema>`, `editorValidate(game: unknown): Promise<string[]>`, with `type Schema = Record<string, any>`.

- [ ] **Step 1: Write the failing tests:** `schema_comes_from_the_games_folder` (after `prepare`, `schema()["$schema"]` is the draft URL and `properties.name` exists), `validate_reports_problems_without_writing` (a game missing `eax` returns a problem starting `(root)` and no file appears), `validate_with_editor_off_is_refused` (same sentence as `games`).
- [ ] **Step 2: Run** `cd gui/src-tauri && cargo test --locked editor_commands`. Expected: FAIL (not defined).
- [ ] **Step 3: Implement** both functions, the two commands (sync is fine, `validate` compiles the schema each call), registered in `lib.rs`, and the TS wrappers.
- [ ] **Step 4: Run the Rust gates.** Expected: PASS.
- [ ] **Step 5: Commit** `git commit -m "Add the editor's schema and validate commands" -- gui/src-tauri/src gui/src/lib/api.ts`.

---

### Task 2: Form logic: paths, pruning and problems

**Files:**
- Create: `gui/src/lib/form/paths.ts`, `gui/src/lib/form/paths.test.ts`

**Interfaces:**
- Produces: `type Path = (string | number)[]`; `isEmpty(v: unknown): boolean`; `prune<T>(v: T): T` (the rule in Global Constraints; leaves everything under a key named `changes` that sits in a setting alone except for dropping empty files); `getAt(root: unknown, path: Path): unknown`; `setAt(root: any, path: Path, value: unknown): void` (creates missing parents; a value that `isEmpty` deletes the key, or splices nothing from an array: arrays shrink only through `removeAt`); `removeAt(root: any, path: Path): void`; `parseProblem(text: string): { path: Path; message: string }` (splits `a/b/0/c: msg` on the first `": "`, numbers become numbers, `(root)` gives `[]`, and `'reason' is a required property` appends `reason` to the path); `sectionOf(path: Path): "overview" | "stores" | "audio" | "settings"` by the first key (`install` → `audio`, `game_config` → `settings`, `stores` → `stores`, anything else `overview`); `pathKey(path: Path): string` (`JSON.stringify`, used as an element's `data-path`).

- [ ] **Step 1: Write the failing tests** (Vitest): `prune_drops_empty_values_but_keeps_false_in_booleans_and_nulls_in_changes`, `prune_leaves_zero_and_false_alone_elsewhere`, `setAt_creates_parents_and_deletes_on_empty`, `getAt_reads_file_names_with_dots` (`["game_config","files","options.ini","format"]`), `removeAt_splices_an_array_item`, `parseProblem_reads_a_nested_path`, `parseProblem_points_a_required_property_at_the_child`, `parseProblem_root_has_an_empty_path`, `sectionOf_maps_the_four_sections`.
- [ ] **Step 2: Run** `cd gui && npm test`. Expected: FAIL (module missing).
- [ ] **Step 3: Implement** the functions in `paths.ts`.
- [ ] **Step 4: Run** `npm test && npm run check`. Expected: PASS.
- [ ] **Step 5: Commit** `git add gui/src/lib/form && git commit -m "Add the form's path and pruning logic" -- gui/src/lib/form`.

---

### Task 3: Form logic: changes, settings and files

**Files:**
- Create: `gui/src/lib/form/settings.ts`, `gui/src/lib/form/settings.test.ts`, `gui/src/lib/form/labels.ts`

**Interfaces:**
- Consumes: `Path`, `getAt`, `setAt`, `removeAt` from Task 2.
- Produces in `settings.ts`: `type ChangeRow = { file: string; section: string; key: string; value: string | boolean | null }`; `isSectioned(format: string | undefined): boolean` (`ini`, `ini_braces`, `xml_attributes`, `registry`); `changesToRows(changes: Record<string, any>, formatOf: (file: string) => string | undefined): ChangeRow[]` and `rowsToChanges(rows: ChangeRow[]): Record<string, any>` (rows with no file or no key are dropped; a section-less row never gets a section); `changeCount(setting: { changes?: Record<string, any> }): number`; `moveItem<T>(list: T[], from: number, by: -1 | 1): T[]`; `moveBetween(game: any, kind: "audio_settings" | "optional_settings", index: number): void` (to the other list, appended); `renameFile(game: any, from: string, to: string): "renamed" | "exists" | "empty"` (rekeys `game_config.files`, keeping order, and every setting's `changes`); `filesInUse(game: any, file: string): number`; `unverifiedCount(settings: { verified?: boolean }[]): number`; `clearVerifiedOnEdit(setting: any, changedKey: string): boolean` (true when it cleared `verified` because `changedKey` is `changes` or `only_if`).
- Produces in `labels.ts`: `human(key: string): string`, `LABELS`, `BASES`, `BASE_HELP`, `ALSOFT_CHOICES`, `LONG_TEXT: RegExp`, ported from `app.js` (read its lines 7-27 and 251-256).

- [ ] **Step 1: Write the failing tests:** `changes_round_trip_text_true_false_and_null`, `a_keyvalue_file_never_gets_a_section`, `a_sectioned_file_nests_section_then_key`, `rows_without_a_file_or_key_are_dropped`, `changeCount_counts_leaf_values`, `moveItem_swaps_and_stops_at_the_ends`, `moveBetween_moves_to_the_other_list_at_the_end`, `renameFile_rekeys_files_and_every_settings_changes` (also keeps key order), `renameFile_refuses_an_existing_name_and_an_empty_one`, `filesInUse_counts_settings_that_change_the_file`, `unverifiedCount_counts_missing_and_false`, `clearVerifiedOnEdit_clears_for_changes_and_only_if_only`.
- [ ] **Step 2: Run** `npm test`. Expected: FAIL.
- [ ] **Step 3: Implement** `settings.ts` and port `labels.ts`.
- [ ] **Step 4: Run** `npm test && npm run check`. Expected: PASS.
- [ ] **Step 5: Commit** `git commit -m "Add the form's changes, settings and label logic" -- gui/src/lib/form`.

---

### Task 4: The form shell and the generic fields

**Files:**
- Create: `gui/src/components/form/Form.svelte`, `SchemaField.svelte`, `Field.svelte` (label, help icon, counter, error message), `Rail.svelte` (Problems and JSON preview)
- Modify: `gui/src/screens/EditorGame.svelte`, `gui/src/lib/strings.ts`

**Interfaces:**
- Consumes: Tasks 1 to 3; `editorSchema`, `editorValidate`, `editorGame`, `editorPreview`, `editorSave`.
- Produces: `Form.svelte` props `{ game: Record<string, unknown>; saved: Record<string, unknown>; schema: Schema; problems: string[]; onchange: () => void }`, holding the active section, the four section tabs (each shows a dot when it has a problem), and the four panes. `SchemaField.svelte` props `{ schema: Schema; root: Schema; value: unknown; path: Path; game: object; onset: (v: unknown) => void }` renders by type: enum → select (first option text `Unknown (not checked yet)` for `compatibility`, `Same as Overview` for a store's, `Default (x)` when the schema has a default, else `Not set`), boolean → switch, integer → number box, string → input or text area (`LONG_TEXT`, a `n/max` counter when `maxLength`; placeholders `YYYY-MM-DD`, `Game.exe`, `Game name as the store lists it`), array of enum → chips, object with `properties` → group, otherwise "(unsupported)" in grey (never a crash). `EditorGame.svelte` gets a Form / JSON switch: Form is the default, JSON is plan 5's text box; switching parses or prints the same value, and invalid JSON blocks the switch with its message. Overview and Stores and DSOAL panes are laid out here; the Game settings pane is Task 6. Validation: 350 ms after the last change, `editorValidate(prune(game))` fills `problems`. The right rail shows the Problems list and `JSON.stringify(prune(game), null, 2)`.

- [ ] **Step 1: Write the failing check:** reference `Form` from `EditorGame.svelte`. `cd gui && npm run check`. Expected: FAIL (module not found).
- [ ] **Step 2: Implement** the components and strings; every control calls `setAt` then `onchange`. A store block not present shows "+ Add Steam" / "+ Add GOG" and a Remove with confirm; `beta_branch` and `companion_apps` show for Steam only.
- [ ] **Step 3: Run** `npm run check && npm test && npm run build`. Expected: PASS.
- [ ] **Step 4: Commit** `git add gui/src/components/form && git commit -m "Add the editor's schema-driven form" -- gui/src`.

---

### Task 5: Lists, chips and the special fields

**Files:**
- Create: `gui/src/components/form/ListField.svelte`, `Chips.svelte`, `LocationRow.svelte`, `SourceRow.svelte`
- Modify: `gui/src/components/form/SchemaField.svelte`, `gui/src/lib/strings.ts`

**Interfaces:**
- Consumes: `moveItem`, `BASES`, `BASE_HELP`, `ALSOFT_CHOICES` from Task 3.
- Produces: `ListField` props `{ items: unknown[]; blank: unknown; addLabel: string; noun?: string; row: Snippet<[item, update]>; onchange: (items: unknown[]) => void }` (↑/↓ only when `noun` is given, ✕ always, "+ addLabel"). `SchemaField` routes by path: `…speakers` and `…stores` (arrays of enum) → chips; `…locations` → rows of a base select (with its help text as a title) and a path box, stored as `base:path`; `sources` → rows of an optional title and an address (an address not matching `^https?://\S+$` is marked invalid), stored as a bare string when there's no title and `{title, url}` when there is; `install.alsoft_ini` keys with an `ALSOFT_CHOICES` entry → a choice select; `install.tweaks` → a checklist; other arrays of strings or integers → a plain list.

- [ ] **Step 1: Write the failing check:** reference `ListField` and `Chips` from `SchemaField`. `npm run check`. Expected: FAIL.
- [ ] **Step 2: Implement** the components and the routing. Row-to-value conversion for locations and sources is a pure function in `gui/src/lib/form/rows.ts` (`splitLocation`, `joinLocation`, `sourceFromRow`, `rowFromSource`) with `rows.test.ts` written first: `a_location_splits_at_the_first_colon_only` (Windows-style paths keep theirs), `a_source_without_a_title_is_a_bare_string`, `a_source_with_a_title_is_an_object`, `a_bare_string_source_opens_as_an_address`.
- [ ] **Step 3: Run** `npm test && npm run check && npm run build`. Expected: PASS (the new tests failed first).
- [ ] **Step 4: Commit** `git add gui/src && git commit -m "Add the form's lists, chips and special fields" -- gui/src`.

---

### Task 6: Game settings: files, settings and the changes table

**Files:**
- Create: `gui/src/components/form/FileCards.svelte`, `SettingCards.svelte`, `ChangesTable.svelte`, `VerifiedChip.svelte`
- Modify: `gui/src/components/form/Form.svelte`, `gui/src/lib/strings.ts`

**Interfaces:**
- Consumes: Task 3's `changesToRows`, `rowsToChanges`, `changeCount`, `moveItem`, `moveBetween`, `renameFile`, `filesInUse`, `unverifiedCount`, `clearVerifiedOnEdit`.
- Produces: the Game settings pane: a "Config files" block (`FileCards`: a card per file with an editable name, the file's fields, a ✕ that asks first when settings use the file; "+ Add a config file" asks for a name and picks `format` from the extension as `app.js` does: `.reg` → registry, `.gdb` → binary_switches, `.ltx` → key_value, `.gas` → ini_braces, else ini); "Audio settings" and "Optional settings" blocks (`SettingCards`: a collapsible card per setting with title, a "only if …" pill, "n changes" pill, a `VerifiedChip`, ↑ ↓, Move to Optional/Audio, Undo this setting, Delete with confirm; open by default when the block has two or fewer or the title is empty; a "n not verified" pill on each block head); `ChangesTable` (columns File, Section, Key, Value with a type select `text | true | false | null`; Section is disabled for a file whose format isn't sectioned; "Add a config file under Config files first" when there are none). The `install.alsoft_ini` card also shows a `VerifiedChip` bound to `install.alsoft_verified`, hidden when there are no values.

- [ ] **Step 1: Write the failing check:** reference `SettingCards` from `Form.svelte`. `npm run check`. Expected: FAIL.
- [ ] **Step 2: Implement** the components. Each edit goes through the Task 3 functions; editing `changes` or `only_if` calls `clearVerifiedOnEdit` and, when it returned true, shows the notice "Marked not verified, since what it changes is different now."
- [ ] **Step 3: Run** `npm run check && npm test && npm run build`. Expected: PASS.
- [ ] **Step 4: Commit** `git add gui/src/components/form && git commit -m "Add the form's config files, settings and changes table" -- gui/src`.

---

### Task 7: Problems that jump, unsaved marks, revert, and the leave check

**Files:**
- Create: `gui/src/lib/form/unsaved.ts`, `gui/src/lib/form/unsaved.test.ts`
- Modify: `gui/src/components/form/Form.svelte`, `Rail.svelte`, `SchemaField.svelte`, `SettingCards.svelte`, `gui/src/screens/EditorGame.svelte`, `gui/src/App.svelte`, `gui/src/lib/strings.ts`

**Interfaces:**
- Consumes: `parseProblem`, `sectionOf`, `pathKey`, `getAt`, `prune`.
- Produces in `unsaved.ts`: `isUnsaved(game: unknown, saved: unknown, path: Path): boolean` (`JSON.stringify(prune(getAt(game,path))) !== JSON.stringify(prune(getAt(saved,path)))`); `anyUnsaved(game, saved): boolean`; `revertAt(game: any, saved: any, path: Path): void` (puts the saved value back, or removes the key or item if it wasn't there). In the window: a problem in the rail is a button that switches to its section, opens the cards around the field, scrolls to it, flashes it and focuses its input; each field with a problem shows its message under it in red; a field whose value differs from the saved one gets a left bar; a setting card gets an "Undo" button when it differs; the header has "Revert all" (with a confirm) and the game's Back, a sidebar change and quitting Editor mode ask "Throw away unsaved changes?" when `anyUnsaved`.

- [ ] **Step 1: Write the failing tests:** `isUnsaved_is_false_for_equal_values_even_with_empties`, `isUnsaved_is_true_for_a_new_key_and_a_removed_one`, `anyUnsaved_compares_the_pruned_games`, `revertAt_restores_a_saved_value`, `revertAt_removes_a_key_that_was_not_saved`, `revertAt_removes_an_added_array_item`.
- [ ] **Step 2: Run** `npm test`. Expected: FAIL.
- [ ] **Step 3: Implement** `unsaved.ts`, then the jump, marks, Undo and the leave check (App asks before `go()` and before the Editor `onback`, through a small confirm dialog component `Confirm.svelte` in `gui/src/components/`).
- [ ] **Step 4: Run** `npm test && npm run check && npm run build`. Expected: PASS.
- [ ] **Step 5: Commit** `git add gui/src && git commit -m "Add problem jumping, unsaved marks, revert and the leave check" -- gui/src`.

---

### Task 8: Add game, words, docs and the hand check

**Files:**
- Modify: `gui/src-tauri/src/editor_commands.rs`, `gui/src-tauri/src/commands.rs`, `gui/src/lib/api.ts`, `gui/src/screens/Editor.svelte`, `gui/src/lib/strings.ts`, `docs/gui.md`, `.claude/context/gui.md`, `docs/roadmap.md`
- Test: `gui/src-tauri/src/editor_commands.rs`

**Interfaces:**
- Consumes: `store::new_stub(home, id, name, store: Option<(&str, u64)>)`, `listGames()` (the library cards, which carry `store`, `name` and a store id through `get_game`).
- Produces: `editor_commands::new_game` takes an optional store and id (`new_game(cfg, home, id, name, store: Option<(String, u64)>)`), the `editor_new` command and `editorNew(id, name, store?)` follow. The Add game form offers "From your library": a searchable list of installed Steam and GOG games that have no profile yet (their ids are not in the editor's list), which fills the name, a file name from `slugify`, and the store and ID, marked as seen on this PC; "By name" stays. A duplicate id gets "There's already a … profile." as in plan 5.

- [ ] **Step 1: Write the failing tests:** `new_game_with_a_store_marks_it_local_install_verified` (Rust, through `editor_commands`).
- [ ] **Step 2: Run** `cargo test --locked editor_commands`. Expected: FAIL.
- [ ] **Step 3: Implement** the command change and the library picker in `Editor.svelte`.
- [ ] **Step 4: Review every new string** with `player-text`, `humanizer`, then the `copy-editor` agent (strings as rendered, with the screen around them); apply its rewrites and fix any test that pins a sentence.
- [ ] **Step 5: Update the docs.** `docs/gui.md`: the Editor has forms now; still missing are Submit, AI and Manage installs. `.claude/context/gui.md`: the `lib/form/` logic, `components/form/`, paths as arrays, the two commands. `docs/roadmap.md`: milestone 2 done.
- [ ] **Step 6: Run every gate**, then check by hand with the dev app: open a game, edit each section, break a field and click its problem, reorder a setting, move it to Optional, undo it, add a game from your library, write the file and confirm the diff.
- [ ] **Step 7: Commit** `git commit -m "Add a game from your library and document the editor's forms" -- gui docs .claude/context/gui.md`.

---

## Self-review notes

- **Spec coverage ("Frontend" in the core design):** forms generated from the schema (Tasks 4, 5), the live JSON preview and Problems list that jumps (4, 7), the write dialog (already in plan 5), Verified buttons with counts (3, 6), reorder and move between Audio and Optional (3, 6), Add game (8). The raw JSON box is kept as an Advanced view (4). Build tags, Rebuild, Move to drafts and Move to database are done in plan 5.
- **Not here:** AI buttons, Submit, Manage installs, themes (milestone 3); "Add a game that isn't in the install list" by folder (milestone 3); a Rust port of `app.js`'s `exeBrowse` (pick the exe from the game's folder), left out because the library already knows the exe from the database. Say so in the ledger if a profile needs it.
- **Types:** `Path`, `ChangeRow`, `Schema` and the function names are the same wherever they appear. Task 7's `revertAt` uses `setAt`/`removeAt` from Task 2.
- **Proportion:** the logic that can break (paths, changes, rename, verified, unsaved, problems) is all in tested `.ts`; the Svelte files are layout over it. If a component needs logic that isn't there, move it into `lib/form/` with a test before using it.
- **Risk:** Task 4 and 6 are the largest and have no component tests; the hand check in Task 8 is the only proof the layout works, and I haven't been able to see the window so far. Plan for one round of fixes from the user's screenshots, as in plans 2 and 3.
