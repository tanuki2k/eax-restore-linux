# Editor front page: design

## Why

The Editor lists profiles in the sidebar as a long, narrow, text-only list. The Library
already shows games as covers in a grid or a list with search and filters. The user wants
the Editor to work the same way, and to stop using the sidebar for the profile list.

## Goals

- Opening Editor shows a front page of every profile as a grid of cover cards or a list,
  with search, a rating filter and the grid/list switch, like the Library.
- Opening a profile shows its form with a Back button, as a game's page does in the
  Library.
- The sidebar goes back to plain navigation plus the Library/Editor switch.
- Search, filters, layout and the last view are kept when moving between screens.

## Non-goals

- No per-profile "has problems" or "unsaved" badge on the front page. Those are known only
  for the profile that is open (validating all of them would be slow).
- No drag to reorder, no bulk edit, no change to how profiles are edited or saved.

## Decisions (made by the user)

- The sidebar list is replaced, not kept alongside.
- Cards use the Library's cover cards.

## Design

**Front page (`EditorHome.svelte`).** `PageHeader` titled "Editor". Its right side matches the
Library's exactly: the search box, then one button in the slot where the Library has Scan again,
here Add game as a + icon button (label "Add game" for the tooltip and screen readers), the same size and style as the Library's Refresh icon. Under it a sticky bar like the Library's: rating chips with counts (All, Verified,
Playable, Unknown, Unsupported, Other, Draft), the Store and Sort dropdowns, and the grid/list
switch. There is no Rating dropdown, because the chips already filter by rating. Rebuild database
and Submit changes (disabled until built) move to a bar pinned to the bottom of the page, beside
the branch and "N profiles changed since the last build". The kept state lives in
`libraryView.svelte.ts` under its own key (`editor`), so search, filters and layout survive
leaving and returning. `ed.query` becomes that key's `query`.

**Cards.** The Library's `GameCard` takes a small variant for the editor: cover, name,
rating, and in place of the install badge a row of tags from data the row already has:
Draft, "Changed" or "Not built" (the existing `build` field), and "N unverified" when
`unverified > 0`. List mode gets the same tags as columns. Clicking a card opens that
profile. The star is not shown.

**Covers.** A profile has Steam and GOG ids (`EditorRow.steam`, `.gog`). The Rust side adds
`art: Option<String>`: the cover already kept by `covers.rs` for those ids (`covers::cached`),
never a download from this page. Drafts have no ids, so they show the plain gradient cover.
The Library's cover fetch already covers listed games; the front page only reads the files.

**Opening a profile.** `App.svelte` already holds `editing: {folder, id} | null`. The Editor
screen shows `EditorHome` when it is null and `EditorGame` when set. `EditorGame` gets a
"← Editor" Back button in its header, guarded by the existing leave-with-unsaved confirm.

**The footer.** "N unsaved · N problems" and the branch name leave the sidebar. On the front
page the branch sits in the bottom bar; in a profile the unsaved and problems counts
sit in `EditorGame`'s header beside Save. `EditorFooter.svelte` and `EditorList.svelte` are
deleted, and `Sidebar`'s `editorPane`/`footer` snippets go.

**Add game.** After creating a profile, the app opens it, as it does now.

## Constraints

- Svelte 5 runes; reuse `GameCard`, `Cover`, `Chip`, `PageHeader` and the Library's CSS
  rather than copying them.
- The Library's behaviour and its tests don't change.
- Player text through `player-text` and the copy-editor; Australian spelling.
- Gates: `cd gui && npm run check && npm test && npm run build`; Rust fmt, clippy and tests.

## Risks and checks

- `GameCard` is shared, so the variant must not change the Library's cards (a test).
- A profile whose game has no ids and no cover must still render a card.
- Leaving a profile with unsaved changes still asks first, from Back, from the Library
  switch and from a nav click.

## Left to the builder

The exact tag wording, the chip order, and whether the card variant is a prop on `GameCard`
or a small wrapper.
