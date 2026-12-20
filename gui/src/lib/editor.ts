import { search } from "./search";
import { stableJson } from "./form/paths";
import { editorText } from "./strings";
import type { IconName } from "./icons";
// Small pure helpers for the editor's screens, so they can be tested without
// a window.

export type EditorFolder = "games" | "drafts";

/** One game file in the list, as the backend sends it. */
export interface EditorBuild {
  state: "current" | "changed" | "new" | "draft";
  fields: string[];
}

export interface EditorTally {
  total: number;
  unverified: number;
}

/** What a card's five badges read, as the backend works it out from the file. */
export interface EditorBadges {
  audio: EditorTally;
  optional: EditorTally;
  patches: number;
  rollback: boolean;
  /** 0 nothing, 1 an exe, 2 marker files. */
  finds: 0 | 1 | 2;
}

export interface EditorRow {
  id: string;
  folder: EditorFolder;
  name: string;
  compatibility: string;
  steam: number | null;
  gog: number | null;
  has_config: boolean;
  settings: number;
  unverified: number;
  badges: EditorBadges;
  /** The release year and audio API as the file has them; "" when it doesn't. */
  year: string;
  api: string;
  /** Seconds since 1970, where they can be told. */
  created: number | null;
  edited: number | null;
  /** The kept cover's path, when one is downloaded. */
  art?: string | null;
  /** Against the built database; only when the game files are there to build from. */
  build: EditorBuild | null;
}

export interface DiffLine {
  kind: "head" | "ctx" | "add" | "del";
  text: string;
}

/** A unified diff as lines to colour: the marker is dropped from the text of
 * context, added and removed lines. */
export function diffLines(diff: string): DiffLine[] {
  const out: DiffLine[] = [];
  for (const line of diff.split("\n")) {
    if (line === "") continue;
    if (line.startsWith("---") || line.startsWith("+++") || line.startsWith("@@")) {
      out.push({ kind: "head", text: line });
    } else if (line.startsWith("+")) {
      out.push({ kind: "add", text: line.slice(1) });
    } else if (line.startsWith("-")) {
      out.push({ kind: "del", text: line.slice(1) });
    } else {
      out.push({ kind: "ctx", text: line.slice(1) });
    }
  }
  return out;
}

/** A game profile is a JSON object; anything else would replace the file with an empty one. */
export function isGameObject(v: unknown): v is Record<string, unknown> {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}

/** Whether the text box holds changes not yet written: its JSON differs from the saved text's.
 * Text that isn't JSON yet counts as changed. */
export function unsavedEdits(text: string, saved: string): boolean {
  if (text === saved) return false;
  // Nothing saved means nothing was opened (still loading, or the file wouldn't read), so there's nothing to lose.
  if (saved === "") return false;
  try {
    return stableJson(JSON.parse(text)) !== stableJson(JSON.parse(saved));
  } catch {
    return true;
  }
}

/** A game's file name from its name: lower case, letters and digits, dashes between. */
/** An installed store game, as the Add game dialog offers it. */
export interface InstalledTitle {
  store: "steam" | "gog";
  id: number;
  name: string;
  /** A picture file on this PC, when the launcher kept one. */
  icon?: string | null;
}

/** The installed games no profile lists yet, in drafts included. */
export const unprofiled = (installed: InstalledTitle[], rows: EditorRow[]): InstalledTitle[] =>
  installed.filter((g) => !rows.some((r) => r[g.store] === g.id));

export function slugify(name: string): string {
  return name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

/** What to flag on a row: a file that differs from `game-database.json`, or isn't in it yet. */
export function buildTag(r: EditorRow): { kind: "changed" | "new"; fields: string[] } | null {
  const b = r.build;
  if (!b || (b.state !== "changed" && b.state !== "new")) return null;
  return { kind: b.state, fields: b.fields };
}

export type EditorGroup = "all" | "verified" | "playable" | "unknown" | "unsupported" | "draft";
export type EditorSort = "name" | "year" | "api" | "settings" | "unverified" | "rating" | "state" | "edited" | "created";

const RATINGS = ["verified", "playable", "unknown", "unsupported"];

/** The group a profile counts under: its rating, with anything unrecognised as unknown, and every draft as a draft. */
function groupOf(r: EditorRow): EditorGroup {
  if (r.folder === "drafts") return "draft";
  return (RATINGS.includes(r.compatibility) ? r.compatibility : "unknown") as EditorGroup;
}

/** The chips above the grid: All, each rating, and Draft when there are drafts, each with its count. */
export function editorChips(rows: EditorRow[]): { id: EditorGroup; count: number }[] {
  const count = (g: EditorGroup) => rows.filter((r) => groupOf(r) === g).length;
  const chips: { id: EditorGroup; count: number }[] = [
    { id: "all", count: rows.length },
    ...RATINGS.map((id) => ({ id: id as EditorGroup, count: count(id as EditorGroup) })),
  ];
  if (count("draft") > 0) chips.push({ id: "draft", count: count("draft") });
  return chips;
}

/** Rows in a rating group, from a store, and matching the search. */
export function filterEditorRows(
  rows: EditorRow[],
  f: { group: EditorGroup; query: string; store: string },
): EditorRow[] {
  const shown = rows.filter((r) => {
    if (f.group !== "all" && groupOf(r) !== f.group) return false;
    if (f.store === "digital" && r.steam == null && r.gog == null) return false;
    if (f.store === "non_store" && (r.steam != null || r.gog != null)) return false;
    if (f.store === "steam" && r.steam == null) return false;
    if (f.store === "gog" && r.gog == null) return false;
    return true;
  });
  return search(shown, f.query, (r) => r.name);
}

/** What a profile sorts on; null when it has nothing, which keeps it at the end. */
function sortValue(r: EditorRow, key: EditorSort): string | number | null {
  switch (key) {
    case "name":
      return r.name;
    case "rating": {
      const g = groupOf(r);
      return g === "draft" ? RATINGS.length : RATINGS.indexOf(g);
    }
    case "state": {
      // Drafts first, then profiles that differ from the built database, then the rest.
      const s = cardState(r);
      return s ? ["draft", "changed", "notbuilt", "current"].indexOf(s) : 4;
    }
    case "year":
    case "api":
      return r[key] || null;
    case "settings":
    case "unverified":
      return r[key] || null;
    default:
      return r[key];
  }
}

/** Ties go by name, A first, whichever way the column runs. */
export function sortEditorRows(rows: EditorRow[], key: EditorSort, descending = false): EditorRow[] {
  const byName = (a: EditorRow, b: EditorRow) => a.name.localeCompare(b.name, undefined, { sensitivity: "base" });
  return [...rows].sort((a, b) => {
    const [x, y] = [sortValue(a, key), sortValue(b, key)];
    if (x === null || y === null) return Number(x === null) - Number(y === null) || byName(a, b);
    const order = typeof x === "number" ? x - (y as number) : x.localeCompare(y as string, undefined, { sensitivity: "base" });
    return (descending ? -order : order) || byName(a, b);
  });
}

/** Counts and dates are most useful from the top: the most settings, the latest edit. */
export const startsDescending = (key: EditorSort): boolean => ["settings", "unverified", "edited", "created"].includes(key);

/** A click on a column header: sort by it, or turn it round if it's the sort already. */
export function clickEditorSort(now: { key: EditorSort; descending: boolean }, key: EditorSort): { key: EditorSort; descending: boolean } {
  return { key, descending: now.key === key ? !now.descending : startsDescending(key) };
}

export interface EditorTag {
  kind: "draft" | "changed" | "notbuilt" | "unverified";
  text: string;
}

/** What to flag on a card: a draft, a file that differs from the built database or isn't in it, and unverified settings. */
/** The colour a row's tag is drawn in. */
export function tagTone(kind: EditorTag["kind"]): "blue" | "warn" | "brass" | "mute" {
  return kind === "changed" ? "blue" : kind === "notbuilt" ? "warn" : kind === "draft" ? "brass" : "mute";
}

export type CardState = "draft" | "changed" | "notbuilt" | "current";

/** Where a profile stands against the built database; none when there are no game files to compare with. */
export function cardState(r: EditorRow): CardState | null {
  if (r.folder === "drafts") return "draft";
  const b = buildTag(r);
  return b ? (b.kind === "changed" ? "changed" : "notbuilt") : r.build ? "current" : null;
}

export type BadgeTone = "ok" | "check" | "info" | "none" | "skip";

export interface CardBadge {
  key: "audio" | "optional" | "patches" | "rollback" | "finds";
  icon: IconName;
  tone: BadgeTone;
  /** The number on the badge: what's left to verify when that's anything, else how many. */
  count: number | null;
  tip: string;
}

/** The five badges on a card, always in this order, so a gap lines up from card to card. */
export function cardBadges(r: EditorRow): CardBadge[] {
  const t = editorText.badge;
  const b = r.badges;
  // An unsupported game has no EAX to restore, so settings aren't a gap for it.
  const skip = r.compatibility === "unsupported";
  const settings = (key: "audio" | "optional", icon: IconName): CardBadge => {
    const { total, unverified } = b[key];
    if (skip) return { key, icon, tone: "skip", count: null, tip: t[key].skip };
    if (total === 0) return { key, icon, tone: "none", count: null, tip: t[key].none };
    return unverified > 0
      ? { key, icon, tone: "check", count: unverified, tip: t[key].check(total, unverified) }
      : { key, icon, tone: "ok", count: total, tip: t[key].ok(total) };
  };
  return [
    settings("audio", "speaker"),
    settings("optional", "general"),
    b.patches > 0
      ? { key: "patches", icon: "patch", tone: "info", count: b.patches > 1 ? b.patches : null, tip: t.patches.some(b.patches) }
      : { key: "patches", icon: "patch", tone: "none", count: null, tip: t.patches.none },
    b.rollback
      ? { key: "rollback", icon: "undo", tone: "info", count: null, tip: t.rollback.some }
      : { key: "rollback", icon: "undo", tone: "none", count: null, tip: t.rollback.none },
    b.finds > 0
      ? { key: "finds", icon: "file", tone: "info", count: null, tip: t.finds[b.finds === 2 ? "markers" : "exe"] }
      : { key: "finds", icon: "file", tone: "none", count: null, tip: t.finds.none },
  ];
}

/** The stores a profile has an ID for, or "non_store" when it has none. */
export function cardStores(r: Pick<EditorRow, "steam" | "gog">): ("steam" | "gog" | "non_store")[] {
  const out: ("steam" | "gog")[] = [];
  if (r.steam !== null) out.push("steam");
  if (r.gog !== null) out.push("gog");
  return out.length > 0 ? out : ["non_store"];
}

export function editorTags(r: EditorRow): EditorTag[] {
  const tags: EditorTag[] = [];
  if (r.folder === "drafts") tags.push({ kind: "draft", text: "Draft" });
  const b = buildTag(r);
  if (b) tags.push(b.kind === "changed" ? { kind: "changed", text: "Changed" } : { kind: "notbuilt", text: "Not built" });
  if (r.unverified > 0) tags.push({ kind: "unverified", text: `${r.unverified} unverified ${r.unverified === 1 ? "setting" : "settings"}` });
  return tags;
}

/** One thing the editor wants fixed. `id` and `folder` name the profile to open; both are empty when it isn't about one. */
export type EditorProblem = { id: string; folder: string; text: string };

/** What an editor command refused with, as a list. A command that explains itself sends the list; any other error is one plain item. */
export function problemsOf(e: unknown): EditorProblem[] {
  if (Array.isArray(e) && e.length > 0 && e.every((p) => p && typeof p.text === "string")) return e as EditorProblem[];
  return [{ id: "", folder: "", text: e instanceof Error ? e.message : String(e) }];
}
