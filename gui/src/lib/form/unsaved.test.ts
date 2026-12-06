import { describe, expect, it } from "vitest";
import { anyUnsaved, isUnsaved, revertAt } from "./unsaved";

describe("isUnsaved", () => {
  it("is false for equal values, even when one has empties the other leaves out", () => {
    const saved = { name: "A", eax: { api: "openal" } };
    const game = { name: "A", description: "", sources: [], eax: { api: "openal", problem: "" } };
    expect(isUnsaved(game, saved, [])).toBe(false);
    expect(isUnsaved(game, saved, ["eax"])).toBe(false);
  });

  it("is true for a new key and for a removed one", () => {
    expect(isUnsaved({ name: "A", notes: "x" }, { name: "A" }, ["notes"])).toBe(true);
    expect(isUnsaved({ name: "A" }, { name: "A", notes: "x" }, ["notes"])).toBe(true);
    expect(isUnsaved({ name: "B" }, { name: "A" }, ["name"])).toBe(true);
    expect(isUnsaved({ name: "A" }, { name: "A" }, ["name"])).toBe(false);
  });
});

describe("anyUnsaved", () => {
  it("compares the pruned games", () => {
    expect(anyUnsaved({ name: "A", notes: "" }, { name: "A" })).toBe(false);
    expect(anyUnsaved({ name: "A", notes: "n" }, { name: "A" })).toBe(true);
  });
});

describe("revertAt", () => {
  it("puts a saved value back", () => {
    const game: Record<string, unknown> = { name: "Changed" };
    revertAt(game, { name: "Saved" }, ["name"]);
    expect(game.name).toBe("Saved");
  });

  it("removes a key that wasn't saved", () => {
    const game: Record<string, unknown> = { name: "A", notes: "new" };
    revertAt(game, { name: "A" }, ["notes"]);
    expect(game).toEqual({ name: "A" });
  });

  it("removes an added array item, and restores a changed one", () => {
    const game = { game_config: { audio_settings: [{ title: "Edited" }, { title: "Added" }] } };
    const saved = { game_config: { audio_settings: [{ title: "Orig" }] } };
    revertAt(game, saved, ["game_config", "audio_settings", 1]);
    revertAt(game, saved, ["game_config", "audio_settings", 0]);
    expect(game).toEqual(saved);
  });

  it("gives back a copy, so later edits don't change the saved game", () => {
    const saved = { eax: { api: "openal" } };
    const game: Record<string, unknown> = { eax: { api: "x" } };
    revertAt(game, saved, ["eax"]);
    (game.eax as Record<string, string>).api = "changed";
    expect(saved.eax.api).toBe("openal");
  });

  it("reverts the whole game with an empty path", () => {
    const game: Record<string, unknown> = { name: "B", notes: "x" };
    revertAt(game, { name: "A" }, []);
    expect(game).toEqual({ name: "A" });
  });
});

describe("key order", () => {
  it("doesn't count as a change", () => {
    expect(anyUnsaved({ name: "A", notes: "n", eax: { api: "x", fix: "f" } }, { eax: { fix: "f", api: "x" }, notes: "n", name: "A" })).toBe(false);
    expect(isUnsaved({ eax: { b: 1, a: 2 } }, { eax: { a: 2, b: 1 } }, ["eax"])).toBe(false);
  });
});
