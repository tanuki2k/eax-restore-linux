# EAX Restore desktop app: UI and UX handover

State as of 26 December 2026, branch `dev`. `PARITY.md` compares screens with the old web app. This file says how
the interface got here, what worked, what didn't, and how to work on it. Commit hashes are in brackets.

## Where things stand

- The app is `gui-native/` (Slint), on `gui-backend/` and `core/`. It is called **EAX Restore** (it was EAXhumed)
  and its icon is a brass speaker (`8bd6e33`).
- The old Tauri and Svelte app in `gui/` has been removed. `git show f5b7d2d:gui/<path>` shows any of its files;
  comments and `PARITY.md` that name a `.svelte` or `.ts` file mean that commit's copy.
- The nightly publishes the native app under the same file names the web app used.
- No stable GUI release has been made. `.github/release-notes/gui-v1.0.0.md` was written for the web app.

## How the interface got here

1. **Web app, 6 to 21 December.** Tauri and Svelte: Library, game page, install flow, Tools, Settings, Profile
   editor, Submit, themes. A shared component set replaced hand-written markup partway through (`bc70e4f` onwards).
2. **WebKitGTK trouble.** Cover grids flickered on hover, ran slowly and looked different between PCs.
3. **Native spike, 22 December.** It ran smoothly on an AMD desktop and an Intel and Nvidia laptop, so the app
   moved to Slint (`c81a1e6`). Slint is used under its royalty-free licence, so its attribution must stay in Settings.
4. **Port, 22 to 25 December.** Library, game page, install and uninstall, Tools, Settings, Profile editor, Submit.
5. **26 December.** A Library preview for the Profile editor, designed for this app, and cover picker changes.

## The game page

`ui/profile.slint` is the page in the Library's pop-up: header and tabs stay put, the content under them scrolls.
Installing is steps in the same pop-up (`ui/wizard.slint`, `src/wizard_flow.rs`). On a game with EAX restored the
settings tabs have switches and an "Apply changes" button; leaving the page or starting "Change setup" drops what
wasn't applied. The editor's preview panel still draws the older layout.

The pop-up is 1024x768, smaller only when the window is. Two panels are built but hidden: "Your install"
(`show-install` in `profile.slint`, with its two tests ignored) and the speaker diagram beside the first step
(`show-rail` in `wizard.slint`). With them off, several width rules can't be reached at this pop-up size (Review's
four columns, the wide rail). When shown, "Your install" goes under the content when that fits and to the right
when it wouldn't (`bottom`, decided from a hidden copy and a few fixed allowances, so check it after changing any
card's height). The delisted line is the header badge's tip, and the test backend doesn't run the hover callback
that shows it.

## One copy at a time

`src/single.rs`: the first copy owns a session-bus name, and a later one passes it the launcher's activation token
and exits, so the open window can come forward. While any copy is open, `cargo run` raises that one instead of
starting the new build. `on_upd_restart` gives the name up before it starts the new version. A start with no token
(a terminal) may only flash in the taskbar on Wayland.

## The Profile editor's side panel

The newest work, and the part that changed direction most.

The panel sits beside the form and shows the Library page's main column (cover card, status card, known issue, tabs), built
from the unsaved profile, or the file as JSON. An eye and a braces button switch between them. In the preview you
pick a store and a state ("EAX restored" is the default). "Change cover" is on the artwork. No install rail.

`src/preview.rs` runs the unsaved profile through the Library's own functions and makes up only
the facts about this PC, so status wording can't drift from the real page (`561dd22`).

| Tried | What happened | Now |
|---|---|---|
| Panel replaces the form below 1180px, with its own show setting | Resizing swapped which side filled the window | Always beside the form, one setting (`9011b79`) |
| State on its own row, left | Unbalanced against Preview and JSON | On the right, under the store buttons |
| "Preview" and "JSON" as words | Changed on request | Icons with hover tips |
| 440px minimum width | Too wide to sit beside the form everywhere | 40% of the page, 360 to 720px |
| "Change cover" button on the General tab | Moved on request | Pill on the artwork, styled like the grid's status pill (`87ecd27`) |
| Form and JSON switch, JSON editable | Removed on request | JSON is read-only, in the panel |

To fit a 360px panel, form tabs and preview tabs wrap, the cover card's chips and "(restorable)"
drop to their own lines, the Game settings list stacks above its details, and boxes beside a button shrink.

The trade-off: a profile can no longer be hand-edited in the app, and the JSON can't be selected or copied.

## Cover picker

| Version | Feedback | Change |
|---|---|---|
| A click saved the cover | Covers shouldn't apply by themselves | A click selects (brass outline, tint, tick), **Apply** saves (`eeb74e3`) |
| Tiles pulsing 55 to 90% of a panel shade, 2.4s | So faint it looked stalled | Much stronger pulse, spinner and "Looking for covers…" |
| Strong pulse, 1.2s | Too extreme | Halved |
| Halved, as a left to right wave | Still too bright; wanted a gentle wave over sand | 3.2s, 5 to 15%, second row 0.14 of a cycle behind (`b774179`) |
| Dialog shrank for an error | Window shouldn't resize | Messages sit in the grid's space |

"Use the automatic cover" still applies at once.

## Lessons from earlier work

### Things that failed

- **Coloured text drawn over an editable box** drifted out of line (`5540029`, fix tried in `3731e55`, removed in
  `591bb8c`). Colour came back only once the JSON was read-only and could be drawn as rows (`561dd22`).
- **Loading flashes.** A game page that opened empty and filled in, and a loading line that showed for a few
  milliseconds, both read as faults. Read what is cheap before opening (`91df465`), prepare on hover (`1daa606`,
  `9ec0f7f`), and show "loading" only after a full second (`f109bb5`).
- **Content that moves.** Messages above the install rail pushed its rows (`894f2d7`). A segmented control grew when
  the selected label went bold (`c8a1fa6`). Keep sizes fixed and put messages where nothing shifts.
- **A rail that varied by game** was replaced by one that always lists all 13 rows, greyed where unused (`69479d0`).
- **Fading covers in** as they arrived was removed (`6b00403`).
- **Popups for tooltips** took the pointer and scrolling. There is now one overlay for every tip (`79c6bf7`).
- **Web card hover effects** cost 49ms a frame and flashed covers blank (`e465d66`, `3e44660`, `c75000a`, `6dbc31e`).
- **A library speed-up** was reverted over dark pixels at hovered card corners (`d501c59`). The cause was never
  found. Don't change card painting for speed without measuring in the running app.

### Slint traps

- A `TouchArea` declared last sits on top and takes every click; the star stopped working this way (`95b3bb1`).
- Replacing list rows rebuilds the field being typed in, which loses focus and text (`8ae77b2`). Hide, don't rebuild.
- A layout can't depend on its own width (binding loop). Work the flag out in the parent and pass it in.
- A `TextField` beside a button needs `min-width: 0` or the button is pushed out.
- An element removed by `if` shrinks its dialog. Use `visible: false` or keep the space.
- Theme panel shades are too close together for an animation to show. Use a faded text colour.
- Slint draws the family name "monospace" in the sans face. The real family comes from `fc-match`.
- `FlexboxLayout` wraps tabs and chips; `HorizontalLayout` forces its full width on the parent.

## Design preferences the owner has stated

- Fix only the element complained about. Suggest neighbouring changes, don't make them.
- Never a border or accent bar on one side only. Use a full outline and fill.
- Picking a cover only selects it until Apply, and a dialog shouldn't resize when its content changes.
- Motion should be calm.
- Keyboard access matters: controls take Tab focus and answer Space and Enter.
- Install log lines are short and terminal-like. Everything else is full sentences.
- Australian spelling. New player-facing text goes through the `player-text` skill and `copy-editor`.
- Players are steered to add games to a launcher first. "Add a game" lists launcher games only (`250a522`).

## Checking a change

```bash
cd gui-native
cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked
```

- `EAX_NATIVE_SHOT=<screen>:<section>` opens a screen, `EAX_NATIVE_SNAP=out.png` saves the window after two seconds.
- Those can't open a profile, hover or click. For that, add a temporary timer in `main()` that calls the callbacks
  or `window().dispatch_event(...)`, then remove it before committing.
- Point `XDG_CONFIG_HOME` and `XDG_DATA_HOME` at a scratch folder so real settings aren't touched.
- Test the editor with the **Spacewar** profile: every field and three stores. It found clipping that other games
  didn't. Try widths of 960, 1100 (the narrowest form, since the full sidebar returns), 1280 and 1600.
- A shared component (`TabBar`, `Hero`, `Segmented`) needs its Library page checked as well.
- A still screenshot can't judge motion. Open the app.

## Open items

- No workflow builds a stable release, and `gui-v1.0.0.md` still describes the web app.
- Install and uninstall have run on a real game. `PARITY.md` lists what hasn't.
- Nobody has listened to a game installed from the native app.
- The Library's "Change cover" pill has no icon or brass edge, unlike the preview's.
- Not checked by hand: the preview pill by keyboard, and saving a real cover with Apply.
- No screen reader testing.
- `core` has an intermittent test, `a_running_installs_set_aside_is_left_alone` (1 failure in 15 runs).
