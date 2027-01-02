# Game file reference

This page covers every field of a game file, in the order of the [example](contributing.md#a-game-file). The formal definition is [`data/schema.json`](https://github.com/tanuki2k/eax-restore-linux/blob/HEAD/data/schema.json).

## At a glance

Only three things are required: `name`, `stores` and `eax` (with `api`). Steam and GOG blocks need an `id`. A game with a [`non_store`](#storesnon_store) block and no Steam or GOG block needs `exe` and `marker_files` to be found by. If you add a `game_config`, it needs `files`, and each setting in it needs a `title`, a `reason` and `changes`.

| Section | Fields | What it holds |
| --- | --- | --- |
| [Basics](#basics) | `name`, `description`, `released`, `exe`, `marker_files`, `compatibility` | Who the game is, how to find it, and how well EAX works |
| [`stores`](#stores) | `id`, `delisted`, `compatibility`, `problem`, `api`, `rollback_steps`, `store_details`, `patches`, ... | What's specific to the Steam, GOG or sideloaded copy |
| [`eax`](#eax) | `api`, `sound_system`, `versions`, `built_in`, `problem`, `fix` | How the game does 3D audio |
| [`install`](#install) | `tweaks`, `dll_overrides`, `alsoft_ini`, `alsoft_verified` | What the install does differently |
| [`game_config`](#game_config) | `files`, `audio_settings`, `optional_settings` | Edits to the game's own config files |
| [`patches`](#patches) | `title`, `description`, `url` | Patches and mods worth knowing about |
| [`sources`](#sources) | | Pages that back up the entry's claims |
| [`notes`](#notes) | | Caveats that fit nowhere else |

> [!TIP]
> Leave a field out when it's empty or at its default. Long text fields can hold line breaks, covered [at the end](#line-breaks-in-long-text).
> `description`, `reason`, `follow_up`, `problem`, `fix` and `store_details` take up to 300 characters, `notes` up to 350. A patch's `description` takes up to 300 and its `title` up to 80.

## Basics

### `name`

The game's display name.

### `description`

One sentence about what the game is. It appears in the profile's Description section in Tools → **[B]rowse game profiles**, not during an install.

Follow PCGamingWiki's pattern, in your own words: modes, then perspective and genres, then the series if there is one. For example: "Deus Ex is a singleplayer and multiplayer first-person action role-playing and immersive sim game in the Deus Ex series."

* Don't repeat what another field says. What a bundle includes, which build this is and a delisting all belong in `store_details` or `notes`.
* An Enhanced Edition, remaster or Anniversary Edition names the original and its year: "...an enhanced edition of 2000's Baldur's Gate II: Shadows of Amn."
* A bundle names its base game ("...an expanded edition of Thief: The Dark Project.") only when no other field already does.
* An expansion names the game it's for rather than the series: "...horror expansion for F.E.A.R."
* If you can't confirm something, like the modes, leave it out.

### `released`

The date of the game's first Windows release, in its earliest region, written `YYYY-MM-DD`. Use `YYYY-MM` or `YYYY` if that's all you can verify. It shows as the "Released" row of the profile.

* Check at least two sources. Wikipedia's infobox is a good start. A console release that came earlier doesn't count.
* A bundle, or a Gold, Complete, GOTY or Classic edition, takes the base game's date.
* An Enhanced Edition, remaster or Anniversary Edition is a separate build and takes its own date.
* Don't use the date a store started selling the game. Stores often show the original date anyway, or the date of a re-listing.

### `exe`

The main game executable, as a file name only, like `"DeusEx.exe"`, exactly as it appears in a real install.

The scanner uses it to pick the folder to work in. That handles layouts that name matching gets wrong, like Splinter Cell: Double Agent's separate single-player and multiplayer builds. If someone types a folder that doesn't contain the exe, they get a warning. Only add it after you've checked a real install.

### `marker_files`

Files that tell this game apart from every other, as paths from the folder that holds the `.exe`, like `["DS9.u", "Maps/M01.unr"]`. All of them must be there, in any capitalisation. Pick files only this game has, not engine files such as `Core.dll`, and check them on a real install.

A copy a launcher runs without a store ID is matched by its marker files first. A game with no `marker_files` is matched by its `exe`, unless its only block is `non_store`, which needs `marker_files`. Either way the copy counts as a [sideloaded copy](#storesnon_store) when the game has that block. When two games still fit, the title the launcher gives it decides, and if that doesn't, both are listed.

### `compatibility`

How well EAX works with the script. Leave it out until someone has played the game with the fix; a game without it is Unknown.

| Value | Meaning |
| --- | --- |
| `"verified"` | Verified on a real install, and EAX works without problems. |
| `"playable"` | EAX works with the script, but something sounds wrong with it restored that sounds right without it. Say what in [`eax.problem`](#eaxproblem). |
| `"unsupported"` | The script can't restore EAX on this build: a remaster that never had EAX, or an update removed it and no rollback brings it back. Say why in `eax.problem`. The install stops. |

The [database overview](database-overview.md#compatibility) has the questions to ask when choosing. A game an update took EAX out of, but whose stores can roll back to a build with EAX ([`beta_branch`](#storesbeta_branch), [`rollback_builds`](#storesrollback_builds)), is not unsupported: rate it on how it plays after the rollback.

## `stores`

An object with a `"steam"` key, a `"gog"` key, a `"non_store"` key, or any of them. Every field below goes inside one of these blocks.

> [!IMPORTANT]
> Leave out the key for a store that doesn't sell the game. A GOG-only game has no `"steam"` key, so there's no need to write "GOG only" anywhere.

### `stores.non_store`

The copies of the game that didn't come from a digital store: a disc, or a free community build such as OldUnreal's. The database doesn't tell retail and community copies apart. Until someone has verified such a copy, give the block `"compatibility": "unknown"`, which only `non_store` can set. Without a `compatibility` of its own the block takes the game's rating.

A game with the block needs `exe`, and one with no Steam or GOG block also needs `marker_files`, since a copy with no store ID is found by its files. Don't make up an ID. A copy of a game that has no `non_store` block shows as Unknown, because nobody has checked it.

The block takes `compatibility`, `problem`, `api`, `store_details`, `patches` and `extra_exe_folders`, with the same meaning as for a store. It has no `id`, `delisted`, `id_source` or `companion_apps`, and nothing to roll back: no `rollback_steps`, `beta_branch` or `rollback_builds`. Half-Life is an example. Its Steam block is unsupported, and its `non_store` block is verified, for the pre-2013 release.

### `stores.non_store.patches`

Works like [`stores.*.patches`](#storespatches), and its entries can take two more fields. Set `"official": true` on the publisher's own patches, such as the updates a disc copy needs to reach the current build, and `version` to the version a patch brings the game to: `{ "title": "Patch 1.1.1.0", "version": "1.1.1.0", "official": true, "url": "https://example.org/patch" }`. A store keeps its own build patched, so only this list allows them. Official patches are shown first and marked as such, and the installed version isn't checked. Link the publisher's own page for an official patch, never a mirror.

### `stores.*.id`

The numeric Steam AppID or GOG game ID. Library scanning matches on it.

For GOG, use the ID Heroic installs the game under. That's its `appName`, which is also the `gameId` in the game folder's `goggame-<id>.info`. If GOG only sells the game inside a pack, use the ID of the game and not the pack. Dungeon Siege's store page is the Dungeon Siege Collection (1142020247), but the game itself is 1185868626. `https://api.gog.com/products/<id>` says `"game_type": "pack"` for a pack.

### `stores.*.delisted`

`true` when the store has pulled the game from sale. People who already own it keep access. This is only about availability, not price.

### `stores.*.id_source`

Leave it out if you checked the ID against the store's own page or API. That's the default.

* `"local_install_verified"` means you also confirmed the ID against a real local install.
* `"steamdb_historical"` means the store page is gone and the ID comes from SteamDB's history, not from a local check. This is the only value that adds a line to the game profile.

### `stores.*.compatibility`

This store's own [`compatibility`](#compatibility), when it differs from the game's. Use it when the stores' builds behave differently, or when only one store's copy was checked: a game with `"compatibility": "verified"` in its `gog` block and none at the top is Verified on GOG and Unknown on Steam. The profile shows each store's rating when they differ, and the install goes by the store it's installing from.

### `stores.*.problem`

This store's own problem text, shown in place of [`eax.problem`](#eaxproblem) for this store. Set it beside a store `compatibility` of `"playable"` or `"unsupported"` when the problem is specific to that store.

### `stores.*.api`

`"directsound3d"` or `"openal"`, to override `eax.api` for this store's build only. Set it only where a store's current build really differs.

Thief Gold and Thief II are an example. Their `eax.api` is `"directsound3d"`, but GOG's build comes with NewDark pre-installed, which runs audio and EAX reverb through OpenAL, so the `gog` block says `"api": "openal"`.

### `stores.*.beta_branch`

Steam only. The exact `BetaKey` name of a beta branch that restores EAX on this store's build (right-click the game, then Properties → Game Versions & Betas). Set it only when the store's rollback steps name such a branch.

It also tells the install that the current build has no EAX: the install waits until the game is on the branch, and the profile shows how to get there. With it, the install can tell whether the user's Steam manifest already has the branch selected.

### `stores.*.rollback_builds`

GOG only. The build IDs that keep EAX, as the `buildId` in the game folder's `goggame-<id>.info`. GOG Galaxy and Heroic can roll a game back to one of them. List every such build GOG still offers. GOG's builds list for a game is at `https://content-system.gog.com/products/<id>/os/windows/builds?generation=2`.

Like `beta_branch` on Steam, it tells the install that the current build has no EAX, and lets it see that the user has already rolled back. When the install's `goggame-<id>.info` has no `buildId`, the install can't tell, so it warns and asks.

### `stores.*.rollback_version`

GOG only. The version to go back to, written as the launcher's version list shows it. When several builds share a name, add the date: Star Wars: Knights of the Old Republic II has three builds called 1.0b, so its entry is `1.0b · 2019-05-29`, copied from Irori's list. The install says "Roll <game> back to version …" ahead of the steps on every launcher, so a user on Faugus or Lutris still learns which version they need.

It is display text. The install checks the build against `rollback_builds`, never this field. Irori's `installed.json` has no date, so the date comes from you.

### `stores.*.rollback_steps`

This store's own steps to roll back to a build where EAX works. The profile, the install's warning and the desktop app show it in place of [`eax.fix`](#eaxfix) for this store. Set it when the way back differs between stores.

### `stores.*.rollback_steps_by_launcher`

Steps for a launcher whose way back differs from `rollback_steps`: a text each for `heroic`, `irori`, `faugus`, `lutris` and `bottles`. A launcher without an entry shows `rollback_steps`. The `faugus`, `lutris` and `bottles` fields are placeholders: those launchers can't roll a game back yet, so leave them empty, and the app says so in its own title. The released script and app only read `rollback_steps`, so that text has to make sense on its own.

Irori holds a game on a build when its "Stay on a specific version" box is ticked, which it records as `pinnedVersion` in its `installed.json`. The install reads that flag and warns when a game is on a `rollback_builds` build without it, because Irori's next update would take EAX out again. Faugus and Lutris can't keep a game on an older version, so for them the text can only say which version is needed and where to get it.

Star Wars: Knights of the Old Republic II is an example. Steam brings EAX back with its `legacypc` beta branch, while GOG keeps the original build as an older version you pick in Heroic or Irori, each with its own `rollback_steps_by_launcher` entry. Each store's block has its own `rollback_steps`, and the profile shows them under "Restore on Steam" and "Restore on GOG". The `gog` block's `rollback_builds` lists the original builds, so an install already on one of them skips the warning.

### `stores.*.extra_exe_folders`

Folders holding other executables that the same title starts, like `["FEARXP", "FEARXP2"]` for F.E.A.R. Platinum, whose expansions Heroic launches from the one install.

* A plain name is a folder under the game's exe folder. A name starting with `game_root:` is under the install folder instead, for builds that sit side by side. Steam's Aliens versus Predator Classic 2000 lists `["game_root:bin", "game_root:bin_Crossplay"]`, because its launcher runs either one.
* List every such folder, including the main one. Whichever folder is the exe folder gets skipped.
* Each folder gets the same game-folder files as the main exe, and folders missing from an install are skipped. The prefix, the registry and the launcher override are shared.
* When Steam lists the extra games as separate apps with their own prefixes, as it does for F.E.A.R.'s expansions (AppIDs 21110 and 21120), give each its own entry with its own `exe` instead. The exception is an app that runs this entry's exe from its own folder. That's what `companion_apps` is for.

### `stores.*.companion_apps`

Steam only. AppIDs of other Steam apps that run this game's exe from its folder with different arguments. DOOM 3's Resurrection of Evil is `[9070]`, and it runs `Doom3.exe +set fs_game d3xp`.

The game-folder files and settings are shared already, but Steam gives each of these apps its own Proton prefix and launch options. So the install also sets up each one's OpenAL runtime, prefix DLLs, VC++ runtime, registry and DLL override. Uninstall puts them back, and Tools → VC++ install covers them.

A companion app that isn't installed is skipped. One that hasn't been launched yet, so it has no prefix, gets the usual "launch it once, then check again" prompt.

### `stores.*.store_details`

Prose about what's specific to this store's listing, such as:

* differences in the engine or audio path ("It comes with NewDark pre-installed...")
* how the game came to be delisted
* packaging quirks ("Heroic installs this bundle as two separate library entries")
* facts that say which build it is ("Both stores sell this as the 'Planetary Pack'", "This is the original 1999 Planescape: Torment")

A few rules apply:

* A game that isn't an Enhanced Edition, remaster or remake never mentions one. That goes for `store_details`, `notes` and every other field, even to say it isn't one. Only the Enhanced Edition's or remaster's own `eax.fix` may point back to the classic ("If you also own the classic...").
* The exception is a store that sells them together. Its `store_details` may name everything in the bundle, remaster included: "DOOM 3 is sold as a bundle with Resurrection of Evil and DOOM 3: BFG Edition."
* If a fact applies to more than one store, repeat the text in each store's block. Write each copy so it stands on its own and never refers to "the other store" or "the Steam version", because a user only sees one store's block.
* Don't name the script's own parts (DSOAL, OpenAL Soft) or talk about "paths" or "intercepting". State the fact and let the script say what it will use. A `problem` may name DSOAL when the problem is something that goes wrong with it.

### `stores.*.patches`

A list of patches for this store's build only. It replaces the game's [`patches`](#patches) for this store, so set it when the stores run different engines and need different patches (for example, one build ships NewDark and the other doesn't). An empty list, `"patches": []`, shows none for this store. A store with no `patches` key takes the game's list. Each entry has the same fields as in [`patches`](#patches).

A patch for one copy only goes in that block, with no game-level list. In `non_store`, that's how to list OldUnreal's community patches for a game whose Steam and GOG builds don't need them.

## `eax`

How the game does 3D audio, and whether EAX works in the current build.

### `eax.api`

Required: `"directsound3d"` or `"openal"`. This is the game-level audio API. It applies to any store without its own `api` override and to installs outside a store, and it decides which engine the script installs.

### `eax.sound_system`

Optional: the audio middleware the game is built on. `"miles"` is the Miles Sound System. A game that uses it ships `mss32.dll`, usually with `msseax.flt` and `mssds3d.flt`. `"qsound"` is QSound's QMixer; a game that uses it ships `qmixer.dll`. Only set it when you can check it, from the game's folder or a source listed in `sources`. Leave it out when you don't know. It is shown on the game's profile as "Sound system" and nothing else depends on it. The choices and their names are in `data/schema.json` (`enum`, `x-labels` and `x-short`), so a new sound system is added there. The database build copies the names into `game-database.json`.

### `eax.versions`

The EAX versions the game supports, as strings. Only fill it in from a source you can point to: the game's manual or readme, its in-game audio menu, or a maintained compatibility database. Cite the source in `sources` or in your PR description. Leave it out for a remaster that never had EAX. For a game an update took EAX out of, list the versions the original release had.

### `eax.built_in`

Set it to `true` when EAX already works in this build without the script, for example because the game ships its own OpenAL32.dll with EAX. The install says so and asks "Install anyway?", which defaults to No. It says nothing about compatibility: a built-in game can still be Verified, Playable or Unknown.

### `eax.problem`

What's wrong, in plain words. It appears in the profile's `Status:` block.

* For a `playable` game, what sounds wrong with EAX restored. Required.
* For an `unsupported` game, why the script can't restore EAX. Required.
* For a `verified` game, a known limitation that isn't the fix's fault, like maps with no environmental audio. Otherwise leave it empty.

Every entry is a current store listing, so don't add "make sure you're patched to at least version X" advice. When the problem differs between stores, put it in each store's own [`problem`](#storesproblem).

### `eax.fix`

How to get a build where EAX works, such as a retail or CD copy, or the original release of a remaster. It applies to the whole game. On an unsupported game it shows under "Alternative". When the steps differ by store, put them in each store's own [`rollback_steps`](#storesrollback_steps) instead. Settings in the game's own config files belong in `game_config`, not here.

## `install`

What the install itself does differently for this game.

### `install.tweaks`

A list drawn from the values below. Each one turns the matching Advanced Compatibility Tweak into a prompt that defaults to yes. For an OpenAL-native install (`eax.api` is `openal`), `eax_unified` and `com_registry_routing` are ignored.

| Value | Use it for |
| --- | --- |
| `"eax_unified"` | Games that reach EAX through Creative's `eax.dll` "EAX Unified" shim instead of native DirectSound3D. The install runs Creative's EAX Unified installer in the game's prefix, unless the game's folder already has its own `eax.dll` or `eaxunified.dll`. Uninstall removes it again. |
| `"directmusic"` | A game whose menu or level music plays through Microsoft's DirectMusic, which Wine doesn't fully provide, so it is silent without it. The install runs winetricks for `dmband dmcompos dmime dmloader dmscript dmstyle dmsynth dmusic dmusic32 dswave` before it copies the audio fix, and skips it when the prefix already has a real `dmusic.dll`. With DSOAL it leaves out winetricks' `dsound`, which is Microsoft's DirectSound and would only be replaced by the fix. An OpenAL Soft install has no DSOAL to take its place, and DirectMusic still needs a real DirectSound, so it adds `dsound` there. Uninstall leaves it in the prefix, since winetricks can't take it out. Set it only after a clean prefix without it has been shown to lose the music. Any game can still opt in: the script offers it among the advanced tweaks and the desktop app always lists it beside VC++, and this value only makes it the default. |
| `"expand_audio_limits"` | A game independently verified to need it, like F.E.A.R., whose audio drops out in large firefights. |
| `"com_registry_routing"` | A game independently verified to need it, like Grand Theft Auto: San Andreas. |
| `"limit_cpu_threads"` | A game that crashes or hangs on a CPU with more than 8 threads, like TimeShift. Only offered on such a PC. The install adds `WINE_CPU_TOPOLOGY=8:0,1,2,3,4,5,6,7` to the game's Steam launch options, Heroic environment variables, Faugus launch arguments or Lutris environment variables, beside the DLL override, and uninstall takes it out again. Anywhere else (the override in the registry or set by hand, or a game run from Bottles or a plain prefix), the install says what to add by hand. |

### `install.dll_overrides`

DLLs the game ships that Wine would otherwise replace with its own. GOG's Alien Nations is an example: its `winmm.dll` plays the music from `.ogg` files, so it has `["winmm"]`. Write each name in lower case without `.dll`. Only names are accepted, and each is loaded from the game's folder first, then Wine's own.

The install adds them beside its own DLL override, in the launcher or the prefix's registry. Uninstall restores the launcher's old value. An override in the registry is left in place.

### `install.alsoft_ini`

OpenAL Soft settings offered for this game in the Game Audio Settings step (phase 3), written as section, key, value strings. Only these keys are allowed:

| Key | What it does |
| --- | --- |
| `reverb.boost` | Decibels added to all reverb. Raise it for a game whose reverb is hard to hear. |
| `general.sources` | How many sounds the game can play at once. |
| `general.frequency` | The sample rate sound is mixed at, in Hz. |
| `general.default-reverb` | The reverb preset used where the game doesn't choose one. |
| `general.resampler` | How sounds at another sample rate are converted. |

For a game with quiet reverb that's `{ "reverb": { "boost": "6" } }`. Listen for the reverb popping before you settle on a value.

### `install.alsoft_verified`

Set it to `true` once the `alsoft_ini` values are verified on a real install. Without it they count as unverified and are treated like an unverified setting: hidden unless `EAX_RESTORE_UNVERIFIED_SETTINGS=1`, and tagged "(unverified)" when shown.

## `game_config`

Changes to the game's own config files, or to its registry settings, offered in the Game Settings step. The user sees each file, each setting and its current and new values, and confirms. Uninstall puts the original values back and leaves alone anything the user has changed since.

### `game_config.files`

The config files, each keyed by file name. A file has the fields below.

#### `format`

| Value | Layout | Example |
| --- | --- | --- |
| `"ini"` | `[Section]` headers with `key=value` lines. Leave the section out for a file with no headers, or for lines above the first one. A value the file has in quotes (`key = "5"`) stays in them, so write it without. | Unreal Tournament's `UnrealTournament.ini`, Thief: Deadly Shadows' `options.ini` (no sections) |
| `"ini_braces"` | A `[section]` with `key = value;` lines between `{` and `}` | Dungeon Siege's `prefs.gas` |
| `"set_commands"` | `set key "value"` and `seta key "value"` lines | DOOM 3's `DoomConfig.cfg` |
| `"key_value"` | `key value` lines with no sections. A bare `key` turns a flag on and `;key` turns it off. | S.T.A.L.K.E.R.'s `user.ltx`, Thief Gold's `cam_ext.cfg` |
| `"braced_pairs"` | `{key} = {value}` lines | Fallout Tactics' `bos.cfg` |
| `"quoted_pairs"` | `"key" "value"` lines, both in quotes | Shogo's `autoexec.cfg` |
| `"xml_attributes"` | A tag with its attributes in double quotes on one line, like `<Sound UseEAX="1" />`. The section is the tag's name and the key an attribute's name. The script only changes a tag the file already has, and adds the attribute to that tag if it isn't there. | Hitman: Codename 47's `Hitman.cfg` |
| `"struct_keys"` | `KEY "name" TYPE value` lines inside `STRUCT "name"` ... `END_OF_STRUCT` blocks. The section is the innermost block's name. The script only changes a line the file already has. | UFO: Aftermath's `UFOOptions.txt` |
| `"binary_offset"` | A binary file with no key names. The key is a byte position counted from 0 (decimal, or hex like `0x1b2`) and the value is that byte as a number from 0 to 255. The script only changes a byte the file already has. | Messiah's `Messiah.cfg` |
| `"binary_text"` | A binary file that stores text as a 4-byte length followed by the characters. The key is the hex bytes just before that length, like `0000803f`, and the value is the new text, up to 64 characters of letters, digits, spaces and `. _ ( ) -`. The text can change length, and the script fixes the length in front of it. It uses the first match with a length of 1 to 64 and printable text after it, and only changes text the file already has. A key like `0000803f+46` is instead the single byte that many bytes past the end of that text, with a value from 0 to 255, for settings stored after a text that can change length. Pick bytes that don't change with the user's other options. | Freedom Force's `options.dat` |
| `"binary_switches"` | A binary file of named on/off settings. The key is the setting's name. The script can only switch a setting the file already has, so the values are `"0"` or `"1"`. | F.E.A.R.'s `Profile000.gdb` |
| `"registry"` | For a game that keeps its options in the registry | Descent 3 |

A `"registry"` file works differently from the rest:

* The "file" is the prefix's `system.reg` (for `HKEY_LOCAL_MACHINE`) or `user.reg` (for `HKEY_CURRENT_USER`), and it is keyed `"system.reg"` or `"user.reg"`.
* Number (dword) and text values can be changed, and numbers are written in decimal. A binary value can only be changed one byte at a time (below).
* A value name ending in `+N` changes one byte of a binary (`REG_BINARY`) value: `"LS3D_setup+30": "0"` sets byte 30, counted from 0, to 0. Only a byte the value already has can be changed, so the user is asked to start the game once if the value isn't there yet. To find a byte, change one option in the game and compare the `.reg` file before and after.
* The script waits for Wine to save the registry and exit before it changes anything, and it won't do that while the game is running.

#### `locations`

Where to look, in order, written as `"base:path"`. The first one that exists is used. The bases are:

| Base | Points at |
| --- | --- |
| `game_exe` | The folder the game's exe runs from |
| `game_root` | The game's top-level install folder |
| `prefix_documents`, `prefix_appdata`, `prefix_localappdata` | Inside the Wine prefix's user folder |
| `prefix_public_documents` | The prefix's shared `Public\Documents`, where F.E.A.R. keeps its profiles |
| `prefix` | For a `registry` file only, as `"prefix:system.reg"` or `"prefix:user.reg"` |

> [!WARNING]
> Paths can't contain `..`, a leading `/` or backslashes. A file name under `files` must end in `.ini`, `.cfg`, `.gdb`, `.reg`, `.txt`, `.ltx`, `.gas` or `.dat`. A location must end in `.ini`, `.cfg`, `.gdb`, `.txt`, `.ltx`, `.gas` or `.dat`, except that a `registry` file takes only `prefix:` locations.

#### `all_locations`

Set it to `true` to change the file in every location that exists, not just the first. Brothers in Arms keeps `bia.ini` in its game folder and also in the prefix's AppData, so it needs this. Leave it out when the locations are alternatives for different builds, as in STALKER's `user.ltx`. The Game Settings step shows the full path of every file it changes.

#### `if_missing`

What to do when the file doesn't exist.

| Value | What happens |
| --- | --- |
| Omitted | For files the game writes on first launch. The script asks the user to launch the game once, then looks again. |
| `"skip"` | For files only some builds have. NewDark's `cam_ext.cfg` isn't in the stock Steam Thief games, for instance. Only that file's part of a setting is left out, and the Game Settings step and the closing summary say so ("left out: Thief Gold has no cam_ext.cfg"). |
| `"create"` | Creates the file in the first location whose folder exists, like Quake 4's `autoexec.cfg`. |

#### `crash_marker`

Optional. The name of a file the game keeps next to this config file while it runs and deletes when you quit from its own menu. If it's left behind, the game resets the config file on its next start. BioShock's `Running.ini` is one. The script removes the marker before changing the file, as long as the game isn't running, and never puts it back on uninstall.

### `game_config.audio_settings`

Settings that turn on EAX and 3D sound, or make them sound right, so the user doesn't have to. They're confirmed together with one prompt that defaults to yes.

### `game_config.optional_settings`

Quality-of-life settings that EAX doesn't need, like Quake 4's low-resolution textures fix. They're offered separately, and the user picks which to apply.

### A setting

Each entry in `audio_settings` and `optional_settings` has the fields below.

#### `title` and `reason`

The `title` starts with Enable, Fix, Remove or Raise, followed by the result the user gets, like `"Enable EAX"`. Reuse the same title for the same result across games. It can be at most 60 characters.

The `reason` is one or two short sentences. It starts with the game's name and says what the game does out of the box. It doesn't repeat the settings that the rows beneath it already show.

Two kinds of setting have fixed wording instead, and the reason never says what the game was set to before:

| Setting | `title` | `reason` |
| --- | --- | --- |
| Switches EAX on | `"Enable EAX"` | `"Automatically enables EAX in Quake 4's configuration."` |
| Stereo | `"Enable stereo sound"` | `"Sets Quake 4's mixer to stereo sound."` |
| Headphones | `"Enable headphones"` | `"Sets Quake 4's mixer to headphones."` |
| Pro Logic (`"matrix"`) | `"Enable Pro Logic surround sound"` | `"Sets Quake 4's mixer to Pro Logic surround sound."` |
| 4.0, 5.1, 7.1 | `"Enable 4.0 surround sound"`, `"Enable 5.1 surround sound"`, `"Enable 7.1 surround sound"` | `"Sets Quake 4's mixer to 5.1 surround sound."` |

Use the game's own word instead of "mixer" where it has one, and a bare apostrophe after a name ending in "s" ("Neverwinter Nights' mixer"). A Pro Logic setting also needs the `follow_up` `"Don't forget to set your AV receiver or Soundbar to Dolby Pro Logic."`. An EAX reason may add one more sentence for something the user would be surprised by, like the game having no sound without the change. An expansion with its own setting inside another game's entry keeps its name in the title: `"Enable EAX in Resurrection of Evil"`.

#### `changes`

The shape depends on the file's format:

* `ini`, `ini_braces`, `xml_attributes` and `struct_keys` files: file, then section, then key, then value. An `ini` file without sections skips the section: file, then key, then value. `ini_braces`, `xml_attributes`, `struct_keys` and `registry` always need the section; the database build rejects a change without one.
* `registry` files: file, then registry key, then value name, then value.
* Every other format: file, then key, then value. The key is a byte position for `binary_offset`, the hex bytes before the text (with an optional `+N`) for `binary_text`, and the setting's name for `binary_switches`.

For `registry`, give the key path as the `.reg` file shows it below its hive: `{ "system.reg": { "Software\\Wow6432Node\\Outrage\\Descent3": { "Name": "3" } } }`. The script also finds it without `Wow6432Node\` in a 32-bit prefix.

Values can use letters, digits, spaces and the characters `. _ ( ) -`. Section, key and registry-key names can use the same, except the brackets. A registry key path may also use `&`, as in `Beyond Good & Evil`. Anything else fails the schema. `true` and `false` switch a `key_value` flag, and `null` removes the key. Every file you mention must be listed in `files`.

#### `only_if`

Optional conditions. `{ "stores": ["gog"] }` limits a setting to some stores, and `{ "speakers": ... }` limits it to an answer from the Speaker Configuration step. The speaker values are:

| Value | Matches |
| --- | --- |
| `"stereo"` | Stereo. It also covers Headphones, unless the game has its own `"headphones"` setting. |
| `"headphones"` | Stereo first, then Headphones |
| `"matrix"` | Matrix |
| `"surround"` | Any surround layout |
| `"quad"`, `"surround51"`, `"surround61"`, `"surround71"` | That exact layout |
| `["surround51", "surround61"]` | Any layout in the list |

If a setting depends on a file that only some builds have, use `if_missing: "skip"` instead of a store condition.

#### `follow_up`

Optional. Something the user should do after the install. It appears in the final summary's "Before you play" box: `"Open Options -> Video and click Autodetect."`

#### `verified`

Optional. Set it to `true` once the setting is verified on a real install, and it shows "(verified)". A setting without it, or with `false`, is unverified. It stays hidden unless the user sets `EAX_RESTORE_UNVERIFIED_SETTINGS=1`, and shows "(unverified)" when it appears.

## `patches`

Patches and mods worth knowing about, shown under "Patches:" with a link to each. They apply to every copy that has no list of its own, including a sideloaded copy. A store or sideloaded block whose build needs different patches sets its own [`stores.*.patches`](#storespatches) instead, and an empty one hides this list for that block. The publisher's own patches can only be marked as official in [`stores.non_store.patches`](#storesnon_storepatches).

Each patch is `{ "title": "TFix", "description": "Bundles the NewDark engine with a range of modern-system fixes.", "url": "https://www.moddb.com/mods/tfix" }`. The `title` and `url` are required. The `description` is optional, one or two sentences on what it does for the user, with no line breaks.

Include patches that are also the practical way to get a legitimate copy of a delisted game, like OldUnreal's patches. Present a community OpenAL reimplementation as a good alternative to this script's approach, not as a second-best fallback. Don't use `patches` to suggest buying the game from another retailer. That goes in `notes`. Link the patch's own page, such as its GitHub repository or release thread, never a mirror, and leave the patch out until you have one.

## `sources`

The pages that back up the entry's claims. The short "(per PCGamingWiki)" citations in the prose point here. They're listed last on the script's game profile screen as clickable links.

Give each one a name: `{ "title": "PCGamingWiki: Quake 4", "url": "https://www.pcgamingwiki.com/wiki/Quake_4" }`. A bare URL string still works, and it shows just the address. The script prints each address under its name, so any terminal can open it.

## `notes`

Caveats that no other field covers: pointers to sibling entries, notes that set expectations ("reverb here is subtle, and that's expected, not a bug"), and controller, multiplayer or mod quirks.

## Line breaks in long text

These fields can hold line breaks: `description`, `notes`, `store_details`, `eax.problem`, `eax.fix`, and a setting's `reason` and `follow_up`. Write `\n` in the JSON (or press Enter in the profiler's editor) for a new line, and `\n\n` for a blank line between paragraphs. Don't break lines just to wrap them. The script wraps text to fit the screen.
