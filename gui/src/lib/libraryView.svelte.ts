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
};

// One per entry point: Library and Installed open the same page on different views.
const saved: Record<string, LibraryView> = $state({});

export function libraryView(key: string, view: View): LibraryView {
  saved[key] ??= { view, query: "", sort: "name", descending: false, layout: "grid", rating: "", store: "" };
  return saved[key];
}

/** Moves a page that's already open to a new starting view, as when the setting changes. */
export function restartView(key: string, view: View) {
  if (saved[key]) saved[key].view = view;
}

/** The last list the Library loaded, shown at once next time while a fresh one loads behind it. */
export const listed = $state({ games: null as import("./api").GameCard[] | null });
