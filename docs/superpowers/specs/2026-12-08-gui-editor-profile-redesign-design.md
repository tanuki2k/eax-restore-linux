# Editor profile page redesign

## Why

The editor does everything the old profiler did, but its pages are hard to read: one field grid per tab,
help hidden behind "?" icons, rarely used fields given the same room as common ones, and settings stacked
as long cards. The aim is pages that are legible, grouped by purpose, and that only ask for what applies.

**The look is the approved mockup:** `~/Pictures/scratchpad/editor-profile/index.html` (`make.py` beside it).
Where this document and the mockup differ, this document wins.

## Goals and non-goals

- Goals: the six tabs below; conditional fields; colour-coded JSON; a file preview that docks at the side or
  the bottom; a layout that holds in a narrow window.
- Non-goals: any change to the game file format or `data/schema.json`; the editor's front page; the app's
  sidebar; a minimum window size; a draggable divider; a code editor library.
- Anti-goal: **nothing the current editor can do may be lost** (checklist at the end).

## Approaches

1. **A layout table in TypeScript, with thin Svelte over it (chosen).** `lib/form/layout.ts` says which
   tab and section holds each field, with pure functions for when a field shows. It can be tested without
   a browser, which matches `paths.ts`, `settings.ts` and `rows.ts`.
2. Hand-written markup per tab. Quicker to start, but nothing notices when a new schema field has no home.
3. Layout hints inside `data/schema.json`. Keeps one source, but puts window design into the database schema.

A test walks `data/schema.json` and fails if any property isn't placed by the table.

## Header

Back, the game's name with the file name under it (and "Draft" for a draft), then: unsaved count and
Discard (only when dirty), problem count (only when there are problems), Show file (Form view only),
Form / JSON, Submit (games only, disabled while dirty), Save. The `EditorBanner` stays above it.

The problem count is a button that opens the list of problems, each a jump link, as the box at the bottom
of the page does today.

## Tabs

| Tab | Sections | Count shown |
|---|---|---|
| General | The game (name, description, released, exe); For the player (notes); Where this came from (sources); Database (Move to drafts / database, only with build tools) | none |
| EAX | Rating (four choices, then problem and fix); How the game plays sound (API, versions, built in, middleware) | none |
| Stores | Steam / GOG switch. Listing; Differences from other copies; Getting an EAX build back; Rarely needed; Remove this store | stores listed |
| Compatibility | Dependencies (EAX Unified, DirectMusic); Workarounds (COM registry routing, 8 CPU threads) | ticked |
| OpenAL Soft | Audio limits (expand audio limits); Overrides (the five alsoft.ini values, checked switch) | ticked plus values set |
| Game settings | Config files / Audio settings / Optional settings | settings |

Settings are a list on the left and the selected one's editor on the right: checked switch and move
buttons; What the player reads; When it's offered; What it edits (grouped by file, then section, each value
set / on / off / remove, plus "change another file"); move to the other list, delete.

## When things show

**A field with a value, an unsaved change or a problem is never hidden or folded.**

- Problem and fix: open for Playable and Unsupported; otherwise an "Add…" link.
- `beta_branch`, `companion_apps`: Steam only. `rollback_builds`: GOG only (the current form wrongly offers
  it for Steam; fix with a test).
- Store API and rating: "Same as EAX tab" until changed. Store problem: when the store's effective rating is
  Playable or Unsupported.
- EAX Unified and COM routing: greyed when neither the game's API nor any store's is DirectSound3D.
- `alsoft_verified`: greyed until a value is set.
- Audio and Optional settings: greyed until there's a config file. A file's `all_locations`: greyed with
  fewer than two places. A registry file only offers the registry base.
- Store condition on a setting: only with two stores.
- Follow-up: an "Add…" link until set.

## Unsaved marks

From `isUnsaved(game, saved, path)`, never from the page. Outside Game settings a text box or dropdown is
outlined and filled in brass by itself; a switch, choice or chip group gets the highlight box around the
field (slightly rounded). In Game settings the highlight box stays. Highlighted fields have Undo. Tabs,
sub-tabs and settings in the list holding a change get a brass dot. `install.tweaks` is one array split over
two tabs, so each tick is compared by membership.

## JSON

The preview and the JSON view colour keys `--blue`, strings `--teal`, numbers `--brass`, true/false/null
`--warn`; check contrast in every theme. The JSON view is a transparent text box over a coloured copy,
growing with its text so the page does the only scrolling. Text that isn't valid JSON yet must still show
exactly as typed. The preview docks Side or Bottom, remembered in `localStorage` like the theme.

## Narrow windows

Container queries on the editor page, not the window: the side preview overlays the form below 1000px;
section headings move above fields and the settings list above the editor below 860px; header buttons wrap,
paired choices stack and tabs scroll below 640px.

## Constraints and checks

- The app draws with WebKitGTK; the mockup was only tried in Chrome. Check there: container queries, the
  caret in the JSON view, and text boxes growing with their text.
- Labels and one-line help are written by hand in `strings.ts` (Australian spelling; player-text, humanizer,
  then copy-editor). The schema's full descriptions stay available on a "?" beside the label, since they
  hold detail the short line can't (the format list, the dating rules).
- Problem jumping must pick the tab, then the store or settings sub-tab and the setting, then open whatever
  is folded. Extend `ctx.reveal` and `sectionOf`; don't add a second mechanism.
- A half-filled change row must survive switching to another setting and back.
- `only_if.speakers` shows as "(unsupported)" today. The new chips write a single string for one choice and
  a list for several, so untouched files don't change.

## Left to the builder

Component boundaries, class names, and which existing `ui/` parts to extend.

## Must keep

Editing a setting's changes or conditions unticks checked, with its note; editing alsoft values unticks
`alsoft_verified`, with its note; move up/down, move to Audio/Optional, delete with a question; add and
remove a store (with a question); add, rename (updating settings), remove (with the in-use count) a config
file; the format guessed from the extension; reorder locations, sources and other lists; the source address
check; unknown alsoft values stay selectable; the diff before writing; the warning on leaving with unsaved
changes; Move and Submit disabled while dirty; the form refusing to open on broken JSON; the JSON view still
working if the schema can't load.
