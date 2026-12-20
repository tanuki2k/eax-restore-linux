import { describe, expect, it } from "vitest";
import { getAt, problemLine, isEmpty, parseProblem, pathKey, prune, removeAt, sectionOf, setAt } from "./paths";

describe("prune", () => {
  it("drops empty values, but keeps false in booleans and nulls and empty strings in changes", () => {
    const game = {
      name: "Quake 4",
      description: "",
      sources: [],
      eax: { api: "directsound3d", problem: "" },
      stores: { steam: { id: 2210, delisted: false }, gog: {} },
      game_config: {
        files: { "a.ini": { format: "ini", locations: [] } },
        audio_settings: [
          { title: "Enable EAX", changes: { "a.ini": { Sound: { Key: null, Flag: false, Blank: "" } }, "b.ini": {} } },
        ],
      },
    };
    expect(prune(game)).toEqual({
      name: "Quake 4",
      eax: { api: "directsound3d" },
      stores: { steam: { id: 2210, delisted: false } },
      game_config: {
        files: { "a.ini": { format: "ini" } },
        audio_settings: [{ title: "Enable EAX", changes: { "a.ini": { Sound: { Key: null, Flag: false, Blank: "" } } } }],
      },
    });
  });

  it("leaves zero and false alone elsewhere, and doesn't change its input", () => {
    const input = { id: 0, verified: false, list: [0, "", false] };
    const copy = JSON.parse(JSON.stringify(input));
    expect(prune(input)).toEqual({ id: 0, verified: false, list: [0, false] });
    expect(input).toEqual(copy);
  });

  it("treats null as a value, not as empty", () => {
    expect(isEmpty(null)).toBe(false);
    expect(isEmpty("")).toBe(true);
    expect(isEmpty([])).toBe(true);
    expect(isEmpty({})).toBe(true);
    expect(isEmpty(0)).toBe(false);
  });
});

describe("getAt and setAt", () => {
  it("reads file names that hold dots", () => {
    const g = { game_config: { files: { "options.ini": { format: "ini" } } } };
    expect(getAt(g, ["game_config", "files", "options.ini", "format"])).toBe("ini");
    expect(getAt(g, ["game_config", "files", "nope.ini", "format"])).toBeUndefined();
    expect(getAt(g, [])).toBe(g);
  });

  it("creates parents, with arrays where the next key is a number", () => {
    const g: Record<string, unknown> = {};
    setAt(g, ["game_config", "audio_settings", 0, "title"], "T");
    expect(g).toEqual({ game_config: { audio_settings: [{ title: "T" }] } });
  });

  it("deletes the key when the value is empty, but keeps array items", () => {
    const g: Record<string, unknown> = { name: "x", list: ["a", "b"] };
    setAt(g, ["name"], "");
    setAt(g, ["list", 1], "");
    expect(g).toEqual({ list: ["a", ""] });
  });

  it("can keep an empty value on purpose", () => {
    const g: Record<string, unknown> = {};
    setAt(g, ["stores", "steam"], {}, { keep: true });
    expect(g).toEqual({ stores: { steam: {} } });
  });
});

describe("removeAt", () => {
  it("splices an array item and deletes an object key", () => {
    const g = { list: ["a", "b", "c"], o: { k: 1, j: 2 } };
    removeAt(g, ["list", 1]);
    removeAt(g, ["o", "k"]);
    expect(g).toEqual({ list: ["a", "c"], o: { j: 2 } });
  });
});

describe("parseProblem", () => {
  it("reads a nested path with numbers", () => {
    expect(parseProblem("game_config/audio_settings/2/title: \"x\" is too long")).toEqual({
      path: ["game_config", "audio_settings", 2, "title"],
      message: '"x" is too long',
    });
  });

  it("points a required property at the child, in either quote style", () => {
    expect(parseProblem('game_config/audio_settings/5: "reason" is a required property').path).toEqual([
      "game_config", "audio_settings", 5, "reason",
    ]);
    expect(parseProblem("eax: 'api' is a required property").path).toEqual(["eax", "api"]);
  });

  it("gives the root an empty path, so a missing top-level field is that field", () => {
    expect(parseProblem('(root): "eax" is a required property').path).toEqual(["eax"]);
    expect(parseProblem("(root): something else").path).toEqual([]);
  });

  it("reads the dotted form the editor's own rule uses", () => {
    const p = parseProblem("game_config.audio_settings[0].changes: 'b.ini' is not defined in game_config.files");
    expect(p.path).toEqual(["game_config", "audio_settings", 0, "changes"]);
  });

  it("keeps a file name with a dot in the slash form", () => {
    expect(parseProblem("game_config/files/options.ini/format: bad").path).toEqual([
      "game_config", "files", "options.ini", "format",
    ]);
  });

  it("copes with text that has no path", () => {
    expect(parseProblem("The schema couldn't be read")).toEqual({ path: [], message: "The schema couldn't be read" });
  });
});

describe("sectionOf and pathKey", () => {
  it("maps each path to the tab that holds it", () => {
    expect(sectionOf(["marker_files"])).toBe("stores");
    expect(sectionOf(["name"])).toBe("general");
    expect(sectionOf(["eax", "api"])).toBe("eax");
    expect(sectionOf(["compatibility"])).toBe("eax");
    expect(sectionOf(["stores", "steam", "id"])).toBe("stores");
    expect(sectionOf(["patches", 0, "url"])).toBe("patches");
    expect(sectionOf(["stores", "steam", "patches", 1, "title"])).toBe("patches");
    expect(sectionOf(["install", "tweaks", 0])).toBe("compat");
    expect(sectionOf(["install", "tweaks", "expand_audio_limits"])).toBe("openal");
    expect(sectionOf(["install", "alsoft_ini", "reverb", "boost"])).toBe("openal");
    expect(sectionOf(["install", "alsoft_verified"])).toBe("openal");
    expect(sectionOf(["game_config", "files"])).toBe("game");
    expect(sectionOf([])).toBe("general");
  });

  it("makes one stable key per path", () => {
    expect(pathKey(["a", 1])).toBe('["a",1]');
  });
});

describe("review fixes", () => {
  it("keeps a setting's empty changes, since the file always has them", () => {
    const game = { game_config: { audio_settings: [{ title: "T", reason: "R", changes: {} }] } };
    expect(prune(game)).toEqual(game);
  });

  it("reads a config file name with a space in a problem's path", () => {
    expect(parseProblem("game_config/files/My Settings.ini/format: bad").path).toEqual([
      "game_config", "files", "My Settings.ini", "format",
    ]);
  });
});

describe("a profile with only an empty store block", () => {
  it("keeps the block, because it is the only thing saying the game has that copy", () => {
    expect(prune({ name: "a", stores: { non_store: {} }, marker_files: ["a"] })).toEqual({ name: "a", stores: { non_store: {} }, marker_files: ["a"] });
  });
});

describe("problemLine", () => {
  it("leaves out the root, which isn't a field", () => {
    expect(problemLine("(root): Halo needs an ID.")).toBe("Halo needs an ID.");
  });
  it("names the field, and the item in a list", () => {
    expect(problemLine("eax/api: Pick one.")).toBe("Audio API: Pick one.");
    expect(problemLine("marker_files/1: Can't be empty.")).toBe("Marker files, item 2: Can't be empty.");
  });
});
