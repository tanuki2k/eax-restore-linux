# GUI UI pass (milestone 4): design

## Why

The GUI works, but most screens are rough approximations of the mockups in
`~/Pictures/scratchpad/`. Fonts are one symptom. Layout, cards, header bars and
controls also differ from screen to screen. This pass makes the real app look like
the mockups and makes every screen share one set of parts.

## Goals

- Every screen matches its mockup in layout, spacing, type and controls.
- One shared set of parts, so a button, card, row or tab looks the same everywhere.
- The editor matches `v3_editor.png`.

## Non-goals

- No new features. Submit, Manage installs, the update banner, the theme switch and
  Add a game by folder stay in milestone 3.
- No behaviour changes to install, library or editor logic. Only markup and CSS move.
- No light theme.

## Anti-goals

- A pass that fixes fonts and leaves layouts alone.
- Per-screen CSS that re-defines buttons, cards or rows.

## Approaches

1. **Screen by screen.** Restyle each screen against its mockup. Fast to start, but
   each screen invents its own parts and they drift apart again.
2. **Foundation first, then screens (chosen by the user).** Build the shared parts
   once from the mockup CSS, then rebuild each screen on them in mockup order.
3. **Full component library with a design tool.** Heavier than this app needs.

## Design

### Source of truth

The mockup HTML and generator scripts in `~/Pictures/scratchpad/`
(`mockup/index.html`, `editor.py`, `mock3.py`, `detail2.py`, `install.py`,
`pages.py`) hold exact values. Where a PNG and its CSS disagree, the CSS wins.

### Foundation (`gui/src/lib/tokens.css` and `gui/src/components/ui/`)

Tokens, taken from the mockup:

- Colours already match (`--bg #0f1317`, `--panel #161c22`, `--panel2 #1b232b`,
  `--line #25303a`, `--text`, `--mute`, `--brass`, `--teal`). Add `--warn #d9825b`
  and the badge colours from `mock3.py`.
- Type: IBM Plex Sans 14px/1.5 body. Page title 20px/600. Panel heading 14px/600.
  Hero title 26px/600. Small text 12.5px. Mono 12.5px. Load weights 400, 500 and
  600 of Sans and 400 of Mono, bundled with the app so it works offline.
- Radii: 10px cards, 8px buttons and search, 7px inputs and selects, 99px chips.
- Spacing: 28px page gutter, 18px between cards, panel padding 18px 20px.

Shared parts, each one Svelte component with the mockup's CSS:

| Part | From the mockup |
|---|---|
| `PageHeader` | 20px title left, actions right, 18px 28px padding, bottom rule, sticky |
| `Card` | `.panel` with optional 14px heading |
| `Row` | label muted on the left, control on the right, rule between rows |
| `Button` | `.btn`, `.pri` (brass), `.danger` (warn colour) |
| `Segmented` | the Settings and view-switch control |
| `Toggle` | 36×20 switch |
| `Field` | label-left input, 7px radius |
| `Tabs` | 22px gap, 2px brass underline |
| `Pill` | chips and the `.bdg` badge variants |
| `Stepper` | the install flow's step bar |

The shell (`App.svelte`, `Sidebar.svelte`) gets the mockup sidebar: brand mark,
nav with brass active icon, and a footer showing OpenAL Soft, Steam and Heroic
status.

### Screens, in mockup order

1. Library: header bar with search, filters, view switch; card grid per mockup.
2. Game page: hero cover with title and actions, two-column panels with stat rows.
3. Install flow: stepper, "is ready" card, "What changed", install log.
4. Tools: icon cards.
5. Settings: segmented-control rows.
6. Installed.
7. Editor, to `v3_editor.png`: sidebar switch between Library and Editor with
   search and games grouped by rating with counts, an "Editor" banner, tabs
   (General, Stores, EAX, Config files, Audio settings), label-left fields, a JSON
   preview column, a problems box, and a footer reading "N unsaved · N problems"
   with the branch name, plus Add game, Rebuild database, Submit changes and Save.
   Submit changes is drawn but disabled until milestone 3.

Each screen is one task. Each task ends with a screenshot of the running app next
to the mockup, checked by the user.

## Constraints

- Svelte 5 runes, existing logic and tests untouched. `npm run check`, `npm test`
  and the Rust checks stay green after every task.
- The window never scrolls; only the page content scrolls, with headers pinned
  (lesson from milestone 2).
- Player-facing strings that change go through `player-text` and the copy-editor.

## Left to the builder

Exact component props, file names under `components/ui/`, and how to bundle the
fonts. Small deviations from the mockup go in the task's notes, not silently.

## Order against milestone 3

This pass goes first so milestone 3's new screens are built on the shared parts.
