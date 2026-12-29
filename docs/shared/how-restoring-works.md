# How restoring works

*About both the app and the script.*

Games from the late 90s and early 2000s used DirectSound3D and Creative's EAX for spatial audio and environmental reverb. Windows dropped that hardware pipeline, and Proton and Wine don't have it either, so the games' advanced audio options are usually greyed out.

The app and the script put [DSOAL](https://github.com/kcat/dsoal) and [OpenAL Soft](https://github.com/kcat/openal-soft) into the game folder and Wine prefix. They turn the game's old EAX calls into OpenAL, so the game finds the sound card it expects. Games that use OpenAL themselves only need OpenAL Soft.

## What changes on your PC

* Audio files in the game folder and Wine prefix, with an `alsoft.ini` for your speakers
* A DLL override, so Wine loads those files. It goes in your launcher's settings or the prefix's registry.
* The game's own settings, only the ones you accept
* If the game needs them, the VC++ runtime, EAX Unified or DirectMusic

## Backups and uninstalling

A file that's replaced is backed up first, with the date in its name. Each install writes a manifest, a list in the game folder of everything it touched. Uninstalling removes only what's listed, restores the backups and leaves alone anything you've changed since.

## Using the app and the script

Both write the same manifest, so either one can uninstall what the other installed. The app also shows a game the script restored as restored. Use whichever you like, one at a time on a game.

| | App | Script |
| --- | --- | --- |
| How you use it | A window | A terminal |
| Version numbers | Its own, tagged `gui-v` | Its own, tagged `v` |
| Settings | Its own | Questions each run, or [environment variables](../script/environment-variables.md) |
| Logs | `gui-logs` | `logs` |
| Writing game profiles | [Profile editor](../app/profile-editor.md) | Not included |

## Ratings

Both read the same [game database](../database/database-overview.md). Its [compatibility ratings](../database/database-overview.md#compatibility) are Verified, Playable, Unsupported and Unknown.
