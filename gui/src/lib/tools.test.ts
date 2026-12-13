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
});

describe("gamesOnThisPc", () => {
  it("leaves out games that aren't on this PC and sorts by name", () => {
    const got = gamesOnThisPc([card("Beta", "enabled"), card("Alpha", "ready"), card("Gone", "not_on_pc")]);
    expect(got.map((g) => g.label)).toEqual(["Alpha", "Beta"]);
  });
  it("adds the launcher when the same game is listed twice", () => {
    const got = gamesOnThisPc([card("Alpha", "enabled", "steam", "Steam"), card("Alpha", "enabled", "gog", "Heroic"), card("Beta", "enabled")]);
    expect(got.map((g) => g.label)).toEqual(["Alpha (Steam)", "Alpha (Heroic)", "Beta"]);
  });
  it("tells a Heroic copy from a Lutris one", () => {
    const got = gamesOnThisPc([card("Alpha", "enabled", "gog", "Lutris"), card("Alpha", "enabled", "gog", "Heroic")]);
    expect(got.map((g) => g.label)).toEqual(["Alpha (Lutris)", "Alpha (Heroic)"]);
  });
  it("names the launcher when one runs the game", () => {
    const got = gamesOnThisPc([card("Alpha", "enabled", null, "Lutris"), card("Alpha", "enabled", "steam", "Steam")]);
    expect(got.map((g) => g.label)).toEqual(["Alpha (Lutris)", "Alpha (Steam)"]);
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
