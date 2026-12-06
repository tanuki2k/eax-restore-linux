# GUI UI Pass (Milestone 4) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make every GUI screen match its mockup by building one shared set of UI parts and rebuilding each screen on them.

**Architecture:** Tokens and shared Svelte parts live in `gui/src/lib/tokens.css` and `gui/src/components/ui/`. Screens drop their own button, card, row and header CSS and use the parts. Logic, API calls and existing tests stay as they are; only markup and CSS move, plus two small pure helpers (editor grouping, sidebar status text) that get unit tests.

**Tech Stack:** Tauri 2, Svelte 5 runes, Vitest, svelte-check, `@fontsource/ibm-plex-*`.

**Spec:** `docs/superpowers/specs/2026-12-06-gui-ui-pass-design.md`

## Global Constraints

- Mockup source is the spec: `~/Pictures/scratchpad/mockup/index.html` (shared CSS), `editor.py`, `mock3.py`, `detail2.py`, `install.py`, `pages.py`. Where a PNG and its CSS disagree, the CSS wins.
- Colours: `--bg #0f1317`, `--sidebar #0b0f12`, `--panel #161c22`, `--panel2 #1b232b`, `--line #25303a`, `--text #e4e9ed`, `--mute #8b98a5`, `--brass #c8a24a`, `--teal #3fb8a6`, `--warn #d9825b`.
- Type: IBM Plex Sans body 14px/1.5; page title 20px/600; panel heading 14px/600; hero title 26px/600 (letter-spacing -.015em); small 12.5px; mono 12.5px.
- Radii: card 10px, button and search 8px, input and select 7px, chip 99px. Page gutter 28px; card gap 18px; panel padding 18px 20px.
- No behaviour changes. `npm run check`, `npm test`, `npm run build` and the Rust checks (`cd src-tauri && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`) pass after every task.
- The window never scrolls; only `main` scrolls, with page headers sticky (`position: sticky; top: 0`, background `var(--bg)`). Closed cards that hold state are hidden with `display: none`, not `{#if}`.
- Player text that changes goes through the `player-text` skill, the humanizer and the `copy-editor` agent. Australian spelling. Do not commit `CLAUDE.md`; commit with `git commit -- <paths>` from the repo root.
- Each screen task ends with a screenshot of the running app (`cd gui && cargo tauri dev`) beside the mockup PNG, shown to the user. Differences from the mockup are listed in the task's ledger line.

## Review Focus

- Narrow window (about 900px wide): cards, header actions and tab rows wrap or truncate instead of overflowing or scrolling the window.
- Long game names and ids truncate with an ellipsis in cards, sidebar rows and headers.
- Empty and error states (no games, failed load, no problems) still render inside the new layout.
- Every new control is reachable and visible by keyboard: `:focus-visible` brass outline on `Button`, `Toggle`, `Segmented`, `Tabs`.
- Sticky headers still pin on every screen, and nothing scrolls the window (the milestone 2 regression).

---

### Task 1: Tokens, type scale and basic controls

**Files:**
- Modify: `gui/src/lib/tokens.css`, `gui/src/main.ts`
- Create: `gui/src/components/ui/Button.svelte`, `Pill.svelte`, `Toggle.svelte`, `Segmented.svelte`

**Interfaces:**
- Produces:
  - `Button` props `{ kind?: "default" | "primary" | "danger"; disabled?: boolean; type?; onclick?; children }`
  - `Pill` props `{ tone?: "neutral" | "good" | "bad" | "info" | "none"; children }` (colours from `.bdg` variants in `mock3.py`)
  - `Toggle` props `{ checked: boolean (bindable); label: string; onchange? }` rendering a 36×20 switch
  - `Segmented` props `{ options: {id: string; label: string}[]; value: string (bindable); label: string }`

- [ ] **Step 1:** Add `--warn: #d9825b`, type variables (`--fs-title: 20px`, `--fs-head: 14px`, `--fs-hero: 26px`, `--fs-small: 12.5px`) and radius variables (`--r-card: 10px`, `--r-btn: 8px`, `--r-input: 7px`) to `tokens.css`. Add global rules so `input[type=text]`, `textarea` and `select` share the 7px input look from the mockup (`.sel`, `.search`).
- [ ] **Step 2:** Build the four components with the mockup CSS (`.btn`, `.btn.pri`, `.btn.danger`, `.tog`, `.chip`, `.bdg`). Each has a brass `:focus-visible` outline and `prefers-reduced-motion` is already handled globally.
- [ ] **Step 3:** Run `cd gui && npm run check && npm test && npm run build`. Expected: 0 errors, all existing tests pass, build succeeds.
- [ ] **Step 4:** Commit from the repo root: `git commit -m "Add tokens and basic UI controls" -- gui/src`.

### Task 2: Layout parts

**Files:**
- Create: `gui/src/components/ui/PageHeader.svelte`, `Card.svelte`, `Row.svelte`, `Field.svelte`, `Tabs.svelte`, `Stepper.svelte`

**Interfaces:**
- Produces:
  - `PageHeader` props `{ title: string; crumb?: Snippet; actions?: Snippet; children? }`: sticky bar, 18px 28px padding, bottom rule, 20px/600 title pushed left
  - `Card` props `{ title?: string; children }`: `.panel`
  - `Row` props `{ label: string; children }`: muted label left, control right, `1px var(--line)` rule between siblings
  - `Field` props `{ label: string; hint?: string; children }`: label-left, control right
  - `Tabs` props `{ tabs: {id: string; label: string}[]; active: string (bindable) }`: 22px gap, 2px brass underline
  - `Stepper` props `{ steps: string[]; current: number }`, from `install.py`

- [ ] **Step 1:** Implement the six components from the mockup CSS. `PageHeader` exposes `--head-h` on its parent as milestone 2's forms expect (`56px`); keep the forms' sticky offsets working.
- [ ] **Step 2:** Run `npm run check && npm test && npm run build`. Expected: green.
- [ ] **Step 3:** Commit: `git commit -m "Add layout parts" -- gui/src`.

### Task 3: Shell and sidebar footer

**Files:**
- Modify: `gui/src/App.svelte`, `gui/src/components/Sidebar.svelte`, `gui/src/lib/strings.ts`
- Create: `gui/src/lib/sidebarStatus.ts`, `gui/src/lib/sidebarStatus.test.ts`

**Interfaces:**
- Produces: `sidebarStatus(s: { alsoft?: string | null; steam: boolean; heroic: boolean }): { label: string; value: string }[]`. Rows are `OpenAL Soft` (version or "Not installed"), `Steam` (Found / Not found), `Heroic` (Found / Not found).
- Consumes: whatever existing `api.ts` call already reports store and OpenAL Soft state (Settings and the library scan use it). If none reports all three, add one small Rust command in `commands.rs` returning them, registered in `lib.rs`, with a Rust test.

- [ ] **Step 1:** Write `sidebarStatus.test.ts`: a missing alsoft gives "Not installed"; `steam: true` gives "Found"; three rows in the order above.
- [ ] **Step 2:** Run `npx vitest run src/lib/sidebarStatus.test.ts`. Expected: FAIL, module not found.
- [ ] **Step 3:** Implement `sidebarStatus`, then the sidebar footer (`.side-foot` in the mockup: 12.5px, `b` in `--text`), brand mark as the mockup `.brand i` (26px, 7px radius, conic gradient, 8px inset hole), and nav per the mockup. Keep the Editor nav item conditional.
- [ ] **Step 4:** Run `npm run check && npm test && npm run build`. Expected: green. Screenshot shell against `library.png`.
- [ ] **Step 5:** Commit: `git commit -m "Rebuild the shell sidebar on the mockup" -- gui/src gui/src-tauri/src`.

### Task 4: Library

**Files:**
- Modify: `gui/src/screens/Library.svelte`, `gui/src/components/GameCard.svelte`, `Cover.svelte`, `Rating.svelte`, `StatusBadge.svelte`

- [ ] **Step 1:** Rebuild on `PageHeader` (search 300px, view and sort selects, grid/list `Segmented`, count) and the mockup `.card`/`.cover`/`.meta`/`.meter` (cover 150px, name 500, `.sub` 12.5px muted, 7px meter segments teal/brass). Grid is `repeat(auto-fill, minmax(176px, 1fr))` with 18px gap. List layout from `list3.png`.
- [ ] **Step 2:** Run `npm run check && npm test && npm run build`. Expected: green. Screenshot against `library3.png` and `list3.png`.
- [ ] **Step 3:** Commit: `git commit -m "Rebuild the Library on the shared parts" -- gui/src`.

### Task 5: Game page

**Files:**
- Modify: `gui/src/screens/GameDetail.svelte`

- [ ] **Step 1:** Rebuild to `detail3.png` using `detail2.py`: hero (150×200 cover, 26px title, `.actions` row), two-column grid `1fr 330px` with `Card`s, `.stat` rows with 9px `.dot`, big meter (14px), `.notes` at 70ch.
- [ ] **Step 2:** Run the checks. Screenshot against `detail3.png`.
- [ ] **Step 3:** Commit: `git commit -m "Rebuild the game page on the shared parts" -- gui/src`.

### Task 6: Install flow

**Files:**
- Modify: `gui/src/screens/InstallSetup.svelte`, `InstallReview.svelte`, `InstallRun.svelte`, `Uninstall.svelte`, `gui/src/components/QuestionDialog.svelte`

- [ ] **Step 1:** Add `Stepper` and `PageHeader` (with back crumb) to each step. Setup uses `Card` and `Row`. Review gets the "is ready" card and "What changed" list. Run shows the `.log` block (mono 12.5px/1.7, teal `b`). Match `install1.png`, `install2.png`, `install3.png` and `install.py`.
- [ ] **Step 2:** Run the checks. Screenshot each step against its mockup.
- [ ] **Step 3:** Commit: `git commit -m "Rebuild the install flow on the shared parts" -- gui/src`.

### Task 7: Tools

**Files:**
- Modify: `gui/src/screens/Tools.svelte`

- [ ] **Step 1:** Rebuild to `tools.png`: `PageHeader`, icon cards in a grid, `Button` actions. Keep `lib/tools.ts` behaviour.
- [ ] **Step 2:** Run the checks. Screenshot against `tools.png`.
- [ ] **Step 3:** Commit: `git commit -m "Rebuild Tools on the shared parts" -- gui/src`.

### Task 8: Settings

**Files:**
- Modify: `gui/src/screens/Settings.svelte`

- [ ] **Step 1:** Rebuild to `v3_settings.png`: `Card` per group, `Row`s with `Segmented` and `Toggle` controls. Same settings, same stored keys.
- [ ] **Step 2:** Run the checks. Screenshot against `v3_settings.png`.
- [ ] **Step 3:** Commit: `git commit -m "Rebuild Settings on the shared parts" -- gui/src`.

### Task 9: Installed

**Files:**
- Modify: `gui/src/App.svelte` (the Installed preset), `gui/src/screens/Library.svelte` if the preset needs its own header text

- [ ] **Step 1:** Make Installed use the same header and cards as Library with its own title and empty state, per `v3_library_on.png`.
- [ ] **Step 2:** Run the checks. Screenshot against `v3_library_on.png`.
- [ ] **Step 3:** Commit: `git commit -m "Rebuild Installed on the shared parts" -- gui/src`.

### Task 10: Editor sidebar and game list

**Files:**
- Modify: `gui/src/screens/Editor.svelte`, `gui/src/components/Sidebar.svelte`, `gui/src/lib/editor.ts`
- Test: `gui/src/lib/editor.test.ts`

**Interfaces:**
- Produces: `groupByRating(rows: EditorRow[]): { rating: string; rows: EditorRow[] }[]`. Groups in the order excellent, good, partial, none, then any other value; rows keep their input order inside a group; empty groups are left out.

- [ ] **Step 1:** Add `editor.test.ts` cases: grouping order, empty groups dropped, unknown rating goes last, input order kept.
- [ ] **Step 2:** Run `npx vitest run src/lib/editor.test.ts`. Expected: FAIL, `groupByRating` is not exported.
- [ ] **Step 3:** Implement `groupByRating`. Rebuild the list per `v3_editor.png`: "Editor" banner, search, games grouped under rating headings with counts, draft and build tags as `Pill`s, Add game and Rebuild database in the header. Keep the add-game form, now on `Field`s.
- [ ] **Step 4:** Run the checks. Screenshot against `v3_editor.png`.
- [ ] **Step 5:** Commit: `git commit -m "Rebuild the editor list on the mockup" -- gui/src`.

### Task 11: Editor game page

**Files:**
- Modify: `gui/src/screens/EditorGame.svelte`, `gui/src/components/form/*.svelte`, `gui/src/components/form/form.css`, `gui/src/components/EditorSettings.svelte`

- [ ] **Step 1:** Rebuild `EditorGame` to `v3_editor.png` and `editor.py`: `PageHeader` with the game name, `Tabs` for General, Stores, EAX, Config files and Audio settings (these map onto the existing form sections and rail), label-left `Field`s, a JSON preview column beside the form (the existing JSON view becomes this column, with the Form/JSON switch kept for narrow windows), the problems box (`#1c1512` background, `#4a3328` border), and a footer reading "N unsaved · N problems" with the branch name, then Add game, Rebuild database, Submit changes (disabled until milestone 3) and Save.
- [ ] **Step 2:** Keep `data-path` attributes, the guard, Revert all and the write dialog working. Run `npm run check && npm test && npm run build` and the Rust checks. Expected: green.
- [ ] **Step 3:** Run the app and check the milestone 2 behaviours still work: problem jump, Undo, rename, leave prompt, write diff. Screenshot against `v3_editor.png`.
- [ ] **Step 4:** Commit: `git commit -m "Rebuild the editor page on the mockup" -- gui/src`.

### Task 12: Docs and sweep

**Files:**
- Modify: `docs/gui.md`, `.claude/context/gui.md`, `docs/roadmap.md`

- [ ] **Step 1:** Grep `gui/src` for leftover per-screen `button {`, `.primary` and hard-coded colours; move any into the shared parts.
- [ ] **Step 2:** Document the shared parts and tokens in `.claude/context/gui.md` and `docs/gui.md`; add milestones 3 and 4 to `docs/roadmap.md`.
- [ ] **Step 3:** Run all GUI checks and the Rust checks. Expected: green.
- [ ] **Step 4:** Commit: `git commit -m "Document the shared UI parts" -- docs .claude/context/gui.md gui/src`.
