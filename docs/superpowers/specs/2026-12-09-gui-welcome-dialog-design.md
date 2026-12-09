# GUI welcome dialog (short design)

## Intent

A first-launch dialog, modelled on OptiScaler Client's "Welcome" screen: a title with
the version, a Disclaimer card, a Changelog card and a "Got it" button. It shows again
after every update, so players see what changed. Why: the GUI is an unofficial community
tool that edits game folders and Wine prefixes, so players should read the disclaimer once,
and an update should say what's new without a trip to GitHub.

## Goals / non-goals

- Goals: show on first launch and whenever the build or version differs from the one last
  acknowledged; Changelog from the release's own notes; work offline.
- Non-goals: the Getting Started card (there is no built-in help); a "view all changes"
  history; fetching notes over the network; any change to the update banner's check.
- Anti-goal: a dialog that returns every launch, or one that blocks the app with an empty
  Changelog card on nightlies.

## Approaches considered

1. Fetch the release notes from GitHub at start-up. Needs the network and fails to an empty card.
2. **Bake the notes file into the app at build time (chosen, as my recommendation).** Offline, always matches
   the running build, no failure mode.
3. A "View changes" link only. Simplest, but not what the screenshot shows.

## Design

- **Identifier.** A nightly has `EAX_GUI_BUILD` (commit count, as now). A stable build has no
  build number, so its identifier is the app's own version (Tauri's version, bumped to `1.0.0` in `tauri.conf.json`
  for the first release). A nightly shows "Build 1850", a stable build shows "v1.0.0". The
  Rust side returns one `{ key, label }` through a new command; the key is what is stored.
- **When it shows.** `localStorage` holds the last key acknowledged (same pattern as
  `lib/update.ts`). The dialog opens at start when the key differs; "Got it" stores it.
  Pure logic lives in `lib/welcome.ts` with tests.
- **Cards.**
  - Disclaimer: unofficial, no affiliation with the DSOAL or OpenAL Soft projects, personal
    project with no commercial purpose, use at your own risk, credits to DSOAL and OpenAL Soft.
    Text lives in `lib/strings.ts`.
  - Changelog: the Markdown of `.github/release-notes/gui-v<version>.md` (the exact version, e.g. `gui-v1.0.0.md`), imported at build time
    (Vite `?raw` glob, so a missing file is simply absent). Shown through a small renderer for
    paragraphs, bullets, bold and links only; links open through the existing open-page command.
    A build with no notes file (every nightly, source builds) leaves the card out.
    A "View changelog on GitHub" button points at the GUI's tag's release page.
- **Look.** A modal built from the existing `ui/Card` and `ui/Button`, tokens only, no hex colours,
  drawn at the app root like `QuestionDialog` so it covers the window. Disclaimer card uses the
  brass tint (`--brass-bg`) with a full outline, never a one-sided border.
- **Release side (later, with the stable GUI workflow).** Tag `gui-v1.0.0`, notes in
  `.github/release-notes/gui-v1.0.0.md` written in player terms, run through humanizer and
  copy-editor, as for the script's notes.

## Calls I made (change any)

- The dialog title uses the app's name as the window already shows it, "EAXhumed" (`strings.ts` `app`).
- Tauri wants a three-part version, so the first stable GUI is `1.0.0`. Tag and notes file are
  named after it exactly: `gui-v1.0.0` and `.github/release-notes/gui-v1.0.0.md`, to keep them apart
  from the script's `vX.Y`.
- The stable update check (against the latest release tag) is not part of this work.
- A source build shows the dialog on its first launch and when Tauri's version changes, with the
  Disclaimer only.

## Tests and docs

- Vitest: `welcome.ts` (first launch, same key, changed key, nightly vs stable label) and the
  Markdown renderer (bullets, bold, link, nothing else passes through as markup).
- Rust: the identifier command (build number wins over version).
- Docs: `docs/gui.md` (what the dialog is), `.claude/context/gui.md` and `release.md` (notes file
  naming, identifier rule).
- Player text goes through `player-text`, `humanizer` and `copy-editor` before handover.
