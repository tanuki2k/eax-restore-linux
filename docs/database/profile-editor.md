# The profile editor

The profile editor is part of [EAX Restore](../gui.md), the desktop app. It edits the game files in `data/games/` and `data/drafts/` through forms, so you don't have to type JSON, and it checks what you write as you go. To work through adding a game from start to finish, follow the [Add a game tutorial](../tutorials/add-a-game.md).

## Turning it on

The editor is off until you turn it on. Open **Settings**, choose **Advanced**, find the **Profile editor** section and switch **Editor mode** on. A **Profile editor** page then appears in the sidebar, under a banner that says changes here edit game profiles and don't touch your installed games.

The app downloads the project's game files once and edits that copy. If you have a clone of the repository, choose its folder under **Use a local repository** and the editor works on your clone instead. **Update profiles** fetches newer game files from the project. It leaves any file you've changed as it is.

## Finding a game

The page lists every game as a card or as a list. You can search, or use the buttons above the list to narrow by rating or show only drafts. Use **Filters** to narrow by store, or by whether a profile is built into the database or needs a rebuild. A card with an orange frame has changed since the database was last built, or isn't in it yet. The list view also shows how many settings are still to verify.

Before you add a game, search for it. If an entry exists but is wrong, open that one instead.

![The Profile editor page: a row of rating filters above a grid of game cards, with Rebuild database and Send changes at the bottom](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-list.png)

The **+** button opens **Add game**, which offers the games installed on your PC, or lets you type a name. It suggests the file name, which is the game's name in lowercase letters, numbers and dashes, and fills in the Steam or GOG ID when it knows it.

## Editing a profile

Opening a game shows its profile as a form. The tabs are **General**, **EAX**, **Stores**, **Compatibility**, **OpenAL Soft**, **Game settings** and **Patches**. A panel beside the form shows the game's Library page as users will see it, for each store and each state of its status card, and its **JSON** view shows the file as it will be saved. Switch between the two with the eye and braces buttons at the top of the panel. **Hide panel** closes it, and **Show panel** brings it back. Problems are listed under the tabs, and picking one jumps to its field.

![Quake 4's profile open on its General tab, with its name, description, release date and program file](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-profile.png)

On the **General** tab, **Fill from PCGamingWiki** reads the game's wiki page and offers a release date, a description and the Steam and GOG IDs. You tick what you want to keep. Check the release date against a second source before you do.

Each game setting has a **Verified in the game** switch. Turn it on only once you've seen the change work in the game. Settings that aren't verified are only offered to users who ask for them. If you edit a verified setting's changes, the switch goes back off, because what you verified has changed. The [game file reference](game-file-reference.md) explains every field.

![Quake 4's Game settings tab, with the Enable EAX setting open and its Verified in the game switch on](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-game-settings.png)

## Saving and building

**Save** shows the exact change to the file under **Save these changes?**, and **Save file** writes it. It then formats the file the way the project does.

**Move to drafts** and **Move to database** move a file between the two folders. Save your changes first, or you'll lose them. **Rebuild database** regenerates `game-database.json` from the game files. Your change won't appear in the app's Library, which uses the database it downloads from the project.

## Sending it in

**Send changes** on the Profile editor page, or **Send** on a game's page, opens four steps: choose the profiles to send, check them, send them, and done. The check flags anything that looks like it came from your computer, such as your home folder or user name, and you tick each one that's fine to share.

Each profile goes as its own pull request against `dev`. With the GitHub CLI (`gh`, logged in) and `jq` installed, the app opens the pull request for you. Without them, the app opens GitHub in your browser with the file filled in.

## What it can't do yet

The editor has no AI helpers, so titles, descriptions and reasons are yours to write.
