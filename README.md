<div align="center">

# EAX Restore for Linux

**Bring back EAX and DirectSound3D audio in classic Windows games on Steam/Proton, and on GOG through Heroic, Lutris, Bottles, Faugus or Irori.**

[![App release](https://img.shields.io/github/v/release/tanuki2k/eax-restore-linux?filter=gui-v*&label=app)](https://github.com/tanuki2k/eax-restore-linux/releases)
[![Script release](https://img.shields.io/github/v/release/tanuki2k/eax-restore-linux?filter=v*&label=script)](https://github.com/tanuki2k/eax-restore-linux/releases/latest)
[![License](https://img.shields.io/github/license/tanuki2k/eax-restore-linux)](LICENSE)

[What it does](#what-it-does) · [The app](#eax-restore-the-desktop-app) · [The script](#the-script) · [Steam Deck](#steam-deck) · [Docs](#documentation)

<img src="docs/images/app/library.png" alt="EAX Restore's Library, showing games as cover cards with their store, release year, audio API and EAX versions">

</div>

## What it does

Games from the late 90s and early 2000s used DirectSound3D and Creative's EAX for spatial audio and environmental reverb. Walk into a cave and the echoes change. Put a thick wall between you and a guard and his footsteps get muffled. *Thief: The Dark Project*, *F.E.A.R.*, *Max Payne 2* and *Star Wars: Knights of the Old Republic* all did this, and on a modern system you mostly don't hear it.

Windows no longer supports that old hardware pipeline, and neither do Proton or Wine, so the games' advanced audio options are usually greyed out. EAX Restore puts **[DSOAL](https://github.com/kcat/dsoal)** and **[OpenAL Soft](https://github.com/kcat/openal-soft)** into your game folder and Wine prefix. They turn the game's old EAX calls into ordinary OpenAL, so the game unlocks its audio options and your CPU does the 3D processing.

Anything it replaces is backed up first, and uninstalling puts everything back. It comes as a [desktop app](#eax-restore-the-desktop-app) and as a [script](#the-script).

> [!WARNING]
> I've tested this on a range of games and launchers, but use it at your own risk. If you hit a bug, please report it on the issue tracker.

## EAX Restore, the desktop app

* **Gets EAX working with less effort.** The app installs the audio files a game needs, and for many games it can switch EAX on in the game's own settings too. The goal is to do that for every game.
* **Finds the games you already have** in Steam, Heroic, Irori, Lutris, Bottles and Faugus, along with each one's Wine prefix.
* **Warns you before you waste your time.** It tells you when EAX can't be restored in a game, and gives rollback steps for games where an update removed it.
* **Handles the fiddly extras.** It can add the VC++ runtime, EAX Unified, DirectMusic and other workarounds that some games need to make sound or stop crashing.
* **Safe to try.** You see what will change before anything happens, replaced files are backed up, and uninstalling puts them back.
* **Stays up to date without reinstalling.** Swap a game to the newest DSOAL and OpenAL Soft and keep the rest of your setup.
* **Add the games it's missing.** The built-in profile editor lets you write a game profile in forms and send it to the project.

![BioShock's page, showing its rating, EAX versions, install status and the choices the app will use](docs/images/app/game-page.png)

### Download

Open the [releases page](https://github.com/tanuki2k/eax-restore-linux/releases), find the newest release whose tag starts with `gui-v`, and download `eax-restore-linux-gui-x86_64.AppImage`. Then run it:

```bash
chmod +x eax-restore-linux-gui-x86_64.AppImage
./eax-restore-linux-gui-x86_64.AppImage
```

If it says FUSE is missing, add `--appimage-extract-and-run` after the file name. Installing into a game needs `curl` and `unzip`, `protontricks` for Steam games and `winetricks` for other games.

The app updates itself from a banner when a new version is out. The [app guide](docs/app/gui.md) covers everything it does, and [Your first install with the app](docs/app/app-first-install.md) walks you through one game.

## The script

The script does the same job in a terminal, and has its own version numbers. It needs `curl`, `unzip`, `file`, `grep`, `awk` and `jq`, plus `protontricks` for Steam games or `winetricks` and `wine` for GOG games. It offers to install what's missing on apt, pacman and dnf systems.

```bash
curl -LO https://github.com/tanuki2k/eax-restore-linux/raw/main/eax-restore-linux.sh
chmod +x eax-restore-linux.sh
./eax-restore-linux.sh
```

This downloads a small launcher that fetches the latest release, checks it and runs it, so you need a connection each time.

<img src="docs/images/script/main-menu.png" width="600" alt="The script in a terminal: it has found the tools it needs and shows its main menu, with choices to scan your game libraries, pick a folder, uninstall or open Tools">

To try unreleased changes, there's an optional [development build of the script](https://github.com/tanuki2k/eax-restore-linux/releases/tag/nightly), built each night the code has changed. It's unsupported.

The main menu scans your libraries for games, or takes a folder you choose. It asks everything first and changes nothing until you answer "Proceed?". [How it works](docs/script/how-it-works.md) goes through each step.

### Steam Deck

In Desktop Mode you can skip the terminal.

1. Switch to Desktop Mode and download [`eax-restore-linux.desktop`](https://github.com/tanuki2k/eax-restore-linux/releases/latest/download/eax-restore-linux.desktop) to your Desktop or Downloads folder.
2. In Dolphin, right-click it, open Properties → Permissions and turn on **Allow Executing File as Program**.
3. Double-click it and choose **Execute**.

It downloads the newest script to `~/eax-restore-linux.sh` and runs it in a terminal. The script refuses to run in Gaming Mode.

### Uninstall

Run the script, choose **[U]ninstall the EAX fix** and give it the game's folder. It puts your original files and settings back, and asks before it changes anything. The app can also uninstall what the script installed, and the other way round.

## Documentation

| The app | The script | Both |
| --- | --- | --- |
| [App guide](docs/app/gui.md) | [The script](docs/script/script.md) | [How restoring works](docs/shared/how-restoring-works.md) |
| [First install](docs/app/app-first-install.md) | [First install](docs/script/first-install.md) | [Troubleshooting](docs/shared/troubleshooting.md) |
| [Profile editor](docs/app/profile-editor.md) | [How it works](docs/script/how-it-works.md) | [The game database](docs/database/database-overview.md) |
| | [Environment variables](docs/script/environment-variables.md) | [Add a game](docs/database/add-a-game.md) |

The [roadmap](docs/roadmap.md) says where the project is heading. The same pages are on the project's wiki.

### Why I made it

Setting up DSOAL by hand works, but it takes a lot of steps: hunting down the right files, copying them to the right places, editing the registry. kevinlekiller's **[reshade-steam-proton](https://github.com/kevinlekiller/reshade-steam-proton)** showed me this kind of thing could be automated. I'm not a coder, so I built the first version with Google Gemini, and it has kept growing with Claude's help.

There was also a terminal app. It's no longer developed, and it's archived at [eax-restore-tui](https://github.com/tanuki2k/eax-restore-tui).

## Credits

The script deploys other people's work:

* **kcat (Christopher Robinson)** writes [DSOAL](https://github.com/kcat/dsoal) and [OpenAL Soft](https://github.com/kcat/openal-soft). The script uses kcat's own builds: a tested DSOAL revision pinned from the [`archive`](https://github.com/kcat/dsoal/releases/tag/archive) release, or the newest `latest-master` or archive build, together with OpenAL Soft's newest release or its rolling pre-release.
* **ThreeDeeJay** contributed the Win32/Win64 packaging pipeline that kcat's daily DSOAL builds now come from.
* **Creative Technology** owns EAX Unified. `assets/EAX4Unified_redist_4001.zip` is Creative's redistributable installer, originally on the *Splinter Cell: Double Agent* DVD (the Steam version ships the same file) and available from [PCGamingWiki's file library](https://community.pcgamingwiki.com/files/file/367-eax-unified/) and the [VOGONS Vintage Driver Library](https://vogonsdrivers.com/getfile.php?fileid=2226&menustate=0). It's kept here because Creative's own download is gone and neither site wants to be linked to for the file itself. It remains Creative's intellectual property and is not covered by this project's GPL licence. To check the installer yourself, the `EAX4Unified_redist_4001.exe` inside the zip, and the one in the `support` folder of a Steam copy of *Splinter Cell: Double Agent*, both have the SHA-256 `c10e904a6f9869009307f5ca6484c9a0cebb90698e6cc404d7901353f25ff484`.

## Licence

[GPL-3.0-or-later](LICENSE) covers this project's own code and data. Earlier releases were under the [MIT License](LICENSE-MIT). Creative's EAX Unified redistributable in `assets/` remains Creative's, under its own terms (see Credits).
