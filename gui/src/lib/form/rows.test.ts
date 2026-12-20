import { describe, expect, it } from "vitest";
import { stepsOf, textOfSteps, isUrl, joinLocation, patchFromRow, rowFromPatch, rowFromSource, sourceFromRow, splitLocation, fileName, idValue } from "./rows";

describe("steps", () => {
  it("shows each line of the string as a row, and drops blank lines", () => {
    expect(stepsOf("Open Properties.\nPick Betas.\n")).toEqual(["Open Properties.", "Pick Betas."]);
    expect(stepsOf("")).toEqual([]);
  });

  it("joins the filled rows with line breaks, and writes nothing when there are none", () => {
    expect(textOfSteps([" Open Properties. ", "", "Pick Betas."])).toBe("Open Properties.\nPick Betas.");
    expect(textOfSteps(["", "  "])).toBeUndefined();
    expect(textOfSteps([])).toBeUndefined();
  });
});

describe("locations", () => {
  it("splits at the first colon only, so a Windows-style path keeps its own", () => {
    expect(splitLocation("game_exe:settings.cfg")).toEqual({ base: "game_exe", path: "settings.cfg" });
    expect(splitLocation("prefix_documents:My Games/C:/x.ini")).toEqual({ base: "prefix_documents", path: "My Games/C:/x.ini" });
  });

  it("treats a value with no colon as a path with no base", () => {
    expect(splitLocation("settings.cfg")).toEqual({ base: "", path: "settings.cfg" });
  });

  it("joins them back, and leaves a row with nothing in it empty", () => {
    expect(joinLocation({ base: "game_exe", path: "a.ini" })).toBe("game_exe:a.ini");
    expect(joinLocation({ base: "game_exe", path: "" })).toBe("");
    expect(joinLocation({ base: "", path: "" })).toBe("");
  });
});

describe("patches", () => {
  it("leaves the description out of the file when it's empty", () => {
    expect(patchFromRow({ title: "TFix", description: "", url: "https://a.example" })).toEqual({ title: "TFix", url: "https://a.example" });
    expect(patchFromRow({ title: "TFix", description: "  ", url: "https://a.example" })).not.toHaveProperty("description");
  });

  it("keeps a description that's there, and opens anything else as empty boxes", () => {
    expect(patchFromRow({ title: "T", description: "D", url: "https://a.example" })).toEqual({ title: "T", description: "D", url: "https://a.example" });
    expect(rowFromPatch({ title: "T", url: "https://a.example" })).toEqual({ title: "T", description: "", url: "https://a.example" });
    expect(rowFromPatch(undefined)).toEqual({ title: "", description: "", url: "" });
  });
});

describe("sources", () => {
  it("is a bare string when there's no title", () => {
    expect(sourceFromRow({ title: "", url: "https://a.example/x" })).toBe("https://a.example/x");
    expect(sourceFromRow({ title: "  ", url: "https://a.example/x" })).toBe("https://a.example/x");
  });

  it("is an object when there's a title", () => {
    expect(sourceFromRow({ title: "PCGamingWiki", url: "https://a.example/x" })).toEqual({
      title: "PCGamingWiki",
      url: "https://a.example/x",
    });
  });

  it("opens a bare string as an address, and an object as both", () => {
    expect(rowFromSource("https://a.example/x")).toEqual({ title: "", url: "https://a.example/x" });
    expect(rowFromSource({ title: "T", url: "https://b.example" })).toEqual({ title: "T", url: "https://b.example" });
  });

  it("says whether an address is one the schema accepts", () => {
    expect(isUrl("https://a.example/x")).toBe(true);
    expect(isUrl("http://a.example")).toBe(true);
    expect(isUrl("a.example")).toBe(false);
    expect(isUrl("https://a b")).toBe(false);
    expect(isUrl("")).toBe(false);
  });
});

describe("fileName", () => {
  it("keeps only the file's own name, with its capitals", () => {
    expect(fileName("/home/x/Steam Games/Deus Ex/System/DeusEx.exe")).toBe("DeusEx.exe");
    expect(fileName("DeusEx.exe")).toBe("DeusEx.exe");
  });
  it("splits on Windows separators too", () => {
    expect(fileName("C:\\Games\\FEAR\\FEAR.exe")).toBe("FEAR.exe");
  });
});

describe("idValue", () => {
  it("saves digits as a number and an empty box as nothing", () => {
    expect(idValue(" 6910 ")).toBe(6910);
    expect(idValue("")).toBeUndefined();
  });
  it("keeps anything else as typed, so the check can point at it", () => {
    expect(idValue("69a")).toBe("69a");
  });
});
