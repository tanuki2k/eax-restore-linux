# The GUI

A desktop window for the same job as the script and the terminal app: find the classic games on your PC and restore their EAX sound. It's a preview, so it can only look so far.

## What it does now

- Lists your games as a grid of covers or as a list, with the game's rating and whether the fix is on it.
- Searches, sorts and filters the list, and keeps your favourites. They're the same favourites the terminal app shows.
- Opens a game's page with what the database says about it and about each store's copy.
- Installs the fix into a game, changes its choices later, and uninstalls it. You see what will change before anything does, and the answers it asks for during an install (such as closing Steam) come up in the window.
- Has a Settings page with the same defaults as the terminal app's settings screen. Change one in either and the other shows it.

Covers come from the art Steam and Heroic have already saved on your PC. For a game neither has art for, the app downloads one once, from Steam's image server by the game's Steam id, or from GOG's by its GOG id, and keeps it in `~/.local/share/eax-restore-linux/covers`. That needs `curl`, and the only thing it sends is that id. A game that has no art anywhere is asked about again after a week, and until then gets a plain coloured cover with its name.

## What it can't do yet

The Tools page, per-game extras, adding a game by hand and the profile editor. Use the script or the terminal app for those.

## Running it

It isn't packaged yet. From a clone of the repository, with Rust and Node installed:

```
cargo install tauri-cli --version '^2'
cd gui
npm install
cargo tauri dev
```

On start it downloads the game database from GitHub, as the terminal app does, and uses its saved copy when you're offline.
