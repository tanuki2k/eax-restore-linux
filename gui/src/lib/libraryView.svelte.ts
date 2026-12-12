import type { SortKey, View } from "./filter";

/** What the Library page was showing, kept so it's the same when you come back from a game. */
export type LibraryView = {
  view: View;
  query: string;
  sort: SortKey;
  descending: boolean;
  layout: "grid" | "list";
  rating: string;
  store: string;
  launcher: string;
};

let saved: LibraryView | null = $state(null);

export function libraryView(view: View): LibraryView {
  saved ??= { view, query: "", sort: "name", descending: false, layout: "grid", rating: "", store: "", launcher: "" };
  return saved;
}

/** Moves a page that's already open to a new starting view, as when the setting changes. */
export function restartView(view: View) {
  if (saved) saved.view = view;
}

/** The last list the Library loaded, shown at once next time while a fresh one loads behind it. */
export const listed = $state({ games: null as import("./api").GameCard[] | null });
