import { describe, expect, it } from "vitest";
import {
  changeCount,
  changesToRows,
  clearVerifiedOnEdit,
  filesInUse,
  groupRows,
  isSectioned,
  moveBetween,
  moveItem,
  renameFile,
  rowsToChanges,
  syncRows,
  unverifiedCount,
  type ChangeRow,
} from "./settings";
import { human } from "./labels";

const formats: Record<string, string> = { "a.ini": "ini", "k.cfg": "key_value", "sys.reg": "registry" };
const formatOf = (f: string) => formats[f];

describe("changes table", () => {
  it("round trips text, true, false and null", () => {
    const changes = { "k.cfg": { A: "text", B: true, C: false, D: null, E: "" } };
    const rows = changesToRows(changes, formatOf);
    expect(rows.map((r) => r.value)).toEqual(["text", true, false, null, ""]);
    expect(rowsToChanges(rows)).toEqual(changes);
  });

  it("never gives a key_value file a section", () => {
    const rows: ChangeRow[] = [{ file: "k.cfg", section: "", key: "A", value: "1" }];
    expect(rowsToChanges(rows)).toEqual({ "k.cfg": { A: "1" } });
    expect(changesToRows({ "k.cfg": { A: "1" } }, formatOf)[0].section).toBe("");
  });

  it("nests section then key for a sectioned file", () => {
    const changes = { "a.ini": { Sound: { Eax: "1", Reverb: "0" }, Top: "x" } };
    const rows = changesToRows(changes, formatOf);
    expect(rows).toEqual([
      { file: "a.ini", section: "Sound", key: "Eax", value: "1" },
      { file: "a.ini", section: "Sound", key: "Reverb", value: "0" },
      { file: "a.ini", section: "", key: "Top", value: "x" },
    ]);
    expect(rowsToChanges(rows)).toEqual(changes);
  });

  it("drops rows with no file or no key", () => {
    const rows: ChangeRow[] = [
      { file: "", section: "", key: "A", value: "1" },
      { file: "k.cfg", section: "", key: "", value: "1" },
      { file: "k.cfg", section: "", key: "B", value: "2" },
    ];
    expect(rowsToChanges(rows)).toEqual({ "k.cfg": { B: "2" } });
  });

  it("knows which formats take a section", () => {
    for (const f of ["ini", "ini_braces", "xml_attributes", "registry"]) expect(isSectioned(f)).toBe(true);
    for (const f of ["key_value", "set_commands", undefined]) expect(isSectioned(f)).toBe(false);
  });

  it("counts leaf values", () => {
    expect(changeCount({ changes: { "a.ini": { S: { a: 1, b: 2 }, K: "v" } } })).toBe(3);
    expect(changeCount({})).toBe(0);
  });
});

describe("moving", () => {
  it("swaps, and stops at the ends", () => {
    expect(moveItem(["a", "b", "c"], 1, -1)).toEqual(["b", "a", "c"]);
    expect(moveItem(["a", "b", "c"], 1, 1)).toEqual(["a", "c", "b"]);
    expect(moveItem(["a", "b"], 0, -1)).toEqual(["a", "b"]);
    expect(moveItem(["a", "b"], 1, 1)).toEqual(["a", "b"]);
  });

  it("moves a setting to the other list, at the end", () => {
    const game = { game_config: { audio_settings: [{ title: "A" }, { title: "B" }], optional_settings: [{ title: "O" }] } };
    moveBetween(game, "audio_settings", 0);
    expect(game.game_config.audio_settings.map((s) => s.title)).toEqual(["B"]);
    expect(game.game_config.optional_settings.map((s) => s.title)).toEqual(["O", "A"]);
    moveBetween(game, "optional_settings", 0);
    expect(game.game_config.audio_settings.map((s) => s.title)).toEqual(["B", "O"]);
  });

  it("creates the other list when there isn't one", () => {
    const game: { game_config: Record<string, { title: string }[]> } = { game_config: { audio_settings: [{ title: "A" }] } };
    moveBetween(game, "audio_settings", 0);
    expect(game.game_config.optional_settings).toEqual([{ title: "A" }]);
  });
});

describe("config files", () => {
  const make = () => ({
    game_config: {
      files: { "a.ini": { format: "ini" }, "b.cfg": { format: "key_value" } },
      audio_settings: [{ title: "x", changes: { "a.ini": { S: { k: "1" } }, "b.cfg": { z: "2" } } }],
      optional_settings: [{ title: "y", changes: { "a.ini": { S: { k: "3" } } } }],
    },
  });

  it("renames a file in the list and in every setting's changes, keeping order", () => {
    const g = make();
    expect(renameFile(g, "a.ini", "game.ini")).toBe("renamed");
    expect(Object.keys(g.game_config.files)).toEqual(["game.ini", "b.cfg"]);
    expect(Object.keys(g.game_config.audio_settings[0].changes)).toEqual(["game.ini", "b.cfg"]);
    expect(Object.keys(g.game_config.optional_settings[0].changes)).toEqual(["game.ini"]);
  });

  it("refuses a name that exists and an empty one", () => {
    const g = make();
    expect(renameFile(g, "a.ini", "b.cfg")).toBe("exists");
    expect(renameFile(g, "a.ini", "   ")).toBe("empty");
    expect(Object.keys(g.game_config.files)).toEqual(["a.ini", "b.cfg"]);
  });

  it("counts the settings that change a file", () => {
    const g = make();
    expect(filesInUse(g, "a.ini")).toBe(2);
    expect(filesInUse(g, "b.cfg")).toBe(1);
    expect(filesInUse(g, "nope")).toBe(0);
  });
});

describe("verified", () => {
  it("counts settings that are missing the flag or have it false", () => {
    expect(unverifiedCount([{ verified: true }, {}, { verified: false }])).toBe(2);
    expect(unverifiedCount([])).toBe(0);
  });

  it("clears the flag when the changes or conditions are edited, and only then", () => {
    const s: { title: string; verified?: boolean } = { title: "t", verified: true };
    expect(clearVerifiedOnEdit(s, "title")).toBe(false);
    expect(s.verified).toBe(true);
    expect(clearVerifiedOnEdit(s, "changes")).toBe(true);
    expect(s.verified).toBeUndefined();
    expect(clearVerifiedOnEdit(s, "only_if")).toBe(false);
    const t = { verified: true };
    expect(clearVerifiedOnEdit(t, "only_if")).toBe(true);
  });
});

describe("labels", () => {
  it("uses the table, else a sentence made from the key", () => {
    expect(human("id")).toBe("Store ID");
    expect(human("only_if")).toBe("Only offer when…");
    expect(human("beta_branch")).toBe("Beta branch");
    expect(human("some-new_field")).toBe("Some new field");
  });
});

describe("review fixes", () => {
  it("rows follow a rename made elsewhere, so the next edit can't put the old file name back", () => {
    const rows = changesToRows({ "a.ini": { S: { k: "1" } } }, () => "ini");
    const renamed = { "b.ini": { S: { k: "1" } } };
    expect(rowsToChanges(syncRows(rows, renamed, () => "ini"))).toEqual(renamed);
  });

  it("keeps rows as they are when they already match, blank ones included", () => {
    const rows: ChangeRow[] = [
      { file: "a.ini", section: "S", key: "k", value: "1" },
      { file: "", section: "", key: "", value: "" },
    ];
    expect(syncRows(rows, { "a.ini": { S: { k: "1" } } }, () => "ini")).toBe(rows);
  });

  it("drops a section from a file whose format has none, whatever the row says", () => {
    const rows: ChangeRow[] = [{ file: "key.ltx", section: "Audio", key: "k", value: "v" }];
    expect(rowsToChanges(rows, (f) => (f === "key.ltx" ? "key_value" : "ini"))).toEqual({ "key.ltx": { k: "v" } });
  });

  it("keeps the section when the file's format isn't known", () => {
    const rows: ChangeRow[] = [{ file: "x.ini", section: "S", key: "k", value: "v" }];
    expect(rowsToChanges(rows, () => undefined)).toEqual({ "x.ini": { S: { k: "v" } } });
  });
});

describe("groupRows", () => {
  const row = (file: string, section: string, key: string, fresh?: number): ChangeRow => ({ file, section, key, value: "1", fresh });

  it("groups by file then section, keeping the rows themselves and their order", () => {
    const rows = [row("a.ini", "S", "x"), row("k.cfg", "", "y"), row("a.ini", "T", "z"), row("a.ini", "S", "")];
    const groups = groupRows(rows);
    expect(groups.map((g) => g.file)).toEqual(["a.ini", "k.cfg"]);
    expect(groups[0].groups.map((g) => g.section)).toEqual(["S", "T"]);
    expect(groups[0].groups[0].rows[0]).toBe(rows[0]);
    expect(groups[0].groups[0].rows[1]).toBe(rows[3]);
  });

  it("keeps a newly added section apart from the keys with none", () => {
    const groups = groupRows([row("a.ini", "", "x"), row("a.ini", "", "", 1)]);
    expect(groups[0].groups).toHaveLength(2);
  });
});
