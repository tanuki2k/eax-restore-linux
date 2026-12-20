import { describe, expect, it } from "vitest";
import type { GameCard } from "./api";
import { applyFilters, clickSort, sortGames, viewFromPref } from "./filter";

const g = (o: Partial<GameCard>): GameCard => ({
  key: o.name ?? "x",
  favourite_key: null,
  name: "x",
  year: "",
  store: null,
  via: null,
  rating: "unknown",
  status: "ready",
  favourite: false,
  art: null,
  icon: null,
  api: null,
  eax_versions: [],
  ...o,
});

const none = { view: "all" as const, query: "", ratings: [], stores: [], launchers: [] };

describe("views", () => {
  const games = [
    g({ name: "a", status: "enabled" }),
    g({ name: "b", status: "ready" }),
    g({ name: "c", status: "cant_install" }),
    g({ name: "d", status: "not_on_pc" }),
    g({ name: "e", status: "not_on_pc", favourite: true }),
  ];
  const names = (v: "all" | "mine" | "patched" | "favourites") =>
    applyFilters(games, { ...none, view: v }).map((x) => x.name);

  it("all shows everything", () => expect(names("all")).toEqual(["a", "b", "c", "d", "e"]));
  it("my library is everything on this PC", () => expect(names("mine")).toEqual(["a", "b", "c"]));
  it("patched is the enabled ones", () => expect(names("patched")).toEqual(["a"]));
  it("favourites is the starred ones", () => expect(names("favourites")).toEqual(["e"]));
});

describe("search", () => {
  const games = [g({ name: "Deus Ex" }), g({ name: "Thief II: The Metal Age" })];
  const find = (query: string) => applyFilters(games, { ...none, query }).map((x) => x.name);

  it("matches words in any order and ignores case", () => {
    expect(find("ex DEUS")).toEqual(["Deus Ex"]);
    expect(find("metal thief")).toEqual(["Thief II: The Metal Age"]);
  });
  it("needs every word", () => expect(find("deus thief")).toEqual([]));
  it("treats blank as no search", () => expect(find("   ")).toHaveLength(2));
});

describe("rating and store groups", () => {
  const games = [
    g({ name: "a", rating: "verified", store: "steam" }),
    g({ name: "b", rating: "playable", store: "gog" }),
    g({ name: "c", rating: "verified", store: "gog" }),
    g({ name: "d", rating: "unknown", store: null }),
  ];
  const pick = (ratings: GameCard["rating"][], stores: string[]) =>
    applyFilters(games, { ...none, ratings, stores }).map((x) => x.name);

  it("is OR within a group", () => expect(pick(["verified", "playable"], [])).toEqual(["a", "b", "c"]));
  it("is AND across groups", () => expect(pick(["verified"], ["gog"])).toEqual(["c"]));
  it("treats an empty group as no filter", () => expect(pick([], [])).toHaveLength(4));
});

describe("sorting", () => {
  it("orders ratings: verified, playable, unsupported, unknown", () => {
    const games = [
      g({ name: "u", rating: "unknown" }),
      g({ name: "s", rating: "unsupported" }),
      g({ name: "p", rating: "playable" }),
      g({ name: "v", rating: "verified" }),
    ];
    expect(sortGames(games, "rating", false).map((x) => x.name)).toEqual(["v", "p", "s", "u"]);
    expect(sortGames(games, "rating", true).map((x) => x.name)).toEqual(["u", "s", "p", "v"]);
  });

  it("keeps the input order for ties", () => {
    const games = [g({ name: "b", rating: "verified" }), g({ name: "a", rating: "verified" })];
    expect(sortGames(games, "rating", false).map((x) => x.name)).toEqual(["b", "a"]);
  });

  it("sorts names without regard to case", () => {
    const games = [g({ name: "banana" }), g({ name: "Apple" }), g({ name: "cherry" })];
    expect(sortGames(games, "name", false).map((x) => x.name)).toEqual(["Apple", "banana", "cherry"]);
  });

  it("does not change the list it was given", () => {
    const games = [g({ name: "b" }), g({ name: "a" })];
    sortGames(games, "name", false);
    expect(games.map((x) => x.name)).toEqual(["b", "a"]);
  });
});

describe("the saved start view", () => {
  it("maps each saved value to the window's view", () => {
    expect(viewFromPref("all")).toBe("all");
    expect(viewFromPref("my-library")).toBe("mine");
    expect(viewFromPref("patched")).toBe("patched");
    expect(viewFromPref("favorites")).toBe("favourites");
  });
  it("accepts the names older versions saved", () => {
    expect(viewFromPref("on-this-pc")).toBe("mine");
    expect(viewFromPref("installed")).toBe("patched");
  });
  it("falls back to all games for anything else", () => {
    expect(viewFromPref(undefined)).toBe("all");
    expect(viewFromPref("nonsense")).toBe("all");
    expect(viewFromPref(3)).toBe("all");
  });
});

describe("clicking a column header", () => {
  it("sorts by that column, ascending", () => {
    expect(clickSort({ key: "name", descending: false }, "year")).toEqual({ key: "year", descending: false });
  });
  it("flips the order when the column is already the sort", () => {
    expect(clickSort({ key: "year", descending: false }, "year")).toEqual({ key: "year", descending: true });
    expect(clickSort({ key: "year", descending: true }, "year")).toEqual({ key: "year", descending: false });
  });
  it("sorts by store, with games that have no store last", () => {
    const list = [g({ name: "b", store: null }), g({ name: "c", store: "steam" }), g({ name: "a", store: "gog" })];
    expect(sortGames(list, "store", false).map((x) => x.name)).toEqual(["a", "c", "b"]);
  });
});

describe("sorting by API", () => {
  it("orders by name of the API, with games that have none last", () => {
    const list = [g({ name: "c" }), g({ name: "b", api: "openal" }), g({ name: "a", api: "directsound3d" })];
    expect(sortGames(list, "api", false).map((g) => g.name)).toEqual(["a", "b", "c"]);
  });
});

describe("launcher group", () => {
  const games = [
    g({ name: "a", store: "steam", via: "Steam" }),
    g({ name: "b", store: "gog", via: "Heroic" }),
    g({ name: "c", store: "gog", via: "Lutris" }),
    g({ name: "d", store: null, via: "Bottles" }),
    g({ name: "e", store: null }),
  ];
  const pick = (launchers: string[]) => applyFilters(games, { ...none, launchers }).map((x) => x.name);

  it("groups a Heroic copy under Heroic", () => expect(pick(["Heroic"])).toEqual(["b"]));
  it("groups a Steam copy under Steam", () => expect(pick(["Steam"])).toEqual(["a"]));
  it("groups a Wine launcher's copy under its launcher", () => expect(pick(["Lutris", "Bottles"])).toEqual(["c", "d"]));
  it("leaves a copy no launcher runs out once one is chosen", () => expect(pick(["Heroic", "Steam"])).not.toContain("e"));
  it("shows everything with none chosen", () => expect(pick([])).toHaveLength(5));
});

describe("origin filter", () => {
  const games = [g({ name: "a", store: "steam" }), g({ name: "b" }), g({ name: "c", manual: true })];
  const names = (stores: string[]) => applyFilters(games, { ...none, stores }).map((x) => x.name);
  it("separates retail from manually added games", () => {
    expect(names(["non_store"])).toEqual(["b"]);
    expect(names(["manual"])).toEqual(["c"]);
    expect(names(["steam"])).toEqual(["a"]);
  });
});
