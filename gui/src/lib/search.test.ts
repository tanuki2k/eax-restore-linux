import { describe, expect, it } from "vitest";
import { search } from "./search";

const names = [
  "BioShock",
  "BioShock 2",
  "Deus Ex",
  "DOOM 3",
  "F.E.A.R. Platinum",
  "Hitman: Codename 47",
  "Star Wars: Knights of the Old Republic",
  "Thief II: The Metal Age",
  "Tom Clancy's Splinter Cell",
  "Unreal Tournament 2004",
];
const find = (query: string) => search(names, query, (n) => n);

describe("fuzzy search", () => {
  it("finds a word typed correctly, punctuation or not", () => {
    expect(find("fear")).toEqual(["F.E.A.R. Platinum"]);
    expect(find("clancys")).toEqual(["Tom Clancy's Splinter Cell"]);
    expect(find("doom3")).toEqual(["DOOM 3"]);
  });
  it("forgives a typo", () => {
    expect(find("bioshok")).toEqual(["BioShock", "BioShock 2"]);
    expect(find("theif")).toEqual(["Thief II: The Metal Age"]);
    expect(find("tournment")).toEqual(["Unreal Tournament 2004"]);
  });
  it("takes skipped letters and initials", () => {
    expect(find("bshock")).toEqual(["BioShock", "BioShock 2"]);
    expect(find("kotor")).toEqual(["Star Wars: Knights of the Old Republic"]);
    expect(find("dsex")).toEqual(["Deus Ex"]);
  });
  it("still needs every word", () => {
    expect(find("bioshock 2")).toEqual(["BioShock 2"]);
    expect(find("deus thief")).toEqual([]);
  });
  it("doesn't guess at short words or numbers", () => {
    expect(find("zzz")).toEqual([]);
    expect(find("2005")).toEqual([]);
    expect(find("hitmen 48")).toEqual([]);
  });
  it("doesn't guess beside a real match", () => {
    const some = ["Splinter Cell", "Call of Juarez"];
    expect(search(some, "call", (n) => n)).toEqual(["Call of Juarez"]);
    expect(search(["Splinter Cell"], "call", (n) => n)).toEqual(["Splinter Cell"]);
  });
  it("doesn't join the end of one word to the next", () => {
    const some = ["Star Wars of Old", "Soldier of Fortune"];
    expect(search(some, "sof", (n) => n)).toContain("Soldier of Fortune");
  });
  it("ignores accents", () => expect(search(["Pokémon"], "pokemon", (n) => n)).toEqual(["Pokémon"]));
  it("shows everything for a blank search", () => expect(find("  ")).toEqual(names));
});
