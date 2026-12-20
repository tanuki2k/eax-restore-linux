import { describe, expect, it } from "vitest";
import { editorChips, editorTags, filterEditorRows, sortEditorRows, type EditorRow, clickEditorSort, unprofiled } from "./editor";

const row = (id: string, name: string, over: Partial<EditorRow> = {}): EditorRow => ({
  id,
  folder: "games",
  name,
  compatibility: "unknown",
  steam: null,
  gog: null,
  has_config: false,
  settings: 0,
  unverified: 0,
  badges: { audio: { total: 0, unverified: 0 }, optional: { total: 0, unverified: 0 }, patches: 0, rollback: false, finds: 0 },
  year: "",
  api: "",
  created: null,
  edited: null,
  build: null,
  ...over,
});

const rows = [
  row("quake-4", "Quake 4", { compatibility: "verified", steam: 1 }),
  row("deus-ex", "Deus Ex", { compatibility: "playable", gog: 2 }),
  row("alpha", "Alpha Centauri", { compatibility: "verified", steam: 3, gog: 4 }),
  row("odd", "Odd one", { compatibility: "mystery" }),
  row("wip", "Work in progress", { folder: "drafts" }),
];

describe("editorChips", () => {
  it("counts every group, with All first and Draft only when there are drafts", () => {
    const chips = editorChips(rows);
    expect(chips.map((c) => c.id)).toEqual(["all", "verified", "playable", "unknown", "unsupported", "draft"]);
    expect(chips.map((c) => c.count)).toEqual([5, 2, 1, 1, 0, 1]);
    expect(editorChips(rows.slice(0, 4)).map((c) => c.id)).not.toContain("draft");
  });
});

describe("filterEditorRows", () => {
  const f = (over: Partial<Parameters<typeof filterEditorRows>[1]>) =>
    filterEditorRows(rows, { group: "all", query: "", store: "", ...over }).map((r) => r.id);
  it("filters by rating group, with unrecognised ratings counted as unknown", () => {
    expect(f({ group: "verified" })).toEqual(["quake-4", "alpha"]);
    expect(f({ group: "unknown" })).toEqual(["odd"]);
    expect(f({ group: "draft" })).toEqual(["wip"]);
  });
  it("filters by store and by every word of the query", () => {
    expect(f({ store: "gog" })).toEqual(["deus-ex", "alpha"]);
    expect(f({ store: "steam" })).toEqual(["quake-4", "alpha"]);
    expect(f({ query: "alpha cent" })).toEqual(["alpha"]);
    expect(f({ query: "zzz" })).toEqual([]);
  });
});

describe("sortEditorRows", () => {
  it("sorts by name, and by rating with drafts last and ties by name", () => {
    expect(sortEditorRows(rows, "name").map((r) => r.id)).toEqual(["alpha", "deus-ex", "odd", "quake-4", "wip"]);
    expect(sortEditorRows(rows, "rating").map((r) => r.id)).toEqual(["alpha", "quake-4", "deus-ex", "odd", "wip"]);
  });
});

describe("editorTags", () => {
  it("gives a clean profile no tags", () => {
    expect(editorTags(rows[0])).toEqual([]);
  });
  it("tags drafts, changed and not-built files, and unverified settings", () => {
    expect(editorTags(rows[4])).toEqual([{ kind: "draft", text: "Draft" }]);
    expect(editorTags(row("a", "A", { build: { state: "changed", fields: ["name"] } }))).toEqual([
      { kind: "changed", text: "Changed" },
    ]);
    expect(editorTags(row("a", "A", { build: { state: "new", fields: [] }, unverified: 2 }))).toEqual([
      { kind: "notbuilt", text: "Not built" },
      { kind: "unverified", text: "2 unverified settings" },
    ]);
  });
});

describe("sorting by a column", () => {
  const list = [
    row("a", "A", { settings: 2, edited: 100, year: "2003" }),
    row("b", "B", { settings: 0, edited: null, year: "" }),
    row("c", "C", { settings: 7, edited: 300, year: "1999" }),
  ];
  const ids = (key: Parameters<typeof sortEditorRows>[1], descending: boolean) => sortEditorRows(list, key, descending).map((r) => r.id);

  it("keeps profiles with nothing to sort by at the end, either way round", () => {
    expect(ids("edited", false)).toEqual(["a", "c", "b"]);
    expect(ids("edited", true)).toEqual(["c", "a", "b"]);
    expect(ids("year", false)).toEqual(["c", "a", "b"]);
    expect(ids("settings", true)).toEqual(["c", "a", "b"]);
  });

  it("starts dates and counts with the newest or most, and words from A", () => {
    expect(clickEditorSort({ key: "name", descending: false }, "edited")).toEqual({ key: "edited", descending: true });
    expect(clickEditorSort({ key: "edited", descending: true }, "api")).toEqual({ key: "api", descending: false });
    expect(clickEditorSort({ key: "api", descending: false }, "api")).toEqual({ key: "api", descending: true });
  });
});

describe("games to start a profile from", () => {
  const installed = [
    { store: "steam" as const, id: 1, name: "Quake 4" },
    { store: "gog" as const, id: 2, name: "Deus Ex" },
    { store: "gog" as const, id: 1, name: "Another" },
  ];

  it("leaves out games a profile already covers, matched by that store's ID", () => {
    expect(unprofiled(installed, [row("q", "Quake 4", { steam: 1 }), row("d", "Deus Ex", { gog: 2 })]).map((g) => g.name)).toEqual(["Another"]);
  });
});
