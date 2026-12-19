import type { Rating } from "./api";
import { facts, type Fact, type FactsOf } from "./gamePage";
import { storeLabel } from "./format";
import { detail as page, editorText } from "./strings";

type Obj = Record<string, unknown>;
const obj = (v: unknown): Obj => (v && typeof v === "object" && !Array.isArray(v) ? (v as Obj) : {});
const text = (v: unknown): string => (typeof v === "string" ? v : "");
/** The patches a profile lists; a row still being typed (no name or address yet) is left out. */
const patchList = (v: unknown): { title: string; description: string; url: string }[] =>
  (Array.isArray(v) ? v : []).map((p) => ({ title: text(obj(p).title), description: text(obj(p).description), url: text(obj(p).url) })).filter((p) => p.title && p.url);
/** A non-store copy's official patches, listed ahead of the community ones. */
const officialList = (v: unknown): { title: string; description: string; url: string; version: string; official: boolean }[] =>
  (Array.isArray(v) ? v : [])
    .map((p) => ({ title: text(obj(p).title), description: "", url: text(obj(p).url), version: text(obj(p).version), official: true }))
    .filter((p) => p.title && p.url);
const RATINGS: Rating[] = ["verified", "playable", "unsupported"];
const rate = (v: unknown): Rating | null => RATINGS.find((r) => r === v) ?? null;

export type StoreKey = "steam" | "gog" | "non_store";

/** The stores a profile has an entry for, in the order the preview opens on. */
export const profileStores = (game: Obj): StoreKey[] => (["steam", "gog", "non_store"] as const).filter((k) => obj(game.stores)[k] !== undefined);

export interface ProfileCard {
  name: string;
  /** The store the card is read from; none for a retail-only profile. */
  store: StoreKey | null;
  rating: Rating;
  /** The first store's name, for the cover's badge; none for a retail-only profile. */
  via: string | null;
  chips: string[];
  facts: Fact[];
  /** The text of the Library page's Overview, for the store the card shows. */
  about: { description: string; storeDetails: string; delisted: string; patches: { title: string; description: string; url: string; version?: string; official?: boolean }[]; notes: string };
  /** The known issue and its steps, as the page shows them. */
  issue: { problem: string; fix: string };
}

/**
 * What the Library's first card would say about this profile, read from the file as it's being edited. It goes through the
 * Library's own `facts`, so the labels and their order are the same.
 */
export function profileCard(game: Obj, id: string, draft: boolean, pick?: StoreKey | null): ProfileCard {
  const stores = obj(game.stores);
  const have = profileStores(game);
  const key = (pick && have.includes(pick) ? pick : have[0]) ?? null;
  const store = key ? obj(stores[key]) : {};
  const eax = obj(game.eax);

  // A store's own rating wins, then the game's; stores that all agree stand in for a game with none.
  const each = Object.values(stores).map((s) => rate(obj(s).compatibility));
  const rating: Rating =
    rate(store.compatibility) ?? rate(game.compatibility) ?? (each.length && each.every((r) => r && r === each[0]) ? each[0]! : "unknown");

  const builtIn = eax.built_in === true;
  const api = text(store.api) || text(eax.api);
  const versions = Array.isArray(eax.versions) ? eax.versions.filter((v): v is string => typeof v === "string") : [];
  const detail: FactsOf = {
    released: text(game.released),
    store: key,
    store_id: store.id === undefined ? "" : String(store.id),
    eax_versions: versions,
    eax_api: api || null,
    sound_system: text(eax.sound_system) || null,
    // The same rule as the Library's: nothing to restore for an unsupported copy or one that already has EAX.
    restore_with: rating === "unsupported" || builtIn ? null : api === "openal" ? "OpenAL Soft" : "DSOAL + OpenAL Soft",
    rollback: Object.values(stores).some((s) => obj(s).beta_branch !== undefined || obj(s).rollback_builds !== undefined),
    built_in: builtIn,
  };

  const chips = [];
  if (draft) chips.push(editorText.draft);
  if (store.delisted === true) chips.push(page.delistedChip);
  const about = {
    description: text(game.description),
    storeDetails: text(store.store_details),
    delisted: key && store.delisted === true ? page.delisted(storeLabel(key)) : "",
    // A store's own list replaces the game's, and an empty one hides it.
    patches: [...officialList(store.official_patches), ...patchList(Array.isArray(store.patches) ? store.patches : game.patches)],
    notes: text(game.notes),
  };
  // A store's own problem text replaces the game's, as in the database.
  const issue = { problem: text(store.problem) || text(eax.problem), fix: text(eax.fix) };
  return { name: text(game.name) || id, store: key, rating, via: key ? storeLabel(key) : null, chips, facts: facts({ rating }, detail), about, issue };
}
