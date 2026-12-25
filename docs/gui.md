# The GUI

A desktop window for the same job as the script: find the classic games on your PC and restore their EAX sound. It's a preview, so it can only look so far.

## What it does now

- Lists your games as a grid of covers or as a list, with the game's rating and whether the fix is on it. The list can be narrowed by rating, store and launcher (Steam, Heroic, Irori, Lutris, Bottles or Faugus), and sorted.
- Searches, sorts and filters the list, and keeps your favourites. When what you type matches no game, the search allows for a typo, a skipped letter or initials, so "theif", "bshock" and "kotor" still find theirs.
- Opens a game's page, which says whether the game is ready to install and what to do first if it isn't. Below that are the notes for your store's copy, the settings an install would offer, and links that open the game folder and Wine prefix.
- Installs the fix into a game, changes its choices later, and uninstalls it. You see what will change before anything does, and the answers it asks for during an install (such as closing Steam) come up in the window.
- Turns DSOAL's sound log on or off for a game that has a launcher to put it in (Steam, Heroic, Irori, Faugus or Lutris), with a switch on the game's Restore tab. Flipping it changes nothing yet: it joins the other changes in the review, and the Change settings button stays greyed out until something differs from what the game has now. It also opens a game's folder.
- Has an Installed view (the games that have the fix) and a Tools page. DirectMusic, the VC++ runtime, EAX Unified and Sound logging each open a table: it lists the games the tool applies to, says what each has now, and does the job for the ones you tick. DirectMusic lists every game on this PC that needs it, with or without the fix. The other three list games that have the fix; EAX Unified only those whose profile asks for it. All four list each game with a status. Sound logging and the VC++ runtime have a switch on each game: flip the ones you want, then Apply. The VC++ runtime goes both ways, so switching a game off removes it from the game's Wine prefix, along with any copy that was there before. EAX Unified and DirectMusic can't be removed from here, so they have no switch: a game that has it shows Installed, and a game without it has an Install or Add button on its row, plus one button under the list for every game that needs it. A "Before you apply" card beside it says Steam, Heroic or Faugus must be closed while the log changes (Lutris can stay open) and each game started again afterwards. On a game that uses DSOAL, the sound log row also has a Basic or Full picker once its switch is on (Basic, the default, records startup and the EAX versions the game asks for; Full records every EAX call and can make the game stutter). A row shows how much space the game's `dsoal.log` and `openal.log` take up and can delete them, as can a button under the list for every game at once. Either one asks "Delete … of log files? This can't be undone." in place first, and the files go once you confirm. Update builds is another table: it lists the games that have the fix, shows the DSOAL and OpenAL Soft builds each has and the newest ones, and swaps just those files for the newest, with nothing else in the game's setup changed. No game is ticked when the list opens, so you choose which to update. A game whose page shows newer builds has the same Update builds button in its status box.
- Has an Editor mode for people who write game profiles. It's off until you turn it on under Settings, in the Profile editor section. In Editor mode the Editor page shows every game file as cover cards in a grid or a list, with search, rating chips, Store and Sort dropdowns and tags for drafts, files that differ from the built database and settings still to verify. Opening one shows it as a form built from the project's schema, with tabs for each part of a profile, a problems box that jumps to the field, Verified buttons and reordering for settings. The JSON view is still there for anything the form doesn't cover. It shows exactly what will be written and then saves it in the project's standard layout. It works on a copy of the game files the app downloads once, or on a clone of the project if you give it the folder. It also shows which files differ from `game-database.json`, rebuilds it, and moves a game between the database and drafts. The app's own copy fetches the project's two build files for this the first time you open the Editor, so it needs a connection that once.
- Fills in part of a profile from [PCGamingWiki](https://www.pcgamingwiki.com). A game's General tab has a **Fill from PCGamingWiki** button, which reads the game's wiki page (the one in the profile's own PCGamingWiki link, or else one named after the game). A pop-up offers the first Windows release date, a description in the database's usual pattern, and the Steam and GOG IDs, each with a tick box, and writes only the ones you tick. It never ticks a description for you when the profile already has one. The wiki's notes on EAX show underneath, to read. Check the release date against a second source before you keep it. No account or key is needed.
- Adds a game the Library doesn't list. **Add a game**, at the top of the Library, first says that Steam and GOG games don't need adding and recommends putting any other game in a launcher. **Next** lists the Windows games you added yourself to Steam, Heroic, Irori, Lutris, Bottles or Faugus that aren't in the Library, each with its own icon. Picking one goes to the usual install pages, and only goes ahead for a game that already has a Wine prefix; otherwise you're asked to launch the game once. Only the launchers turned on under **Library sources** in Settings are read, and at least one has to stay on.
- Sends a finished profile to the project from the Editor, as its own pull request for each profile. **Submit changes** on the Editor page (or **Submit** on a profile's page) opens four steps: Choose the changed profiles, Check them (it flags anything that looks like it came from your computer, such as your home folder or user name, and you tick that it's fine), Send, then Done with a link for each pull request. It uses the GitHub CLI (`gh`, signed in) and `jq`. Without them, or if you choose the browser, it opens GitHub's new-file page with one profile filled in at a time. A pull request carries only the profile's own file and its `game-database.json` entry, to the `dev` branch; the browser route carries the profile file alone, and a maintainer adds the database entry when merging. A profile already sent isn't offered again until you edit it.
- Remembers the window's size, position and whether it was maximised. On Wayland the desktop decides where a window opens, so the position may not come back there.
- Has a Settings page for the defaults a new install starts with.
- Has a Support section in Settings with cards for Ko-fi, PayPal and the project's GitHub page. Each opens in your browser.
- Has a choice of colour themes under Settings, in Appearance: the default Brass, the colours of the old profile editor (light and dark), Nord, Dracula, Catppuccin (Mocha, Macchiato and Latte), Tokyo Night, Everforest, Gruvbox, Solarized, Ayu, Adwaita, Breeze and Doomed, or Match my system. A theme applies straight away and is kept on this computer. The community themes follow the palettes their projects publish: Nord, Dracula, Catppuccin, Tokyo Night, GNOME's Adwaita, KDE's Breeze and the Doom One style of Noctalia's Doomed palette.
- Shows a welcome window on the first launch and again after each update. It carries a short disclaimer and, for a release, what's new in it. Click "Got it" and it stays away until the next update.
- Shows a banner when a newer version is out. A nightly follows the nightly release and a stable release follows the newest stable one. "Update now" downloads the new AppImage (or the plain program, if that's what you run) with a progress bar and a Cancel button, checks it against its published checksum, replaces the old file and offers to restart. A copy whose folder you can't write to links to the releases page instead. Setting `EAX_RESTORE_SKIP_UPDATE_CHECK=1` turns the check off, and a copy you build yourself never checks.

Covers come from the art Steam and Heroic have already saved on your PC. For a game neither has art for, the app downloads one once, from Steam's image server by the game's Steam id, or from GOG's by its GOG id, and keeps it in `~/.local/share/eax-restore-linux/covers`. That needs `curl`, and the only thing it sends is that id. A game that has no art anywhere is asked about again after a week, and until then gets a plain coloured cover with its name. In list view each game shows Steam's own small icon beside its name when Steam has one.

For games that only have a wide banner, or none, you can add a free [SteamGridDB](https://www.steamgriddb.com) key in Settings under Artwork. With a key saved the app looks up a tall cover there, by the game's Steam id, or by its exact name when it has no Steam id, and swaps out a kept banner for it. It also replaces Steam's own stand-in for a game with no tall art, the banner stretched over a blurred fill. The key is kept in your desktop's wallet (the system secret store, the same way Heroic keeps its own key), and `gui.json` only notes that it's there. With no wallet running it falls back to `gui.json`, which only you can read. It's passed to `curl` without appearing in the process list, and the window can't read it back. Without a key nothing is sent to SteamGridDB. A game that already has a tall cover keeps it, even a low-res one; use Change cover on the game's page to pick another.

## What it can't do yet

The Editor has no AI helpers yet, and there's no page for removing an install or a prefix. Use the script for updates.

## Running it

The app is a preview, built from the `dev` branch each night it has changed. Download `eax-restore-linux-gui-x86_64.AppImage` from the [dev release](https://github.com/tanuki2k/eax-restore-linux/releases/tag/nightly), then run:

```
chmod +x eax-restore-linux-gui-x86_64.AppImage
./eax-restore-linux-gui-x86_64.AppImage
```

If it says FUSE is missing, add `--appimage-extract-and-run` after the file name when you run it.

The release also has `eax-restore-linux-gui-x86_64`, the same app without the AppImage wrapper. It needs fontconfig and xkbcommon installed (the packages `fontconfig` and `libxkbcommon` on Arch, `libfontconfig1` and `libxkbcommon0` on Debian and Ubuntu), plus your graphics driver's OpenGL. Make it executable, then start it:

```
chmod +x eax-restore-linux-gui-x86_64
./eax-restore-linux-gui-x86_64
```

To build it yourself, clone the repository and install Rust plus the development packages for fontconfig and xkbcommon (`libfontconfig1-dev` and `libxkbcommon-dev` on Debian and Ubuntu; Arch's packages already include them). Then, from the clone:

```
cd gui-native
cargo run --release
```

On start it downloads the game database from GitHub, and uses its saved copy when you're offline.
