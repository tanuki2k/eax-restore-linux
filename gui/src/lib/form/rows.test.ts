import { describe, expect, it } from "vitest";
import { isUrl, joinLocation, rowFromSource, sourceFromRow, splitLocation } from "./rows";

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
    expect(joinLocation({ base: "game_exe", path: "" })).toBe("game_exe:");
    expect(joinLocation({ base: "", path: "" })).toBe("");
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
