# Add a game

This tutorial adds a game to the database. You'll write its entry in the profile editor, test it with the script, and send it in.

You need a clone of this repository, `python3`, `jq`, `curl`, the Python `jsonschema` package and `fzf` (for the profile browser), and the game installed through Steam or Heroic. If you haven't run the script yet, do [Your first install](first-install.md) first so you know what a profile is for.

## 1. Check the game isn't there

Open the script and go to Tools, then Browse game profiles, and search for the game. The browser hides games nobody has checked yet (Unknown), so press Ctrl-T until it shows all games. The editor's sidebar lists every game file. If an entry exists but is wrong, open it from the sidebar instead of pressing **+ Add game**. [The game database](../database/database-overview.md) explains how entries are stored.

## 2. Start the editor

From the repository folder:

```bash
tools/profiler/eax-profiler
```

It opens in your browser. The [editor guide](https://github.com/tanuki2k/eax-restore-linux/blob/HEAD/tools/profiler/README.md) describes every button, and this page only follows the path you need.

## 3. Add the game

Press **+ Add game** and pick the game from the ones installed in Steam or Heroic, or type its name. Then fill in the tabs:

* Overview: the name, a one-sentence description, the release date, the file name of the game's main program (the `exe`), the audio API (DirectSound3D or OpenAL) and the EAX versions. Check them against a source such as PCGamingWiki and add that source to the Sources list.
* Stores: the Steam or GOG ID. Check each ID against the store's own page, because the script finds your game in the database by that ID.
* DSOAL settings: install options such as `alsoft.ini` values and recommended tweaks. Most games need nothing here.

The editor lists problems on the right as you go. The [game file reference](../database/game-file-reference.md) explains every field.

## 4. Find the game's settings

The Game settings tab holds the changes to the game's own config files, such as the ones that switch EAX on. To find them, compare the game's config files before and after you switch its sound options on. For settings kept in the registry, compare the prefix's `user.reg` and `system.reg`. Then add each change on the Game settings tab.

## 5. Save and rebuild

Press **Save**. The editor shows the exact change to the file, and you press **Write file** to confirm. Then press **Rebuild database** at the bottom of the sidebar. That regenerates `game-database.json` from your game file.

## 6. Test it with the script

Build the script and run it against your rebuilt database. `EAX_RESTORE_UNKNOWN_GAMES` makes it include a game with no compatibility yet, and `EAX_RESTORE_UNVERIFIED_SETTINGS` makes it offer settings you haven't marked verified yet, which is all of them for now.

```bash
./build.sh
EAX_RESTORE_GAME_DATABASE_FILE="$PWD/game-database.json" EAX_RESTORE_UNKNOWN_GAMES=1 EAX_RESTORE_UNVERIFIED_SETTINGS=1 ./dist/eax-restore-linux.sh
```

Press `S` to scan, pick your game, and read the profile on screen. It should say what you wrote. Go through the install, start the game and check that the EAX options and the settings you added work. If you can't tell whether EAX is on, turn on **Tools → DSOAL logging**, play for a bit and read `dsoal.log` in the game folder, or hand it to an AI to read. The [troubleshooting page](../script/troubleshooting.md) explains what the log shows. Then run the uninstall and confirm it puts the files and settings back.

To look at the profile on its own, run `tools/browse-game-database.sh game-database.json`. It opens the same browser as Tools, then Browse game profiles, and it needs `fzf`.

## 7. Mark what you verified

Back in the editor, click **Not verified** on each setting you confirmed in the game, so it shows as verified. Leave a new game's compatibility empty (Unknown). A maintainer rates it after checking every store ID and setting on a real install. If you're correcting a game that already has a rating, leave it as it is unless your change affects how EAX sounds.

## 8. Send it in

Press **Submit...** in the game's header. The editor checks the entry against the schema and lists anything that looks personal, such as your home folder or user name, and you tick each one that's fine to share. With the GitHub CLI installed and logged in, it opens a pull request against `dev` for you. Without it, it opens GitHub's new-file page with the entry filled in. [Contributing a game](../database/contributing.md) lists what reviewers look for.
