# GUI Welcome Dialog Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A modal "Welcome to EAXhumed" dialog (Disclaimer card, optional Changelog card, "Got it") that shows on first launch and whenever the build or version differs from the last one acknowledged.

**Architecture:** Rust reports one identifier per build (`build:<n>` for a nightly, `v:<version>` otherwise). The window keeps the last acknowledged key in `localStorage` (the `lib/update.ts` pattern). Release notes are Markdown files from `.github/release-notes/gui-v<version>.md`, bundled by a Vite glob and drawn by a small renderer that never uses `{@html}`.

**Tech Stack:** Tauri 2 (Rust), Svelte 5, TypeScript, Vite glob imports, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-09-gui-welcome-dialog-design.md`

## Global Constraints

- Every string a player reads lives in `gui/src/lib/strings.ts`; Australian spelling; load the `player-text` skill, run `humanizer`, then the `copy-editor` agent on all new strings.
- Screens use tokens only: no hex colours; no one-sided borders (highlight = full outline + fill); use `ui/Card` and `ui/Button`.
- The app name is `app` in `strings.ts` ("EAXhumed").
- No new npm or crate dependencies. No `{@html}`.
- Notes file name is exactly `gui-v<version>.md` in `.github/release-notes/`; tag is `gui-v<version>`.
- Gates: `cd gui && npm run check && npm test && npm run build`, then `cd gui/src-tauri && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`.
- Commit with `git commit -- <paths>` (the user stages their own work). `gui/src-tauri/src/lib.rs`, `.claude/context/gui.md` and `docs/gui.md` already hold the user's uncommitted webview/Nvidia changes: edit them, but leave them uncommitted and tell the user at the end.
- Commit trailer: `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.

## Review Focus

- Storage that throws or holds rubbish: the dialog still shows (disclaimer must not be skippable by a broken store) and nothing crashes.
- Notes containing HTML or `<script>`: drawn as literal text.
- A link whose address isn't `https://github.com/…` (e.g. `javascript:`): drawn as plain text, not a link.
- A notes file that is empty or only whitespace: the Changelog card is left out.
- `app_identity` rejecting: no dialog, and the app stays usable.

---

### Task 1: Rust build identity

**Files:**
- Modify: `gui/src-tauri/src/update.rs` (add `Identity`, `identity`, tests)
- Modify: `gui/src-tauri/src/commands.rs` (add `app_identity`, next to `app_build` ~line 413)
- Modify: `gui/src-tauri/src/lib.rs` (register in `invoke_handler`, next to `commands::check_update`)

**Interfaces:**
- Produces: `pub struct Identity { pub key: String, pub label: String, pub version: Option<String> }` (`serde::Serialize`, `Debug`, `PartialEq`); `pub fn identity(build: Option<u32>, version: &str) -> Identity`; command `app_identity(app: tauri::AppHandle) -> Identity`.

- [ ] **Step 1: Write the failing tests** in `update.rs`'s `tests` module:

```rust
#[test]
fn a_numbered_build_is_known_by_its_number() {
    let id = identity(Some(1850), "0.1.0");
    assert_eq!(id, Identity { key: "build:1850".into(), label: "Build 1850".into(), version: None });
}

#[test]
fn a_build_without_a_number_is_known_by_its_version() {
    let id = identity(None, "1.0.0");
    assert_eq!(id, Identity { key: "v:1.0.0".into(), label: "v1.0.0".into(), version: Some("1.0.0".into()) });
}
```

- [ ] **Step 2: Run** `cd gui/src-tauri && cargo test --locked identity` — Expected: FAIL, `identity` not found.
- [ ] **Step 3: Implement** `Identity` and `identity` in `update.rs` (a numbered build never carries a version, so a nightly never looks for notes). Add `app_identity` to `commands.rs`: `identity(update::local_build(), &app.package_info().version.to_string())`. Register it in `lib.rs`.
- [ ] **Step 4: Run** the Rust gates (fmt, clippy, test). Expected: all pass.
- [ ] **Step 5: Commit** `git commit -m "Report a build identity for the welcome dialog" -- gui/src-tauri/src/update.rs gui/src-tauri/src/commands.rs` (not `lib.rs`; see Global Constraints).

### Task 2: Remembering what was shown

**Files:**
- Create: `gui/src/lib/welcome.ts`, `gui/src/lib/welcome.test.ts`

**Interfaces:**
- Produces: `due(storage: Storage, key: string): boolean`; `acknowledge(storage: Storage, key: string): void`. `Storage` is the same two-method shape as in `lib/update.ts`. Storage key `"eax-welcome-seen"`.

- [ ] **Step 1: Write the failing tests** (`welcome.test.ts`, using the `store()` helper pattern from `update.test.ts`):
  - `due(store(), "build:12")` is `true` (first launch).
  - after `acknowledge(s, "build:12")`: `due(s, "build:12")` is `false`; `due(s, "build:13")` is `true`; `due(s, "v:1.0.0")` is `true`.
  - storage whose `getItem` throws: `due` is `true`; `acknowledge` on throwing storage doesn't throw.
- [ ] **Step 2: Run** `cd gui && npx vitest run src/lib/welcome.test.ts` — Expected: FAIL (module missing).
- [ ] **Step 3: Implement** both functions in `welcome.ts`; `due` is `true` on any read error.
- [ ] **Step 4: Run** the same command — Expected: PASS.
- [ ] **Step 5: Commit** `git commit -m "Remember which build the welcome dialog was shown for" -- gui/src/lib/welcome.ts gui/src/lib/welcome.test.ts`.

### Task 3: Notes renderer

**Files:**
- Create: `gui/src/lib/notes.ts`, `gui/src/lib/notes.test.ts`

**Interfaces:**
- Produces:
  ```ts
  export type Inline = { kind: "text" | "bold"; text: string } | { kind: "link"; text: string; href: string };
  export type Block = { kind: "p"; inlines: Inline[] } | { kind: "ul"; items: Inline[][] };
  export function parseNotes(markdown: string): Block[];          // [] for empty/whitespace
  export function pickNotes(files: Record<string, string>, version: string | null): string | null;
  ```
  `pickNotes` finds the file whose path ends in `/gui-v<version>.md`; `null` when `version` is null, no file matches, or the matching text is blank.

- [ ] **Step 1: Write the failing tests** (`notes.test.ts`):
  - `parseNotes("- New: a\n- Fixed: **b**")` → one `ul` with two items; the second contains a `bold` inline `b`.
  - blank line separates paragraphs; consecutive non-bullet lines join into one paragraph.
  - a bracketed label followed by a parenthesised `https://github.com/tanuki2k/eax-restore-linux` address → a `link` inline; the same shape with a `javascript:` address or an `https://example.com` address → plain `text` inline containing the label.
  - `<script>alert(1)</script>` stays in a `text` inline unchanged.
  - `parseNotes("  \n")` → `[]`.
  - `pickNotes({"../../../.github/release-notes/gui-v1.0.0.md": "- hi"}, "1.0.0")` → `"- hi"`; with `"1.0.1"` → `null`; with `null` → `null`; with a blank file → `null`.
- [ ] **Step 2: Run** `cd gui && npx vitest run src/lib/notes.test.ts` — Expected: FAIL.
- [ ] **Step 3: Implement** in `notes.ts`: line-based block split; inline scan for `**bold**` and a bracketed label followed by a parenthesised address, links allowed only when the address starts with `https://github.com/`. Nothing else is interpreted.
- [ ] **Step 4: Run** the same command — Expected: PASS.
- [ ] **Step 5: Commit** `git commit -m "Add a small renderer for release notes" -- gui/src/lib/notes.ts gui/src/lib/notes.test.ts`.

### Task 4: The dialog, wired in

**Files:**
- Modify: `gui/src/lib/strings.ts` (add `export const welcome`, after `updateBanner`)
- Modify: `gui/src/lib/api.ts` (add `AppIdentity`, `appIdentity`)
- Modify: `gui/vite.config.ts` (`server.fs.allow: [".."]` so the dev server may read `../.github`)
- Create: `gui/src/components/WelcomeDialog.svelte`
- Modify: `gui/src/App.svelte` (mount `<WelcomeDialog />` beside the other root dialogs, before `<div class="shell">`)

**Interfaces:**
- Consumes: `due`, `acknowledge` (Task 2); `parseNotes`, `pickNotes`, `Block` (Task 3); `app_identity` (Task 1); existing `openUrl(url): Promise<void>` in `api.ts`.
- Produces: `export interface AppIdentity { key: string; label: string; version: string | null }` and `export const appIdentity = (): Promise<AppIdentity> => invoke("app_identity")` in `api.ts`.

- [ ] **Step 1: Strings.** `welcome` holds: the title (a function of the app name), the label line, Disclaimer heading and body paragraphs, Changelog heading, the "view the full notes on GitHub" button, and "Got it". Disclaimer content to cover: unofficial; not affiliated with the DSOAL or OpenAL Soft projects; personal project with no commercial purpose; use at your own risk; credits to DSOAL and OpenAL Soft. Load `player-text`, then `humanizer`, then `copy-editor` on the final strings.
- [ ] **Step 2: Notes source.** In `WelcomeDialog.svelte`: `const files = import.meta.glob("../../../.github/release-notes/gui-v*.md", { query: "?raw", import: "default", eager: true }) as Record<string, string>;`.
- [ ] **Step 3: Component.** On mount: `appIdentity()`; on rejection do nothing. Open only when `due(localStorage, id.key)`. Notes = `pickNotes(files, id.version)`, parsed with `parseNotes`; the Changelog card (and the GitHub button, address `https://github.com/tanuki2k/eax-restore-linux/releases/tag/gui-v<version>`) render only when there are blocks. Rendering walks `Block[]` with `{#each}`; links are `<button>`s calling `openUrl(href).catch(() => {})`. Layout follows `Confirm.svelte` (fixed backdrop, `z-index: 20`, role `dialog`, `aria-modal`, labelled by the title) at about `min(560px, 92vw)`, body scrolls when tall; header shows title and `id.label`; Disclaimer card tinted with `--brass-bg` and a full `1px` outline; "Got it" (`kind="primary"`) calls `acknowledge(localStorage, id.key)` then closes. Escape also acknowledges.
- [ ] **Step 4: Run** `cd gui && npm run check && npm test && npm run build` — Expected: no errors, all tests pass.
- [ ] **Step 5: Try it.** Make a scratch notes file `.github/release-notes/gui-v0.1.0.md` with two bullets, one bold and one GitHub link, run `cd gui && cargo tauri dev`, confirm both cards show once, "Got it" hides it, a relaunch doesn't show it, and `localStorage.removeItem("eax-welcome-seen")` brings it back. Delete the scratch file afterwards. Resize narrow to check the scroll.
- [ ] **Step 6: Commit** `git commit -m "Add a welcome dialog for first launch and updates" -- gui/src/lib/strings.ts gui/src/lib/api.ts gui/vite.config.ts gui/src/components/WelcomeDialog.svelte gui/src/App.svelte`.

### Task 5: Docs and final gates

**Files:**
- Modify: `docs/gui.md` (a short paragraph: the dialog, when it shows)
- Modify: `.claude/context/gui.md` (a "Welcome dialog" bullet: files, identifier rule, notes naming, `fs.allow`)
- Modify: `.claude/context/release.md` (a GUI release note: bump `tauri.conf.json` version, add `.github/release-notes/gui-v<version>.md`, tag `gui-v<version>`)
- Modify: `docs/superpowers/specs/2026-12-09-gui-welcome-dialog-design.md` only if the build forced a change.

- [ ] **Step 1: Write the three doc edits** (player-facing wording in `docs/gui.md` goes through `humanizer` and `copy-editor`).
- [ ] **Step 2: Run the full gates** from Global Constraints, plus `bash -n`-style checks aren't needed (no script change). Expected: all pass.
- [ ] **Step 3: Commit** the spec and plan docs only: `git commit -m "Document the welcome dialog" -- docs/superpowers/specs/2026-12-09-gui-welcome-dialog-design.md docs/superpowers/plans/2026-12-09-gui-welcome-dialog.md .claude/context/release.md`. Then tell the user `lib.rs`, `docs/gui.md` and `.claude/context/gui.md` carry both their webview changes and ours and are left for them to commit.
