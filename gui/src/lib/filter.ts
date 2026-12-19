import type { GameCard, Rating } from "./api";
import { search } from "./search";

export type View = "all" | "mine" | "patched" | "favourites";
/** The Library's starting view from the saved "view" setting. */
export function viewFromPref(saved: unknown): View {
  switch (saved) {
    case "my-library":
    case "on-this-pc":
      return "mine";
    case "patched":
    case "installed":
      return "patched";
    case "favorites":
      return "favourites";
    default:
      return "all";
  }
}

export type SortKey = "name" | "rating" | "year" | "status" | "store" | "api";

export interface Filters {
  view: View;
  query: string;
  ratings: Rating[];
  stores: string[];
  launchers: string[];
}

// Best rating first.
const ratingRank: Record<Rating, number> = { verified: 0, playable: 1, unsupported: 2, unknown: 3 };
const statusRank = { enabled: 0, ready: 1, cant_install: 2, not_on_pc: 3 } as const;

export function applyFilters(games: GameCard[], f: Filters): GameCard[] {
  const shown = games.filter((g) => {
    if (f.view === "mine" && g.status === "not_on_pc") return false;
    if (f.view === "patched" && g.status !== "enabled") return false;
    if (f.view === "favourites" && !g.favourite) return false;
    if (f.ratings.length && !f.ratings.includes(g.rating)) return false;
    // A copy with no store is a non-store copy unless it was added by hand.
    if (f.stores.length && !f.stores.includes(g.manual ? "manual" : (g.store ?? "non_store"))) return false;
    if (f.launchers.length) {
      if (!(g.via && f.launchers.includes(g.via))) return false;
    }
    return true;
  });
  return search(shown, f.query, (g) => g.name);
}

export function sortGames(games: GameCard[], key: SortKey, descending: boolean): GameCard[] {
  const cmp = (a: GameCard, b: GameCard): number => {
    switch (key) {
      case "rating":
        return ratingRank[a.rating] - ratingRank[b.rating];
      case "status":
        return statusRank[a.status] - statusRank[b.status];
      case "year":
        return a.year.localeCompare(b.year);
      case "store":
        // A game with no store goes last when ascending.
        return (a.store ?? "\uffff").localeCompare(b.store ?? "\uffff");
      case "api":
        return (a.api ?? "\uffff").localeCompare(b.api ?? "\uffff");
      default:
        return a.name.localeCompare(b.name, undefined, { sensitivity: "base" });
    }
  };
  // Array.prototype.sort is stable, so ties keep the order they came in.
  return [...games].sort((a, b) => (descending ? -cmp(a, b) : cmp(a, b)));
}

/** What clicking a column header does: sort by that column, or reverse the order if it already is the sort. */
export function clickSort(now: { key: SortKey; descending: boolean }, clicked: SortKey): { key: SortKey; descending: boolean } {
  return now.key === clicked ? { key: clicked, descending: !now.descending } : { key: clicked, descending: false };
}
