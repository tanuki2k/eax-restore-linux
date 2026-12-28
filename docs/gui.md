# EAX Restore

EAX Restore is the desktop app for this project. It does the script's job in a window: it finds the classic games on your PC and restores their EAX sound. It's an early preview and isn't part of a stable release yet.

![EAX Restore's Library, showing games as cover cards with their store, release year, audio API and EAX versions](images/app/library.png)

## Get it

The app is built from the `dev` branch each night it has changed. Download `eax-restore-linux-gui-x86_64.AppImage` from the [nightly release](https://github.com/tanuki2k/eax-restore-linux/releases/tag/nightly), then run:

```bash
chmod +x eax-restore-linux-gui-x86_64.AppImage
./eax-restore-linux-gui-x86_64.AppImage
```

If it says FUSE is missing, add `--appimage-extract-and-run` after the file name when you run it.

The same release has `eax-restore-linux-gui-x86_64`, the app without the AppImage wrapper. It needs fontconfig, xkbcommon and D-Bus (`fontconfig`, `libxkbcommon` and `dbus` on Arch; `libfontconfig1`, `libxkbcommon0` and `libdbus-1-3` on Debian and Ubuntu), plus your graphics driver's OpenGL.

On start the app downloads the game database from GitHub, and uses its saved copy when you're offline. When a newer version is out, a banner offers **Update now**. The app downloads the new file, checks it against its published checksum and offers to restart. If it can't write to its own folder, it links to the releases page instead. `EAX_RESTORE_SKIP_UPDATE_CHECK=1` turns the check off, and a copy you build yourself never checks.

## Library

The Library shows your games as cover cards or as a list, with each game's rating and whether the fix is on it. **All games**, **My library**, **Patched** and **Favourites** sit above the list, and **Filters** narrows it by rating, store and launcher (Steam, Heroic, Irori, Lutris, Bottles or Faugus). The search allows for a typo, a skipped letter or initials, so "theif", "bshock" and "kotor" still find their games.

The **+** button adds a game the database doesn't know. Steam and GOG games don't need it, and any other game is best added to a launcher first. **Next** then lists the games you added to a launcher that the app doesn't recognise. An install needs the game's Wine prefix, so launch the game once if the app asks you to.

## A game's page

Click a game to open its page. It says whether the game is ready to install and what to do first if it isn't, and **Check again** re-reads it. The tabs hold the notes for your store's copy, the choices for this install, the settings it would change, the sources and the checks. A game on your PC also has a **Files** tab, which opens the game folder and Wine prefix, or deletes the prefix after you type the game's name.

Before an install or an uninstall, you see what will change. Nothing happens until you confirm, and questions that come up during the run (such as closing Steam) appear in the window.

A game with the fix can have its choices changed, be updated to newer builds with **Update builds**, or be uninstalled. Some games also have a sound log switch, with **Basic** and **Full** levels on games that use DSOAL.

## Tools

| Tool | What it does |
| --- | --- |
| Sound logging | Turns the sound log on or off per game, and deletes log files |
| VC++ runtime | Adds or removes the VC++ runtime in a game's Wine prefix |
| EAX Unified | Puts Creative's EAX Unified into a game's prefix |
| DirectMusic | Puts Microsoft's DirectMusic into a game's prefix, for games whose music is silent without it |
| Update builds | Swaps a game's DSOAL and OpenAL Soft files for the newest builds, changing nothing else |
| Uninstall | Uninstalls EAX from the games you tick, or deletes a game's Wine prefix |

Each tool lists the games it applies to. The EAX Unified and DirectMusic pages can't remove what they install. Uninstalling the fix from a game removes EAX Unified, but DirectMusic stays. Removing the VC++ runtime also removes a copy that was in the prefix before the app.

Steam, Heroic, Irori and Faugus have to be closed while the sound log changes. The app asks you to close an open one and reopens it afterwards. Lutris can stay open. Start the game again for the change to take effect.

## Settings

* **Library** chooses which launchers to read, and holds the artwork key described below, with a switch that turns SteamGridDB off without removing the key. Turning it off only stops new downloads, so artwork already saved still shows.
* **Install defaults** sets the defaults for new installs.
* **Appearance** picks a colour theme. The default is Brass.
* **Cache** shows what the app has downloaded and clears it.
* **Advanced** opens the log and settings folders, and turns on Editor mode.
* **Support** links to Ko-fi, PayPal and the project on GitHub.
* **About** shows the version, shows the welcome window again, opens the releases page, and credits the projects the app is built on.

## Artwork and what's sent online

EAX Restore downloads covers and the art behind a game's page from Steam or GOG, using the game's store ID. It doesn't use the art your launchers have saved, so a game looks the same on each of your computers. Downloading needs `curl`, and Steam and GOG are sent only the ID. Downloaded art is kept here:

```
~/.local/share/eax-restore-linux/covers
```

The AppImage keeps its covers in its own folder instead (see [Where your files are kept](#where-your-files-are-kept)).

For games with only a wide banner, or no art, you can add a free [SteamGridDB](https://www.steamgriddb.com) key in Settings. The app then looks up a tall cover by the game's Steam ID, or by its name if it has none. **Change cover** on a game's page picks a different one. Without a key, nothing is sent to SteamGridDB.

The key is kept in your desktop's wallet (the system secret store). With no wallet running, it goes in `gui.json`, which only your user can read.

## Where your files are kept

The AppImage keeps its settings, profile edits, covers, downloads and logs in its own folder:

```
~/.var/app/io.github.tanuki2k.eax-restore
```

The non-AppImage version uses the usual folders under `~/.config`, `~/.local/share` and `~/.local/state`, so if you have both, they don't share settings or profile edits. Your games are shared: EAX restored by one shows in the other, and either can uninstall it. They also share the SteamGridDB key in your desktop's wallet.

## The profile editor

Switch on **Editor mode** to write and fix game profiles, and to send them to the project as pull requests. [The profile editor](database/profile-editor.md) explains it.

## What it can't do yet

The editor has no AI helpers, so you write titles, descriptions and reasons yourself.

## Build it yourself

Install Rust, then the development packages for fontconfig, xkbcommon and D-Bus, plus `pkg-config`. On Debian and Ubuntu these are `libfontconfig1-dev`, `libxkbcommon-dev`, `libdbus-1-dev` and `pkg-config`. From a clone of the repository:

```bash
cd gui-native
cargo run --release
```
