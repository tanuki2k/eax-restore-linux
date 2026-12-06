import { stableJson } from "./form/paths";
// Small pure helpers for the editor's screens, so they can be tested without
// a window.

export type EditorFolder = "games" | "drafts";

/** One game file in the list, as the backend sends it. */
export interface EditorBuild {
  state: "current" | "changed" | "new" | "draft";
  fields: string[];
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
  /** The kept cover's path, when one is downloaded. */
  art?: string | null;
  /** Against the built database; only with a clone and `jq`. */
  build: EditorBuild | null;
}

export function filterRows(rows: EditorRow[], text: string, folder: EditorFolder | "all"): EditorRow[] {
  const q = text.trim().toLowerCase();
  return rows.filter(
    (r) =>
      (folder === "all" || r.folder === folder) &&
      (q === "" || r.name.toLowerCase().includes(q) || r.id.toLowerCase().includes(q)),
  );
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

const GROUP_ORDER = ["verified", "playable", "unknown", "unsupported"];

/** The list's groups: games by rating in the app's usual order, then every draft. Empty groups are left out. */
export function groupByRating(rows: EditorRow[]): { group: string; rows: EditorRow[] }[] {
  const groups = new Map<string, EditorRow[]>();
  for (const row of rows) {
    const key = row.folder === "drafts" ? "draft" : row.compatibility;
    groups.set(key, [...(groups.get(key) ?? []), row]);
  }
  const rank = (k: string) => (k === "draft" ? Infinity : GROUP_ORDER.includes(k) ? GROUP_ORDER.indexOf(k) : GROUP_ORDER.length);
  return [...groups].map(([group, rows]) => ({ group, rows })).sort((a, b) => rank(a.group) - rank(b.group));
}

export type EditorGroup = "all" | "verified" | "playable" | "unknown" | "unsupported" | "draft";
export type EditorSort = "name" | "rating";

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

/** Rows in a rating group, from a store, and matching every word of the search. */
export function filterEditorRows(
  rows: EditorRow[],
  f: { group: EditorGroup; query: string; store: string },
): EditorRow[] {
  const words = f.query.toLowerCase().split(/\s+/).filter(Boolean);
  return rows.filter((r) => {
    if (f.group !== "all" && groupOf(r) !== f.group) return false;
    if (f.store === "steam" && r.steam == null) return false;
    if (f.store === "gog" && r.gog == null) return false;
    const name = r.name.toLowerCase();
    return words.every((w) => name.includes(w));
  });
}

/** By name, or by rating (verified first, drafts last) with ties by name. */
export function sortEditorRows(rows: EditorRow[], key: EditorSort): EditorRow[] {
  const rank = (r: EditorRow) => {
    const g = groupOf(r);
    return g === "draft" ? RATINGS.length : RATINGS.indexOf(g);
  };
  return [...rows].sort(
    (a, b) => (key === "rating" ? rank(a) - rank(b) : 0) || a.name.localeCompare(b.name, undefined, { sensitivity: "base" }),
  );
}

export interface EditorTag {
  kind: "draft" | "changed" | "notbuilt" | "unverified";
  text: string;
}

/** What to flag on a card: a draft, a file that differs from the built database or isn't in it, and unverified settings. */
export function editorTags(r: EditorRow): EditorTag[] {
  const tags: EditorTag[] = [];
  if (r.folder === "drafts") tags.push({ kind: "draft", text: "Draft" });
  const b = buildTag(r);
  if (b) tags.push(b.kind === "changed" ? { kind: "changed", text: "Changed" } : { kind: "notbuilt", text: "Not built" });
  if (r.unverified > 0) tags.push({ kind: "unverified", text: `${r.unverified} unverified` });
  return tags;
}
