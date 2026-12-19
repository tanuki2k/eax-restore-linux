import { describe, expect, it } from "vitest";
import type { PcgwFacts } from "../api";
import { apply, pageTitle, rows } from "./pcgw";

const facts = (o: Partial<PcgwFacts> = {}): PcgwFacts => ({
  title: "Quake 4",
  url: "https://www.pcgamingwiki.com/wiki/Quake_4",
  description: "Quake 4 is a singleplayer and multiplayer first-person shooter game in the Quake series.",
  released: "2005-10-18",
  steam: 2210,
  gog: null,
  eax: true,
  eax_notes: "EAX 4.0, EAX 5.0 (via OpenAL).",
  ...o,
});
const state = (r: ReturnType<typeof rows>, k: string) => r.find((x) => x.key === k)!;

describe("pageTitle", () => {
  it("takes the page from the profile's own PCGamingWiki link, spaces and colons restored", () => {
    const g = { name: "x", sources: [{ url: "https://example.org" }, { url: "https://www.pcgamingwiki.com/wiki/Star_Trek%3A_Deep_Space_Nine_-_The_Fallen" }] };
    expect(pageTitle(g)).toEqual({ title: "Star Trek: Deep Space Nine - The Fallen", linked: true });
  });
  it("falls back to the game's name when there's no link", () => {
    expect(pageTitle({ name: "  Quake 4 ", sources: [] })).toEqual({ title: "Quake 4", linked: false });
  });
});

describe("rows", () => {
  it("never ticks a description the profile already has, but does tick a date and an ID that differ", () => {
    const g = { name: "Quake 4", description: "Quake 4 is a … and the fourth in the Quake series.", released: "2005", sources: [{ url: "https://www.pcgamingwiki.com/wiki/Quake_4" }] };
    const r = rows(g, facts());
    expect(state(r, "description")).toMatchObject({ state: "new", tick: false });
    expect(state(r, "released")).toMatchObject({ state: "new", tick: true });
    expect(state(r, "steam")).toMatchObject({ state: "new", tick: true });
  });
  it("ticks the description when the profile has none", () => {
    expect(state(rows({ name: "Quake 4" }, facts()), "description").tick).toBe(true);
  });
  it("marks what already agrees, and what the wiki has nothing for", () => {
    const g = { description: facts().description, released: "2005-10-18", stores: { steam: { id: 2210 } }, sources: [{ url: "https://www.pcgamingwiki.com/wiki/Quake_4" }] };
    const r = rows(g, facts());
    expect(r.filter((x) => x.state === "same").map((x) => x.key)).toEqual(["description", "released", "steam", "source"]);
    expect(state(r, "gog").state).toBe("none");
  });
  it("offers the source link only when the profile doesn't already have that page", () => {
    expect(state(rows({ name: "Quake 4" }, facts()), "source")).toMatchObject({ state: "new", tick: true });
  });
});

describe("apply", () => {
  it("writes only what was ticked, creating the store and the source list as needed", () => {
    const g: Record<string, any> = { name: "Quake 4", description: "mine" };
    apply(g, facts(), ["released", "steam", "source"]);
    expect(g).toEqual({
      name: "Quake 4",
      description: "mine",
      released: "2005-10-18",
      stores: { steam: { id: 2210 } },
      sources: [{ title: "PCGamingWiki", url: "https://www.pcgamingwiki.com/wiki/Quake_4" }],
    });
  });
});
