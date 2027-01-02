# The profile editor

*About the desktop app.*

The profile editor edits the game files in `data/games/` and `data/drafts/` through forms, so you don't have to type JSON, and it checks what you write as you go. To add a game from start to finish, follow the [Add a game tutorial](../database/add-a-game.md). The [game file reference](../database/game-file-reference.md) explains every field.

## Turning it on

Open **Settings**, choose **Developer** and switch on **Editor mode**. A **Profile editor** page appears in the sidebar.

The same section has **Use unverified settings**, which doesn't need Editor mode. It lets installs use game settings nobody has verified yet, and unverified audio settings start switched on for a new install.

![The Developer section of Settings with Editor mode switched on](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-turn-on.png)

| Setting | What it does |
| --- | --- |
| Editor mode | Adds the Profile editor page |
| Store on covers | Shows each game's store on its cover as a name or an icon |
| Show store | Shows the store on a cover always, or only on hover |
| Show rating | Shows the rating on a cover always, or only on hover |
| Use a local repository | Edits the profiles in your clone of the project, in the folder you choose, instead of the copy the app downloads |
| Use my profiles in the Library | The Library and installs use your database once you've pressed **Rebuild database** |
| Update profiles | Without a local repository, fetches newer profiles. Any you've changed are left as they are. |

## The profile list

![Profiles as cover cards, with rating buttons above and Rebuild database and Send changes below](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-list.png)

Your changes here don't touch your installed games unless you turn on **Use my profiles in the Library**.

| Control | What it does |
| --- | --- |
| Search profiles | Finds a game by name. Typos and initials work. |
| Refresh | Reads the profile files again |
| **+** | Adds a game |
| All profiles, Verified, Playable, Unknown, Unsupported, Draft | Shows one group, with its count |
| Filters | Narrows by store, audio API, whether a profile is built into the database, and what it has or lacks: settings, patches, rollback steps and marker files |
| Grid and list buttons | Switch between cards and a table |
| Rebuild database | Regenerates `game-database.json` from the game files |
| Send changes | Sends your changed profiles to the project |

The icons under a card stand for audio settings, optional settings, patches, rollback steps and how the game is found (its program file or marker files). A number counts the entries, and amber means some aren't verified yet. An orange frame means the profile has changed since the database was last built, or isn't in it yet.

The list view adds columns for settings, unverified settings, rating, last edit, creation date and tags. Click a column heading to sort by it.

![Profiles as a table](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-list-view.png)

![The Filters panel, with Store and Database choices](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-filters.png)

## Adding a game

Search before you add. If an entry exists but is wrong, open that one.

**+** opens **Add game**. Pick a game from the ones installed on your PC, or type its name. The app suggests a file name (lowercase letters, numbers and dashes) and fills in the Steam or GOG ID when it knows it.

![The Add game dialog, searching installed games](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-add-game.png)

## Editing a profile

A profile opens as a form with seven tabs. Numbers beside a tab count what the profile has there, and a dot marks unsaved changes. Problems are listed under the tabs, and picking one jumps to its field. The **?** beside a field explains it.

The buttons at the top:

| Button | What it does |
| --- | --- |
| Back arrow | Returns to the list. With unsaved changes it asks whether to keep editing, leave without saving or save first. |
| Discard changes | Throws away unsaved changes |
| Hide panel, Show panel | Closes or opens the panel beside the form |
| Delete profile | Deletes the file |
| Send | Sends this profile to the project |
| Save | Shows the change, then writes the file |

### General

![The General tab](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-profile.png)

| Field | What it's for |
| --- | --- |
| Move to drafts, Move to database | Moves the file between the two folders. Drafts are kept, but users never get them. Save first. |
| Name | As the stores show it |
| Description | One sentence on what the game is |
| First released on Windows | The earliest date in any region |
| Program file | The `.exe` name with its exact capitals. **Browse…** picks it from a folder. |
| Notes | Anything the other tabs don't cover, shown to users |
| Where this came from | The pages that back up the profile. Add, reorder or remove them, or open one in your browser. |

**Fill from PCGamingWiki** reads the game's wiki page and offers a description, a release date and the Steam and GOG IDs. Tick what you want and press **Apply**. It also shows what the wiki says about EAX, for you to read. Check the release date against a second source.

![The PCGamingWiki dialog, comparing the wiki's description with the profile's](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-pcgamingwiki.png)

### EAX

![The EAX tab](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-eax.png)

| Field | What it's for |
| --- | --- |
| Rating | **Unknown**: nobody has verified it. **Verified**: tried on a real install and EAX works. **Playable**: something sounds wrong with EAX on. **Unsupported**: EAX can't be restored, so users can't install. |
| Add a known limitation, Add how to fix it | What sounds wrong, or why it can't be restored, and a workaround. Shown on the game's page. |
| Audio API | DirectSound3D installs DSOAL and OpenAL Soft. OpenAL installs OpenAL Soft only. |
| EAX versions | The versions the game uses, from a source you can check |
| EAX already works without the install | Users can still install, but the app asks first |
| Sound system | Such as Miles Sound System. Leave it unknown unless you've checked. |

### Stores

![The Stores tab for Steam](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-stores.png)

Switch between **Steam**, **GOG** and **Sideloaded** at the top. Add a store the game doesn't have yet, or **Remove** one (click twice).

| Field | What it's for |
| --- | --- |
| Steam ID, GOG ID | The store's ID for the game. Check it on the store's own page. |
| No longer on sale | The game was delisted. People who own it keep it. |
| What's different about this listing | Shown to users of this store's copy |
| Differences from other copies | Sets a different audio API, rating or problem for this store only |
| Getting an EAX build back | For games where an update removed EAX: a beta branch or older version, the steps to roll back, and build IDs that still support EAX |
| Rarely needed | Extra program folders, other Steam apps that run the game, and how the ID was checked |

The **Sideloaded** tab is for a copy no store sold. Name files only this game has, so the app can recognise it.

### Compatibility

![The Compatibility tab](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-compatibility.png)

Tick what the game needs. Ticked ones are offered to the user with Yes already chosen.

| Option | For |
| --- | --- |
| EAX Unified | DirectSound3D games that ask Windows for Creative's package |
| DirectMusic | Games whose music is silent without it |
| COM registry routing | Older DirectSound3D games that ignore a `dsound.dll` in their folder |
| Limit to 8 CPU threads | Games that crash on bigger processors |

### OpenAL Soft

![The OpenAL Soft tab](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-openal-soft.png)

**Expand audio limits** allows 256 sounds at once at 48 kHz, for games that drop sounds in busy scenes. Below it are the `alsoft.ini` changes: reverb boost, sounds at once, sample rate, default reverb and resampler. Leave each on **Default** unless the game needs a change, and switch **Verified in the game** on once you've heard it work.

### Game settings

This tab changes the game's own config files. It has three parts.

**Config files** names each file, its format and where to look for it. **+ Add a config file** opens a pop-up; choose **File** or **Registry** there. **Browse for the file…** fills in the name, works out the format from what's in the file and suggests where to look, so check all three. Under the format is a sample of what it looks like, and **Compare formats** shows every sample. The places are tried in order. **More options** covers a missing file, several copies and files left by a crash.

![The Config files part of Game settings](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-config-files.png)

**Audio settings** turn on EAX and 3D sound. **Optional settings** are extras the user can pick. Each setting has a title, a reason, the changes it makes and when it's offered (always, or only for some speakers or stores). You can reorder, move between the two lists or delete them.

![An audio setting that turns EAX on, with the keys it changes](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-game-settings.png)

Turn **Verified in the game** on only once you've seen the change work. Until then only users who ask for unverified settings see it. Changing what a setting edits switches it off again.

### Patches

![The Patches tab](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-patches.png)

Patches and mods worth trying, each with a name, address and short description. The **Every copy** list applies to all copies. A store can have its own list, which replaces it, or show none.

On the **Sideloaded** list, turn on **Official** for the publisher's own patches and add the version they bring the game to. Each other patch has a **Move or copy…** menu for putting it on another list. A store that was using the Every copy list gets its own copy of that list first.

## The preview panel

The panel shows the game's page as users will see it. Choose a store, and a **State** such as ready to install or EAX restored. The results are samples; everything else comes from your profile. The braces button shows the file as it will be saved.

![The JSON view of a profile](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-json.png)

## Saving and deleting

**Save** shows the exact change under **Save these changes?**, and **Save file** writes it, formatted the way the project does.

![The save dialog showing the lines that will change](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-save.png)

**Delete profile** asks you to confirm, then to type the file name. A game already in the database stays there until you rebuild.

![The delete confirmation](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-delete.png)

## Sending it in

**Send changes** (or **Send** on a profile) has four steps. Each profile becomes its own pull request against the `dev` branch.

**Choose** the profiles. A profile with problems can't be sent. With the GitHub CLI (`gh`, signed in) and `jq`, the app opens the pull request for you. Without them, or if you choose **Use the browser instead**, it opens GitHub with the file filled in.

![Choosing which changed profiles to send](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-send-choose.png)

**Check** flags anything that looks like it came from your computer, such as your user name. Say whether you verified the game on your own install and the store IDs on the store's page, and add a note if you like. Nothing is sent until you press **Send**.

![The check step](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-send-check.png)

**Send** shows progress. Your first send also makes your own copy of the project.

![A profile being sent](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-send-progress.png)

**Done** links to each pull request.

![The finished step, with a link to the pull request](https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/main/docs/images/profile-editor/editor-send-done.png)
