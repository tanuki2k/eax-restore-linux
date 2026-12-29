# Native GUI against the web GUI

How each screen compares with the web GUI it was rebuilt from. That app has been removed; its last copy is in
commit `f5b7d2d`. Anything done differently on purpose is in the last column.

Status: **done** matches the web screen and runs on real data; **look only** matches how it looks
but nothing is wired to the real backend yet; **todo** not started.

| Screen | Status | Gaps and deliberate differences |
|---|---|---|
| Library grid | data wired, actions in | Games, status, rating, favourites and covers come from `gui-backend`'s scan. The star saves to `gui.json`, the Library opens on the saved View, the refresh button (it turns while loading) and a changed Library source re-scan (covers whose file hasn't changed are kept, not decoded again). The Filters panel (Rating, Store, Launcher and, in the grid, Sort by, with a count on the button and a Reset link) and the list view (a header that sorts by Game, Year, Store, API, Rating or Status, one row per game) follow `lib/filter.ts`: the chips count what each view would show with the choices and search kept, and a game added by hand is its own Store choice. Differences: the list's rows scroll inside their box, with the header pinned above, instead of the whole page scrolling; the list is one Tab stop (arrows, Page keys, Home, End and Enter), so its star is by mouse only. The Filters choices aren't kept between runs, as in the web. The header's `+` (add a game), the update banner and the cover top-up after a refresh are in (see their sections below). The game database is the saved or downloaded copy, as in the web window, so a first run with no network shows an empty library. Covers come from the backend's lookup (Steam's art, Heroic's poster, the kept `covers` folder); a wide banner is shown whole over a blurred copy of itself (native only); Heroic's files have no extension, so they're opened by their contents. As the web does, the games no launcher has art for are downloaded once a session (and again on Refresh), with the saved SteamGridDB key if there is one, and the grid redraws if any arrive. |
| Profile editor grid and list | data wired, form in | Reads the profiles through `gui-backend` (the same call as the web), so it follows Editor mode and the saved repository folder or the app's own copy, and carries each profile's dates and build state; the five badges follow `store.rs` and `editor.ts`. The chip counts follow the search and the Filters choices (the web's editor counts every profile whatever the filters say). The Filters panel (Store, Database (All, Built or Needs rebuild, where build states are known; native only), and Sort by in the grid) and the grid and list toggle work, and the list has the web's nine sortable columns (Game, Year, API, Settings, Unverified, Rating, Last edited, Created, Tags), giving up API and Created, then Year, Settings and Unverified, as the window narrows. Differences: the list is one Tab stop (arrows, Page keys, Home, End and Enter), and the Tags column shows Draft, Changed and Not built. The orange "needs a rebuild" frame, add and refresh are in (see Profile editor: build state). A draft's cover turns to colour on hover, as the web's does. The "none" and "not needed" badges use a faded solid border because Slint can't dash a border. |
| Settings | data wired (Library, Install defaults) | About is its own section, above Support, with cards crediting the projects the app is built on and Slint's attribution. The six setting rows and the library sources read and write the real `gui.json` through `gui-backend`, and Reset returns every setting (rows, sources, theme, editor panel, Editor mode) to its default, keeping favourites, the artwork key and dismissed notices. Build lists show the saved lookup first, then GitHub's. The Appearance theme is saved in `gui-native.json` beside `gui.json` (the web window keeps its own in the browser's storage, so the two don't share it); "Match my system" follows the desktop's dark or light setting, live. The section list stays pinned while the page scrolls and becomes a strip along the top below 700px, as the web page does. The Storage section (its Cache and Files cards) lists what the backend counts (with its hints), Open folder opens it, and Clear cache runs the web's two-step typed confirmation (type "clear cache"), refuses during an install, says "Cleared N." and re-reads the sizes; the Files and Releases buttons open their folder or page, with the web's errors under the card. The Welcome dialog (the disclaimer, and this version's release notes as a "What's new" card when a notes file exists; a development build says it has none and shows no link) opens on the first run of each build and from Settings → About → Show it again; Got it or Escape acknowledges the build, which is kept in `gui-native.json`. Differences: bold marks and links in the notes show as plain text (a line can't mix styles), and the "full notes" button is the only link. The SteamGridDB key saves and removes through the same backend as the web (system keyring), looks for covers when one is saved (only a failure is shown, not the count), hides the key row and its note while Use SteamGridDB is off, and has the "Get a free key" link; the strings are the web's. Editor mode is wired to the same backend calls as the web: the toggle, the local-repository toggle with its folder field (checked when you press Enter, or leave the field, or pick a folder), Browse, and Update profiles with the web's result sentence. The sidebar's Profile editor entry shows only while the mode is on. Browse runs the system's own dialog (`zenity`, then `kdialog`) because Slint has none; with neither installed it asks for the path to be typed. The Profile editor screen reads the same saved folder or app copy. The Builds rows list "Latest" and every build the lookup found (a pinned one is saved and shown with its release date), the dropdown is capped at 280px and scrolls, opening on the chosen entry, and "Looking up the available builds…" shows while GitHub answers. |
| Search box (shared) | done | Clear (✕) button and Esc, as a browser's search field has; the text is kept on the window, so it survives a visit to another screen, as the web's does. |
| Card (shared) | done for look | 2px frame, 3px on hover, rises 4px. The hover ring starts 1px inside the frame so its soft edge sits on solid colour. |
| Game page | partly | The hero card has the game's wide art behind it, fading into the card (native only; it is also fetched when the pointer rests on a card). Click a card to open it; the close button goes back. The pop-up has no header bar, unlike the web: Close floats over the profile, the review and a finished run, and Back and the confirming button sit pinned under the left column (a successful run has OK instead). Escape also closes a finished run. Header, hero (cover, store chip, rating, star that follows the Library's, Delisted chip, facts two to a row) and the Overview and Sources tabs match the web page and read `gui-backend`'s `detail`. Differences: the About card's label column is a fixed 150px (the web's fits its content), and the hero never stacks. The web stacks it (cover above the details, facts in one column) at 520px or less; here it is always side by side, which is harmless because the hero is only that narrow in a window about 980 to 985px wide (worked out from the layout, not seen in the window), where the details column is still about 300px. The status box is in, ported from `statusBox` and reading the engine's checks (`gui-backend`'s `status::of`), with Check again. The Checks and Files tabs are in, with the "N checks passed" link opening Checks, the game folder and prefix opening in the file manager, and Check again. Differences: the Checks list doesn't reflow at the web's 520px. The install rail and the Restore EAX tab are in: opening a game opens its install session in the backend, the tab lists the setup's choices as dropdowns (the web's Select), picking one goes through the session, and the rail beside the page (under the tabs when the page is under 900px) lists what the install will use, with changed values in brass; Check again re-reads it. The rail always lists all 13 rows the engine can offer, so its size never depends on the game: a game's own choices live, the others greyed "N/A" (a dash while the page opens), where the web lists only the game's own rows and shows a message instead for a game with nothing to install, and the install page is opened on hover so its rows are there on arrival. The Game settings and Optional tabs list each setting with its badges, why, what to do before playing, what it edits (collapsed) and, when the install knows it, a switch; the Restore EAX tab has the sound log switch and level, and the rail counts what is on. The page opens as a pop-up over the library, which stays where it was (Escape or a click outside closes it, though an outside click does nothing during a run or a setup change), without the web's fade and lift. The rail's button opens the Review (the web's review screen, in the same pop-up: steps, the plan's lines, Good to know, a bottom bar); Install starts the run, shown in the same pop-up: steps with a bar and spinner, the run's questions as a dialog, the outcome (or failure), What changed, notes and the install log; Back reloads the page and the library. Closing the window during a run asks first, as the web does. Install and uninstall were run on a real game on 27 December 2026. The rail's Uninstall button opens "Undo restoring EAX" (the files removed, those that stay, the choices, Good to know) and its Uninstall runs through the same run page; the button is always there and greyed for a game without the fix, so the rail stays one size (the web shows it only when installed). The Files tab's Delete prefix opens the web's three-step typed confirmation (what goes, what that means, type the game's name), refusing where the engine does; deleting then re-checks the game. Differences: a setting's badges sit beside its title (on their own line under it in a narrow card; the web wraps them), are coloured by status and include "Verified" (the web shows only "Unverified"), the rail isn't sticky in the narrow layout. The build lists come from the last saved lookup at start-up, replaced by GitHub's when it lands (the settings, the install pages and the checks all read it), and a game with EAX restored shows the web's brass "Newer builds are available" strip, inside the status box, with Update builds, which runs through the run page without a review. The known-issue card is in, under the status box by the web's rule. In a narrow page the status box's link and buttons go under its text. The pop-up eases in and out as the web's Dialog does (the backdrop fades over 180ms, the box lifts in from 40px below over 280ms and drops 16px on the way out). A "Change cover" link under the page's cover opens the web editor's picker (SteamGridDB's most popular grids as tiles (twelve, six across; grey placeholders swell in a left-to-right wave while they load, then the covers fade in; no scores, which SteamGridDB reports as 0 for most grids), or back to the automatic cover); it needs a saved key, a click only selects a tile and Apply saves it (the web saves on the click), pinned so no lookup replaces it, and updates the page and the Library at once. "Use the automatic cover" looks again, and the page's own picture only changes when it's opened next. The Profile editor uses the same dialog. Library covers that are muted (not on this PC) fade from grey to colour while the card is hovered or focused and back, as the web's `muted` does; the cards still waiting for a cover pulse (opacity 1 to 0.6 over 2.4s, all together) while the cover download or the reload after it runs; both stop when the desktop asks for less motion. The Profile editor does the same: once a session, when Editor mode is on, it downloads covers for the profiles that have none (the web's `fetchEditorCovers`, with the saved SteamGridDB key), pulses the placeholders meanwhile, then reloads to show the new ones (a cover appears at once, with no fade-in). A card still without a cover says "Finding artwork…" while the lookup runs and "No artwork found" once it has finished with nothing; a failed lookup (offline, say) says nothing, as the web's does. |
| Install setup, review, run, uninstall | done (see the Game page row) | Run progress uses `gui-backend`'s `runner::pump`. Install and uninstall were run on a real game on 27 December 2026. |
| Tools (DirectMusic, VC++, EAX Unified, sound log) | done | See the Tools section below. |
| Profile editor form, Submit | done | See the Profile editor sections below. Ported before the web GUI was removed. |

## Open gaps

Delete a line when it's done. Deliberate differences from the web aren't listed here; they're in the table and sections below.

Run on 27 December 2026 with The Wheel of Time (GOG, Heroic): install and uninstall on the real game. The game
folder and Heroic's config came back apart from the uninstall record; the prefix kept the VC++ runtime the install
added (uninstall leaves it), and was then put back from a backup. On a copy of it in a sandbox: install, uninstall, sound logging on and off, log file deletion,
the VC++ runtime batch, uninstall from the Tools list and prefix deletion. Nobody has listened to the game since.

Run from the window on 27 December 2026, on real installs. Game folders and prefixes were put back from backups
afterwards:

- Update builds on F.E.A.R. (Steam) and Clive Barker's Undying (Faugus), two games in one batch.
- DirectMusic on Unreal II (Heroic), one game, from its row's Add button.
- EAX Unified on Arx Fatalis (Steam), one game, after installing EAX there without it.
- The sound log's Basic and Full picker on F.E.A.R.
- The Profile editor's Add game, into a scratch copy of the repository.

**Missing**

- Listening: none of the games above has been played since.
- A leftover `dsoal-aldrv.dll` with no `dsound.dll` beside it (seen in Unreal II after an uninstall) makes
  DirectMusic skip Microsoft's `dsound`. The script's `directmusic-flow.sh` checks the same way.
- No screen reader testing: controls carry names and roles, checked in the accessibility tree only.

## Phase 2: cosmetic fixes

Each was checked on 27 December 2026, in the code and, except the last, on screen. The "Good to know" cards in a
narrow page, the config file name's face, local dates, the list tags' hover text and the banner's animation are done (it slides, where the web's faded).

- The Checks list keeps its two columns in a narrow card, where the old web app stacked them. Minor: at a 985px
  window it still reads cleanly.
- Release notes would show bold text and links as plain text. The current `gui-v1.0.0.md` has neither.
- Cover height is the width times 1.5, not rounded to whole pixels. No visible fault found (code and one width).

## Known differences that apply everywhere

- **Scrollbars** are themed (see Scrollbar below).
- **Less motion**: when the desktop asks for it (the portal's `reduced-motion`, KDE's instant animation speed or
  GNOME's animations switch), transitions, the loading placeholders and long card names stop moving. Spinners still
  turn, because they say work is going on.
- **Keyboard**: buttons, toggles, tick boxes, chips, the sidebar, the Settings side list, the game page's tabs, links, dropdowns, segmented controls and theme swatches take Tab focus (a brass ring inside the edge, except the game page's tabs, whose focused label goes bold and bright with a quiet underline; the mouse never focuses them). Space and Enter press them; the arrows step a segmented control and a closed dropdown; an open dropdown list takes Up and Down, Space or Enter to pick and Escape to close. The library's and the editor's card grids are one Tab stop: the arrows move between cards (the focused card lifts and is outlined as under the pointer), Page Up, Page Down, Home and End jump, Space or Enter opens a game, and the list scrolls to keep the card in view. Under a pop-up Tab only reaches the pop-up, and under a dialog only the dialog, so it can't wander behind; Escape closes the dialog before the pop-up. Not done: each theme swatch is its own Tab stop (about twenty), and nothing has been tested with a screen reader.
- **Rich text**: a `Text` can't mix bold, links and plain text in one wrapped paragraph. The Welcome dialog's release notes have their formatting flattened.
- **Text selection**: labels aren't selectable, so paths and the run log need a read-only text input where copying matters.
- **Minimum window size** is the web window's, 960 by 600.
- **Pixel alignment**: the cover height is the card width times 1.5, which isn't a whole number for an odd width. Not rounded yet.

## Tools

The tile page matches the web's (same six tiles, wording and icons). Sound logging, VC++ runtime, EAX Unified, DirectMusic and Update builds have their table: search, All / needs it / has it filter, refresh, sortable Game and Status columns, switches (VC++ runtime, sound logging) or ticks (EAX Unified, DirectMusic, Update builds), the "Good to know" card, and the bar with its button. Each game runs on its own, through the same runner as an install, with launchers held shut until the batch ends; a failure shows under its row and the rest go on. Under 980px the cards move below the table and the page scrolls to them. Differences: the arrows move between a table's rows and Space ticks or switches (never uninstalls or deletes), and the row's own controls are still reached with Tab. Sound logging adds the Basic / Full picker (shown while a game's log is on), each game's log file size with Delete, and Delete all log files, which reuse the Delete prefix dialog (the typed phrase is the game's name, or "delete all logs"). DirectMusic uses the same table with its own survey and job, and its two side cards (the parts that go in, and that it can't be removed). Uninstall (the web's Manage installs) lists every game on this PC with search, an All / EAX installed / No EAX filter, a launcher filter, sortable Game, Launcher and EAX columns, ticks with an Uninstall bar that asks first (one ticked game opens its own Uninstall page over the list; several are each run with that page's default choices), and Delete prefix opens the same typed-confirmation dialog without opening the game's page.  All six tools are in. The layers page stays on screen 3, reachable only from a snapshot hook. Run against a copy of a real prefix: sound logging on and off, log file deletion, the VC++ runtime batch, Uninstall and a prefix delete. EAX Unified, DirectMusic, Update builds and the level picker have run on real installs.

## List icons

Every list view shows the game's own small icon, falling back to its poster: the Library's list mode, the Profile editor's list (looked up by the profile's Steam or GOG id, which the web doesn't do) and the Tools tables. The grids keep the posters.

## Profile editor form (slice 1)

Click a card or list row to open the profile. The page has the web's header (back, name, Draft chip, Save), a tab
bar with an edit dot and a red problem dot, a problems strip that expands, and the leave-without-saving bar.

- **General tab:** name, description, first-released date, program file, notes and sources (add, move, remove, Undo
  per field), with the schema's length counters and the web's URL rule.
- **Checking:** the backend's `validate` runs 350 ms after the last edit, off the window thread; a problem lands on its
  tab and field. Save writes through `save` and lists what is still wrong.
- **EAX tab:** rating cards, the limitation and fix fields (folded behind a link until wanted, and boxed together under the rating once it is Playable or Unsupported, as on the web),
  audio API, EAX versions, built-in switch and audio middleware. The API card has no schema description line.
- **Stores tab (part):** a Steam / GOG / Sideloaded picker with an edit or problem dot, add and remove a store (the
  remove button asks twice, red, beside the picker), the store ID (a number once it reads as one), delisted, listing
  details, the per-store audio API and rating overrides, and the per-store problem. "Getting an EAX build back" (beta
  branch, version, numbered steps, build IDs, steps per launcher) and "Rarely needed" (extra exe folders, companion apps,
  how the ID was checked) are folds as on the web, open by themselves when something is set. A Sideloaded copy lists its
  marker files. Not here yet: official patches for a Sideloaded copy. The picker row stays fixed above the scrolling
  page on the Stores, Patches and Game settings tabs.
- **Patches tab:** the game's list ("Every copy") and a store's own list that replaces it, with the web's "same as
Every copy", "Change for" and "Show none for" choices. Each patch has a name, an address and an optional description,
and can move or be removed. Official patches (Sideloaded) are not here yet.
- **Compatibility and OpenAL Soft tabs:** the five tweaks as tick cards (the two DirectSound-only ones are greyed out
  for an OpenAL game, unless already ticked), the five alsoft.ini drop-downs with the web's choices (an unknown value
  stays selectable), and "Verified in the game", which clears itself when a value changes. A tab's edit dot now follows
  what changed on it, so a patch edit no longer lights Stores.
- **Sound system** is a drop-down.
- **Game settings, Config files page:** the files are listed at the left (name and format, with the box that adds one under them) and the one picked shows at the right, as the Audio settings page lists its settings; this is a deliberate change from the web, which stacks a card per file. The card holds its name (editable, and the
  settings that change it follow the rename) and Remove on one line, Format, an ordered list of places (a base
  drop-down and a path), "More options" (if missing, every copy, crash marker; open by itself when one is set), and the
  add box under the cards. Remove asks twice, only for the file it was pressed on, and says how many settings use it.
- **Fill from PCGamingWiki:** the General tab's button looks the game up (the page its sources already link to, else its
  name) and offers the description, release date, Steam and GOG IDs and the link in a pop-up. A date or an ID is ticked
  for you, a description already there is not, and nothing is written until Apply.
- **Game settings, Audio and Optional pages:** the settings are listed at the left (a tick when checked, "Always
  offered" or "Only for ...", dots for an edit or a problem, and Add a setting) and the one picked shows at the right:
  the Verified in the game switch with up, down, Move to Optional/Audio and a two-click Delete; title, reason and an
  optional "after installing"; Always or Only sometimes with speaker and store chips (stores only with two stores
  listed); and what it edits, as the web's table of files, sections, keys and values (Set to, Turn on, Turn off,
  Remove key), Add a key, Add a section and Change another file. Editing what it edits or when it's offered clears the
  checked mark and says so. Differences: switching to another setting drops a half-filled blank key row (the web keeps
  every editor mounted). A problem inside another setting now picks that setting.
- **Help marks:** a "?" beside a label shows the schema's full description when hovered, as the web's title does, on the text, paragraph, chip, drop-down and switch fields, the list headings and the config files' format and places. Differences: the web uses the browser's own tooltip, which also appears on keyboard focus; this one is hover only, in a 340px box.
- **Browse, tab counts and the bottom bar:** Browse beside Program file and under Marker files opens the system's file dialog (`zenity`, else `kdialog`), and marker paths are measured from the exe's folder as in the web. The tabs show the web's counts. The bar sits under the grid as well as the pages, and its top line meets the sidebar's Build divider. The bar shows the branch, the changed-since-build count and Rebuild database. A disabled Submit (the header's and the bar's) says "Save your changes first." in a tip, as the web's title does.
- **Page header and pop-ups:** the file name sits under the title (with Draft beside it), and the header has Discard changes, Hide panel / Show panel, Delete profile, Submit and Save. Save opens the web's "Write these changes?" pop-up with the diff. Delete asks in three steps and ends with typing the name. Discard asks first. Move to drafts / database sits under the tab bar on General. A problem in the list jumps to its tab and opens what is folded around it. A problem in the list jumps to its tab, opens what is folded around it, scrolls the field to the top and outlines it in brass for about two seconds. Differences: Patches is now the last tab (the web keeps it fourth).
- **Send:** the header's Send and the bar's Send changes open the web's four steps (Choose, Check, Send, Done) over the Profile editor, with the same checks, the pull-request route through the GitHub CLI and the one-profile browser route. Differences: the browser route's Copy uses `wl-copy`, `xclip` or `xsel` and says so if none is installed; the step bar is plain text; the personal-data list isn't scrolled apart from the page. Sending itself hasn't been tried against GitHub from this window, only the first two steps against real data.
- **Official patches:** the Sideloaded store lists them (name, version, address), with the web's add, move and remove.
- **Marks and icons:** every schema-required field shows a red star; an edited input, dropdown or paragraph gets the brass outline and fill; the header counts unsaved fields ("3 unsaved"); Undo sits right after the heading; counters sit beside the box, centred on it; the tab bar and the Game settings picker have the web's icons; a help mark answers over its whole disc and shows the help cursor. A fold with something set opens by itself and can be closed again.
- **Cover picker:** hovering the artwork in the side panel's preview shows "Change cover", drawn as the grid's state pill, which opens the Library page's cover dialog, wired to the profile (`editor_commands::cover_candidates`, `pick_cover`, `reset_cover`). The web has a button under the cover in its side column. Picking or going back to automatic reloads the editor's list. Not tried against SteamGridDB (needs the real key).
- **Side panel:** designed for this window, not ported. "Preview" is the Library page's main column (cover card, status
  card, known issue, and the Overview, Game settings, Optional and Sources tabs) built from the unsaved profile, with a
  switch for the stores the profile lists and a State list for each status card the copy can show. The PC's side of those
  states is made up; the wording is the Library's. "JSON" is the file as Save would write it, coloured and read-only, so a profile can
  no longer be hand-edited in the app (nor its text selected). The panel is beside the form at every width (40% of the
  page, 360 to 720px), and the form's tabs wrap onto a second row when they don't fit; hiding it is remembered
  (`editor_panel` in `gui.json`). Restore EAX, Checks, Files and the install rail are
  left out, and Check again and Update builds are drawn greyed out.

## Update banner

A strip over every screen, ported from `UpdateBanner.svelte`: a newer build is out (Update now or Open the releases page, Dismiss), downloading (size, bar, Cancel), installed (Restart now, Later), and a failure (Try again, Open the releases page). It uses `gui-backend`'s `update`, so the check, the download and the swap are the web's; the dismissed build is remembered in `gui-native.json` (`update_dismissed`). Not exercised against a real release: the download, the swap and the restart (scripted snapshots only).

## Profile editor: build state

- A grid card for a profile that is changed or not built yet has the web's orange frame, at rest and under the pointer; hovering shows a "Changed" (blue) or "Not built" (orange) pill on the cover, like the Library's state pill, where the web uses the browser's own tooltip. The list rows' Changed and Not built tags also say how it differs on hover.
- **Rebuild database** lights orange with a count ("Rebuild database (3)") whenever profiles are changed or not built, or the database lists games with no file, as the original profiler's did. The web app lights it only for the dropped-games case.
- The two banners over the grid: the dropped-games one with its own Rebuild button, and "Rebuilt game-database.json." with Dismiss.
- The first open says "Getting the game files…" while the app's own copy is fetched, and "Couldn't get the game files." with Try again when it fails; the footer is hidden meanwhile. The refresh button reloads the list. The add button opens the Add game dialog (see Add game (Editor)).

## List-view icons

Every list (the Library list, the editor's list and the Tools tables) shows the game's own small icon and falls back to its poster. **Use SteamGridDB** in Settings turns its requests and icons off and keeps the key (native only). GOG's own `goggame-<id>.ico` in the game's folder is read too. Where no launcher, GOG file or SteamGridDB has one, the Library list and the Tools tables use the icon built into the game's program (the editor's list has no game folder, so it doesn't). With a SteamGridDB key, the cover download also asks SteamGridDB for a small icon for each game that has none from Steam or Heroic (best-scored still picture, kept under `covers/icon-…`, asked again after a week if it had none). This lives in `gui-backend`, so the web app gets it too. A "covers found" note counts these icons with the covers.

## Search and tooltips

- Search is the web's fuzzy search (`src/search.rs`): accents and dots ignored ("stalker" finds S.T.A.L.K.E.R.), initials ("kotor"), run-together words ("doom3"), and one or two typos. It only guesses when the words as typed find nothing. It applies to the Library, the Profile editor and both Tools lists. Accent folding is a small table of common Latin letters rather than full Unicode normalisation.
- Every hover tip (card badges, draft mark, form help marks) is one overlay drawn by the window, never a popup window, so a tip can't take the wheel, the pointer or the focus. The dropdown menus are still popups on purpose.

## Add game (Profile editor)

The `+` in the editor header opens the web's Add game dialog: installed games that have no profile yet (searchable, the fuzzy search), a game name and a file name that follows the name until typed over. Picking an installed game fills its store ID. Create writes the stub through the shared backend, reloads the list and opens the new profile. Not driven in tests against the real profile folder.

## Add a game (Library)

The Library header's `+` opens Add a game: a note to add the game to a launcher first, then Next, which lists the games your launchers have that the Library doesn't, each with its launcher, and a search box. Picking one opens its install page, or its game page if the Library already lists it. Unlike the web, you can't add a game by choosing a folder. A game added this way isn't in the Library's list afterwards, as in the web.

## Uninstalling

The game pop-up and Tools → Uninstall share one flow (`src/uninstall_flow.rs`): the same review and progress
screens, inside the pop-up or inside the Tools page. One ticked game gets those screens; rows have no Uninstall
button of their own. Several ticked games get one summary (the usual choices, not editable), then every game's
steps on one screen, both laid out like the one-game screens with Good to know or the log in a side rail. The web
opened the pop-up from a Tools row and showed only a chip per row for several games. No real uninstall has been run through the Tools screens yet: their tests and
screenshots stop at the review and the summary, with made-up data for the progress screens.

## Uninstall list columns

Native: tick 16, icon 34, Game (stretches), Launcher 76, EAX status 96 (right-aligned), Delete prefix 110 (a red button). Web: 16, 34, Game, 72, 114 and 100, with its Uninstall and Delete prefix stacked and Delete prefix a quiet text button. Having no Uninstall button is deliberate, and a long game name wraps onto a second line as the web's does; the header's last column matches the rows' so the headings sit over their columns.

## Patches tab

Each patch is a card with labelled Name, Address and "What it does" boxes (an official patch has Version in place of the description), and an Open button that opens the address in the browser, which the web doesn't have. A list that is empty says so above its Add link, and a store's own list is no longer boxed as a whole, so both tabs look alike. Everything else, the Every copy / store tabs, "same" lists and the Use the same link, follows the web.

## Support

A sixth Settings section, "Support" (a heart in the side list), with an intro line and three cards, Ko-fi (One-time tip), PayPal (Donation) and GitHub (Open source). Each has a full-width Open button with a link arrow that opens the page in the browser, and the whole card lights with the Tools tiles' brass ring on hover. The web GUI has no such page, so this is native only. The addresses are fixed in `main.rs` (`SUPPORT_PAGES`), not passed from the page. The Open buttons weren't pressed in testing.

## Scrollbar

Every `ScrollView` in the app is now the wrapper in `common.slint` (Slint's own view with its bar turned off and a themed bar over its right edge: a thin thumb that widens on hover and turns brass while dragged, and a click on the track pages). The three Library and editor lists and the two Tools lists use Slint's `ListView`, which can't be wrapped, so each has the same bar placed beside it. Differences from a native bar: no arrow buttons, and no horizontal bar of ours (a view that scrolls sideways still shows Slint's). The layers diagnostic screen's list keeps Slint's bar.
- Native only: with Editor mode on, "Use my profiles in the Library" (Settings) makes the Library and installs read the editor's rebuilt `game-database.json`, with a strip on the Library while it does. Closing the Profile editor's strip is remembered until Reset to defaults. `EAX_NATIVE_DB` still comes first.
