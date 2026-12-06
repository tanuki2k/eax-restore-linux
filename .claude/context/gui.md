# The GUI

Moved out of CLAUDE.md so it isn't loaded into every session; CLAUDE.md says when to read it.

- **What it is:** a Tauri 2 window (`gui/`) with a Svelte 5 front end. It does what the
  TUI does, in a grid or list library. Design: `docs/superpowers/specs/2026-12-05-gui-design.md`.
- **Layout:** `gui/src-tauri/` is the Rust side (its own Cargo package and `Cargo.lock`,
  not part of a workspace, so `cd tui && cargo ...` and the oracle tests are untouched).
  `gui/src/` is the Svelte side: `lib/` (strings, api, filter, tokens), `components/`,
  `screens/`.
- **The engine is the TUI's:** `gui/src-tauri` depends on the `eax-restore` crate in
  `tui/` by path. The GUI never reimplements the engine, and it never runs the Bash
  script. A change to engine behaviour goes in bash and Rust as CLAUDE.md says, and the
  GUI picks it up.
- **Rust side:** `model.rs` (a game as a card), `art.rs` (cover art from Steam's and
  Heroic's own caches; no outside requests), `detail.rs` (the game page), `settings.rs`
  (the settings rows, served from the TUI's `prefs_screen::Field`), `state.rs` (plain
  functions over paths, where the tests are), `commands.rs` (thin wrappers the window calls).
- **Shared settings file:** the GUI and TUI both use `~/.config/eax-restore-linux/tui.json`.
  `state::update_prefs` re-reads it, changes one field and writes it back, so a favourite
  the TUI added and a field a newer TUI wrote are kept. A file it can't parse is left alone.
- **Words:** every string a player reads is in `gui/src/lib/strings.ts`, except what the
  Rust side returns as errors and what comes from the TUI's settings rows. Run the
  `player-text` skill and the `copy-editor` agent on all three.
- **Run:** `cd gui && cargo tauri dev` (needs `cargo install tauri-cli --version '^2'`
  and Node). The database is fetched on start, as the TUI does; `EAX_RESTORE_GAME_DATABASE_FILE`
  names a file instead.
- **Gates, as `.github/workflows/gui.yml` runs them** (frontend first, because the Rust build
  embeds `gui/dist`): `cd gui && npm ci && npm run check && npm test && npm run build`, then
  `cd gui/src-tauri && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings
  && cargo test --locked`.
- **Pins:** `svelte-check` crashes on TypeScript 7, so `typescript` stays on `^5`.
- **Not built yet:** install, change and uninstall; Tools and per-game extras; Add a game;
  the profile editor. See the plan files in `docs/superpowers/plans/`.
