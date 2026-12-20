import { describe, expect, it } from "vitest";
import type { GameCard } from "./api";
import { gamesOnThisPc, TOOLS } from "./tools";

const card = (name: string, status: GameCard["status"], store: string | null = "steam", via: string | null = null): GameCard => ({
  key: `${name}/${store}`,
  favourite_key: null,
  name,
  year: "2000",
  store,
  via,
  rating: "verified",
  status,
  favourite: false,
  art: null,
  icon: null,
  api: null,
  eax_versions: [],
});

describe("gamesOnThisPc", () => {
  it("leaves out games that aren't on this PC and sorts by name", () => {
    const got = gamesOnThisPc([card("Beta", "enabled"), card("Alpha", "ready"), card("Gone", "not_on_pc")]);
    expect(got.map((g) => g.card.name)).toEqual(["Alpha", "Beta"]);
  });
  it("lists a game once for each launcher, by name then launcher", () => {
    const got = gamesOnThisPc([card("Alpha", "enabled", "gog", "Heroic"), card("Beta", "enabled", "steam", "Steam"), card("Alpha", "enabled", "steam", "Steam")]);
    expect(got.map((g) => `${g.card.name}/${g.card.via}`)).toEqual(["Alpha/Heroic", "Alpha/Steam", "Beta/Steam"]);
  });
  it("is empty for an empty library", () => expect(gamesOnThisPc([])).toEqual([]));
});

describe("TOOLS", () => {
  it("has unique ids", () => {
    const ids = TOOLS.map((t) => t.id);
    expect(new Set(ids).size).toBe(ids.length);
  });
  it("opens the update tool as a table of its own", () => {
    expect(TOOLS.find((t) => t.id === "update-builds")?.table).toBe("update_builds");
  });
  it("leaves out the tools that pick a game", () => {
    expect(TOOLS.map((t) => t.id)).toEqual(["sound-log", "vcrun", "eax-unified", "direct-music", "update-builds"]);
  });
});
