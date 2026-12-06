# SteamGridDB Covers Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fetch tall covers from SteamGridDB, with the player's own optional API key, for games that have no tall cover from Steam, Heroic or GOG.

**Architecture:** `covers.rs` gains SteamGridDB as a source behind a key, moves Steam's wide header behind it, and marks header-only covers so a key can upgrade them. The key lives in `gui.json` and never leaves the Rust side. Settings gets an Artwork group to set or remove it.

**Tech Stack:** Rust (Tauri 2 backend, `serde_json`, `curl`), Svelte 5, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-06-gui-steamgriddb-design.md`

## Global Constraints

- Network access only through injected closures; tests never touch the network.
- The key never appears in a curl argument (use `curl -K -` with the config on stdin), never in logs, never returned to the window. `get_art_key` returns a bool.
- With no key the source order and behaviour are unchanged from today.
- SteamGridDB calls: base `https://www.steamgriddb.com/api/v2`, header `Authorization: Bearer <key>`; grids query `?dimensions=600x900&types=static&limit=10`; response shape `{"success":true,"data":[{"url":"…"}]}`; search `/search/autocomplete/<url-encoded name>` returns `data[]` of `{id, name}`.
- Player-facing text goes through the `player-text` skill, the humanizer and the `copy-editor` agent. Australian spelling.
- Commit from the repo root with `git commit -- <paths>`. Gates: `cd gui/src-tauri && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`, then `cd gui && npm run check && npm test && npm run build`.

## Review Focus

- A name search must not take a wrong game: a result whose name differs from ours is rejected (test).
- A 401, 429, malformed JSON, an empty `data` list, or a non-image download all fall through to the next source without error.
- The key with quotes, spaces or a newline pasted in can't break the curl config or inject options (test the config builder).
- An empty or whitespace key removes the key, and a removed key stops all SteamGridDB calls.
- A game whose header-only cover is upgraded keeps the header if SteamGridDB finds nothing, and isn't asked again for a week.

---

### Task 1: SteamGridDB source in `covers.rs`

**Files:**
- Modify: `gui/src-tauri/src/covers.rs`, `gui/src-tauri/src/state.rs` (callers of `fetch`, `Want::of`)
- Test: `gui/src-tauri/src/covers.rs` (its `tests` module)

**Interfaces:**
- Produces:
  - `Want.name: Option<String>` (the game's name from the database entry; filled by `Want::of`)
  - `pub type GetAuth<'a> = &'a dyn Fn(&str, &str) -> Option<Vec<u8>>;` (url, key)
  - `pub fn fetch(home: &Path, wants: &[Want], get: &dyn Fn(&str) -> Option<Vec<u8>>, sgdb: Option<(&str, GetAuth)>) -> usize`
  - `pub fn needs_download(home: &Path, w: &Want, has_key: bool) -> bool` (true also for a header-only cover with a `.wide` marker when `has_key` and the weekly retry allows)
  - `pub fn curl_auth(url: &str, key: &str) -> Option<Vec<u8>>`
  - `fn curl_config(url: &str, key: &str) -> Option<String>` (None if either contains a newline, quote or backslash)
  - `fn sgdb_cover(w: &Want, key: &str, get: GetAuth, image: &dyn Fn(&str) -> Option<Vec<u8>>) -> Option<Vec<u8>>`

- [ ] **Step 1:** Write failing tests in `covers.rs`: (a) a Steam game with no 600×900 but a header and a key gets the SteamGridDB grid (`/grids/steam/<id>?dimensions=600x900&types=static&limit=10` called with the key) and the header isn't downloaded; (b) with no key the header is used as before and `<stem>.wide` is written; (c) a `.wide` cover plus a key makes `needs_download` true, a successful upgrade replaces the file and removes `.wide`; (d) an upgrade that finds nothing keeps the header and writes `<stem>.none` so it waits a week; (e) a game with no Steam id searches by name and takes only a result whose name equals the game's name, case-insensitively; (f) a `.png` grid is passed over for a `.jpg` one in the same list; (g) 401/empty `data`/bad JSON/non-image bytes all return nothing and fall through to the header; (h) `curl_config` rejects a key containing a newline, quote or backslash and otherwise returns `header = "Authorization: Bearer <key>"` and `url = "<url>"` lines.
- [ ] **Step 2:** Run `cd gui/src-tauri && cargo test --locked covers`. Expected: FAIL (compile errors, missing items).
- [ ] **Step 3:** Implement `Want.name`, `sgdb_cover`, the reordered `download` (Heroic poster, Steam `library_600x900`, GOG vertical cover, SteamGridDB when a key is given, Steam `header.jpg` last, returning whether the header was used so `fetch` writes the `.wide` marker), `needs_download(.., has_key)`, `curl_config`, `curl_auth` (spawn `curl -fsSL --connect-timeout 5 --max-time 20 -K -` with the config on stdin). Update `state.rs` callers to pass `None` for now so the crate builds.
- [ ] **Step 4:** Run `cargo test --locked covers`. Expected: PASS. Then the full Rust gates. Expected: green.
- [ ] **Step 5:** Commit: `git commit -m "Fetch tall covers from SteamGridDB when a key is set" -- gui/src-tauri/src`.

### Task 2: Key storage and commands

**Files:**
- Create: `gui/src-tauri/src/artkey.rs` (declare `mod artkey;` in `lib.rs`)
- Modify: `gui/src-tauri/src/state.rs`, `gui/src-tauri/src/commands.rs`, `gui/src-tauri/src/lib.rs`, `gui/src/lib/api.ts`
- Test: `gui/src-tauri/src/artkey.rs`, `gui/src-tauri/src/state.rs`

**Interfaces:**
- Consumes: Task 1's `fetch(.., sgdb)` and `curl_auth`; `AppState.gui_config: PathBuf` (the `gui.json` path used by the editor).
- Produces:
  - `artkey::load(file: &Path) -> Option<String>` (the `steamgriddb_key` string, trimmed; None when missing or empty)
  - `artkey::save(file: &Path, key: &str) -> Result<(), String>` (trims; empty removes the field; keeps every other key in the file, writes atomically like `editor/config.rs`; error if the key has a newline)
  - commands `get_art_key() -> bool` and `set_art_key(key: String) -> Result<bool, String>`
  - `state::fetch_covers(home, own_db, get, sgdb: Option<(&str, GetAuth)>)`, which includes entries whose cover is header-only (`.wide` marker) when a key is given, even though `poster_for` finds a file
  - `api.ts`: `getArtKey(): Promise<boolean>`, `setArtKey(key: string): Promise<boolean>`

- [ ] **Step 1:** Write failing tests: `artkey` round trip; an empty key removes it; an `editor` block already in `gui.json` survives a save; a newline in the key is refused; `state::fetch_covers` with a key asks SteamGridDB for a header-only game and not for a game that already has a tall cover.
- [ ] **Step 2:** Run `cargo test --locked artkey state`. Expected: FAIL.
- [ ] **Step 3:** Implement `artkey.rs`, the two commands (register in `lib.rs`), pass the saved key into `state::fetch_covers` from the `fetch_covers` command with `crate::covers::curl_auth`, and add the two `api.ts` wrappers.
- [ ] **Step 4:** Run the full Rust gates and `npm run check`. Expected: green.
- [ ] **Step 5:** Commit: `git commit -m "Store the SteamGridDB key and use it for covers" -- gui/src-tauri/src gui/src/lib/api.ts`.

### Task 3: Artwork group in Settings

**Files:**
- Modify: `gui/src/screens/Settings.svelte`, `gui/src/lib/strings.ts`
- Create: `gui/src/components/ArtworkSettings.svelte`

**Interfaces:**
- Consumes: `getArtKey`, `setArtKey`, `fetchCovers` from `api.ts`; `Card`, `Row`, `Button` from `components/ui/`.
- Produces: an "Artwork" group under Settings.

- [ ] **Step 1:** Write strings in `strings.ts` as `artwork: { heading, keyLabel, keySet, keyHelp, save, remove, sends, saved, removed }` through the `player-text` skill: the field is a password input; shows "A key is saved" when set (never the key); a line on how to get a free key at steamgriddb.com; and the note that with a key set, game ids or names are sent to SteamGridDB to find covers.
- [ ] **Step 2:** Build `ArtworkSettings.svelte`: save calls `setArtKey` then `fetchCovers()` so the Library fills in; remove calls `setArtKey("")`; errors show inline. Place it in `Settings.svelte` after the Installs group.
- [ ] **Step 3:** Run `npm run check && npm test && npm run build`. Expected: green. Run the `copy-editor` agent on the new strings and apply its rewrites.
- [ ] **Step 4:** Commit: `git commit -m "Add the Artwork group to Settings" -- gui/src`.

### Task 4: Docs

**Files:**
- Modify: `docs/gui.md`, `.claude/context/gui.md`

- [ ] **Step 1:** In both files add: the source order, the opt-in key (where it's stored, that the window never reads it back, what is sent to SteamGridDB), and the `.wide` upgrade.
- [ ] **Step 2:** Run all gates. Expected: green. Commit: `git commit -m "Document SteamGridDB covers" -- docs/gui.md .claude/context/gui.md`.
