import type { PcgwFacts } from "../api";

/** What Fill from PCGamingWiki can suggest, in the order the pop-up lists it. */
export type Key = "description" | "released" | "steam" | "gog" | "source";
export const KEYS: Key[] = ["description", "released", "steam", "gog", "source"];

export interface Row {
  key: Key;
  /** What the profile says now ("" if nothing). */
  now: string;
  /** What the wiki offers ("" if nothing). */
  wiki: string;
  /** "new": the wiki has something the profile doesn't; "same": it agrees; "none": the wiki has nothing for this. */
  state: "new" | "same" | "none";
  /** Ticked when the pop-up opens. */
  tick: boolean;
}

type Game = Record<string, any>;

const PAGE = /^https?:\/\/(?:www\.)?pcgamingwiki\.com\/wiki\/([^?#]+)/i;

/** The page that is the same page, whatever its spelling of spaces and punctuation. */
const sameKey = (title: string) => title.replace(/_/g, " ").trim().toLowerCase();

const wikiPages = (game: Game): string[] =>
  (Array.isArray(game.sources) ? game.sources : []).flatMap((s: { url?: string }) => {
    const m = PAGE.exec(String(s?.url ?? ""));
    if (!m) return [];
    try {
      return [decodeURIComponent(m[1]).replace(/_/g, " ")];
    } catch {
      return [];
    }
  });

/** The wiki page to look up: the one the profile already links to, else the game's own name. `linked` says which. */
export function pageTitle(game: Game): { title: string; linked: boolean } {
  const first = wikiPages(game)[0];
  return first ? { title: first, linked: true } : { title: String(game.name ?? "").trim(), linked: false };
}

/** The suggestions, each checked against what the profile says. A description the profile already has is never ticked for you: it is
 * usually hand-written, and the wiki's is only a pattern. A date or an ID is a fact a person can check, so it is. */
export function rows(game: Game, f: PcgwFacts): Row[] {
  const stores = (game.stores ?? {}) as Record<string, { id?: number } | undefined>;
  const linked = wikiPages(game).some((p) => sameKey(p) === sameKey(f.title));
  const now: Record<Key, string> = {
    description: String(game.description ?? ""),
    released: String(game.released ?? ""),
    steam: String(stores.steam?.id ?? ""),
    gog: String(stores.gog?.id ?? ""),
    source: linked ? f.url : "",
  };
  const wiki: Record<Key, string> = {
    description: f.description ?? "",
    released: f.released ?? "",
    steam: f.steam == null ? "" : String(f.steam),
    gog: f.gog == null ? "" : String(f.gog),
    source: f.url,
  };
  return KEYS.map((key) => {
    const state = !wiki[key] ? "none" : wiki[key] === now[key] ? "same" : "new";
    return { key, now: now[key], wiki: wiki[key], state, tick: state === "new" && (key !== "description" || !now.description) };
  });
}

/** Writes the ticked suggestions into the profile. */
export function apply(game: Game, f: PcgwFacts, ticked: Key[]) {
  if (ticked.includes("description") && f.description) game.description = f.description;
  if (ticked.includes("released") && f.released) game.released = f.released;
  for (const k of ["steam", "gog"] as const) {
    const id = f[k];
    if (!ticked.includes(k) || id == null) continue;
    game.stores ??= {};
    game.stores[k] ??= {};
    game.stores[k].id = id;
  }
  if (ticked.includes("source")) {
    game.sources = Array.isArray(game.sources) ? game.sources : [];
    game.sources.push({ title: "PCGamingWiki", url: f.url });
  }
}
