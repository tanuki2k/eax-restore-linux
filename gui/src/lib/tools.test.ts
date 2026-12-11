import { describe, expect, it } from "vitest";
import type { GameCard } from "./api";
import { installedGames, KNOWN_ROWS, TOOLS } from "./tools";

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

describe("installedGames", () => {
  it("keeps only games that have the fix, sorted by name", () => {
    const got = installedGames([
      card("Zed", "enabled"),
      card("Alpha", "ready"),
      card("Beta", "enabled"),
      card("Gone", "not_on_pc"),
    ]);
    expect(got.map((g) => g.card.name)).toEqual(["Beta", "Zed"]);
  });

  it("names the store only when the same game is listed twice", () => {
    const got = installedGames([card("Alpha", "enabled", "steam"), card("Alpha", "enabled", "gog"), card("Beta", "enabled")]);
    expect(got.map((g) => g.label)).toEqual(["Alpha (Steam)", "Alpha (GOG)", "Beta"]);
  });

  it("says which launcher runs a copy when there is no store", () => {
    const got = installedGames([card("Alpha", "enabled", null, "Lutris"), card("Alpha", "enabled", "steam")]);
    expect(got.map((g) => g.label).sort()).toEqual(["Alpha (Lutris)", "Alpha (Steam)"]);
  });

  it("is empty for an empty library", () => expect(installedGames([])).toEqual([]));
});

describe("TOOLS", () => {
  it("has unique ids, and every row is one the setup page has", () => {
    const ids = TOOLS.map((t) => t.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const t of TOOLS) expect(KNOWN_ROWS).toContain(t.row);
  });
  it("opens the update tool as a table of its own", () => {
    expect(TOOLS.find((t) => t.id === "update-builds")?.table).toBe("update_builds");
  });
  it("covers the script's tools", () => {
    expect(TOOLS.map((t) => t.row)).toEqual(
      expect.arrayContaining(["game_settings", "speakers", "sound_log", "vcrun", "eax_unified", "direct_music", "update_builds"]),
    );
  });
});
