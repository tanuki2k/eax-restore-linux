import { describe, expect, it } from "vitest";
import { diffLines, filterRows, slugify, type EditorRow } from "./editor";

const row = (id: string, name: string, folder: "games" | "drafts" = "games"): EditorRow => ({
  id,
  folder,
  name,
  compatibility: "unknown",
  steam: null,
  gog: null,
  has_config: false,
  settings: 0,
  unverified: 0,
});

const rows = [row("quake-4", "Quake 4"), row("deus-ex", "Deus Ex"), row("wip", "Work in progress", "drafts")];

describe("filterRows", () => {
  it("matches the name and the id, ignoring case", () => {
    expect(filterRows(rows, "QUAKE", "all").map((r) => r.id)).toEqual(["quake-4"]);
    expect(filterRows(rows, "deus-ex", "all").map((r) => r.id)).toEqual(["deus-ex"]);
    expect(filterRows(rows, "  ", "all")).toHaveLength(3);
  });

  it("keeps only the chosen folder", () => {
    expect(filterRows(rows, "", "drafts").map((r) => r.id)).toEqual(["wip"]);
    expect(filterRows(rows, "", "games").map((r) => r.id)).toEqual(["quake-4", "deus-ex"]);
  });
});

describe("diffLines", () => {
  it("marks headers, context, removed and added lines, and drops the marker", () => {
    const diff = "--- a.json (on disk)\n+++ a.json (new)\n@@ -1,2 +1,2 @@\n keep\n-old\n+new\n";
    expect(diffLines(diff)).toEqual([
      { kind: "head", text: "--- a.json (on disk)" },
      { kind: "head", text: "+++ a.json (new)" },
      { kind: "head", text: "@@ -1,2 +1,2 @@" },
      { kind: "ctx", text: "keep" },
      { kind: "del", text: "old" },
      { kind: "add", text: "new" },
    ]);
  });

  it("is empty for no diff", () => {
    expect(diffLines("")).toEqual([]);
  });
});

describe("slugify", () => {
  it("makes a file name from a game's name", () => {
    expect(slugify("Quake 4")).toBe("quake-4");
    expect(slugify("  Deus Ex: Invisible War! ")).toBe("deus-ex-invisible-war");
    expect(slugify("Tom Clancy's Splinter Cell")).toBe("tom-clancy-s-splinter-cell");
    expect(slugify("???")).toBe("");
  });
});
