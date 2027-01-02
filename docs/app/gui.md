# EAX Restore

*About the desktop app.*

EAX Restore finds the classic games on your PC and brings back their EAX and DirectSound3D sound. You pick a game by its cover, check what will change and press one button. It's a separate program from [the script](../script/script.md), with its own version numbers.

![The Library, showing games as cover cards with their store, release year, audio API and EAX versions](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/app/library.png)

To install your first game, follow [Your first install with the app](app-first-install.md).

## Get it

1. Open the [releases page](https://github.com/tanuki2k/eax-restore-linux/releases) and find the newest release whose tag starts with `gui-v`.
2. Download `eax-restore-linux-gui-x86_64.AppImage`.
3. Run it:

```bash
chmod +x eax-restore-linux-gui-x86_64.AppImage
./eax-restore-linux-gui-x86_64.AppImage
```

If it says FUSE is missing, add `--appimage-extract-and-run` after the file name.

The same release has `eax-restore-linux-gui-x86_64`, the app without the AppImage wrapper. It needs fontconfig, xkbcommon and D-Bus (`fontconfig`, `libxkbcommon` and `dbus` on Arch; `libfontconfig1`, `libxkbcommon0` and `libdbus-1-3` on Debian and Ubuntu), plus your graphics driver's OpenGL.

Installing into a game also needs `curl` and `unzip`, `protontricks` for Steam games, and `winetricks` for other games.

When a newer version is out, a banner offers **Update now**. The app downloads it, checks it against its published checksum and offers to restart. `EAX_RESTORE_SKIP_UPDATE_CHECK=1` turns the check off.

## Library

The Library shows your games as cover cards or as a list, with each game's rating and whether EAX is restored on it. **All games**, **My library**, **Patched** and **Favourites** sit above the list, and **Filters** narrows it by rating, store, launcher (Steam, Heroic, Irori, Lutris, Bottles or Faugus) and audio API (DirectSound3D or OpenAL). The search allows for a typo, a skipped letter or initials, so "theif", "bshock" and "kotor" still find their games.

The **+** button adds a game the database doesn't know. Steam and GOG games don't need it. Add any other game to a launcher first, and the app lists it there. An install needs the game's Wine prefix, so launch the game once if the app asks you to.

## A game's page

Click a game to open its page. It says whether the game is ready to install and what to do first if it isn't, and **Check again** re-reads it.

![BioShock's page, showing its rating, EAX versions, install status and the choices the app will use](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/app/game-page.png)

| Tab | What's on it |
| --- | --- |
| Overview | Whether the game is ready, any known problem with your store's copy, and what the game is |
| Game settings | Changes to the game's own config files, such as switching EAX on |
| Optional | Extras that aren't needed for EAX |
| Patches | Patches for the game. The publisher's own are marked Official |
| Sources | The pages the profile is based on |
| Checks | What the app checked on your PC |
| Files | Opens the game folder or Wine prefix, or deletes the prefix after you type the game's name |

**Restore EAX** takes you through the install in steps. You choose the audio engine, builds and speakers, then the game's settings and optional extras if it has any. A review shows what will happen, and nothing changes until you press **Install**. A game with no settings or extras skips the review unless there's something to warn you about.

![The Restore EAX tab, with choices for the audio engine, build, architecture and runtimes](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/app/game-setup.png)

On a game with EAX restored, **Change setup** takes you back through the steps. You can also flip switches on the **Game settings** and **Optional** tabs and press **Apply changes**. **Update builds** swaps in newer builds, and **Uninstall** shows what it will remove before it does anything.

## Tools

![The Tools page, with a card for each tool](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/app/tools.png)

| Tool | What it does |
| --- | --- |
| VC++ runtime | Adds or removes the VC++ runtime in a game's Wine prefix |
| EAX Unified | Puts Creative's EAX Unified into a game's prefix |
| DirectMusic | Puts Microsoft's DirectMusic into a game's prefix, for games whose music is silent without it |
| Update builds | Swaps a game's DSOAL and OpenAL Soft files for the newest builds, changing nothing else |
| Sound logging | Turns the sound log on or off per game, and deletes log files |
| Uninstall | Uninstalls EAX from the games you tick, or deletes a game's Wine prefix |

Each tool lists the games it applies to. DirectMusic lists every game on the PC, with the ones known to need it first, and the box at the top of its list ticks only those. EAX Unified and DirectMusic can't be removed from their tool pages. Uninstalling from a game removes EAX Unified, but DirectMusic stays. Removing the VC++ runtime also removes a copy that was in the prefix before.

Steam, Heroic, Irori and Faugus have to be closed while the sound log changes. The app asks you to close an open one and reopens it afterwards.

## Settings

![The Library section of Settings, with the view, library sources and artwork choices](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/app/settings.png)

| Section | What's in it |
| --- | --- |
| Library | Which view the Library starts on, which launchers it reads, and the artwork key |
| Install defaults | DSOAL and OpenAL Soft builds, DLL override, speakers and VC++ runtime for new installs |
| Appearance | The colour theme. The default is Brass. |
| Storage | What the app has downloaded, a button to clear it, and the log and settings folders |
| Developer | Turns on [the Profile editor](profile-editor.md), or lets installs use game settings nobody has verified yet |
| About | The version, release notes and the projects the app is built on |
| Support | Ko-fi, PayPal and the project on GitHub |

## Artwork and what's sent online

The app downloads covers and the art behind a game's page from Steam or GOG, using the game's store ID. It doesn't use your launchers' saved art, so a game looks the same on each of your computers.

For games with only a wide banner, or no art, you can add a free [SteamGridDB](https://www.steamgriddb.com) key in Settings. The app then looks up a tall cover by the game's Steam ID, or by its name if it has none. **Change cover** on a game's page picks a different one. Without a key, nothing is sent to SteamGridDB. The key is kept in your desktop's wallet, or in `gui.json` (readable only by you) if no wallet is running.

## Where your files are kept

The AppImage keeps its settings, profile edits, covers, downloads and logs here:

```
~/.var/app/io.github.tanuki2k.eax-restore
```

The plain program uses the usual folders under `~/.config`, `~/.local/share` and `~/.local/state`, so the two don't share settings. Installed games are shared, and so is a SteamGridDB key in your wallet. See [How restoring works](../shared/how-restoring-works.md#using-the-app-and-the-script).

## Build it yourself

Install Rust, then `pkg-config` and the development packages for fontconfig, xkbcommon and D-Bus (`libfontconfig1-dev`, `libxkbcommon-dev` and `libdbus-1-dev` on Debian and Ubuntu). From a clone of the repository:

```bash
cd gui-native
cargo run --release
```
