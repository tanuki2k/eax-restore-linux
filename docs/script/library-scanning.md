# Library scanning and the game database

When you start an install, the script can scan your game libraries for games it recognises. You pick one from the list instead of hunting for its folder.

What it recognises comes from the [game database](../database/database-overview.md), a community-maintained list the script downloads on every run.

## Where it looks

* Steam, native, Flatpak or Snap, in every library folder it knows about. A game that's still downloading shows up once Steam has finished installing it.
* Heroic, native or Flatpak, for GOG and Epic games and the ones you added yourself.
* Irori, native, Flatpak or relocated, for the GOG games you installed through it and the ones you added yourself.
* Lutris, Bottles and Faugus, native or Flatpak, for the Windows games they run.
* Games added by hand: Steam's **Add a Non-Steam Game** and Heroic's **Add Game**.

Each row in the list is named after the launcher that has the game, for example "(Heroic)" or "(Lutris)", and Steam's games say "(Steam)". A game that two launchers have gets a row for each. The row you pick decides which launcher the script sets the game up through.

Steam, Heroic and Irori's GOG games are matched by their store IDs. For the games you added to Irori yourself, and for the other three launchers, the script reads the GOG ID from the game's own folder when it's a GOG install, and otherwise matches the `.exe` the launcher starts against the one the database names.

The script also takes the Wine prefix and the Wine version from the launcher, so the DLL override is written with the same Wine the game runs on. For a Faugus game the override goes in the game's launch arguments, and for a Lutris game in its DLL overrides under Runner options. Bottles has no such setting the script edits, so for its games the override goes in the prefix's registry.

Lutris keeps its game list in a small database. The script reads it with `sqlite3` if that's installed. Without it, a Lutris game whose `.exe` path is relative to the game's folder can't be found, and you'll need to type its path.

## What a game's entry gives you

If the game is in the database, the install can do a lot more than copy files:

* show a "heads up" with anything worth knowing about the game before you start
* warn you when an install wouldn't do anything, for example because the game has no EAX to restore
* tell you when a game has been delisted from a store
* skip the guessing about whether the game uses DirectSound3D or OpenAL
* offer changes to the game's own settings, which is where most of the benefit comes from

That last one needs an explanation. Plenty of games ship with EAX turned off in their config files, or load their own copy of an audio library instead of the one the script installs. The entry lists those settings. For each one the script shows the file, the value it has now and the value it would set, and applies the ones you accept. Audio settings go in together, once you agree. Optional ones, like a fix for Quake 4's low-resolution textures, are offered one at a time, and only if you want to look through them.

## Compatibility

Every game in the database has a compatibility rating: Verified, Playable, Unsupported or Unknown. The game's profile shows it, one per store when the stores differ. The [database overview](../database/database-overview.md#compatibility) explains each one.

* **Unknown** games, the ones nobody has checked on a real install yet, are left out of the scan and the install, so they're treated as having no entry. Set `EAX_RESTORE_UNKNOWN_GAMES=1` to include them.
* **Unsupported** games show up in the scan, but the install stops and says why, because there's no EAX for the script to restore in that build.

Single settings can be unverified too, even in a verified game. Those stay hidden unless you set `EAX_RESTORE_UNVERIFIED_SETTINGS=1`, and then they're marked "(unverified)". See [Environment variables](environment-variables.md).

## When your game isn't in the database

The list is small and checked by hand, so plenty of EAX games aren't on it. The install still works, and the script falls back in two steps.

First it reads the game's own `.exe` and `.dll` files for references to OpenAL or DirectSound, to guess which one the game uses. This is less reliable than the database, and the script tells you so.

If that doesn't settle it, or you skip it, the script asks you to choose between DirectSound3D with DSOAL and native OpenAL. DirectSound3D is the default. That prompt is the only way to pick OpenAL for a game nothing could identify.

> [!NOTE]
> The scan only finds games that are in the database. If yours isn't listed, choose the option under the list to type its path yourself.

### A folder more than one launcher has

A folder you type in has no scan row to say which launcher runs it. If only one launcher has the folder, the script uses it. If more than one does, say Heroic and Lutris, it lists them and asks which to set the game up through. The desktop app's Add folder screen asks the same way. A Steam folder is always Steam's, so it never asks.

## Retail and CD copies

The scanner can't see a game that no launcher knows about, because there's no library to read. A retail copy of Half-Life from a disc, running in a Wine prefix you set up yourself, is an example. Adding it to Steam, Heroic, Lutris, Bottles, Faugus or Irori is enough for the scan to find it, as long as the database can tell which game it is, by its files or the name of its `.exe`. It's then listed as a non-store copy, and uses the rating of the game's non-store profile if it has one. Otherwise the install still handles it. Point the script at the folder with the game's `.exe` and give it the prefix path when it asks.

## Adding or fixing a game

The [Add a game tutorial](../tutorials/add-a-game.md) walks through it, and [Contributing a game](../database/contributing.md) has the rules.
