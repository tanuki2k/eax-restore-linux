# Non-store copy block Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add `stores.non_store` beside `steam` and `gog`, so a disc or community copy gets its own rating, patches and official patches, and retire the "sideloaded game" shape.

**Architecture:** The game file gains an id-less `non_store` block. The build writes it as a top-level `non_store` key of the built entry (not under `stores`), so released scripts that treat `stores == {}` as retail-only keep working. New readers fold it back into `stores` (script `entry0`, Rust `Game::store`). The script and `core/` change together; the GUI follows.

**Tech Stack:** bash + jq (script, `tools/`), bats, Rust (`core/`, `gui/src-tauri/`), Svelte + vitest (`gui/`).

**Spec:** `docs/superpowers/specs/2026-12-19-non-store-block-design.md`

## Global Constraints

- Key `non_store`; player label "Non-store copy" (copy-editor still to run on it).
- `stores.non_store` takes `compatibility`, `problem`, `api`, `store_details`, `patches`, `extra_exe_folders`, `official_patches`. It never takes `id`, `delisted`, `id_source`, `rollback_steps`, `beta_branch`, `rollback_builds`, `companion_apps`. Steam and GOG keep all their fields.
- `official_patches`: list of `{title (≤80), version, url}`, all required, only on `non_store`, display-only.
- `patches`: game-level list plus per-store lists. A store's own `patches` key replaces the game's; `[]` means none for that store; an absent key inherits.
- A non-store copy of a game with no `non_store` block is Unknown. It never takes the game's rating.
- Design rule: nothing game-specific in code. Australian spelling in player text. No period after a path or URL.
- Script and `core/src/engine/` stay in step; the oracle tests in `cargo test` compare them.
- Commit only on request, with `git commit -- <paths>`; the user stages their own `data/` work.

## Review Focus

- A `non_store` block on a game with no `exe`: the build must fail with a clear message.
- A game with Steam and `non_store` where the copy sits in `steamapps`: it stays Steam.
- `"patches": []` on one store while the game has a list: that store shows none, the others show the list.
- The built file for a non-store-only game still has `stores: {}` (released scripts).
- GUI code that defaults any store key other than `gog` to Steam (`gui/src-tauri/src/detail.rs`): `non_store` must not become Steam.

---

### Task 1: Schema and build

**Files:**
- Modify: `data/schema.json` (top `anyOf` line 8, `stores` ~41, `$defs/store`, `$defs/patches` description)
- Modify: `tools/game-database.jq` (`normalize_store`, `normalize_game` order, `resolve_patches`, `built_entry`, `legacy_fields`)
- Modify: `tools/build-game-database.sh` (the "no stores, so it needs exe and marker_files" check ~line 71)
- Create: `tests/unit/non-store-build.bats`

**Interfaces:**
- Produces: built entry shape `{ id, …, stores: {steam?, gog?}, non_store?: {compatibility, problem?, patch_list?, patches?, official_patches?, …} }`. `compatibility` is filled by `store_compatibility($g)` as for other blocks. `patch_list` is written whenever the store has a `patches` key (empty included) or the game has a list; flattened text `patches` stays for released scripts and is omitted when the list is empty.

- [ ] **Step 1: Write failing tests** in `tests/unit/non-store-build.bats`, building a database from fixture game files in a temp dir (look at how `tests/unit/tools.bats` runs `tools/build-game-database.sh`): `built non_store sits beside stores, not in it`; `a non_store-only game builds with stores {}`; `non_store with no exe fails the build`; `a non_store-only game with no marker_files fails the build`; `non_store with rollback_steps fails schema validation`; `"patches": [] on steam gives patch_list [] and no text`; `an absent patches key takes the game's list`.
- [ ] **Step 2: Run** `./build.sh && tests/run.sh tests/unit/non-store-build.bats`. Expected: FAIL.
- [ ] **Step 3: Schema.** `stores` allows `non_store` as `$defs/non_store_block` (a new def: `additionalProperties:false`, only the allowed fields above). `id` is required only for `steam` and `gog`. Replace the top-level `anyOf` with `required: ["name","stores","eax"]` plus an `if stores.required[non_store] then required exe`. Remove the top-level "Required for a game with no stores" wording from `marker_files`. Add `official_patches` ($defs). `patches` descriptions say `[]` hides the list for that store. Add `non_store` to `normalize_store`'s key order and `normalize_game`'s store order (`["steam","gog","non_store"]`).
- [ ] **Step 4: Build.** In `built_entry`, move `stores.non_store` to top-level `.non_store` after the per-store work, keeping `.stores` as `{}` when it was the only block. `resolve_patches($g)` tests `has("patches")` instead of length. In `build-game-database.sh`, replace the "no stores" check: a game with `non_store` and no `steam`/`gog` needs `exe` and `marker_files`; any game with `non_store` needs `exe`.
- [ ] **Step 5: Run** `./build.sh && tests/run.sh tests/unit/non-store-build.bats tests/unit/tools.bats`. Expected: PASS.

---

### Task 2: Migrate the data

**Files:**
- Modify: `data/games/heretic-ii.json`, `halo-combat-evolved.json`, `star-trek-deep-space-nine-the-fallen.json` (add `"stores": { "non_store": {} }`)
- Modify: `data/games/half-life.json` (move `patches` MetaAudio into `stores.steam.patches`; add `stores.non_store` with `compatibility: "verified"`, `store_details` naming the pre-2013 retail release, and `official_patches` only if a real source is known — leave it out otherwise)
- Modify: `game-database.json` (rebuilt)

**Interfaces:** Consumes Task 1's schema and build.

- [ ] **Step 1:** Edit the four files. For Half-Life, check the other 11 files with a game-level `patches` and leave them as they are (the rule for them is unchanged).
- [ ] **Step 2:** Run `tools/format-game-database.sh && tools/build-game-database.sh`. Expected: no errors; `jq '.games[]|select(.id=="half-life")|[.stores,.non_store]' game-database.json` shows a Steam block and a top-level `non_store`; `jq '.games[]|select(.id=="heretic-ii").stores' game-database.json` is `{}`.
- [ ] **Step 3:** Run `tests/run.sh`. Expected: PASS (fix fixtures that still assume a store-less game).

---

### Task 3: The script

**Files:**
- Modify: `src/game-database.sh` (`gdb_jq` defs ~424, `_SCAN_KEY_JQ` ~616, labels ~1499 and ~565, the patch lookup ~1553, profile printing, the matching around `marker_games`/`exe_games` ~599-660)
- Modify: `src/globals.sh`, `src/header.sh` only if a new variable is needed (none planned)
- Modify: `tests/unit/game-database-patches.bats`, `tests/unit/game-database-library-scan.bats`, `tests/unit/game-database.bats`, fixtures in `tests/fixtures/game-database.json`

**Interfaces:**
- The store key `local` becomes `non_store` everywhere the script passes a store word (`gdb_jq <id> <steam|gog|non_store>`). The `$id` for `non_store` is the game's own database id.
- `entry0` folds `.non_store` into `.stores` first, so `.stores[$store].x` filters work unchanged for it.

- [ ] **Step 1: Write failing bats tests:** `a non_store copy is found by marker files and takes the non_store block's rating`; `a non-store copy of a steam-only game is Unknown`; `a copy in steamapps stays Steam for a game with both`; `patches [] hides the game's list for that store`; `the profile shows Official patches with title, version and link`; `the store label reads Non-store copy`.
- [ ] **Step 2: Run** `./build.sh && tests/run.sh tests/unit/game-database*.bats`. Expected: FAIL.
- [ ] **Step 3: Implement.** `gdb_jq`'s `matches`: for `non_store`, `.id == $id and .non_store != null`, and `entry0` returns `. + {stores: ((.stores // {}) + (if .non_store then {non_store: .non_store} else {} end))}`. The scan key's else branch becomes `["non_store", .id]`. Patch lookup (~1553) uses `has("patch_list")` on the store, else the game's `.patches`. A copy with no `non_store` block resolves to compatibility "unknown". Official patches print under "Official patches:" via the existing `print_*` helpers, one line per entry: title, version, link on the next line. Load the `player-text` skill before writing the strings.
- [ ] **Step 4: Run** `./build.sh && tests/run.sh` and `bash -n dist/eax-restore-linux.sh` and the shellcheck line from CLAUDE.md. Expected: all pass.

---

### Task 4: The Rust engine

**Files:**
- Modify: `core/src/db.rs` (`Game`, `Stores`, `Store`, `Game::store/compat/patches/store_list`, parse/upgrade), `core/src/library.rs` (`StoreKind`, `Found`, marker matching ~521-604), `core/src/games.rs` (`store_of_copy`, `build_from`, `is_match`), `core/src/describe.rs` (`key_of`, `offered`), `core/src/checks.rs`, `core/src/engine/prepare.rs`, `core/src/runlog.rs`, `core/src/engine/game_settings.rs`

**Interfaces:**
- `StoreKind::NonStore` with `key() == "non_store"`.
- `Game.non_store: Option<Store>` (the built top-level key); `Store.id` becomes `#[serde(default)] u64` (0 for `non_store`). `Game::store(Some("non_store"))` returns it.
- `Game::compat(Some("non_store"))` returns the block's compatibility, or `Compat::Unknown` when the game has no block.
- `Game::patches(store: Option<&str>) -> &[Patch]`: the store's `patch_list` when `patch_list` is `Some`, else the game's. `Store.patch_list` becomes `Option<Vec<Patch>>`.
- `Game::store_list()` still lists only Steam and GOG (where the game is sold).
- `Found.store` for a copy matched by marker files or exe with no store ID is `Some(StoreKind::NonStore)`. `store_of_copy` returns `NonStore` for a copy outside `steamapps` and Heroic's GOG folders when the game has a `non_store` block, else `None`.

- [ ] **Step 1: Write failing tests** next to the code: in `db.rs` (`non_store_rating_comes_from_its_block`, `a_game_without_a_block_is_unknown_for_a_non_store_copy`, `an_empty_patch_list_hides_the_games`, `an_absent_patch_list_inherits`), in `games.rs` (`a_steamapps_copy_stays_steam_when_the_game_has_a_non_store_block`, `a_marker_matched_copy_is_non_store`), and update the existing `library.rs` retail-copy tests (~1710) to expect `Some(NonStore)`.
- [ ] **Step 2: Run** `cd core && cargo test --locked`. Expected: FAIL.
- [ ] **Step 3: Implement** the interfaces above. Mirror every behaviour change from Task 3; the oracle tests compare the two. `prepare.rs`/`checks.rs` must treat `NonStore` as having no rollback (`has_rollback` is false: the block has no such fields).
- [ ] **Step 4: Run** `cd core && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`. Expected: PASS.

---

### Task 5: GUI and editor

**Files:**
- Modify: `gui/src-tauri/src/detail.rs` (`shown_store`, ~170-200: map key `non_store` to `StoreKind::NonStore`), `model.rs`, `status.rs`, `commands.rs`, `editor/database.rs`, `editor/format.rs` (key order for `non_store`), `artwork.rs` if it matches on store
- Modify: `gui/src/lib/strings.ts` (label "Non-store copy", "Official patches"), `gui/src/lib/form/{layout,paths,rows,labels,schema}.ts`, `gui/src/components/form/StoresTab.svelte`, `PatchesTab.svelte` (per-store patch list with a "None for this store" control that writes `[]`), `Form.svelte`, `SchemaField.svelte`, `gui/src/screens/GameDetail.svelte`, `InstallRun.svelte`, `gui/src/components/AboutCard.svelte`
- Test: the existing `*.test.ts` beside each (`layout`, `paths`, `rows`, `schema`, `editorCard`) and `cargo test` in `src-tauri`

**Interfaces:** Consumes the `non_store` key in game files (editor) and the built shape (detail view). The editor's store tabs list `steam`, `gog`, `non_store`; the `non_store` section has no rollback, id or delisted rows.

- [ ] **Step 1: Write failing tests:** `non_store has no rollback rows` (layout/rows), `a patches [] writes an empty list` (paths), `detail does not default non_store to Steam` (Rust, detail.rs ~291), `the library shows a non-store copy under its own label`.
- [ ] **Step 2: Run** `cd gui && npm test` and `cd src-tauri && cargo test --locked`. Expected: FAIL.
- [ ] **Step 3: Implement** the files above, following how `gog` is handled in each. Run the `player-text` skill for every new string.
- [ ] **Step 4: Run** `cd gui && npm ci && npm run check && npm test && npm run build`, then `cd src-tauri && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`. Expected: PASS.

---

### Task 6: Docs and wording

**Files:**
- Modify: `docs/database/game-file-reference.md` (replace "Sideloaded games"; document `stores.non_store`, `official_patches`, the three `patches` cases; fix the "At a glance" paragraph), `docs/database/contributing.md`, `docs/database/database-overview.md`, `README.md` and `.claude/context/*.md` only where they mention sideloaded games or the store list
- Modify: comments in `src/game-database.sh` and `core/src/library.rs` that say "sideloaded game" for the shape (the launcher scanning keeps its name; reword as "a game added to a launcher by hand")

- [ ] **Step 1:** Edit the docs and comments. Load the `humanizer` skill on new docs text.
- [ ] **Step 2:** Run the `copy-editor` agent on the new label, "Official patches" lines and any new script output, as they render, and apply its rewrites.
- [ ] **Step 3:** `tools/build-wiki.py docs tools/profiler/README.md /tmp/wiki`. Expected: builds with no broken links.

---

### Task 7: Whole-branch check

- [ ] **Step 1:** Run the `preflight` skill (it picks the CI checks that match the changes), then `design-rule-reviewer` on the changed `src/` and `core/src/engine/` files.
- [ ] **Step 2:** Run `./dist/eax-restore-linux.sh` with `EAX_RESTORE_GAME_DATABASE_FILE=./game-database.json` against a Half-Life retail-style folder and a DS9 folder; the profile shows "Non-store copy", Half-Life's Verified rating, and Steam's Unsupported.
- [ ] **Step 3:** Report anything not run or failing, with its output.
