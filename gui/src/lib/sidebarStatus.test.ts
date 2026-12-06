import { describe, expect, it } from "vitest";
import { sidebarStatus } from "./sidebarStatus";

describe("sidebarStatus", () => {
  it("gives three rows in order", () => {
    const rows = sidebarStatus({ openal: null, games: [] });
    expect(rows.map((r) => r.label)).toEqual(["OpenAL Soft", "Steam", "Heroic"]);
  });
  it("says Latest when no build is pinned", () => {
    expect(sidebarStatus({ openal: null, games: [] })[0].value).toBe("Latest");
    expect(sidebarStatus({ openal: "1.24.3", games: [] })[0].value).toBe("1.24.3");
  });
  it("counts games per launcher", () => {
    const games = [{ store: "steam", via: null }, { store: "steam", via: null }, { store: "gog", via: "heroic" }];
    const rows = sidebarStatus({ openal: null, games });
    expect(rows[1].value).toBe("2 games");
    expect(rows[2].value).toBe("1 game");
  });
  it("says No games found when a launcher has no games", () => {
    expect(sidebarStatus({ openal: null, games: [] })[1].value).toBe("No games found");
  });
});
