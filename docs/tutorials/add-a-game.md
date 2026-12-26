# Add a game

This tutorial adds a game to the database. You'll write its entry in the desktop app's [profile editor](../database/profile-editor.md), test it with the script, and send it in.

You need [EAX Restore](../gui.md), the desktop app, a clone of this repository, `jq` and `curl`, and the game installed through Steam or Heroic. If you haven't run the script yet, do [Your first install](first-install.md) first so you know what a profile is for.

## 1. Check the game isn't there

Search the editor's list for the game. If an entry exists but is wrong, open it instead of adding a new one. [The game database](../database/database-overview.md) explains how entries are stored.

## 2. Open the editor

In the app, open **Settings**, choose **Advanced**, find the **Profile editor** section and switch **Editor mode** on. Under **Use a local repository**, choose the folder of your clone, so the editor works on your clone and the rebuilt database lands there. A **Profile editor** page appears in the sidebar. The [editor guide](../database/profile-editor.md) describes every part of it, and this page only follows the path you need.

## 3. Add the game

Press **+** and pick the game from the ones installed on your PC, or type its name. Then fill in the tabs:

* General and EAX: the name, a one-sentence description, the release date, the file name of the game's main program (the `exe`), the audio API (DirectSound3D or OpenAL) and the EAX versions. **Fill from PCGamingWiki** on the General tab offers the description, release date and store IDs. Check them against a second source, and add the pages you checked as sources.
* Stores: the Steam or GOG ID. Check each ID against the store's own page, because the script finds your game in the database by that ID.
* OpenAL Soft: any `alsoft.ini` settings the game needs. Most games need none.

Problems are listed under the tabs as you go. The [game file reference](../database/game-file-reference.md) explains every field.

## 4. Find the game's settings

The Game settings tab holds the changes to the game's own config files, such as the ones that switch EAX on. To find them, compare the game's config files before and after you switch its sound options on. For settings kept in the registry, compare the `user.reg` and `system.reg` files in the prefix. Then add each change there.

## 5. Save and rebuild

Press **Save**. The editor shows the exact change to the file, and you press **Write file** to confirm. Then press **Rebuild database** at the bottom of the page. That regenerates `game-database.json` from your game file.

## 6. Test it with the script

Build the script and run it against your rebuilt database. `EAX_RESTORE_UNKNOWN_GAMES` makes it include a game with no compatibility yet, and `EAX_RESTORE_UNVERIFIED_SETTINGS` makes it offer settings that aren't marked as checked yet, which for a new game is all of them.

```bash
./build.sh
EAX_RESTORE_GAME_DATABASE_FILE="$PWD/game-database.json" EAX_RESTORE_UNKNOWN_GAMES=1 EAX_RESTORE_UNVERIFIED_SETTINGS=1 ./dist/eax-restore-linux.sh
```

Press `S` to scan, pick your game, and read the profile on screen. It should say what you wrote. Go through the install, start the game and check that the EAX options and the settings you added work. If you can't tell whether EAX is on, turn on **Tools → DSOAL logging**, play for a bit and read `dsoal.log` in the game folder, or hand it to an AI to read. The [troubleshooting page](../script/troubleshooting.md) explains what the log shows. Then run the uninstall and confirm it puts the files and settings back.

## 7. Mark what you verified

Back in the editor, switch on **Checked in the game** for each setting you confirmed in the game. Leave a new game's compatibility empty (Unknown). A maintainer rates it after checking every store ID and setting on a real install. If you're correcting a game that already has a rating, leave it as it is unless your change affects how EAX sounds.

## 8. Send it in

Press **Submit** on the game's page. The app checks the entry and lists anything that looks personal, such as your home folder or user name, and you tick each one that's fine to share. With the GitHub CLI (`gh`, logged in) and `jq` installed, it opens a pull request against `dev` for you. Without them, it opens GitHub in your browser with the entry filled in. [Contributing a game](../database/contributing.md) lists what reviewers look for.
