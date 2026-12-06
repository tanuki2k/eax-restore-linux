# EAXhumed: sending profiles to the project (Submit)

Milestone 3, piece 2. The old editor's flow (`tools/profiler/submit.py`) ported into the GUI, as a four-step page like the install steps instead of a pop-up. Mockups: `~/Pictures/scratchpad/submit/1.png` to `5.png`.

## Intent

A person who writes or fixes a game profile in the Editor can send it to the project from the same window, without leaving for a terminal or learning git. The project gets a pull request it can review and merge.

## Goals

- Send one or more changed profiles, **one pull request per profile** (decided). A maintainer can merge or reject each on its own.
- Warn before anything leaves the machine if a profile looks like it came from the sender's computer.
- Work through the GitHub CLI (`gh`) when it's installed and signed in, and fall back to GitHub's new-file page in the browser when it isn't.
- Show every phase of the send, as the install page does, so a slow step (the first fork) doesn't look like a hang.

## Non-goals and anti-goals

- No git on the player's machine. The pull request is made through GitHub's API on the sender's fork. The local clone's state is never touched.
- No GitHub sign-in inside the app, no token storage. `gh` owns the sign-in.
- Only the profile's own file (and its `game-database.json` entry) is sent. Nothing else from the machine.
- No sending drafts, and no sending a profile with validation problems.
- Not an AI step. AI buttons are a separate piece.

## The page

Reached from the Editor front page's **Submit changes** and from a profile's page (a **Submit** button that opens the same page with that profile ticked). Steps, as the install page shows them: **Choose, Check, Send, Done**. Cancel is always available until Send starts.

1. **Choose.** Every profile that differs from the built database, each with a tick. Drafts, and profiles with schema problems or a leftover `TODO` title or reason, are listed but can't be ticked, with the reason beside them. The side panel is a "Before you send" list, like the install page's "Before you start": a tick for each thing found (GitHub CLI, signed in as whom, `jq`, and where it goes: upstream repo, branch `dev`), and a "!" line for each thing missing that says what it affects and what to do. No `gh`: "Pull requests need the GitHub CLI. You can still send one profile at a time through your browser." Not signed in: the same, with "or run `gh auth login` in a terminal". No `jq`: pull requests are off because the database entry can't be made, and the browser is offered. With none of them, the page still works through the browser. It also offers "Use the browser instead" when `gh` is ready.
2. **Check.** A list of the ticked profiles, each Ready or Needs your OK, and for the selected one: the personal-data findings with a "fine to share" tick, the two "I checked" ticks, and an optional note for the reviewer. Send is disabled until every profile is Ready. "Nothing is sent until you press Send."
3. **Send.** One progress bar and a line per profile, run one after another. The running profile lists its phases: fork ready, branch made from `dev`, game file added, `game-database.json` entry added, pull request opened. A failure stops that profile, says why, and lets the rest carry on; the Done page lists what failed with a Try again button.
4. **Done.** A pull request link per profile, and Back to the editor.

**Browser route.** The browser can carry only one file, so it sends one profile at a time: the first ticked one. The others stay ticked for next time. A profile too long for the address is copied to the clipboard instead (as the old editor did), with GitHub opened to the empty new-file page. A maintainer rebuilds `game-database.json` when merging.

## What a pull request contains

As `submit.py` does now, so existing reviewers see no change:

- Branch `profile/<id>-<timestamp>` on the sender's fork, from the current `dev` head upstream.
- `data/games/<id>.json`, in the project's canonical format (`editor::format::canonical`).
- `game-database.json` with this game's entry added or replaced, by the repo's own jq (`built_entry`, `splice_entry` in `tools/game-database.jq`), so the build stays in one place.
- Title "Add <name>" or "Update <name>", chosen by whether the file already exists upstream (only a 404 means new).
- A body with the store IDs, the note, the two ticks, and the line about compatibility: a new game goes in unrated (unknown) until someone tries it on a real install.

## The personal-data check

Ported from `submit.privacy_findings`: every string and key in the profile is checked for the sender's home folder, a `/home/...` or `C:\Users\...` path, the sender's user name (3+ characters, whole word), or a run of 9+ digits. A finding shows where, the value (cut to 120 characters) and why. The sender ticks that they've checked. The check runs again in Rust at Send, so the window can't skip it.

## Approaches

1. **Port `submit.py` to Rust, call `gh` as a subprocess** (chosen). Same behaviour as today, nothing new to trust, tests with an injected runner like the cover and update code.
2. A GitHub library (`octocrab`) with its own token. Rejected: it means storing a token and building a sign-in.
3. Shell out to the old Python. Rejected: the Python editor is being retired and the GUI never runs scripts for engine work.
4. One pull request carrying every ticked profile. Rejected by the user; it ties unrelated profiles together and the browser route can't do it.

## Parts

- `src-tauri/src/submit/` (new): `privacy.rs` (findings, tests copied from `tools/profiler/tests`), `gh.rs` (the runner trait, login, fork, branch, contents, pull request; a `Runner` closure passed in so tests never reach GitHub), `pr.rs` (title, body, the jq entry and splice), `mod.rs` (`prepare`, `send_one`, `browser`).
- `commands.rs` wrappers: `submit_prepare` (list, per-profile problems, findings, `gh` user), `submit_send` (one profile, emits a `submit-update` event per phase, like `run-update`), `submit_browser` (returns the URL, and the JSON when too long).
- Svelte: `screens/Submit.svelte` with `SubmitChoose`, `SubmitCheck`, `SubmitSend`, `SubmitDone`; `lib/submit.ts` (steps, what's ready, tick rules, with tests); strings in `lib/strings.ts`. The Editor footer's disabled button becomes a real one.
- Environment: `EAX_PROFILER_UPSTREAM` and `EAX_PROFILER_BASE` keep working (default `tanuki2k/eax-restore-linux`, `dev`), so tests and forks of the project can point elsewhere.

## Constraints

- The window never gets a token or runs `gh` itself; it names a profile id, and Rust reads the saved file. A pull request is made from what's saved on disk, so Save comes first (the page saves, or asks, if a profile has unsaved changes).
- `gh` is run with no stdin unless it has input, a 60 second timeout, and its output cut to 400 characters in errors, as `submit.py` does.
- Needs `jq` for the database entry. With no `jq`, the `gh` route is off (the pull request would lack the database change) and the browser route is offered, with a sentence saying why.
- Player-facing text goes through `player-text`, humanizer and `copy-editor`. Australian spelling.

## Tests

Rust, with fakes for `gh`: a 404 means new and any other error stops; the branch and files are made in order; one profile failing leaves the others sent; no `jq` means no `gh` route; privacy findings match each rule and ignore numeric store IDs. TypeScript: Choose can't tick a draft or a profile with problems; Send stays disabled until every ticked profile is Ready; the browser sends only the first ticked profile.

## Left to the builder

Exact wording and layout beyond the mockups; whether Done keeps a log panel; the retry button's behaviour for a half-made branch (leaving it on the fork is fine).

## Not here

The Python editor is retired in the last piece of milestone 3, after AI buttons. Until then `tools/profiler` keeps its own Submit.

## Changes after the code review

- **The note is checked too.** It goes into the public pull request as typed, so the personal-data check runs over it, in the window as the player types and again in Rust at send.
- **The browser route is checked like a send** (problems and the personal-data tick), in Rust.
- **Existing profiles.** GitHub's new-file page can't update a file the project already has, and its edit page can't be filled in from the address. For a profile the project has (asked of `raw.githubusercontent.com`), the browser route opens the edit page and the player pastes the copied profile over the old text.
- **What "changed" means.** An own copy: the saved file's hash differs from the download's (`baseline.json`). A clone: it differs from a fresh download of the project's files (so Rebuild changes nothing), falling back to the build state if offline. A profile already sent, and not edited since, isn't offered again (`submitted.json`, beside `gui.json`, never in the game files, where a later update would mistake it for the project's own copy).
- **The footer button is always on**; the page says when nothing has changed.
- **Leaving mid-send is blocked** (the sidebar is locked while the Send step runs).
- **A profile the checks can't read** is listed with the reason, not dropped.
