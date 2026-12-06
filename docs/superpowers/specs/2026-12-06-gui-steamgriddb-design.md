# SteamGridDB covers: design

## Why

Some games have no tall cover art. Steam may only have the wide `header.jpg`, and GOG or
Heroic sideloads may have nothing. They show a stretched banner or a plain gradient in
the Library. SteamGridDB has community-made tall (600×900) grids for most games.

## Goals

- A game with no tall cover from Steam, Heroic or GOG gets a tall one from SteamGridDB.
- It's opt-in: the player pastes their own free SteamGridDB API key in Settings. With no
  key the app behaves exactly as it does now.
- Covers already kept as a wide header upgrade themselves once a key is set.

## Non-goals

- No bundled project key. No change to the game page layout. No choosing between
  several grids by hand. No animated or non-600×900 art. No exe-icon fallback.

## Approaches

1. **Player's own optional key (chosen by the user).** Nothing is sent anywhere until the
   player sets a key. A shared key in an open-source app would be public and rate-limited.
2. A bundled key. Rejected: anyone can extract and abuse it.
3. Both. Rejected: the bundled half carries the problems of option 2.

Compared with OptiScaler Client, which was the model: it searches SteamGridDB by name
only, as its last step, and takes the first hit. We look up by Steam id (exact) and use
the name search only for games with no Steam id, and only accept a result whose name
matches ours.

## Design

**Source order** for a game's cover, first hit wins (in `covers.rs`):
Heroic's own poster, Steam `library_600x900.jpg`, GOG's vertical cover, then, only with a
key, SteamGridDB, and last Steam's wide `header.jpg`. The header moves behind SteamGridDB
so a key can replace it; with no key the order is unchanged.

**SteamGridDB lookups** (`Authorization: Bearer <key>`, still images only):
- Game has a Steam id: `GET /api/v2/grids/steam/<id>?dimensions=600x900&types=static&limit=10`.
- No Steam id: `GET /api/v2/search/autocomplete/<name>`; take the first result whose name
  equals the game's name (case-insensitive), then `GET /api/v2/grids/game/<id>` with the
  same query. No matching name means no cover.
- Of the grids returned, prefer a `.jpg` over a `.png`, then the first. Download it,
  check it is an image, keep it as `<stem>.jpg` like any other cover.
- The key goes to curl on stdin (`curl -K -`), never in its arguments, so it isn't visible
  in the process list.

**Upgrading wide covers.** When the header is kept as a fallback, a `<stem>.wide` marker is
written beside it. With a key set, a game that has the marker is asked again (once a week,
like the existing empty-answer rule). On success the new cover replaces the header and the
marker is removed.

**The key** is stored in `gui.json` (the window's own settings file, beside the TUI's
`tui.json`) as `steamgriddb_key`, never in `tui.json`. Commands: `get_art_key` returns only
whether a key is set, never the key; `set_art_key(key)` saves it (trimmed; empty removes
it); a saved key triggers a cover fetch so the Library fills in.

**Settings.** A new group, "Artwork": a password-style field for the key with Save and
Remove, a line saying how to get a free key at steamgriddb.com, and a plain note that
with a key set, game ids or names are sent to SteamGridDB to find covers. Wording goes
through `player-text` and the copy-editor.

**Failures** are quiet: no key, no network, a 401 or 429, or no result all fall through to
the next source and, last, the gradient. A bad key shows nowhere but also costs nothing.

## Constraints

- The engine and the Bash script are untouched; this is `gui/` only.
- Network access goes through the injected `get` functions so tests never use it.
- Rust tests first; `cargo fmt --check`, clippy `-D warnings`, `cargo test --locked`,
  `npm run check`, `npm test`, `npm run build` stay green.

## Left to the builder

Exact function names, the JSON shape SteamGridDB returns (check against its API docs:
`data[].url`), and the Settings layout within the new group.
