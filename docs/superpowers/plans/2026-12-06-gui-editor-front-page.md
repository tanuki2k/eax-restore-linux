# EAXhumed Editor Front Page Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:executing-plans (the user chose native execution before) or superpowers:subagent-driven-development. Steps use checkbox syntax.
>

**Goal:** Replace the Editor's sidebar profile list with a front page of cover cards (grid or list) with search, rating chips, Store and Sort dropdowns and a bottom action bar, as mocked up in `~/Pictures/scratchpad/editor-front/`.

**Architecture:** `Row` (Rust `editor/store.rs`) gains `art`. Pure helpers in `lib/editor.ts` do chips, filters, sort and tags (unit-tested). The shared `GameCard` gets an optional `tags` snippet so the Editor reuses the Library's card and hover style. A new `EditorHome` screen replaces `Editor.svelte`; `EditorGame` gets a Back button and the unsaved/problems counts; `EditorList`, `EditorFooter` and the Sidebar's editor snippets are deleted. Search, rating group, store, sort and layout live in the `ed` store so they survive leaving the screen.

**Tech Stack:** Rust (Tauri 2, serde), Svelte 5 runes, Vitest, svelte-check.

**Spec:** `docs/superpowers/specs/2026-12-06-gui-editor-front-page-design.md`. Mockups: `~/Pictures/scratchpad/editor-front/{grid,list,profile}.png`.

## Global Constraints

- App name in new text is EAXhumed; Australian spelling. New player text goes through `player-text`, the humanizer and the `copy-editor` agent.
- The Library's behaviour and look do not change: `GameCard` renders identically when `tags` isn't passed.
- No per-profile problems or unsaved badge on the front page (those are known only for the open profile).
- Header matches the Library's: search box at the right, then one 34px square icon button (`+`, label "Add game").
- Reuse `PageHeader`, `Chip`, `GameCard`, `Cover`, `Button` and the Library's grid/list toggle; no copied card CSS.
- Gates, chained with `&&` (never a `;` before a commit): `cd gui/src-tauri && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`, then `cd gui && npm run check && npm test && npm run build`.
- Commit with `git commit -- <paths>`; `git add` new files first (an untracked file is skipped by `-- <paths>`). End messages with the Co-Authored-By line.
- TDD: write the test, watch it fail, then implement.

## Review Focus

1. A draft (no Steam/GOG id, no cover) renders a card with the fallback cover and a "Draft" tag.
2. `GameCard` without `tags` still renders what the Library shows today (star, status badge, Install/Open button).
3. Leaving a profile with unsaved changes by Back, the Library/Editor switch or a nav click still asks first.
4. A search or chip with no matches shows a sentence, not a blank page.
5. The pinned bottom bar never hides the last row of cards, and Rebuild database is hidden unless `ed.tools`.

---

### Task 1: Cover art on editor rows (Rust)

**Files:** Modify `gui/src-tauri/src/editor/store.rs` (`Row`, `row()`), `gui/src-tauri/src/editor_commands.rs` (`games`); test beside them.

**Interfaces:** Produces `Row.art: Option<String>`, the kept cover's absolute path or None. Consumed by Task 4.

- [ ] **Step 1: Failing test** `a_profile_with_a_kept_cover_carries_its_path` in `editor_commands.rs`: temp home with a profile (steam id 7) and `covers/steam-7.jpg`; `games()` returns `art == Some(path)`. A profile with no cover and a draft with no ids both give `None`.
- [ ] **Step 2: Run** `cd gui/src-tauri && cargo test --locked editor_commands`. Expected: FAIL (no field `art`).
- [ ] **Step 3: Implement.** Add `pub art: Option<String>` (None in `row()`); in `games()` set it from `covers::cached` for the row's steam/gog id. Never download here.
- [ ] **Step 4: Run** the Rust gates. Expected: PASS.
- [ ] **Step 5: Commit** `Give editor rows their kept cover` -- `gui/src-tauri/src`.

### Task 2: Front page helpers and kept state (TypeScript)

**Files:** Modify `gui/src/lib/editor.ts`, `gui/src/lib/editorList.svelte.ts`; test `gui/src/lib/editor.test.ts`.

**Interfaces (produces):**
- `type EditorGroup = "all" | "verified" | "playable" | "unknown" | "unsupported" | "draft"`
- `editorChips(rows): { id: EditorGroup; count: number }[]` (All first; Draft listed only when drafts exist)
- `filterEditorRows(rows, { group, query, store }): EditorRow[]` (query words match the name; `store` `"steam"|"gog"|""` matches `row.steam`/`row.gog`; an unrecognised rating counts as unknown)
- `sortEditorRows(rows, key: "name" | "rating"): EditorRow[]` (verified, playable, unknown, unsupported, drafts last, ties by name)
- `editorTags(r): { kind: "draft" | "changed" | "notbuilt" | "unverified"; text: string }[]` (uses `buildTag`: changed → "Changed", new → "Not built"; `r.unverified` → "N unverified"; drafts → "Draft"; a clean row gives `[]`)
- `ed` gains `group`, `store`, `sort`, `layout` (defaults "all", "", "name", "grid"); `ed.query` stays; `ed.shut` goes.

- [ ] **Step 1: Failing tests** for each helper with small fixture rows (counts, group filter, store filter, query, sort order with drafts last, tags for every state).
- [ ] **Step 2: Run** `cd gui && npm test`. Expected: FAIL (not exported).
- [ ] **Step 3: Implement** the helpers and the `ed` fields.
- [ ] **Step 4: Run** `npm run check && npm test`. Expected: PASS.
- [ ] **Step 5: Commit** `Add the editor front page's filters, sort and tags` -- `gui/src/lib`.

### Task 3: Shared card takes a tags row

**Files:** Modify `gui/src/components/GameCard.svelte`.

**Interfaces:** Produces optional `tags?: Snippet` on `GameCard`. When given it replaces the status badge in the grid body and the list row, and the star and list Install/Open button are hidden (so `onstar` becomes optional). Without it nothing changes.

- [ ] **Step 1:** Take a screenshot of the Library (grid and list) as the "before".
- [ ] **Step 2: Implement** the prop; keep the hover overlay, sizes and 22px list icons exactly as they are.
- [ ] **Step 3: Run** `npm run check && npm test && npm run build`, then screenshot again and compare. Expected: PASS, Library unchanged.
- [ ] **Step 4: Commit** `Let the game card show tags instead of status` -- `gui/src/components/GameCard.svelte`.

### Task 4: The EditorHome screen

**Files:** Create `gui/src/screens/EditorHome.svelte`; modify `gui/src/lib/strings.ts` (`editorText`: `searchProfiles`, chip labels, `storeAll`, sort labels, `emptyFiltered`, `changedSince(n)`), and `gui/src/lib/editor.ts` types if `art` needs adding.

**Interfaces:** Consumes Tasks 1–3, `ed`, `loadEditorList`, `rebuild`, `EditorBanner`. Produces `EditorHome` with prop `onopen(folder, id)`.

- [ ] **Step 1:** Build to the mockup:
  - `EditorBanner`, then `PageHeader` titled "Editor" with the search box and a square `+` button (`aria-label`/`title` "Add game", sets `ed.adding = true`).
  - A sticky bar at `top: 62px` with rating `Chip`s (counts from `editorChips`), Store and Sort dropdowns, and the Library's grid/list switch.
  - `GameCard`s from rows mapped to the Library card shape (key `folder/id`, rating mapped to the four known ratings else unknown, `art` from `row.art`, no star), tags from `editorTags`.
  - The loading, "preparing" and "failed" states moved over from `EditorList`; the empty-result sentence.
  - A bottom bar pinned inside `main`: branch, "N profiles changed since the last build" (from the rows' build tags), Rebuild database when `ed.tools`, Submit changes (disabled). Page bottom padding clears it.
- [ ] **Step 2: Run** `npm run check && npm test && npm run build`. Expected: PASS.
- [ ] **Step 3: Commit** (after `git add`) `Add the Editor front page` -- `gui/src`.

### Task 5: Wire it in and retire the sidebar list

**Files:** Modify `gui/src/App.svelte`, `gui/src/screens/EditorGame.svelte`, `gui/src/components/Sidebar.svelte`, `gui/src/lib/strings.ts`; delete `gui/src/components/EditorList.svelte`, `EditorFooter.svelte`, `EditorActions.svelte` (if nothing else uses it), `gui/src/screens/Editor.svelte`.

- [ ] **Step 1:** `App.svelte` shows `EditorHome` when `editing` is null (opening goes through `guarded`); drop the `editorPane`/`footer` snippets and imports. `Sidebar.svelte` drops those props; in Editor mode the Library/Editor switch stays.
- [ ] **Step 2:** `EditorGame.svelte`: a "← Editor" Back button in its header that leaves through the same `guarded` path; the unsaved and problems counts beside Save (from `guard`); remove its use of `EditorActions`.
- [ ] **Step 3:** Delete the unused files, `groupByRating`, `ed.shut` and leftover strings with their tests.
- [ ] **Step 4: Run** all gates, Rust and frontend. Expected: PASS, no dead exports.
- [ ] **Step 5: Commit** (`git rm` first) `Open profiles from the Editor front page and drop the sidebar list` -- `gui/src`.

### Task 6: Words, docs and a hand check

- [ ] **Step 1:** Run `player-text`, the humanizer and `copy-editor` over every new string as rendered (chips, tags, bottom bar, empty state, tooltips); apply rewrites.
- [ ] **Step 2:** Update `docs/gui.md` (Editor: front page, search and filters, action bar) and `.claude/context/gui.md` (removed components, the `ed` fields, `GameCard` `tags`).
- [ ] **Step 3:** Run every gate. By hand in `cargo tauri dev`: open Editor, search, filter, switch layouts, open a profile, edit, Back with the unsaved prompt, Add game with `+`, Rebuild, return and check state is kept.
- [ ] **Step 4: Commit** `Document the Editor front page` -- `docs/gui.md .claude/context/gui.md gui/src`.

## Self-review

- **Spec coverage:** front page, chips with counts, Store and Sort, kept state, tags, covers, Back button, counts moving to the profile header, deleting the sidebar pieces: Tasks 1–5. "No per-profile badge" is a constraint, not a task.
- **Risk:** `GameCard` is shared; Task 3's before/after Library screenshots are the guard.
- **Left to the builder:** exact tag wording, chip order (as in the mockup), the `+` icon drawing.
- **Open from the spec:** whether "N unverified" stays as a tag. This plan keeps it.
