# Submit (send profiles to the project) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** From the Editor, send each changed profile to the project as its own pull request (through `gh`) or as a pre-filled GitHub page (browser), on a four-step page: Choose, Check, Send, Done.

**Architecture:** A Rust module `submit/` ports `tools/profiler/submit.py`: privacy check, the pull-request text, and the `gh` calls behind an injected runner so tests never reach GitHub. Thin commands in `commands.rs` expose it; one `submit_send` call sends one profile and emits `submit-update` events per phase, and the window loops over the ticked profiles. The Svelte side is pure logic in `lib/submit.ts` (tested) plus one screen with four step components.

**Tech Stack:** Rust (Tauri 2, `serde_json`, `base64`), the `gh` and `jq` programs, Svelte 5 runes, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-06-gui-submit-design.md`. Mockups: `~/Pictures/scratchpad/submit/1.png` to `5.png`.

## Global Constraints

- One pull request per profile. The branch is `dev` by default and the upstream is `tanuki2k/eax-restore-linux`; `EAX_PROFILER_UPSTREAM` and `EAX_PROFILER_BASE` override them.
- The window never runs `gh`, never sees a token, and names a profile by id only. Rust reads the saved file. The privacy check and validation run again in Rust at send.
- Only `data/games/<id>.json` and `game-database.json` are sent. Drafts are never sent. A profile with validation problems, a `TODO` in `game_config`, or no store ID is never sent.
- `gh` runs with no stdin unless it has input, a 60 second timeout, and error text cut to 400 characters. Only a 404 means "not there yet".
- Every phase streams out as it happens; a profile that fails stops, the others carry on.
- Player-facing text: `player-text` skill, humanizer, then `copy-editor`; Australian spelling; strings live in `gui/src/lib/strings.ts`. No border or accent on one side only of any element (full outline or none).
- Tests first, watched failing. Gates chained with `&&`. Commit with `git commit -- <paths>` after `git add` of new files.
- Gates: `cd gui && npm run check && npm test && npm run build`, then `cd src-tauri && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`.

## Decisions made while planning

- **Which profiles count as changed.** Own copy (no clone): the saved file's hash differs from `baseline.json`, or it has no baseline entry. Clone: its build state is `changed` or `new` (needs `jq`; with no `jq` none are known). Drafts never count. The Choose step lists the changed ones; opening Submit from a profile's page adds that profile even if it isn't changed.
- **The database entry.** An own copy has no `tools/`, so the entry is built with `tools/game-database.jq` fetched from upstream at `BASE` into a temp folder at send time, and `jq -L` pointed at it. That keeps the entry in step with upstream's own filter and removes the clone requirement. `jq` is the only extra program needed.
- **base64.** Add `base64 = "0.23"` (already in `Cargo.lock` as 0.23.1); one non-`--locked` `cargo build` updates the lock, then back to `--locked`.

## Review Focus

Failure modes the spec implies; each has a test named in its task.

1. A rate limit or dropped connection while checking "is this profile already upstream" must stop the send, not resend it as new (Task 3).
2. A profile whose notes hold the sender's home folder or user name can't be sent without the tick, even if the window skips the tick (Task 6).
3. One profile failing (fork refused, branch exists) leaves the others to carry on and the Done page names the failure (Tasks 4, 9).
4. No `jq`, or no `gh`, or not signed in: the page says so and still offers the browser (Tasks 6, 8).
5. A profile with unsaved changes is saved before it is sent, and the saved file is what goes (Task 10).

---

### Task 1: Personal-data check

**Files:**
- Create: `gui/src-tauri/src/submit/mod.rs` (just `pub mod privacy;` for now), `gui/src-tauri/src/submit/privacy.rs`
- Modify: `gui/src-tauri/src/lib.rs` (`mod submit;`)

**Interfaces:**
- Produces: `pub struct Finding { pub where_: String, pub value: String, pub why: String }` (Serialize; the JSON field is named `where`), `pub fn findings(game: &serde_json::Value, home: &str, user: &str) -> Vec<Finding>`.

- [ ] **Step 1: Write the failing tests** in `privacy.rs`, named for each rule from `tools/profiler/submit.py::privacy_findings`: `a_home_folder_is_found`, `a_path_under_slash_home_is_found`, `a_windows_users_path_is_found`, `a_user_name_is_found_as_a_whole_word` (user `ben` in "ben's notes" matches, in "bench" does not), `a_short_user_name_is_ignored` (2 characters), `a_run_of_nine_digits_is_found` (8 is not), `store_ids_that_are_numbers_never_match` (a JSON number, not a string), `keys_are_checked_too` (finding path ends in " (key)"), `a_value_is_cut_to_120_characters`.
- [ ] **Step 2: Run** `cd gui/src-tauri && cargo test --locked privacy` — Expected: FAIL (module empty).
- [ ] **Step 3: Implement** `findings` walking strings and object keys with a JSON-pointer-style path (`/stores/gog/notes`; the root is `(root)`); the home check runs first, then the `/home/` or `X:\Users\` check, then the user name, then the long number, one finding per string at most.
- [ ] **Step 4: Run** the same command — Expected: PASS.
- [ ] **Step 5: Commit** `git add gui/src-tauri/src/submit && git commit -m "Check a profile for what looks like the sender's own details" -- gui/src-tauri/src/submit gui/src-tauri/src/lib.rs`

### Task 2: The pull request's words

**Files:** Create `gui/src-tauri/src/submit/pr.rs`; modify `submit/mod.rs` (`pub mod pr;`).

**Interfaces:**
- Produces: `pub fn store_ids(game: &Value) -> Vec<String>` (`"steam 13200"`), `pub fn title(name: &str, replaced: bool) -> String`, `pub fn body(game: &Value, id: &str, note: &str, checked_install: bool, checked_ids: bool, replaced: bool) -> String`, `pub fn branch(id: &str, stamp: &str) -> String` (`profile/<id>-<stamp>`).

- [ ] **Step 1: Failing tests:** `a_new_profile_is_titled_add` ("Add Quake 4"), `an_existing_one_is_titled_update`, `the_body_lists_store_ids_note_and_ticks` (checks `- [x] Checked on my own install` and `- [ ] Store IDs checked on the store's page`), `a_new_profile_says_it_has_no_rating_yet` (contains "no compatibility rating (unknown)"), `an_updated_one_says_it_keeps_its_rating`, `the_branch_name_has_the_id_and_stamp`. Wording is copied from `submit.py::pr_body`, with "sent from the profile editor" changed to "sent from EAXhumed".
- [ ] **Step 2:** Run `cargo test --locked submit::pr` — Expected: FAIL.
- [ ] **Step 3:** Implement the four functions.
- [ ] **Step 4:** Run — Expected: PASS.
- [ ] **Step 5:** Commit the two files.

### Task 3: The `gh` runner

**Files:** Create `gui/src-tauri/src/submit/gh.rs`; modify `mod.rs`, `Cargo.toml` (`base64 = "0.23"`), `Cargo.lock`.

**Interfaces:**
- Produces:
  - `pub struct Out { pub ok: bool, pub stdout: String, pub stderr: String }`
  - `pub type Run<'a> = &'a dyn Fn(&[&str], Option<&str>) -> Result<Out, String>` (Err means gh couldn't run or timed out)
  - `pub fn real(args: &[&str], stdin: Option<&str>) -> Result<Out, String>` (spawns `gh`, 60 s timeout, no stdin when `None`)
  - `pub fn login(run: Run) -> Option<String>`
  - `pub fn api_json(run: Run, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String>` (error text cut to 400 characters)
  - `pub fn exists_upstream(run: Run, repo: &str, path: &str, base: &str) -> Result<Option<String>, String>` (the file's sha)

- [ ] **Step 1: Failing tests** with a fake `Run` recording calls: `login_is_none_when_gh_fails`, `login_is_the_trimmed_user`, `a_404_means_not_upstream_yet`, `a_rate_limit_is_an_error_not_new` (stderr "HTTP 403 rate limit" → `Err`; this is Review Focus 1), `a_found_file_returns_its_sha`, `an_api_error_is_cut_to_400_characters`, `a_body_goes_in_on_stdin_as_json`.
- [ ] **Step 2:** Run `cargo test --locked submit::gh` — Expected: FAIL.
- [ ] **Step 3:** Implement. `real` uses `Command` with `stdin(Stdio::null())` when there is no input, waits with a 60 s deadline (poll `try_wait`, kill on timeout), error text "GitHub didn't answer in time. Check the connection and try again."
- [ ] **Step 4:** `cd gui/src-tauri && cargo build` once to update the lock, then `cargo test --locked submit::gh` — Expected: PASS.
- [ ] **Step 5:** Commit `submit/`, `Cargo.toml`, `Cargo.lock`.

### Task 4: Sending one profile through `gh`

**Files:** Create `gui/src-tauri/src/submit/send.rs`; modify `mod.rs`.

**Interfaces:**
- Consumes: Tasks 2 and 3.
- Produces:
  - `#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)] #[serde(rename_all = "snake_case")] pub enum Phase { Fork, Branch, File, Database, Pull }`
  - `pub struct Target { pub upstream: String, pub base: String }` and `pub fn target() -> Target` (reads the two environment variables)
  - `pub struct Job<'a> { pub id: &'a str, pub text: &'a str, pub game: &'a Value, pub note: &'a str, pub checked_install: bool, pub checked_ids: bool, pub stamp: &'a str }`
  - `pub fn send(run: Run, jq: &dyn Fn(&Path, &[&str], &str) -> Result<String, String>, pause: &dyn Fn(), on: &mut dyn FnMut(Phase), t: &Target, j: &Job) -> Result<String, String>` returning the pull request's URL.
- Order inside `send`: login (error "The GitHub CLI isn't installed or isn't signed in…" if none), `exists_upstream` for `data/games/<id>.json`, `gh repo fork … --clone=false` (a failure is ignored: the fork may exist), wait for `repos/<login>/<repo>` to exist (8 tries with `pause`), then **Fork** done; **Branch**: `git/ref/heads/<base>` sha, `POST git/refs`; **File**: commit the game file (base64) to the branch; **Database**: fetch `tools/game-database.jq` and `game-database.json` from upstream at `base`, write the filter to a temp folder, run `jq` for `built_entry($id)` then `splice_entry`, commit `game-database.json`; **Pull**: `gh pr create --repo … --base … --head <login>:<branch> --title … --body-file -`, last line of stdout is the URL.

- [ ] **Step 1: Failing tests** with fakes recording every call and the order of phases:
  - `phases_run_in_order_and_the_url_comes_back`
  - `an_existing_profile_is_an_update_and_carries_its_sha` (the contents PUT has `sha` set when the fork already has the file)
  - `a_fork_that_already_exists_is_fine`
  - `the_fork_is_waited_for` (first two `repos/<fork>` calls fail; `pause` was called twice; send still succeeds)
  - `a_fork_that_never_appears_stops_after_eight_tries`
  - `the_database_entry_is_spliced_not_rebuilt` (the `jq` fake receives upstream's database text; the PUT content decodes to what the fake returned)
  - `no_gh_login_stops_before_anything_is_sent`
  - `a_failure_in_one_phase_reports_which_one` (the callback saw `Fork, Branch` and nothing after when the branch POST fails)
- [ ] **Step 2:** Run `cargo test --locked submit::send` — Expected: FAIL.
- [ ] **Step 3:** Implement `send` as the ordered calls above. `on(Phase)` is called when a phase **finishes**; the window shows the next one as running.
- [ ] **Step 4:** Run — Expected: PASS.
- [ ] **Step 5:** Commit.

### Task 5: The browser route

**Files:** Create `gui/src-tauri/src/submit/browser.rs`; modify `mod.rs`.

**Interfaces:**
- Produces: `pub struct Page { pub url: String, pub json: Option<String> }`, `pub fn page(t: &Target, id: &str, text: &str) -> Page`.

- [ ] **Step 1: Failing tests:** `a_short_profile_is_in_the_address` (url contains `/new/dev?filename=data%2Fgames%2Fq4.json&value=` and `json` is `None`), `a_long_profile_gets_the_plain_page_and_its_json` (url has no `value=`, `json` is the text, limit 7000 characters of address), `reserved_characters_are_percent_encoded` (space, newline, `&`, `#`, `"`, non-ASCII `é` as UTF-8 bytes).
- [ ] **Step 2:** Run `cargo test --locked submit::browser` — Expected: FAIL.
- [ ] **Step 3:** Implement with a small percent-encoder (unreserved characters `A-Za-z0-9-_.~` stay).
- [ ] **Step 4:** Run — Expected: PASS.
- [ ] **Step 5:** Commit.

### Task 6: What the Choose and Check steps need

**Files:** Modify `submit/mod.rs`; create `gui/src-tauri/src/submit/prepare.rs`.

**Interfaces:**
- Consumes: `editor::store::{load, list}`, `editor::files::Home`, `editor::build::states`, `editor::validate::errors`, `store::schema`, Task 1.
- Produces:
  - `pub struct Needs { pub gh: bool, pub login: Option<String>, pub jq: bool, pub upstream: String, pub base: String }`
  - `pub fn needs(run: Run, jq_on_path: bool, t: &Target) -> Needs`
  - `pub fn changed(home: &Home) -> Vec<String>` (ids in `games`)
  - `pub struct Check { pub id: String, pub name: String, pub errors: Vec<String>, pub findings: Vec<Finding>, pub replaces: bool }` and `pub fn check(home: &Home, id: &str, user_home: &str, user: &str) -> Result<Check, String>`; errors include schema problems, "A setting still has a TODO title or reason. Write them before sending." and "Add at least one store with its ID, so the profile can be matched to a game."

- [ ] **Step 1: Failing tests** over a temp home with a few `data/games` files:
  - `changed_is_every_file_whose_hash_differs_from_its_baseline`
  - `a_file_with_no_baseline_entry_is_changed`
  - `drafts_are_never_changed`
  - `a_clone_with_no_jq_has_no_changed_profiles`
  - `a_todo_in_a_setting_is_an_error`
  - `a_profile_with_no_store_id_is_an_error`
  - `a_clean_profile_has_no_errors`
  - `a_home_folder_in_the_notes_is_a_finding` (Review Focus 2)
  - `needs_says_which_of_gh_login_and_jq_are_missing`
- [ ] **Step 2:** Run `cargo test --locked submit::prepare` — Expected: FAIL.
- [ ] **Step 3:** Implement. `check` reads the saved file with `store::load`, validates with the editor's schema, and calls `privacy::findings`.
- [ ] **Step 4:** Run — Expected: PASS.
- [ ] **Step 5:** Commit.

### Task 7: Commands and events

**Files:** Modify `gui/src-tauri/src/commands.rs`, `lib.rs`, `submit/mod.rs`.

**Interfaces:**
- Produces commands (all `async` and run in `spawn_blocking`, since they call `gh`):
  - `submit_needs() -> Needs`
  - `submit_changed() -> Vec<String>`
  - `submit_check(id: String) -> Check`
  - `submit_send(id, note, checked_install, checked_ids, ok_private) -> String` (the pull request URL; emits `submit-update` `{ id, phase, state }` with `state` = `"done"` after each phase; Err text is what the window shows)
  - `submit_browser(id) -> Page` and `open_url(url)` (opens with `xdg-open` through `folder::open_target`; only `https://github.com/` addresses are allowed)
- `submit_send` re-runs `check` and refuses with the Check's first error, or with "These look like they came from your computer. Tick that you've checked them." when findings exist and `ok_private` is false. One send at a time: a static mutex, "Another profile is still being sent. Wait for it to finish."

- [ ] **Step 1: Failing tests** in `submit/mod.rs` for the logic these wrap: `a_send_with_a_finding_and_no_tick_is_refused`, `a_send_with_a_schema_problem_is_refused`, `a_second_send_while_one_runs_is_refused`, `open_url_only_takes_github_addresses` (a `file://` and an `http://github.com.evil` are refused).
- [ ] **Step 2:** Run `cargo test --locked submit` — Expected: FAIL.
- [ ] **Step 3:** Implement `submit::run(...)` (the testable body, taking `Run`, the jq function and a phase callback) and the command wrappers; register in `lib.rs`.
- [ ] **Step 4:** Run the full Rust gate — Expected: PASS.
- [ ] **Step 5:** Commit.

### Task 8: Front-end logic

**Files:** Create `gui/src/lib/submit.ts`, `gui/src/lib/submit.test.ts`; modify `gui/src/lib/api.ts`.

**Interfaces:**
- Produces in `api.ts`: `submitNeeds`, `submitChanged`, `submitCheck(id)`, `submitSend(id, opts)`, `submitBrowser(id)`, `openUrl(url)`, `onSubmitUpdate(cb)`; types `SubmitNeeds`, `SubmitCheck`, `SubmitFinding`.
- Produces in `submit.ts`: `STEPS = ["Choose","Check","Send","Done"]` (strings from `strings.ts`), `canTick(c: SubmitCheck): boolean` (no errors), `ready(c, state): boolean` (every finding acknowledged and both "checked" ticks answered; the ticks may stay unticked, they only fill the body), `canSend(items): boolean` (at least one ticked and every ticked one ready), `route(needs): "gh" | "browser"` (gh only with gh, login and jq), `needsNotes(needs): {ok: string[]; missing: string[]}`, `browserPick(ticked: string[]): string | null` (the first), `summary(results): { sent: n; failed: n }`.

- [ ] **Step 1: Failing tests:** `a_profile_with_errors_cannot_be_ticked`, `a_finding_must_be_acknowledged_before_ready`, `send_needs_at_least_one_tick`, `send_waits_for_every_ticked_profile`, `route_is_browser_without_gh`, `route_is_browser_without_login`, `route_is_browser_without_jq`, `route_is_gh_with_all_three`, `needs_notes_names_each_missing_thing`, `the_browser_takes_the_first_ticked_profile`, `the_summary_counts_sent_and_failed`.
- [ ] **Step 2:** Run `cd gui && npm test -- submit` — Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `npm test` and `npm run check` — Expected: PASS, 0 errors.
- [ ] **Step 5:** Commit.

### Task 9: The Submit page

**Files:** Create `gui/src/screens/Submit.svelte`, `gui/src/components/submit/SubmitChoose.svelte`, `SubmitCheck.svelte`, `SubmitSend.svelte`, `SubmitDone.svelte`; modify `gui/src/lib/strings.ts` (a `submitText` group, replacing `editorText.submitSoon`).

**Interfaces:**
- Consumes: Task 8, `ui/Stepper.svelte`, `ui/Card`, `ui/Row`, `ui/Button`, `ui/PageHeader`, `GameCard` cover for thumbnails (or `Cover`).
- Produces: `<Submit {first} onclose={() => void} />` where `first?: string` is a profile to add to the ticks; step state lives in `Submit.svelte` (`step`, `ticked`, per-profile `acks`, `note`, results).

Behaviour from the spec and mockups: Choose lists changed profiles (ticked by default) with the "Before you send" panel from `needsNotes`, plus "Use the browser instead" when `route` is `gh`; Check shows the profile list and, for the selected one, the findings box, the two ticks, and the note; Send runs the ticked profiles one after another with `submitSend`, showing each phase as `onSubmitUpdate` events arrive (the running profile lists its five phases, the next one is the running one); a failure marks that profile failed with its message and carries on; Done lists pull request links or failures with Try again for the failed ones. The browser route sends `browserPick` only, then shows "GitHub is ready" with Open GitHub and, for a long profile, Copy the profile (`json` from `submitBrowser`). Selected rows use a full outline and fill, never a one-sided border.

- [ ] **Step 1:** Write the strings in `submitText` (every line a player reads, including the missing-dependency lines from the spec) and run `player-text`, humanizer, then `copy-editor` on them; keep the spec's fixed wording.
- [ ] **Step 2:** Build the four step components and `Submit.svelte` from the mockups; check with `npm run check`.
- [ ] **Step 3:** Add a test in `submit.test.ts` for `Submit`'s pure step transitions if any were put in `submit.ts` (`next(step, state)`, `back(step)`): `choose_to_check_needs_a_tick`, `check_to_send_needs_every_profile_ready`, `cancel_is_not_offered_once_sending_starts`. Run it failing first, then implement.
- [ ] **Step 4:** Run `cd gui && npm run check && npm test && npm run build` — Expected: PASS.
- [ ] **Step 5:** Commit all new files and `strings.ts`.

### Task 10: Wire it into the Editor

**Files:** Modify `gui/src/App.svelte`, `gui/src/screens/EditorHome.svelte`, `gui/src/screens/EditorGame.svelte`, `gui/src/lib/editorList.svelte.ts`.

- [ ] **Step 1: Failing test** in `editorHome.test.ts` or `submit.test.ts`: `the_footer_button_is_on_when_a_profile_has_changed` (a helper `canSubmit(changedIds: string[]): boolean`).
- [ ] **Step 2:** Run `npm test` — Expected: FAIL.
- [ ] **Step 3:** `ed` gains `changedIds`, loaded with `submitChanged()` when the list loads and after a save. `EditorHome`'s footer button becomes enabled with `canSubmit`, and opens the page (`App` view `submit`, with `first` unset). `EditorGame` gets a **Submit** button beside Save that saves first when `guard.dirty` (`editorSave`, and stops if the save returns errors) and opens the page with `first` set to that profile. `App.svelte` shows `Submit` in place of the editor page while submitting, and Cancel and Done return to the Editor front page.
- [ ] **Step 4:** Run the full frontend and Rust gates — Expected: PASS.
- [ ] **Step 5:** Commit.

### Task 11: Docs, hand check and review

**Files:** Modify `docs/gui.md` (add Submit to "What it does now", trim "What it can't do yet"), `.claude/context/gui.md` (Submit module and the `submit-update` event; remove Submit from "Not built yet"; keep AI and Manage installs).

- [ ] **Step 1:** Update both docs; run the `player-text` skill and `copy-editor` on the `docs/gui.md` lines.
- [ ] **Step 2: By hand** in `cargo tauri dev` with `EAX_PROFILER_UPSTREAM` pointed at a throwaway fork of the project (never the real upstream): Choose shows the changed profiles; a home folder in a note blocks Send until ticked; send two profiles and check each pull request on the fork; remove `gh` from the path and see the missing-dependency lines and the browser route; remove `jq` and see the same; cancel at each step.
- [ ] **Step 3:** Run the full gates, then a whole-branch review of the Submit commits (`/code-review`), and fix what it finds.
- [ ] **Step 4:** Commit. Do not push: the push is the last step of milestone 3.
