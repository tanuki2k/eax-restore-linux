import { describe, expect, it } from "vitest";
import { editorText as t } from "./strings";
import { cardBadges, cardState, cardStores, buildTag, diffLines, tagTone, filterEditorRows, sortEditorRows, isGameObject, problemsOf, slugify, unsavedEdits, type EditorRow } from "./editor";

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
  badges: { audio: { total: 0, unverified: 0 }, optional: { total: 0, unverified: 0 }, patches: 0, rollback: false, finds: 0 },
  year: "",
  api: "",
  created: null,
  edited: null,
  build: null,
});

const rows = [row("quake-4", "Quake 4"), row("deus-ex", "Deus Ex"), row("wip", "Work in progress", "drafts")];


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


describe("non-store filter", () => {
  it("keeps only profiles with no store ID", () => {
    const all = [{ ...row("a", "A"), steam: 1 }, { ...row("b", "B"), gog: 2 }, row("c", "C")];
    const ids = (store: string) => filterEditorRows(all, { group: "all", query: "", store }).map((r) => r.id);
    expect(ids("non_store")).toEqual(["c"]);
    expect(ids("steam")).toEqual(["a"]);
  });

  it("keeps profiles sold on Steam or GOG for the digital filter", () => {
    const all = [{ ...row("a", "A"), steam: 1 }, { ...row("b", "B"), gog: 2 }, row("c", "C")];
    expect(filterEditorRows(all, { group: "all", query: "", store: "digital" }).map((r) => r.id)).toEqual(["a", "b"]);
  });
});

describe("sorting by tags", () => {
  it("puts drafts first, then the rest", () => {
    const r = (id: string, folder: string) => ({ ...row(id, id), folder }) as EditorRow;
    const sorted = sortEditorRows([r("a", "games"), r("b", "drafts"), r("c", "games")], "state");
    expect(sorted.map((x) => x.id)).toEqual(["b", "a", "c"]);
    expect(sortEditorRows([r("a", "games"), r("b", "drafts")], "state", true).map((x) => x.id)).toEqual(["a", "b"]);
  });
});

describe("tagTone", () => {
  it("colours changed blue, not built warn, drafts brass and the rest plain", () => {
    expect(["changed", "notbuilt", "draft", "unverified"].map((k) => tagTone(k as never))).toEqual(["blue", "warn", "brass", "mute"]);
  });
});

describe("cardState", () => {
  const row = (o: Partial<EditorRow>) => ({ folder: "games", build: { state: "current", fields: [] }, ...o }) as EditorRow;
  it("puts a draft first, then changed, not built, in the database", () => {
    expect(cardState(row({ folder: "drafts" }))).toBe("draft");
    expect(cardState(row({ build: { state: "changed", fields: ["notes"] } }))).toBe("changed");
    expect(cardState(row({ build: { state: "new", fields: [] } }))).toBe("notbuilt");
    expect(cardState(row({}))).toBe("current");
  });
  it("says nothing when there are no game files to compare with", () => {
    expect(cardState(row({ build: null }))).toBeNull();
  });
});

describe("cardStores", () => {
  it("lists the stores with an ID, and falls back to non_store", () => {
    expect(cardStores({ steam: 1, gog: 2 })).toEqual(["steam", "gog"]);
    expect(cardStores({ steam: null, gog: 2 })).toEqual(["gog"]);
    expect(cardStores({ steam: null, gog: null })).toEqual(["non_store"]);
  });
});

describe("problemsOf", () => {
  it("keeps a list from a command that explained itself", () => {
    const list = [{ id: "halo", folder: "games", text: "Halo has no store." }];
    expect(problemsOf(list)).toEqual(list);
  });
  it("turns any other error into one plain item", () => {
    expect(problemsOf("The game files haven't been downloaded yet.")).toEqual([
      { id: "", folder: "", text: "The game files haven't been downloaded yet." },
    ]);
    expect(problemsOf(new Error("boom"))[0].text).toBe("boom");
    expect(problemsOf([])[0].text).toBe("");
  });
});

describe("store filter choices", () => {
  it("names each store once", () => {
    const names = Object.values(t.stores);
    expect(new Set(names).size).toBe(names.length);
  });
});

describe("cardBadges", () => {
  const withBadges = (over: Partial<EditorRow["badges"]>, rating = "verified") =>
    cardBadges({ ...row("x", "X"), compatibility: rating, badges: { ...row("x", "X").badges, ...over } });

  it("always gives the same five slots in the same order", () => {
    expect(withBadges({}).map((b) => b.key)).toEqual(["audio", "optional", "patches", "rollback", "finds"]);
  });

  it("shows how many are left to verify, or the total when all are verified", () => {
    const [audio, optional] = withBadges({ audio: { total: 3, unverified: 1 }, optional: { total: 2, unverified: 0 } });
    expect([audio.tone, audio.count]).toEqual(["check", 1]);
    expect([optional.tone, optional.count]).toEqual(["ok", 2]);
  });

  it("leaves a gap where there is nothing, and skips settings for an unsupported game", () => {
    expect(withBadges({}).map((b) => b.tone)).toEqual(["none", "none", "none", "none", "none"]);
    expect(withBadges({}, "unsupported").slice(0, 2).map((b) => b.tone)).toEqual(["skip", "skip"]);
  });

  it("counts patches only past one, and names what finds the game", () => {
    const [, , patches, rollback, finds] = withBadges({ patches: 2, rollback: true, finds: 2 });
    expect([patches.count, rollback.tone, finds.tip]).toEqual([2, "info", "Found by its marker files"]);
    expect(withBadges({ patches: 1 })[2].count).toBeNull();
  });
});
