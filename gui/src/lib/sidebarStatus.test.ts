import { describe, expect, it } from "vitest";
import { sidebarStatus } from "./sidebarStatus";

describe("sidebarStatus", () => {
  it("gives four rows in order", () => {
    const rows = sidebarStatus({ dsoal: null, openal: null, games: [] });
    expect(rows.map((r) => r.label)).toEqual(["DSOAL", "OpenAL Soft", "Steam", "Heroic"]);
  });
  it("says Latest when no build is pinned", () => {
    expect(sidebarStatus({ dsoal: null, openal: null, games: [] })[0].value).toBe("Latest");
    expect(sidebarStatus({ dsoal: "r699", openal: null, games: [] })[0].value).toBe("r699");
    expect(sidebarStatus({ dsoal: null, openal: null, games: [] })[1].value).toBe("Latest");
    expect(sidebarStatus({ dsoal: null, openal: "1.24.3", games: [] })[1].value).toBe("1.24.3");
  });
  it("counts games per launcher", () => {
    // As the scan marks them: Heroic's are the GOG copies no other launcher runs.
    const games = [{ store: "steam", via: null }, { store: "steam", via: null }, { store: "gog", via: null }];
    const rows = sidebarStatus({ dsoal: null, openal: null, games });
    expect(rows[2].value).toBe("2 games");
    expect(rows[3].value).toBe("1 game");
  });
  it("leaves another launcher's games out of both counts", () => {
    const games = [{ store: "gog", via: "Lutris" }, { store: "steam", via: "Bottles" }];
    const rows = sidebarStatus({ dsoal: null, openal: null, games });
    expect([rows[2].value, rows[3].value]).toEqual(["No games found", "No games found"]);
  });
  it("ends with this app's build when it's known", () => {
    expect(sidebarStatus({ build: "1850", dsoal: null, openal: null, games: [] })[4]).toEqual({ label: "Build", value: "1850" });
  });
  it("says No games found when a launcher has no games", () => {
    expect(sidebarStatus({ dsoal: null, openal: null, games: [] })[2].value).toBe("No games found");
  });
});
