import { describe, expect, it } from "vitest";
import { profileCard, profileStores } from "./editorCard";

const steam = { name: "Alpha", released: "2001-05", stores: { steam: { id: 10 } }, eax: { api: "directsound3d", versions: ["2.0", "3.0"] }, compatibility: "verified" };
const by = (c: ReturnType<typeof profileCard>, id: string) => c.facts.find((f) => f.id === id);

describe("profileCard", () => {
  it("reads a Steam game the way the Library's card does", () => {
    const c = profileCard(steam, "alpha", false);
    expect(c).toMatchObject({ name: "Alpha", rating: "verified", via: "Steam", chips: [] });
    expect(c.facts.map((f) => f.id)).toEqual(["compat", "released", "id", "eax", "audio", "restore"]);
    expect(by(c, "id")?.value).toBe("10");
    expect(by(c, "eax")?.value).toBe("2.0, 3.0");
    expect(by(c, "restore")?.value).toBe("DSOAL + OpenAL Soft");
  });

  it("previews the first store, or the one picked", () => {
    const both = { name: "B", stores: { steam: { id: 10, compatibility: "verified" }, gog: { id: 99, compatibility: "playable", store_details: "GOG note" } }, eax: {} };
    expect(profileStores(both)).toEqual(["steam", "gog"]);
    expect(profileCard(both, "b", false)).toMatchObject({ store: "steam", via: "Steam", rating: "verified" });
    const gog = profileCard(both, "b", false, "gog");
    expect(gog).toMatchObject({ store: "gog", via: "GOG", rating: "playable" });
    expect(gog.about.storeDetails).toBe("GOG note");
    expect(by(gog, "id")?.value).toBe("99");
    expect(profileCard({ name: "G", stores: { gog: {} } }, "g", false, "steam").store).toBe("gog");
  });

  it("takes a GOG-only game's store, id and own audio api", () => {
    const c = profileCard({ name: "G", stores: { gog: { id: 99, api: "openal" } }, eax: { api: "directsound3d" } }, "g", false);
    expect(c.via).toBe("GOG");
    expect(by(c, "id")?.value).toBe("99");
    expect(by(c, "restore")?.value).toBe("OpenAL Soft");
  });

  it("has no store badge or ID for a retail-only profile, and falls back to the file name", () => {
    const c = profileCard({ eax: { api: "directsound3d" } }, "ds9", false);
    expect(c).toMatchObject({ name: "ds9", via: null, rating: "unknown" });
    expect(by(c, "id")).toBeUndefined();
  });

  it("offers nothing to restore for an unsupported or built-in game", () => {
    const off = profileCard({ ...steam, compatibility: "unsupported" }, "a", false);
    expect(by(off, "restore")).toBeUndefined();
    expect(by(off, "eax")?.note).toBe("not in this build");
    const built = profileCard({ ...steam, eax: { ...steam.eax, built_in: true } }, "a", false);
    expect(by(built, "restore")).toBeUndefined();
    expect(by(built, "eax")?.note).toBe("already built in");
  });

  it("notes a store with a way back to EAX", () => {
    const c = profileCard({ ...steam, stores: { steam: { id: 10, beta_branch: "eax" } } }, "a", false);
    expect(by(c, "eax")?.note).toBe("restorable");
  });

  it("rates by the store when the game has no rating of its own", () => {
    const own = { name: "A", stores: { steam: { id: 1, compatibility: "playable" } } };
    expect(profileCard(own, "a", false).rating).toBe("playable");
    const split = { name: "A", stores: { steam: { id: 1, compatibility: "playable" }, gog: { id: 2, compatibility: "verified" } } };
    expect(profileCard({ ...split, stores: { gog: split.stores.gog } }, "a", false).rating).toBe("verified");
    expect(profileCard({ name: "A", stores: { ...split.stores, steam: { id: 1 } } }, "a", false).rating).toBe("unknown");
  });

  it("marks a draft and a delisted store, and copes with an empty new profile", () => {
    expect(profileCard({ ...steam, stores: { steam: { id: 10, delisted: true } } }, "a", true).chips).toEqual(["Draft", "Delisted"]);
    const blank = profileCard({}, "new-game", false);
    expect(blank.name).toBe("new-game");
    expect(blank.facts.map((f) => f.id)).toEqual(["compat", "eax", "restore"]);
  });

  it("carries the overview text for the shown store, and the store's own problem over the game's", () => {
    const c = profileCard(
      { name: "A", description: "D", notes: "N", patches: [{ title: "Game", url: "https://example.org/g" }], stores: { gog: { id: 1, delisted: true, store_details: "S", patches: [{ title: "P", description: "Does it.", url: "https://example.org/p" }, { title: "half typed", url: "" }], problem: "Own." } }, eax: { api: "openal", problem: "Game's.", fix: "Steps." } },
      "a",
      false,
    );
    expect(c.about).toEqual({ description: "D", storeDetails: "S", delisted: "Delisted from GOG, but existing owners keep access.", patches: [{ title: "P", description: "Does it.", url: "https://example.org/p" }], notes: "N" });
    expect(c.issue).toEqual({ problem: "Own.", fix: "Steps." });
    expect(profileCard({ eax: { problem: "Game's." } }, "a", false).issue.problem).toBe("Game's.");
  });

  it("lists a non-store copy's official patches first, and lets an empty list hide the game's", () => {
    const game = {
      name: "A",
      patches: [{ title: "Game", url: "https://example.org/g" }],
      stores: {
        steam: { id: 1, patches: [] },
        non_store: { official_patches: [{ title: "Patch 1.1", version: "1.1.1.0", url: "https://example.org/o" }] },
      },
    };
    expect(profileStores(game)).toEqual(["steam", "non_store"]);
    expect(profileCard(game, "a", false, "steam").about.patches).toEqual([]);
    expect(profileCard(game, "a", false, "non_store").about.patches).toEqual([
      { title: "Patch 1.1", description: "", url: "https://example.org/o", version: "1.1.1.0", official: true },
      { title: "Game", description: "", url: "https://example.org/g" },
    ]);
  });
});
