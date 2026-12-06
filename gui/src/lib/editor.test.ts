import { describe, expect, it } from "vitest";
import { buildTag, diffLines, filterRows, groupByRating, isGameObject, slugify, unsavedEdits, type EditorRow } from "./editor";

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
  build: null,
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

describe("buildTag", () => {
  const with_ = (state: string, fields: string[] = []) => ({ ...row("a", "A"), build: { state, fields } }) as EditorRow;

  it("tags a game that differs from, or is missing in, the built database", () => {
    expect(buildTag(with_("changed", ["name", "notes"]))).toEqual({ kind: "changed", fields: ["name", "notes"] });
    expect(buildTag(with_("new"))).toEqual({ kind: "new", fields: [] });
  });

  it("says nothing for a current game, a draft, or when there are no build tools", () => {
    expect(buildTag(with_("current"))).toBeNull();
    expect(buildTag(with_("draft"))).toBeNull();
    expect(buildTag(row("a", "A"))).toBeNull();
  });
});

describe("unsavedEdits", () => {
  it("is false for the same text, or the same JSON laid out differently", () => {
    expect(unsavedEdits('{"a": 1}', '{"a": 1}')).toBe(false);
    expect(unsavedEdits('{ "a":   1 }', '{\n  "a": 1\n}')).toBe(false);
  });

  it("is true when the content changed or isn't JSON any more", () => {
    expect(unsavedEdits('{"a": 2}', '{"a": 1}')).toBe(true);
    expect(unsavedEdits('{"a": ', '{"a": 1}')).toBe(true);
  });

  it("is false when nothing was ever loaded, so a profile that didn't open isn't 'changed'", () => {
    expect(unsavedEdits("{}", "")).toBe(false);
  });

  it("ignores the order of keys, which the file's layout decides", () => {
    expect(unsavedEdits('{"b": 1, "a": {"y": 1, "x": 2}}', '{"a": {"x": 2, "y": 1}, "b": 1}')).toBe(false);
  });
});

describe("isGameObject", () => {
  it("accepts only a JSON object", () => {
    expect(isGameObject({ name: "x" })).toBe(true);
    for (const v of [null, [], "x", 3, true]) expect(isGameObject(v)).toBe(false);
  });
});

describe("groupByRating", () => {
  const r = (id: string, compatibility: string, folder: "games" | "drafts" = "games") => ({ ...row(id, id, folder), compatibility });

  it("orders groups verified, playable, unknown, unsupported and drops empty ones", () => {
    const g = groupByRating([r("a", "unsupported"), r("b", "verified"), r("c", "unknown")]);
    expect(g.map((x) => x.group)).toEqual(["verified", "unknown", "unsupported"]);
  });

  it("keeps input order inside a group", () => {
    const g = groupByRating([r("b", "verified"), r("a", "verified")]);
    expect(g[0].rows.map((x) => x.id)).toEqual(["b", "a"]);
  });

  it("puts every draft in a last draft group, whatever its rating", () => {
    const g = groupByRating([r("d", "verified", "drafts"), r("a", "verified")]);
    expect(g.map((x) => x.group)).toEqual(["verified", "draft"]);
    expect(g[1].rows.map((x) => x.id)).toEqual(["d"]);
  });

  it("puts an unfamiliar rating after the known ones, before drafts", () => {
    const g = groupByRating([r("d", "x", "drafts"), r("a", "odd"), r("b", "verified")]);
    expect(g.map((x) => x.group)).toEqual(["verified", "odd", "draft"]);
  });
});
