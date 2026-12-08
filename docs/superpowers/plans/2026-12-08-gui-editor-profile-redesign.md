# Editor profile page redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** The editor's profile page laid out as six tabs, as the approved mockup shows.

**Architecture:** Pure TypeScript in `gui/src/lib/form/` decides placement, visibility, unsaved marks and JSON
colouring; Svelte in `gui/src/components/form/` is layout over it. One component per tab.

**Tech Stack:** Svelte 5, TypeScript 5, vitest.

**Spec:** `docs/superpowers/specs/2026-12-08-gui-editor-profile-redesign-design.md`.
**Look:** `~/Pictures/scratchpad/editor-profile/make.py` (CSS and structure).

## Global Constraints

- No change to `data/schema.json`, game files, Rust or Bash.
- A field with a value, an unsaved change or a problem is never hidden or folded.
- Colours only from tokens; no one-sided borders; Australian spelling; every new string in `strings.ts`.
- Commit to `dev` with `git commit -- <paths>`; no push.

## Review Focus

- A value the form has no choice for (unknown format, alsoft value, location base) stays shown and unchanged.
- Opening a profile and saving without edits changes nothing (speakers string/list, empty blocks).
- A half-filled change row survives switching settings and tabs.
- Half-typed or invalid JSON shows exactly as typed.
- A problem inside a folded or unselected thing can still be jumped to.

---

### Task 1: Placement, tabs and visibility

**Files:** Create `lib/form/layout.ts`, `lib/form/layout.test.ts`. Modify `lib/form/paths.ts` (`Section`,
`sectionOf`), `lib/form/paths.test.ts`.

**Produces:**
- `type Section = "general" | "eax" | "stores" | "compat" | "openal" | "game"`; `sectionOf(path): Section`
  (`install.tweaks` index paths and `install` → `compat`; `install.alsoft_*` and the `expand_audio_limits`
  tick → `openal`; `eax`, `compatibility` → `eax`).
- `PLACED: Record<Section, string[]>` schema field ids, e.g. `stores.rollback_builds`, `files.format`,
  `setting.only_if.speakers`.
- `storeFields(store: "steam" | "gog"): string[]`
- `TWEAKS: { dependencies, workarounds, limits: Tweak[] }`, `DS_ONLY = ["eax_unified","com_registry_routing"]`
- `usesDirectSound(game): boolean`, `ratingOf(game, store): string`, `tabCount(game, section): number`
- `speakersOf(only_if): string[]`, `setSpeakers(setting, list)` (one → string, many → list in schema order,
  none → key removed, empty `only_if` removed)

- [ ] Tests: every schema property is in `PLACED` exactly once; `rollback_builds` not in `storeFields("steam")`,
  `beta_branch` and `companion_apps` not in `storeFields("gog")`; `sectionOf` cases above; `setSpeakers` round
  trip keeps `"matrix"` a string and `["surround51","surround61"]` a list; `usesDirectSound` true when only a
  store overrides to DirectSound3D; `tabCount` for compat/openal/stores/game.
- [ ] Run `npm test` (fail), implement, run (pass), commit.

### Task 2: Unsaved marks

**Files:** Create `lib/form/marks.ts`, `marks.test.ts`.

**Produces:** `tweakUnsaved(game, saved, tweak): boolean`; `unsavedFields(game, saved): Path[]` (one path per
changed field: leaf fields, each tweak as `["install","tweaks",name]`, each setting field, each file field);
`revertTweak(game, saved, tweak)`.

- [ ] Tests: no edits → `[]`; typed then cleared → `[]`; one tweak ticked marks only that tweak and its tab;
  a changed setting title gives `["game_config","audio_settings",0,"title"]`; added store gives its path.
- [ ] Fail, implement, pass, commit.

### Task 3: JSON colouring

**Files:** Create `lib/form/highlight.ts`, `highlight.test.ts`.

**Produces:** `tokens(text: string): { kind: "key" | "string" | "number" | "word" | "plain"; text: string }[]`

- [ ] Tests: joined token text equals the input for valid, half-typed (`{"a": "<b>&", "open`) and empty input;
  `"a":` is a key, its value a string; `12` number; `true`/`null` word.
- [ ] Fail, implement, pass, commit.

### Task 4: Page shell

**Files:** Modify `components/form/{Form,Field,SchemaField,Rail}.svelte`, `form.css`, `screens/EditorGame.svelte`,
`lib/strings.ts`, `lib/form/ctx.ts`. Create `components/form/{Section,JsonView,GeneralTab,EaxTab,Choice}.svelte`.

- [ ] Header per spec; problem list opens from the count; Discard replaces Revert all.
- [ ] `Field` marks the input alone for text, number, long text and dropdown; box otherwise; Undo uses `revertAt`.
- [ ] `Field` shows a hand-written hint under the label and keeps the schema description on "?".
- [ ] `Rail` docks side or bottom, choice in `localStorage` key `editor-file-dock`; `JsonView` is used by both.
- [ ] General and EAX tabs. Container queries at 1000 / 860 / 640px.
- [ ] `npm run check && npm test && npm run build`, commit.

### Task 5: Stores, Compatibility, OpenAL Soft

**Files:** Create `components/form/{StoresTab,CompatTab,OpenalTab,Fold}.svelte`.

- [ ] Built from `storeFields`, `TWEAKS`, `ALSOFT_CHOICES`; folds open when anything inside is set, unsaved,
  problem-bearing or named by `ctx.reveal`.
- [ ] Remove store and its question; `alsoft_verified` clearing and note.
- [ ] check, test, build, commit.

### Task 6: Game settings

**Files:** Create `components/form/{GameTab,SettingsPane,SettingDetail,ChangesEditor}.svelte`. Rewrite
`FileCards.svelte`. Delete `SettingCards.svelte`, `ChangesTable.svelte`, `VerifiedChip.svelte`. Modify
`lib/form/settings.ts`, `settings.test.ts`.

**Produces:** `groupRows(rows: ChangeRow[]): { file: string; groups: { section: string; rows: ChangeRow[] }[] }[]`
holding the same row objects, in first-seen order.

- [ ] Test `groupRows`: order, same object identity, a blank row stays under its file and section.
- [ ] Every setting's detail stays mounted and hidden, so blank rows survive.
- [ ] Speaker chips through `setSpeakers`; editing changes or conditions unticks checked.
- [ ] check, test, build, commit.

### Task 7: Words, docs, real window

- [ ] player-text skill, humanizer, then copy-editor agent on the new strings.
- [ ] Update `.claude/context/gui.md` (Editor forms paragraph).
- [ ] Run under `cargo tauri dev` or a Vite page with a stubbed backend; look at each tab, narrow widths, the
  caret in the JSON view. Report what couldn't be checked.
- [ ] Full gates, commit.
