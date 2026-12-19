# Design: a "non-store copy" block beside Steam and GOG

Status: approved by the author on 2026-12-19.

## Context

A game profile can say how EAX behaves on a Steam or GOG copy, but nothing about a copy
that didn't come from a digital store: a retail disc, or a free community build such as
OldUnreal's Unreal. Two things follow.

- Half-Life is `unsupported` because Steam's 2013 update removed EAX. Its `eax.fix` says "use
  your pre-2013 retail install", but that is prose. A retail copy found by `hl.exe` has no
  rating of its own.
- Today's "sideloaded" shape (no `stores`, top-level `exe` + `marker_files`) is a separate kind of
  game with one game-wide rating. Only Heretic II, Halo: Combat Evolved and Star Trek DS9: The
  Fallen use it. They are test cases for games that will never be sold digitally.
  (The Steam Halo releases are remakes and would be separate files.)

Intended outcome: a third block, `stores.non_store`, that covers every copy not bought from a
store, retail or community alike (the database does not distinguish them). Sideloading stops
being a kind of game.

## Goals

- One model: every game has one or more blocks, and `steam`, `gog` and `non_store` sit side by side.
- A block rates its own copy. Half-Life: `steam` unsupported, `non_store` verified.
- A game valid with only `non_store` (the 3 test cases, plus 169 of 227 drafts with no stores yet)
  can gain `steam` or `gog` later by adding a block. Nothing else changes.
- Script (`src/`) and the Rust engine (`core/src/engine/`, `core/src/`) stay in step, as do the
  GUI and the editor form.

## Non-goals / anti-goals

- No retail-vs-community split.
- No rollback for `non_store` copies: no `rollback_steps`, `beta_branch`, `rollback_builds`.
- No `id`, no `delisted`, no `companion_apps` on `non_store` (no store to hold them).
- Not a way to guess a rating: a non-store copy of a game with no `non_store` block shows
  Unknown (decided with the author), not the game's top-level rating.
- No game-specific special cases in code. Everything lives in the database.

## Approaches considered

- **A. `stores.non_store` third block (chosen).** One model, per-block ratings, and a draft becomes a
  listed game by adding a block. Reaches schema, jq build, script, Rust and GUI.
- B. Keep today's sideload shape and add an overlay for non-store copies. Smaller migration, but
  two ways to say "not from a store", and drafts must choose one. Rejected.
- Rating fallback for a game with no `non_store` block: Unknown (chosen), inherit the game's rating
  or don't match at all (both rejected by the author).

## Design

**Data.** `stores.non_store` takes: `compatibility`, `problem`, `api`, `store_details`, `patches`,
`extra_exe_folders`, and one field only it has, `official_patches`: a list of
`{ title, version, url }`, all three required (`title` up to 80 characters, `url` like a
`patches` url, `version` a short string such as "1.1.1.0"). A store keeps its own build
patched, so only a disc copy needs them. It is display-only: the profile lists it under "Official
patches", and the script doesn't check the installed version. It's separate from `patches`,
which stays community patches and mods. An empty `{}` is valid and takes the game's rating, as an empty Steam block
does. `exe` and `marker_files` stay game-level; a game with a `non_store` block needs one of
them (marker files first, as `docs/database/game-file-reference.md` describes). The `stores`
schema allows `non_store`; the `store` definition makes `id` required only for `steam` and `gog`.
The 3 sideloaded games migrate to `"stores": { "non_store": {} }`.

**Matching.** Launcher and store ids still win. A copy counts as Steam when it sits in
`steamapps` and the game has a Steam block, as GOG when it comes from Heroic's GOG folders,
and as `non_store` when matched by marker files or exe and the game has a `non_store` block.
A match with no `non_store` block stays unlisted or Unknown, as decided.

**Engine.** `StoreKind` gains `NonStore` (key `non_store`). A copy found by marker files or exe with no store ID is `Some(NonStore)` (it was `None`); `None` stays only for an entry nothing was found for, or a copy the game has no `non_store` block for. The script's store key `"local"` (label "Retail") becomes `non_store`. Touches
`core/src/db.rs` (`Stores`), `library.rs`, `games.rs` (`store_of_copy`, build), `describe.rs`
(`key_of`, `offered`), and the matching code in `src/game-database.sh`. Both ports change together;
the oracle tests in `cargo test` compare them.

**GUI.** The library, game detail and install screens show a third store (player label to be
written with the copy-editor). The editor form gets a `non_store` section; rollback fields do not
appear in it. `gui/src-tauri/src/detail.rs` matches on store key, which currently defaults to Steam
for anything not `gog`.

**Build and docs.** `tools/game-database.jq` and the schema, then `tools/format-game-database.sh`
and `tools/build-game-database.sh`. Update `docs/database/game-file-reference.md` (replace the
"Sideloaded games" section), `contributing.md`, `database-overview.md` and README if they mention it.

## Community patches: game-level list, store overrides, `[]` means none

The author's call: keep the uncommitted rework (a game-level `patches` list and a per-store
list that replaces it), now with `non_store` as a third place to override.

- **Resolution:** a store's own `patches` key, when present, replaces the game's list for that
  store, and an explicit `[]` means no patches for that store. Only a store with no `patches`
  key inherits the game's list. So "Steam only" is a list in `steam` and none at the game level;
  "everything but Steam" is a game-level list plus `"patches": []` in `steam`.
- **Change to the uncommitted code:** `Game::patches` (`core/src/db.rs`) and `resolve_patches`
  (`tools/game-database.jq`) test whether the store has the key, not whether the list is empty.
  `Store` needs to tell "absent" from "empty" (`Option<Vec<Patch>>`, or keep `patch_list`
  and have the build always write it, empty included). The build keeps the flattened text copy for
  released scripts; an empty list leaves that text out.
- **Schema:** the store's `patches` description says that `[]` hides the game's list for this store.
  `non_store` accepts `patches` like the others.
- **Tests:** add bats and Rust cases: inherit, override, `[]` hides, `non_store` own list.
- **Docs:** `game-file-reference.md` explains the three cases.
- **Editor:** the store's patch list can be set to "none", which writes `[]`.


## What happens to "sideloading"

The word covers two things.

- **The game shape** (a game file with no `stores`): removed. Replaced by `stores.non_store`.
  Docs section "Sideloaded games" goes; `Found.store: None` and the "no store takes the game's
  rating" rule in `core/src/db.rs` go with it (a non-store copy now takes the `non_store` block's
  rating, or Unknown if the game has none).
- **The scanning** (Heroic "Add Game" `sideload_apps`, Steam non-Steam shortcuts, Irori sideload,
  Lutris, Bottles, Faugus; `Library::Sideload` in `core/src/library.rs`, `_scan_heroic_sideloads` and
  friends in `src/game-database.sh`): kept. It is how any hand-added game is found, GOG copies
  included, and how a non-store copy is found at all. Only the wording changes ("sideloaded
  game" in comments and docs becomes "a game added to a launcher by hand").

## Built database shape (released scripts)

Released scripts read the shipped `game-database.json` and treat `stores == {}` as a retail-only game
(`src/game-database.sh`: `matches`, `_SCAN_KEY_JQ`), and iterate `.stores[]`. So the build writes a
`non_store` block as a top-level `non_store` key of the built entry and leaves it out of `stores`.
A non-store-only game still has `stores: {}`, and old scripts keep working. New readers fold it back
(`entry0` in the script, `Game::store` in Rust) so `.stores[$store]` filters work for `non_store` too.

## Open / out of scope

- **Rollback outside Steam and Heroic is untested.** For Steam and GOG games run from Lutris,
  Bottles, Faugus or Irori, nobody has checked that the rollback flow works (reading
  `beta_branch` or the `buildId`). Separate follow-up: audit those launchers' rollback paths.
- Key `non_store` and player label "Non-store copy" are settled; the label still goes through the copy-editor.
- The in-progress game-level `patches` work in the working tree touches the same files. Build
  on top of it; don't revert it.
- Exe hashes for matching stay deferred.

## Verification

- `./build.sh && tests/run.sh` with new bats cases: a `non_store`-only game found by marker files
  and by exe; a Steam+`non_store` game where a copy outside `steamapps` is `non_store`; a game with no
  `non_store` block giving Unknown; Half-Life's two ratings; schema rejects `rollback_steps` and `id`
  on `non_store`.
- `cd core && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`.
- `cd gui && npm run check && npm test`, then the `src-tauri` cargo checks.
- Player text: `player-text` skill, humanizer, then `copy-editor` on the new label and prose.
- Run the script against a Half-Life retail folder and a DS9 folder.
