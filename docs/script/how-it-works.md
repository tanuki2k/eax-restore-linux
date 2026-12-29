# How it works

*About the script.*

This page follows one install from start to finish, then covers the Tools menu and the safety nets. You don't need any of it to use the script, since it explains each step as it goes. It's here for when you want to know what's about to happen.

An install has four phases. The first three only ask questions and look around. Nothing on your system changes until the fourth, and only after you've answered a final "Proceed?".

## Phase 1: Game

The script starts by finding the game. It can scan your Steam, Heroic, Irori, Lutris, Bottles and Faugus libraries and show the games it recognises, or you can browse to the game's folder or type the path. Scanning is the easier route, because the script already knows the game, its store IDs and its Wine prefix. A game that isn't on the list still works. [Library scanning and the game database](library-scanning.md) covers both cases.

Next it works out how the game is launched, so it can find the right Wine prefix. For Steam it looks up the AppID and checks it with protontricks. For Heroic or Irori it finds the game's prefix and makes sure it has been set up, meaning the game has been launched at least once. If it hasn't, the script says so and waits while you start the game and close it again. For Lutris, Bottles and Faugus it reads the game's prefix and Wine version from the launcher's own settings. A retail copy running in a prefix you made yourself works too, and the script asks you for the path.

Then it works out how the game plays 3D sound. Some games use DirectSound3D, which is what DSOAL translates. A few talk to OpenAL directly and need a different fix. If the game is in the database, the script already knows. If it isn't, it looks through the game's own `.exe` and `.dll` files for hints and tells you it's only guessing. If that doesn't settle it either, it asks you, and DirectSound3D is the default.

Last, it checks whether the game is 32-bit or 64-bit by reading its executables, so it fetches the matching files. A wrong guess here is a game that crashes on launch.

## Phase 2: Sound fix

This phase chooses what gets installed.

**The engine.** For most games this is kcat's DSOAL together with OpenAL Soft. A handful of games use OpenAL themselves and only need OpenAL Soft swapped in. When phase 1 already settled which one the game uses, the script doesn't ask.

**The builds.** You pick Stable, Latest, or each separately. Stable is a DSOAL revision that has been tested with this script, plus OpenAL Soft's newest release. Latest is DSOAL's newest build plus OpenAL Soft's rolling pre-release. Latest is the default, unless it can't be downloaded and isn't cached. Only the builds you pick are downloaded, and each download is checked against its SHA256, so a corrupt or tampered file is caught. Downloads are cached, so installing to a second game doesn't fetch them again.

**The VC++ runtime.** Older Proton and Wine builds need Microsoft's VC++ 2022 runtime before they can load DSOAL and OpenAL Soft. The script checks whether the prefix has it and offers to install it through winetricks or protontricks. If those fail, it downloads it from Microsoft directly. It checks that the DLLs are really there afterwards, because the exit codes of those tools can't be trusted.

**Your speakers.** You say whether you're on stereo, headphones, surround or a matrix setup, and the script writes an `alsoft.ini` to match. For headphones it turns on OpenAL Soft's HRTF, a binaural mode that gives headphones a convincing sense of direction.

**Workarounds.** A few games stay silent or stutter even with the fix in place. For those the script installs Creative's EAX Unified into the game's prefix (from a copy kept in this repo's `assets/` folder, checked against a pinned checksum, and skipped when the game ships its own `eax.dll`), offers routing of the DirectSound CLSIDs through the Wine registry (what fixes grayed-out EAX menus in *Grand Theft Auto: San Andreas* and *Halo: Combat Evolved*), and higher audio limits, which stop busy games like *F.E.A.R.* from stuttering. When the database knows a game needs one, it recommends it.

**The DLL override.** Wine only loads the new `dsound` and `openal32` files if told to. The script can set that for you in the game's Steam launch options, its Heroic environment variables, its Faugus launch arguments (a `WINEDLLOVERRIDES=` line) or its Lutris DLL overrides (under Runner options, Wine), or in its Irori DLL overrides, which is the default because you can see it there and undo it easily. Games run by Bottles get it in the registry instead. It can also write it into the Wine registry, or you can do it yourself and it prints the instructions. Any launch options you already have are kept. If Steam, Heroic, Faugus or Irori is running, the script offers to close it for the change and reopen it afterwards, since they keep these settings in memory and would overwrite the edit. Lutris reads a game's settings each time it starts the game, so it can stay open.

## Phase 3: Game settings

Many games ship with EAX switched off in their own config files, or load their own audio DLL instead of the one the script installs. If the database knows about the game, this phase lists what it would change, with each file, the current value and the new one, and asks first. Audio settings are applied together. Optional settings, like Quake 4's low-resolution texture fix, are offered one at a time. If the game has nothing to change, the phase says so and moves on.

A game that hasn't created its config file yet, because you haven't launched it, gets the same treatment as a missing prefix: the script asks you to launch it once and then looks again.

## Phase 4: Install

Now the script does the work. It puts the files in the game folder and the Wine prefix. Anything already sitting where a file goes is backed up with a timestamp first, so you keep your original game data. It applies the DLL override and the game settings you accepted, and it writes a manifest, a list in the game folder of every file, registry key, launch option and setting it touched.

## Uninstalling

The manifest is what makes the uninstall safe. The script removes only what is listed there and restores your backups. If a game update or your launcher's file check has since replaced one of those files, the script leaves it alone. If you changed a game setting yourself after the install, it leaves that alone. For an install that predates the manifest, the script falls back to looking for its known file names and only offers to remove files whose contents match what it installs. Running the uninstall twice on the same game does nothing the second time.

Uninstall also checks the game's Steam launch options, Heroic environment variables, Faugus launch arguments, Lutris environment variables or Irori environment variables for sound logging, a debug log you can switch on. If it's on, uninstall offers to turn it off, which is the default. Say no to keep it on. If the manifest has no record of a DLL override the install added, uninstall can still find it and offer to remove it, just as it does for a recorded one. It won't offer this if you used the registry override, or if it's putting back the game's own copy of that DLL.

## Tools

The main menu has a Tools submenu for after the install.

**Game settings** turns a game's settings on or off again, like the EAX options in its own config files and any optional settings. **Speaker configuration** changes the speaker setup, along with any of the game's own settings that depend on it, like BioShock's speaker mode. Both work on games this script has installed to, and uninstall still restores the original values.

**DSOAL logging** turns DSOAL's own log on or off for a game, so you don't edit launch options by hand. It's mainly for bug reports. See [Troubleshooting](../shared/troubleshooting.md#dsoal-logging).

**VC++ install** installs the VC++ runtime into a game's prefix without a full install, which helps if you skipped it the first time.

**EAX Unified install** puts Creative's EAX Unified into a game's prefix without a full install, for a game that looks for Creative's `eax.dll`. Uninstall removes it again.

**Music install** puts Microsoft's DirectMusic into a game's prefix without a full install, for a game whose music is silent without it. Uninstall leaves it in place, since the script can't remove it again.

**Game profiles.** The script doesn't have a game profile browser. Each game's page in [EAX Restore](../app/gui.md), the desktop app, shows its profile. The script's job is setting up a game.

## Safety

The script won't run as root or from Steam's Gaming Mode, and it doesn't modify SteamOS's read-only filesystem. At start-up it checks for a newer version of itself and offers to download it, checking the download against the release's `.sha256` (set `EAX_RESTORE_SKIP_UPDATE_CHECK=1` to skip that). Every run is logged, and [Troubleshooting](../shared/troubleshooting.md) says where to find the log.
