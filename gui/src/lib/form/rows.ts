// Turning the schema's compact values (a "base:path" string, a bare address or
// a titled one) into the separate boxes a form shows, and back.

export type Location = { base: string; path: string };
/** Rollback steps are one string with a line break between actions; the form shows a row for each. */
export const stepsOf = (text: string): string[] =>
  text.split("\n").map((s) => s.trim()).filter((s) => s !== "");

/** The string for the rows that have something in them; nothing when none do, so the key is left out. */
export const textOfSteps = (rows: string[]): string | undefined => stepsOf(rows.join("\n")).join("\n") || undefined;

export type SourceRow = { title: string; url: string };

/** "game_exe:settings.cfg" as base and path. Only the first colon splits, so a path may hold its own. */
export function splitLocation(value: string): Location {
  const at = value.indexOf(":");
  return at < 0 ? { base: "", path: value } : { base: value.slice(0, at), path: value.slice(at + 1) };
}

export function joinLocation(l: Location): string {
  // A row with no file name yet is left empty, so a blank row isn't saved as "game_exe:".
  return l.path === "" ? "" : `${l.base}:${l.path}`;
}

/** A source with no title is just its address; with one, a title and an address. */
export function sourceFromRow(r: SourceRow): string | SourceRow {
  return r.title.trim() === "" ? r.url : { title: r.title, url: r.url };
}

export function rowFromSource(s: unknown): SourceRow {
  if (typeof s === "string") return { title: "", url: s };
  if (typeof s === "object" && s !== null) {
    const o = s as Record<string, unknown>;
    return { title: typeof o.title === "string" ? o.title : "", url: typeof o.url === "string" ? o.url : "" };
  }
  return { title: "", url: "" };
}

export type PatchRow = { title: string; description: string; url: string };

/** A patch's description is left out of the file when it's empty. */
export function patchFromRow(r: PatchRow): { title: string; description?: string; url: string } {
  return r.description.trim() === "" ? { title: r.title, url: r.url } : { title: r.title, description: r.description, url: r.url };
}

export function rowFromPatch(p: unknown): PatchRow {
  const o = typeof p === "object" && p !== null ? (p as Record<string, unknown>) : {};
  const str = (v: unknown) => (typeof v === "string" ? v : "");
  return { title: str(o.title), description: str(o.description), url: str(o.url) };
}

/** The schema's address rule: http or https, no spaces. */
export const isUrl = (v: string): boolean => /^https?:\/\/\S+$/.test(v);

/** The name at the end of a picked file's path. The game file stores no folders for its program. */
export const fileName = (path: string): string => path.split(/[/\\]/).pop() ?? path;

/** What a typed store ID is saved as. */
export function idValue(text: string): number | string | undefined {
  const t = text.trim();
  return t === "" ? undefined : /^\d+$/.test(t) ? Number(t) : t;
}
