# Native GUI against the web GUI

The web GUI in `gui/` is the reference. Each screen is rebuilt here to look and behave the same.
Anything done differently on purpose goes in the last column, so no difference is silent.

Status: **done** matches the web screen and runs on real data; **look only** matches how it looks
but nothing is wired to the real backend yet; **todo** not started.

| Screen | Status | Gaps and deliberate differences |
|---|---|---|
| Library grid | data wired, actions in | Games, status, rating, favourites and covers come from `gui-backend`'s scan. The star saves to `gui.json`, the Library opens on the saved View, the refresh button (it turns while loading) and a changed Library source re-scan (covers whose file hasn't changed are kept, not decoded again). Still missing: Filters panel (with sort), list view, add a game, the update banner, opening a game, the web's cover top-up after a refresh. The game database is the saved or downloaded copy, as in the web window, so a first run with no network shows an empty library. |
| Profile editor grid | look only | Reads `data/games` and `data/drafts`; the five badges follow `store.rs` and `editor.ts`. The orange "needs a rebuild" frame, Filters panel, list view, add and refresh are missing. A draft's cover stays grey on hover (the web card turns it to colour). The "none" and "not needed" badges use a faded solid border because Slint can't dash a border. |
| Settings | data wired (Library, Installs) | The six setting rows and the library sources read and write the real `gui.json` through `gui-backend`, and Reset keeps favourites. Build lists show the saved choice only (no GitHub lookup). The Appearance theme is saved in `gui-native.json` beside `gui.json` (the web window keeps its own in the browser's storage, so the two don't share it); "System" doesn't follow the desktop yet. The section list stays pinned while the page scrolls and becomes a strip along the top below 700px, as the web page does. Cache sizes are read, but Clear isn't wired; the Files buttons, the SteamGridDB key, Editor mode and Welcome screen do nothing. |
| Search box (shared) | done | Clear (✕) button and Esc, as a browser's search field has; the text is kept on the window, so it survives a visit to another screen, as the web's does. |
| Card (shared) | done for look | 2px frame, 3px on hover, rises 4px. The hover ring starts 1px inside the frame so its soft edge sits on solid colour. The web hover drop shadow isn't drawn yet. |
| Game page | partly | Click a card to open it; the close button goes back. Header, hero (cover, store chip, rating, star that follows the Library's, Delisted chip, facts two to a row) and the Overview and Sources tabs match the web page and read `gui-backend`'s `detail`. Differences: the About card's label column is a fixed 150px (the web's fits its content), and the hero doesn't switch to one column in a narrow window. The status box is in, ported from `statusBox` and reading the engine's checks (`gui-backend`'s `status::of`), with Check again. The Checks and Files tabs are in, with the "N checks passed" link opening Checks, the game folder and prefix opening in the file manager, and Check again. Differences: Files has no Delete prefix button yet (it needs a confirmation dialog), the Checks list doesn't reflow at the web's 520px, no Update builds row (needs the build lookup), and the Install button isn't there. The install rail and the Restore EAX tab are in: opening a game opens its install session in the backend, the tab lists the setup's choices as dropdowns (the web's Select), picking one goes through the session, and the rail beside the page (under the tabs when the page is under 900px) lists what the install will use, with changed values in brass; Check again re-reads it. The rail always lists its rows: greyed placeholders ("–") for a game with no install to choose for, a gated one, or while the page opens (the web shows a message and no rows), and the install page is opened on hover so its rows are there on arrival. Differences: the rail isn't sticky in the narrow layout, the Restore EAX button is shown disabled (review, run and result come next), the rail's Game settings and Optional counts wait for their tabs, the sound log switch isn't on the tab yet, and build lists show only what the backend has cached (no GitHub lookup of my own yet). Still missing: the Game settings and Optional tabs, the review and run, Uninstall, the known-issue card and the prefix dialog. |
| Install setup, review, run, uninstall | todo | Run progress will use `gui-backend`'s `runner::pump`, which is already toolkit-free. |
| Tools (DirectMusic, VC++, EAX Unified, sound log) | todo | |
| Profile editor form, Submit | todo | Needed before the web GUI is retired. |

## Known differences that apply everywhere

- **Scrollbars** use Slint's built-in Fluent one, which can't take the theme colours. A themed one is a custom component, still to build.
- **Keyboard**: the custom controls don't take Tab focus or Enter and Space yet, and nothing has been tested with a screen reader.
- **Rich text**: a `Text` can't mix bold, links and plain text in one wrapped paragraph. The Welcome dialog's release notes will need their formatting flattened.
- **Text selection**: labels aren't selectable, so paths and the run log need a read-only text input where copying matters.
- **Minimum window size** is the web window's, 960 by 600.
- **Pixel alignment**: the cover height is the card width times 1.5, which isn't a whole number for an odd width. Not rounded yet.
