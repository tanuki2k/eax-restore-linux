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
