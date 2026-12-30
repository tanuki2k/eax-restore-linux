# Profile, install and uninstall redesign (gui-native): plan and checklist

## Context
The approved mock-up redesigns the game profile and turns install into steps. It was refined over a long session. This checklist records every final decision so none is lost when building it. Each box is ticked only after it has been seen working in the app.

## Phase 0: keep the source of truth
- [x] The mock-up and this checklist are kept in `gui-native/design/`; tick the boxes here. `template.html` is the source and `build.py` turns it into `spacewar-setup.html` using this PC's cover cache.
- [ ] Add to the working mock-up and get the user's OK before building: the profile **Apply** button (Phase 3), and the Sound logging card on a first install with its Review card (check it fits without scrolling), and a mock-up control for the Developer switch. Also fix the speaker diagram changing size with the description's line count.
- [x] Read `.claude/context/gui.md` and `gui-native/HANDOVER.md`.

## Files
- `gui-native/ui/game.slint` (`Hero`, `GamePage`, `Rail`, `Stepper`, `ReviewPage`, `RunPage`, `UninstallPage`, `AboutCard`, `SettingList`, `StatusBox`), `ui/app.slint` (pop-up, `g-view`)
- `gui-native/src/main.rs`, `game_page.rs` (`rail_rows`, `tab_list`, `setting_items`, `audio_extras`), `status_box.rs`, `run_page.rs`, `uninstall_flow.rs`
- `gui-backend/src/review.rs` (grouped review data, game folder and prefix), `install.rs` (`set_tick`, `close_install`)
- Shared callers: `ui/preview.slint` (profile editor preview) uses `Hero`, `AboutCard`, `TabBar`, so it takes the new look. The Tools page (`mg-view`) uses `RunPage` and `UninstallPage`, so it stays as it is (new look only when `popup`).

## Phase 1: prototype the risky layout
- [x] Prototype passed: an invisible full-width copy measures the content, so the choice can't feed back into itself. No binding loop; in tests, advance the mock clock before reading sizes.
- [ ] "Your install" sits at the bottom and moves to the right only when the page would scroll. Decide from heights that don't depend on the chosen placement, or Slint reports a binding loop. If it can't be done cleanly, show the user before substituting a fixed width rule.

## Phase 2: install steps
**Built 2026-12-30, not yet seen in the running app** (boxes stay unticked until it is): the steps, Restore EAX with the speaker diagram, facts and sound log, Game settings and Optional cards, Review cards, the run stepper and the Developer switch.
**Done 2026-12-30:** **What it edits** as a window; the **Install and done** screen (full-height card, a line kept for each detail, What changed folded, Open log folder, no side log in the pop-up).
Still to do: no-scroll checks at each size with real game data; keyboard focus on Edit and the step names; a test of the Review cards against real engine output; a look at every screen.
Flow
- [ ] Steps: Restore EAX, Game settings, Optional, Review, Install. Numbers follow the visible steps.
- [ ] Game settings and Optional are hidden when the game has none.
- [ ] A first install with neither skips Review; the button reads **Install**. `review_install` still runs (it parks the jobs), and Review is shown if it returns a caution or an error.
- [ ] Every other forward button reads **Next**.
- [ ] Change setup: Next is grey until something changes; step names are clickable; Review is kept.
- [ ] Back and Cancel work. Cancel throws the choices away (`close_install`, then reopen), so they can't be picked up by the profile's Apply.

Restore EAX
- [ ] Cards: Audio engine, Runtimes | Speakers, Compatibility tweaks, DLL override. One-line hint under each row (core's hints). No row name that just repeats the card's heading (Speakers, DLL override, Sound logging); keep it for screen readers.
- [ ] **Sound logging** card under Runtimes, hint "For bug reports." beside one Off/Basic/Full dropdown. It replaces today's switch and Basic/Full buttons; a game without levels (`sound_log_levels`) offers Off/On.
- [ ] **Developer switch:** the card shows only when a new "Sound logging" switch under Settings → Developer is on (off by default). Add it beside `Prefs::unverified_settings` (`gui.json`), in `ui/settings.slint`; an open game page picks up the change.
- [ ] Hiding the card changes nothing on disk: a log already on stays on, survives Change setup, and uninstall still removes it.
- [ ] With the switch on, it appears on a first install and in Change setup, whenever `SetupDto.sound_log` is set (the game has a launcher to hold the log), as today. No engine change: `Panel::review_install` already adds `Job::SoundLog` after the install. The Tools page's sound log is unchanged.
- [ ] On a first install the log starts Off. Basic and Full are offered only when DSOAL is the chosen engine (`sound_log_has_levels`), otherwise Off/On.
- [ ] The first-install Review shows a Sound logging card when it's on, including for games that would otherwise have nothing extra. A first install that skips Review still runs the log job.
- [ ] While the card shows, this screen's card and row padding tighten so nothing scrolls at 1340×800 and larger.
- [ ] Changing only the log enables Next, and applies as its own job (`Job::SoundLog`) with no reinstall or file copying.
- [ ] Right side: speaker diagram card, then a facts card (name, Delisted chip, Compatibility, Released, Store and launcher on one row, ID, EAX, Audio, Restore with).
- [ ] Speaker diagram: all nine setups; card stays one size; text at the bottom so the graphic gets the room; the head is the same size in every setup, with ears (cups for headphones); fine rings visible; description matches the chosen setup.
- [ ] The diagram is the same size for every setup, however long its name or description: reserve the text block's height for the longest one at the current width (as `Row`'s `hint-longest` does), so only the text changes. Check all nine setups at each width. **The mock-up has this bug now.**

Game settings and Optional
- [ ] One card per setting: title, Verified/Unverified and limit tags, reason, **What it edits** (a window, so cards don't change size), switch.
- [ ] Game settings says which speakers they match, with **Change speakers**; the others are collapsed under "N settings are for other speakers".
- [ ] A new install starts game settings on and optional ones off. Unverified ones show only with the Developer switch.

Review
- [ ] Cards in order: Audio engine, Runtimes, Speakers (with diagram), Compatibility, DLL override, Game settings, Optional, Where it goes (first install), Reinstall and Sound logging (Change setup). Each has **Edit**.
- [ ] No row name that repeats the card's heading: DLL override, Sound logging ("Off → On, Basic") and Reinstall ("With the choices above") show the value only.
- [ ] The Sound logging card appears when the log is turned on (first install, value only, such as "On") or changed (Change setup).
- [ ] Carries the same details as today's Review. Change setup shows only what changes ("old → new"), a Reinstall card when needed, or "There's nothing to change".
- [ ] No bar across the bottom; columns line up at the bottom.

Install and done
- [ ] Full-height card: progress bar, "Don't close the app", steps with detail under each heading, aligned with the heading text and not the icon. A detail line is reserved so rows don't move.
- [ ] Steam close question and countdown still work.
- [ ] Done: "What to do next", "What changed" collapsed, **Open log folder** (only here, as a button), **OK**, and the warning when Steam's launch options were left alone.

## Phase 3: profile
Header
- [ ] Header and tabs stay pinned; only the content below scrolls.
- [ ] Poster as the app has it: launcher badge, rating badge, favourite star, Change cover, wide backdrop, never under 180px.
- [ ] Name, Delisted chip; Compatibility, Released, ID, EAX, Audio, Restore with.
- [ ] **Restore EAX / Change setup** and **Uninstall** are always present (greyed when not usable).
- [ ] In one column the buttons move under the details and the poster grows, unless that alone causes scrolling.

Tabs
- [ ] Overview, Game settings, Optional, Patches, then Sources, Checks, Files. Empty ones are hidden; the Restore EAX tab is gone.

Overview, in order
- [ ] Status card: coloured by condition, icon in a circle, fixed height, "Details" or "Show steps" window for long text, Check again, checks-passed link. The Update builds button stays here.
- [ ] Known issue, or "Why there's no EAX", directly under it, with real database text only.
- [ ] Description, then Store details and Notes side by side, each its own card. A profile with only a description uses the full width.
- [ ] Your install: "What Restore EAX will use", greyed "–" where not applicable, hidden for unsupported games, no buttons or info text.

Other tabs
- [ ] Game settings and Optional: the same cards, "N of M on", including OpenAL Soft settings, EAX Unified and DirectMusic (`audio_extras`).
- [ ] Switches on an installed game queue the change. An **Apply** button (live when `SetupDto.changed`) applies at once and shows the run screen (`review_apply` then `g_run_start`, like `on_g_update_builds`). A caution from the engine shows Review first. Leaving the page discards queued changes.
- [ ] Patches: one card each, **official and community** under their own headings.
- [ ] Sources: one card each. Checks and Files keep what they have, including Delete prefix and its note.

States the mock-up doesn't show
- [ ] Setup loading, setup error, gate messages, `open-error`, `rail-message`, Review's "nothing" and error states each have a home.

## Phase 4: uninstall
**Built 2026-12-30, not yet seen in the running app:** the pop-up's review screen (`UninstallReview` in `ui/wizard.slint`). The Tools page keeps `UninstallPage`. Not done: an uninstall's run screen still lists only the steps announced so far, as `pending` is filled for installs only.
- [ ] Two steps, Review then Uninstall, in the install design.
- [ ] Files removed, per folder; Choices as switches; "Stays in the prefix"; real data from `uninstall_dto`.
- [ ] Back, Cancel, Uninstall; progress and "Uninstalled" screens match install.

## Phase 5: breakpoints
Components get the pop-up's size, not the window's. Pass `dlg.height` in as well as `dlg.width`.

| Mock-up (window) | In Slint | Effect below it |
|---|---|---|
| 800 tall | `dlg.height < 768px` | compact spacing |
| 1200 wide | `dlg.width < 1104px` | compact profile, two-column install list, wider right column |
| 1280 wide | `dlg.width < 1177px` | Review in three columns |
| 1272 wide | `dlg.width < 1170px` | Restore EAX in one column (two at the default window size) |

- [ ] Nothing scrolls, is cut off or spills at 960×600 and either side of each row, except: Restore EAX under 1272 wide and the profile at 600 tall (both accepted).

## Don't bring back
Relabelling Next to "Apply" in the steps; info text under Restore EAX; a bar behind the step buttons; a speaker card on the profile; a permanent log link; community patches on Overview; a "Copies" card.

## Out of scope
One card per game with copy switching (on hold); roll-back steps for Playable games; the wording in `data/games/half-life.json`; the mock-up's control bar, invented status texts and example file lists.

## Verification
- [ ] Each phase leaves the app working.
- [ ] Unit tests: visible steps, skipping Review, Next and Apply enabling, Cancel discarding, the Apply run, a log-only change (no reinstall, its own Review card), and the Developer switch off (no card, an existing log left on). Update tests in `main.rs` that set `g_view` by number.
- [ ] `cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked` in `gui-backend/` and `gui-native/` (and `core/` if touched).
- [ ] New strings: `player-text`, humanizer, then `copy-editor`. Mock-up wording is not approved text.
- [ ] Walk Spacewar, System Shock 2, Half-Life, Deep Space Nine and MDK2, new and installed, and every status: ready, catch, skipped, check first, unfinished, never run, Linux version, roll back, not ready, installed, unsupported, not on PC, error, checking.
- [ ] Ask before any off-screen GUI run. Compare screens with the pinned mock-up.
- [ ] Update `gui.md`, `HANDOVER.md`, `PARITY.md` and any affected page in `docs/`.
- [ ] Final pass: every box above ticked, or listed to the user with the reason.
