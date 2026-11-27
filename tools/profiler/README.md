# Game profile editor

This is a local web page for editing the game files in `data/games/` and `data/drafts/`. It's plain Python 3 from the standard library, plus `jsonschema` for validation.

This guide is part of the [game database](https://github.com/tanuki2k/eax-restore-linux/blob/HEAD/docs/database/database-overview.md) docs. To work through adding a game from start to finish, follow the [Add a game tutorial](https://github.com/tanuki2k/eax-restore-linux/blob/HEAD/docs/tutorials/add-a-game.md).

```bash
tools/profiler/eax-profiler               # starts it and opens http://127.0.0.1:8765
```

You need `python3`, `jq`, `curl` and the Python `jsonschema` package (`python3-jsonschema` on most distros). `--port N` picks another port. It builds `dist/` itself when that's missing or out of date.

![The editor with Quake 4 open on its Overview tab: the game list on the left, the form in the middle, and the problems list and JSON preview on the right](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-overview.png)

The list on the left holds every game file, the form is in the middle, and the right-hand column shows any problems and a live preview of the JSON file that will be written.

## Contents

[Starting it](#starting-it) · [Editing](#editing) · [AI](#ai) · [Submit](#submit) · [Manage installs](#manage-installs) · [Housekeeping](#housekeeping)

## Starting it

Run `tools/profiler/install-launcher.sh` once to get it into your app menu as "EAX profile editor". `--remove` takes it out again.

Started from the menu, it has no terminal, so the **Quit** button in the page's header stops it. It also stops on its own a few minutes after you close the page, by default 180 seconds (`EAX_PROFILER_QUIT_SECONDS`). It never stops while **Manage installs** is still removing something. If you start it a second time while it's running, it just opens the page again. When `chromium` or `google-chrome` is installed, the page opens in its own window without the browser's toolbars.

The plain command still works: `python3 tools/profiler/profiler.py [--port 8765] [--no-open] [--quit-when-closed]`.

## Editing

The **Edit** tab builds its forms from `data/schema.json`, with dropdowns, checkboxes and a table for a setting's changes. It validates as you type. When you save, it first shows the exact change to the file, then writes it, runs `tools/format-game-database.sh` and lists anything still invalid. **Move to drafts** and **Move to database** do the `git mv` between `data/games/` and `data/drafts/`. A game's compatibility is a field on the Overview tab, and the list in the sidebar groups the games by it. **Rebuild database** runs `tools/build-game-database.sh`.

The preview before anything is written looks like this:

![The "Write these changes?" window showing the lines that will be added to quake-4.json, with Cancel and Write file buttons](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-save-preview.png)

**Verified.** Each game setting, and a game's alsoft.ini values, has a *Verified* or *Not verified* button in its header. It's visible even when the card is folded, and a click switches it. The Audio and Optional settings headings count how many are not verified yet. If you edit a verified setting's changes, its *Only offer when...* or the alsoft.ini values, it goes back to not verified, because what was checked has changed. The card's ↺ undoes that along with the edit. The list under the search box can show only the games with no game settings, or only those with something not verified. An amber *cfg* tag marks the second kind.

![The Game settings tab for Quake 4, with a setting's header showing its change count, a green Verified button, and the up, down and move-to-Optional buttons](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-game-settings.png)

**Build status.** The tool compares each saved game file with `game-database.json`, the way `tools/build-game-database.sh` would write it. A game that differs gets an amber "changed" or "not built" tag in the list and a badge in its header. The **Rebuild database** button shows how many games it's behind, including entries whose file has been removed. Drafts are never built, so they show nothing. This reflects the saved file, not edits you haven't saved yet.

**Finding a game's settings.** Compare the game's config files before and after you switch its sound options on. For settings kept in the registry, compare the prefix's `user.reg` and `system.reg`. To check that EAX works once the fix is installed, turn on the script's **Tools → DSOAL logging**, play for a bit and read `dsoal.log` in the game folder, or hand it to an AI to read. The [troubleshooting page](https://github.com/tanuki2k/eax-restore-linux/blob/HEAD/docs/script/troubleshooting.md) explains what the log shows.

## AI

The ✨ buttons, Research and the setting titles and reasons use AI. The editor looks for credentials in this order: the `ANTHROPIC_API_KEY` environment variable, an API key saved from the editor, and the logged-in `claude` command. Open **Settings** in the top bar to set it up without a terminal.

Everything starts off, so nothing is sent until you turn something on. **Use AI** is the master switch, and each feature has its own:

* Research, Description, Notes, and Setting titles and reasons each control a ✨ button. Research is at the top of a game, Description and Notes are on the Overview tab, and setting titles are on the Game settings tab. A button is hidden while its switch is off.

**Appearance** switches between light, dark and your system's setting, and the browser remembers it.

To sign in, **Sign in** runs the `claude` command's own browser sign-in, and **Sign out** reverses it. You can also paste an Anthropic API key into the key field. The editor checks it with Anthropic and saves it to `~/.config/eax-restore-linux/profiler.json`, readable only by you. **Remove** deletes it. The page never gets the key back, only its last four characters.

Only the game's name and the parts of its profile the AI works from, such as a setting's changes, go to Anthropic. Your home folder, user name and any run of nine or more digits are replaced first. Nothing else from your machine is sent. The `claude` command runs from an empty folder with its tools off. Whatever comes back is only a suggestion. Store IDs are never filled in, and `id_source` is never set for you.

## Submit

**Submit...**, in a game's header, sends the profile to the project. It first checks the profile against the schema and lists anything that looks like it came from your computer, such as your home folder, your user name or a long number. You have to tick that each one is fine to share.

If the GitHub CLI (`gh`) is installed and you're logged in, it then forks the repo if you don't have a fork. It puts the profile and the matching `game-database.json` entry on a new `profile/<id>-<date>` branch of your fork through GitHub's API, so your own clone's git state isn't touched. Finally it opens a pull request against `dev`.

Without `gh`, or if you pick *Use the browser instead*, it opens GitHub's new-file page with the profile filled in. A profile too long for the address comes with a Copy button. A maintainer rebuilds `game-database.json` when merging.

A game goes in `data/games/`. A new one has no compatibility (Unknown) until a maintainer has checked it. Only the game file is sent. `EAX_PROFILER_UPSTREAM=owner/repo` and `EAX_PROFILER_BASE=branch` point it at a test repo.

## Manage installs

**Manage installs...**, in the sidebar next to + Add game, lists every install of the script. That includes leftovers of games you've since removed from Steam or Heroic, and every prefix of a game that has a profile. For each game you can:

* **Remove install.** For a game still in your library, this runs the script's own uninstall unattended. For a game that's gone, the tool deletes the files in the install record itself, puts back the backed-up originals and removes the folder if it's empty. If Steam or Heroic is running, the launch-option override is left in place instead of closing the launcher.
* **Delete prefix.** This deletes the game's Wine prefix, which is Steam's `compatdata/<AppID>` or the Heroic prefix. The launcher makes a new one on the next launch. It refuses a symlink, a folder that isn't a Steam compatdata or Heroic prefix folder, a prefix shared by several Heroic games, and anything while the game or Wine is running.
* **Start fresh.** This does both, for a clean test.

Every action shows exactly what it will delete first, and nothing is touched until you confirm. Prefixes are only offered for games that have a profile, never from a blanket list of orphan folders.

## Housekeeping

**Problems.** Click one in the right-hand list and the editor switches to the right tab, opens any collapsed setting around it, scrolls to the field, flashes it and puts the cursor in it.

**Setting order.** On the Game settings tab, each setting has ↑ and ↓ to reorder it, and **→ Optional** or **→ Audio** to move it to the other list. The order in the file is the order the player sees.

**Source order.** On the Overview tab, each source has ↑ and ↓ to move it. The game profile lists them in that order.

**Manage installs** keeps the uninstall's answers and log in `~/.local/state/eax-restore-linux/profiler/cleanup/`, or under `$XDG_STATE_HOME` instead if it's set. The saved AI key lives under `$XDG_CONFIG_HOME`, which defaults to `~/.config`.

When it starts, the editor fetches its checkout's upstream branch in the background. If you're behind, a banner offers **Update**. That runs `git pull --ff-only` (or `git merge --ff-only` onto the upstream branch it fetched), rebuilds `dist/` and asks you to restart the editor. A checkout with commits of its own, no upstream or no network gets no offer. `EAX_PROFILER_NO_UPDATE_CHECK=1` turns the check off.

The header shows a build number next to the title, with the branch and commit the editor is running from. It's the number of commits that have touched `tools/profiler`, counted from git, so there's nothing to bump.

## For developers

The code is in `library.py` (the Steam and Heroic games, and whether a game is running), `cleanup.py` (Manage installs), `dbio.py`, `ai.py`, `profiler.py` (the server), `submit.py` (the Submit button), `update.py` (the Update banner), `web/` (the page) and `install-launcher.sh` (the app-menu entry).

The tests run with `python3 -I -m unittest discover -s tools/profiler/tests`. `tests/integration/profiler-answers.bats` fails if the script's uninstall prompts drift from the canned answers in `cleanup.py`.
