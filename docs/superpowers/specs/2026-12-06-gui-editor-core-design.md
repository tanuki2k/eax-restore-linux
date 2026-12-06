# GUI profile editor, core: design

Milestone 2 of `2026-12-05-gui-design.md`. That doc has the look (Editor mode, its
sidebar, the banner) and the three-milestone split. This one decides how the
editor's backend and data work.

## Intent

The profile editor (`tools/profiler`, Python, a local web page) is how game
entries in the database get written and fixed. The GUI is meant to replace it,
for the maintainer and for a person who has just downloaded the app and has
never used git. Both use the same Editor mode, switched on in Settings (off by
default).

## Who it's for

- **A first-time contributor.** Owns a classic game, has downloaded the app, has
  no clone, no terminal, no `jq`, no Python, no `gh`. They add a game or fix one.
- **The maintainer** (the user). Edits a clone directly, rebuilds
  `game-database.json`, moves entries between drafts and the database. The GUI
  replaces the Python editor for them too, once milestone 3 has shipped.

## Goals

- Edit any game file with forms built from `data/schema.json`, validation as you
  type, and a "Write these changes?" preview showing the exact change to the file.
- Work with no clone and no `jq`: the app owns a copy of the game files.
- Work on a clone when one is named, with the maintainer's tools: build status,
  Rebuild database, Move to drafts, Move to database.
- Write each file in the same canonical form the repo's formatter writes, byte
  for byte, so a contributor's diff never shows formatting noise.

## Non-goals (milestone 2)

- AI buttons, Submit (through `gh` or the browser), Manage installs
  (`cleanup.py`), the update banner and the theme switch. Milestone 3.
- A Rust port of the database build (`built_entry`, `splice_entry`). The build
  stays in `jq` and `tools/build-game-database.sh`.
- Replacing the repo's own scripts. `tools/format-game-database.sh` and the build
  keep working and keep being what CI and the script's contributors use.

## Anti-goals

- A second formatter that drifts from the repo's. If the Rust and `jq` outputs
  ever differ on a real file, that's a failure even if the editor "works".
- An editor that needs git. Git is used only where it already is (Move in a clone
  that has tracked the file).
- Surprising loss of a contributor's unsent edits when the game files refresh.

## Approaches considered

- **A. Shell out to `jq` and the repo's scripts for everything.** Cheapest, but a
  downloaded app has no `jq`, scripts or repo. Fails the first-time contributor.
- **B. Port all of `tools/game-database.jq` to Rust.** One language, no `jq`. But
  CI and the script's own tools still run the `jq` build, so there'd be two builds
  to keep identical, and the build half only the maintainer uses.
- **C. Port the formatter only; the build stays in `jq`.** Chosen by the user.
  The formatter (`normalize_*`, `compact`, `render`, `render_game`; about 60
  lines) is what every user needs. Build status and Rebuild call the repo's
  `jq` scripts, which the maintainer has. Porting the build later stays possible.

## Design

**One folder of game files, two homes.** The editor works on a "games folder"
with the repo's own layout: `data/schema.json`, `data/games/`, `data/drafts/`
(so each file's `"$schema": "../schema.json"` stays correct).

- *The app's own copy* (default), in `~/.local/share/eax-restore-linux/editor/`.
  The first time Editor mode opens, the app downloads the `dev` branch tarball
  with `curl` and extracts only `data/`. "Update game files" in Settings fetches
  again; a file the contributor has edited is never overwritten, and the update
  says which ones it skipped.
- *A clone*, when Settings → Profile names a folder. It's accepted only if it has
  `data/schema.json`, `data/games`, and `tools/build-game-database.sh`. Saves
  write straight into the clone. Nothing here runs `git` except Move on a file
  git tracks, as the Python editor does.

**Rust side**, in a new `editor/` module in `gui/src-tauri` (not the engine crate;
it isn't engine behaviour and the TUI may be dropped). Pieces:

- `format`: `normalize_game` and `render_game` ported from the jq. Counts
  characters, not bytes, where jq's `length` does; escapes strings as `tojson`
  does. Key order uses serde_json's `preserve_order`.
- `store`: list games (with name, rating, store ids, setting counts), load, save,
  new stub, promote (move between `games` and `drafts`). Save writes only the one
  file (the Python editor reformatted every file each save), drops `id`, and keeps
  an invalid entry as a draft in progress, returning its errors.
- `validate`: JSON Schema draft 2020-12 from `data/schema.json`, plus the one rule
  the schema can't state (a setting's `changes` may only name files in
  `game_config.files`). Messages are the crate's, in the same `where: message`
  shape; their wording needn't match Python's.
- `diff`: a unified diff of the saved file against the canonical new text.
- `build` (clone mode only): build status per game (current, changed with the
  top-level fields that differ, new, draft), stale entries, and Rebuild database,
  by running the clone's `jq` code and `tools/build-game-database.sh`. Hidden when
  there's no clone or no `jq`.

**Frontend** in Svelte: the Editor-mode shell from the first spec; forms generated
from the schema (the logic in `tools/profiler/web/app.js`, about 1,000 lines, is
the reference); the live JSON preview; the Problems list that jumps to a field;
the "Write these changes?" dialog; Verified buttons with counts; reorder settings
and sources; move a setting between Audio and Optional; Add game; and, in clone
mode, build tags, Rebuild database, Move to drafts and Move to database.

**Tests.** The Rust formatter is checked against the repo's own: every file in
`data/games` and `data/drafts` must format to itself byte for byte; the same files
with keys shuffled, empty fields added and `$schema` removed must format to the
original; where `jq` exists the test also runs `tools/game-database.jq` on the
shuffled input and compares (skipped, not failed, without `jq`; CI has it). Store,
validate and diff are tested on a temporary games folder. The Python editor's own
tests (`tools/profiler/tests`) are the list of behaviours to match.

## Constraints

- No `jq`, Python, `gh` or git needed for the first-time contributor path.
- The Python profiler stays supported until milestone 3 ships (spec).
- Player-facing text follows the `player-text` rules; GUI code uses no ratatui or
  crossterm types.
- Never write outside the games folder.

## Decisions made by the user

- Who it's for: a first-time contributor with no git, and the maintainer too.
- Approach C: port the formatter to Rust; the build stays in `jq`.
- The GUI replaces the Python editor for the maintainer as well.
- No milestone is released until all three are done (2026-12-06), so milestone 2
  ships without Submit. A newcomer can edit but can't send an entry in until
  milestone 3. Nothing is pushed in the meantime.

## My calls (the user can overrule any of these)

- **What "edited" means for the refresh rule.** The app records each file's hash
  as downloaded, in `editor/baseline.json` beside the copy. A file whose hash
  differs from its baseline counts as edited, and the update leaves it alone.
  Reason: the only way to tell the contributor's changes from upstream's.
- **The tarball is untrusted input.** Only paths under `data/` are extracted;
  `..`, absolute paths and links are skipped. Reason: it comes from the network.
- **Offline on the first open.** The editor says it needs the internet once to
  fetch the game files, and offers Try again. Later opens work offline.
- **New games** go in `data/games/` with no compatibility (Unknown), as the Python
  editor's Add game does, so a contributor's new entry is in the same place a
  maintainer would put it.

## How the work is split

Plan 5 (`docs/superpowers/plans/2026-12-06-gui-editor-core.md`) builds the backend, the
settings, the list and a raw-JSON edit with the write preview, and the clone tools. A second plan
adds the forms generated from the schema, the live JSON preview, the Problems list that jumps to
a field, Verified buttons, reordering and the full Add game form.

## Left to the builder

The exact layout and styling (the mockups and `docs/superpowers/specs/2026-12-05-gui-design.md`
decide the look); how to cache the schema; the order of tasks; which diff and
JSON Schema crates to use (any maintained ones that pass the tests).
