# GUI for eax-restore-linux: design

Status: draft for approval. Nothing has been built. Mockups: `library.png`,
`detail.png`, `editor.png`, `tools.png`, `settings.png` (scratchpad renders,
HTML source alongside; throwaway, to be redone as the real frontend).

## Intent

Give the script and the TUI a modern graphical sibling: a grid-style library,
one panel per game that holds every choice and the install status, and the
profile editor's feature set in the same app. The user likes Optiscaler-Client,
irori, SubVision and RetroRecomp: clean, card-based, easy to scan. The GUI
should feel like those while reusing the Rust engine that already exists.

## Goals

- Everything the TUI does today: scan libraries, install and update, uninstall,
  Game Settings, Settings (builds, DLL override, speakers, VC++ runtime),
  Tools (DirectMusic, sound logging, updates, cache, uninstall everything).
- The profile editor's feature set (browse, edit, add games, problems list,
  JSON preview, rebuild database) inside the same app.
- A library grid and a list view with a plain status badge, a rating and a
  favourite star per game (for example Enabled, Verified).
- One look and one set of tokens shared by every screen.
- Usable with a gamepad (Steam Deck) as well as mouse and keyboard.

## Non-goals

- Replacing the script or the TUI. Both stay supported.
- Windows or macOS builds.
- Any per-game or per-engine code. The design rule holds: game specifics stay
  in `game-database.json`; the GUI only renders what the engine and database
  describe.

## Anti-goals (a failure even if it technically works)

- The GUI and the TUI behaving differently for the same input.
- Needing Node or a browser to run the script or the TUI.
- Prompts or blocking reads inside the engine. Confirmations become dialogs in
  the GUI layer only.

## Constraints

- `tui/src/engine/` (about 14k lines of Rust, prompt-free) is the single
  implementation the GUI calls. A change to ported behaviour still goes in
  both bash and Rust (`.claude/context/tui.md`).
- Rust gates apply: `cargo fmt --check`, `cargo clippy --locked --all-targets
  -- -D warnings`, `cargo test --locked`. Add a test with each bug fix.
- Player-facing text follows the `player-text` skill, goes through `humanizer`,
  then the `copy-editor` agent. Australian spelling ("Favourites", "colour").
- Docs (`README.md`, `docs/`) updated with the feature.
- New `EAX_RESTORE_*` variables, if any, go in `src/header.sh`, `src/args.sh`
  and `docs/script/environment-variables.md`.
- Work lands on `dev`; the GUI is a feature, so it does not go to `main`.

## Approaches considered

| Approach | Trade-off | Verdict |
|---|---|---|
| **Tauri 2 + Svelte** | Engine as a shared crate, CSS Grid for the layout, the profiler's `web/` UI ports over. Costs a Node toolchain and a WebKitGTK runtime dependency. | **Chosen** |
| Slint (pure Rust) | Stable API, small binary, no web stack. Profile editor rewritten from scratch, theming built by hand, licence (GPL-3 or royalty-free with attribution) must be checked against this MIT repo. | Runner-up |
| GPUI + gpui-component | Best looks and editor widgets, but pre-1.0 (`gpui` 0.2.2, `gpui-component` 0.12) and irori itself maintains forked Linux backends. | Rejected for maintenance risk |
| Avalonia (C#), PyQt, Tk | All rewrite the engine a third time. | Rejected |

Chosen by the user after the comparison.

## Design

**Layout.** Fixed left sidebar (Library, Installed, Profile editor, Tools,
Settings) with a footer showing the OpenAL Soft build and detected Steam and
Heroic libraries. Main area per screen:

- **Library:** search, filter chips (All, Enabled, Ready, Not installed, Steam,
  Heroic), five-column card grid. Each card: cover, name, developer, one
  status badge.
- **Rating and status are separate.** Each game shows its rating from the
  database's `compatibility` field (Verified, Playable, Unsupported, Unknown;
  per-store ratings apply when the stores differ) and, apart from it, an
  install status badge (Enabled, Ready to install, Not installed). An
  Unsupported game shows "Can't install", since the install stops for it.
  Verified is blue so it can't be mistaken for the teal Enabled badge.
- **Favourites** are a star on the cover (grid) or first column (list), with a
  Favourites chip beside the status chips. The GUI reads and writes the same
  favourites set as the TUI (`tui/src/prefs.rs`), so the two stay in step.
- **Grid and list views** switch from a toggle at the top right of the
  Library. The list adds Developer, Store and a per-row action (Open, Install).
  Rating and Store dropdown filters work in both.
- **Install flow** is three steps, matching the engine's `Plan`:
  1. *Review:* the plan summary from `Plan::summary` (Folder, Prefix,
     Architecture, Audio engine, Speakers, DLL override, VC++ runtime,
     DirectMusic, Game settings), each choice with a Change link, plus a
     "Before you start" check list (curl, unzip, winetricks, cached
     downloads, launcher running) and a Close Steam action when the launcher
     must be closed. Nothing changes until Install is pressed.
  2. *Install:* a progress bar and a step list streamed from the engine, with
     the log beside it.
  3. *Done:* "<Game> is ready", the engine's `next_steps` text as the what-to-do
     list, a what-changed list, and Back to library, Open game folder and
     Uninstall actions.
- **Game detail:** hero (cover, title, one-line notes, Update, Verify,
  Uninstall), Audio and Game settings panels, Notes, and a right column with
  Install status and Install log.
- **Two workspaces, one app.** The user wants the library and installer as
  the everyday workflow and the profile editor as an advanced one, feeling
  separate but part of the same app. **The editor is off by default.** Settings
  has an Advanced section with a "Profile editor" switch ("Adds an Editor mode
  beside the Library. Off until you need it."). Only when it is on does a
  Library | Editor switch appear at the top of the sidebar, and the switch
  changes the whole window:
  - *Library mode* (brass accent): sidebar of Library, Installed, Tools and
    Settings. With the editor off there is no mode switch and no editor entry
    anywhere.
  - *Editor mode* (steel-blue accent, thin blue rule across the top, darker
    sidebar, blue Save button): the sidebar becomes the game list, with a
    search box and the games grouped like the real profiler's list: Verified,
    Playable, Unknown, Unsupported and Draft, each group collapsible with a
    count (Unsupported and Draft start collapsed). Each row carries the same
    rating icon and colour as the Library cards; Draft is a dashed grey
    circle. A game in `data/drafts/` always shows as Draft whatever its
    `compatibility` says, as in the profiler's `ratingOf()`; drafts never ship
    in `game-database.json`. A blue dot marks an unsaved game and an orange
    badge a game with problems. The footer reads "1 unsaved · 3 problems" and
    the git branch. There is one sidebar only; a second one beside it was
    rejected. Add game, Rebuild database, Submit changes and Save sit in the
    header, and the header also needs the profiler's "Move to drafts" and
    "Move to database" actions (not yet mocked).
  - A banner in Editor mode says that changes edit the game database in the
    repo and don't touch any game on the computer.
  - Shared parts (tokens, buttons, badges, one rating component used by both
    modes) stay in one place; only the accent and the sidebar change per mode.
  - The blue accent is close to the blue used for the Verified rating. The two
    never appear together, but pick distinct blues when building.
- **Profile editor:** tabs mirroring the database schema (General, Stores,
  EAX, Config files, Audio settings) and a live JSON preview of the record
  being saved. The game list is the Editor-mode sidebar.
- **Tools:** tile grid, one action per tile; Uninstall everything is the only
  warning-coloured tile.
- **Extras on the game screen:** DirectMusic, VC++ runtime and sound logging
  also appear as an "Extras for this game" panel on Game detail, since each
  acts on one game's Wine prefix. A game whose profile lists the `directmusic`
  tweak gets a "Needed by this game's profile" tag; any other game still gets
  the row. The Tools page keeps the same items as a cross-game view (for
  example, DirectMusic across every game that needs it). Both exist, by the
  user's decision. The two views must call the same engine functions.
- **Settings:** one page for the whole app with two sections, **Library**
  (starting view, builds, DLL override, speakers, VC++ runtime) and
  **Profile** (the editor switch, the AI switch and its sign-in; shown only
  where the editor is on, or as the switch itself). Rows are grouped, using segmented
  controls for short choices and dropdowns for build lists. "Latest" builds
  show "currently X".

**Visual tokens.** Graphite `#0F1317`, panel `#161C22`, line `#25303A`, text
`#E4E9ED`, brass `#C8A24A` (primary action), signal teal `#3FB8A6` (installed).
IBM Plex Sans for UI, IBM Plex Mono for logs and JSON. Sentence case; no
all-caps labels. Status is a plain badge: teal for enabled, brass for ready
to install, grey for not installed. The earlier segmented install meter was
dropped by the user. The mockup PNGs still show it, so treat them as
layout references only.

**Structure.** A Cargo workspace. The engine moves out of `tui/` into a shared
crate that `tui/` and a new `gui/` (Tauri backend plus Svelte frontend) both
depend on. Tauri commands wrap engine calls; long operations stream progress to
the frontend as events (the install log). The oracle tests that compare the
engine to bash keep running against the shared crate.

**Profile editor backend.** The existing profiler is Python (`dbio`, `ai`,
`cleanup`, `library`, `submit`, `update`) behind a local web server. Milestone
1 keeps it out of scope; the editor is built in milestones 2 and 3.

## Feature parity

The GUI reaches parity with the script, the TUI and the Python profile editor
in three milestones. The Python profiler stays supported until milestone 3
ships. Each line below is a checklist item for the plan.

**Milestone 1: TUI parity** (all calls into the existing engine)
- Library: grid and list, search, sort by column, view filters (All games,
  My library, Patched, Favourites), rating and store filters, favourites,
  rescan, scanning of
  every launcher the TUI scans.
- Game detail and "Browse game profiles": description, stores and store
  details, patches, rollback steps, EAX versions, notes, problem text.
- Install, change and uninstall for one game, with the three-step install flow,
  companions, and every plan choice (audio engine, builds, speakers with
  listening mode, HRTF and matrix, DLL override, VC++ runtime, EAX Unified,
  DirectMusic, advanced tweaks, `alsoft.ini` overrides, game settings).
- Tools and per-game extras: game settings, speakers, sound logging, VC++,
  EAX Unified, DirectMusic.
- Settings: starting view, builds, DLL override, speakers, VC++ runtime,
  update check, and the Advanced switch for the editor.
- The unattended `EAX_RESTORE_ACTION` paths stay in the script and TUI; the
  GUI needs no equivalent.

**Milestone 2: editor core** (needs the editor backend in Rust)
- Forms generated from `data/schema.json`, validation as you type, and the
  "Write these changes?" preview with the exact file diff before saving, then
  the format script.
- Per-setting and per-`alsoft.ini` Verified buttons with counts; reorder
  settings and sources; move a setting between Audio and Optional.
- Problems list that jumps to the field; build-status tags (changed, not
  built) and Rebuild database.
- Add game, Move to drafts, Move to database, and the rating groups with Draft.

**Milestone 3: contributor extras**
- AI buttons (Research, Description, Notes, setting titles) with their own
  settings and sign-in. **Wanted, and off by default** like the profiler's
  current build: a switch in the Profile section of Settings turns them on.
- Submit (the profile editor's: sends a finished entry in as a contribution): personal-data check, then a fork and PR through `gh`, or the browser.
- Manage installs: Remove install, Delete prefix, Start fresh, each with a
  preview of what will be deleted.
- Add a game that isn't in the list (pick its folder). Moved here from
  milestone 1 by the user on 2026-12-06. A plan is drafted in
  `docs/superpowers/plans/2026-12-06-gui-add-a-game.md`.
- Self-update banner and the light, dark and system theme.

## Decisions made by the user

- Direction: a modern grid-style GUI covering the script, the TUI and the
  profile editor features, delivered with phased parity (the three milestones
  above).
- Stack: Tauri 2 + Svelte.
- Look: the mockups, with the later changes recorded in the Layout section.

## My calls (the user can overrule any of these)

- Milestone 2's default: reimplement database IO and validation in Rust inside
  the shared crate. Reason: one language, and no Python runtime inside the
  GUI. `ai` and `submit` wait for milestone 3.
- Frontend: plain TypeScript with Svelte, no CSS framework; tokens as CSS
  variables. Reason: the mockups are already plain CSS.
- Packaging: AppImage first, Flatpak and AUR later. Reason: AppImage needs no
  store review and works on Steam Deck desktop mode.
- Gamepad: spatial navigation with visible focus rings through the browser
  Gamepad API. Reason: avoids a second input layer.
- Cover art: the mockup covers are generated gradients, placeholders only.
  Real art comes from the local Steam cache, by the game's `stores.steam.id`:
  `<steam>/appcache/librarycache/<appid>/library_600x900.jpg` (checked on the
  user's machine: present for many games; some sit in a hashed subfolder, so
  search the folder). Heroic stores each game's art as a URL (`art_cover` in
  its library data, for example `sideload_apps/library.json` for games added
  by hand, whose art comes from SteamGridDB) and caches the image in
  `~/.config/heroic/images-cache/` under the SHA-256 of that URL (checked on
  the user's machine: the hash of a sideloaded game's `art_cover` matched a
  cached file). So Heroic art is matchable: read the URL, hash it, open the
  file. Store-library games (GOG, Epic) keep their art URLs in their own
  library files and were not checked. A
  game with no local art gets the gradient cover. A network fallback (Steam's
  CDN) would be an opt-in setting, since the app otherwise makes no outside
  requests. Real art is portrait (2:3), so grid cards become taller than the
  mockups, and the title printed on the cover shows only on the gradient
  fallback, since the art carries the game's logo.
- Folder name `gui/`, mirroring `tui/`.

## Left to the builder

- Exact workspace layout and crate names.
- The command and event API between Tauri and the engine.
- Cover art lookup and caching details.
- State management inside the frontend.
- Test strategy for the frontend (the engine is already covered).
- CI additions (Node install, Tauri build, AppImage artifact on the nightly
  prerelease).

## Decisions on the open questions

- **AI and Submit are in the GUI.** AI is off by default, as it is in the
  current profiler. Submit is the profile editor's.
- **Separate downloads.** The script, the TUI and the GUI each ship on their
  own. The script stays supported for as long as it can, so nothing in the GUI
  may become a requirement of the script, and the engine stays shared by path
  with the TUI.
