import { describe, expect, it } from "vitest";
import type { GameCard } from "./api";
import { formatSize } from "./format";
import { prefixText } from "./strings";
import { gamesOnThisPc } from "./tools";

const card = (name: string, status: string) => ({ key: name, name, status, store: "steam", via: null }) as unknown as GameCard;

describe("deleting a prefix", () => {
  it("offers every game on this PC, installed or not", () => {
    const found = gamesOnThisPc([card("B", "enabled"), card("A", "installed"), card("C", "not_on_pc")]);
    expect(found.map((g) => g.label)).toEqual(["A", "B"]);
  });

  it("gives a name ending in s a bare apostrophe", () => {
    expect(prefixText.title("Psychonauts")).toBe("Delete Psychonauts' Wine prefix?");
    expect(prefixText.done("Quake 4")).toBe("Deleted Quake 4's prefix.");
  });

  it("says how big the folder is", () => {
    expect(formatSize(1_240_000_000)).toBe("1.2 GB");
    expect(formatSize(340_400_000)).toBe("340 MB");
    expect(formatSize(12)).toBe("1 MB");
  });
});
