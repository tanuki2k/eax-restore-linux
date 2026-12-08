// The rules for a game's config files and settings: the changes table, moving
// and renaming, and when a setting stops counting as verified.
/* eslint-disable @typescript-eslint/no-explicit-any */

export type ChangeRow = {
  file: string;
  section: string;
  key: string;
  value: string | boolean | null;
  /** Set on a section that was just added, so it isn't merged with the keys that have no section. */
  fresh?: number;
};

/** These formats keep their keys under a section (or a registry key). */
export const isSectioned = (format: string | undefined): boolean =>
  ["ini", "ini_braces", "xml_attributes", "registry"].includes(format ?? "");

const isObj = (v: unknown): v is Record<string, any> => typeof v === "object" && v !== null && !Array.isArray(v);

/** `changes` (file → [section →] key → value) as one row per value. */
export function changesToRows(changes: Record<string, any>, formatOf: (file: string) => string | undefined): ChangeRow[] {
  const rows: ChangeRow[] = [];
  for (const [file, values] of Object.entries(changes ?? {})) {
    for (const [key, v] of Object.entries(values ?? {})) {
      if (isSectioned(formatOf(file)) && isObj(v)) {
        for (const [key2, v2] of Object.entries(v)) rows.push({ file, section: key, key: key2, value: v2 });
      } else {
        rows.push({ file, section: "", key, value: v as ChangeRow["value"] });
      }
    }
  }
  return rows;
}

/** The rows back as `changes`. A row with no file or no key is a blank line in the table and goes. */
export function rowsToChanges(rows: ChangeRow[], formatOf?: (file: string) => string | undefined): Record<string, any> {
  const out: Record<string, any> = {};
  for (const r of rows) {
    if (!r.file || !r.key) continue;
    const file = (out[r.file] ??= {});
    // A row may still carry a section from the file it was switched away from; a format without sections ignores it.
    const format = formatOf?.(r.file);
    const sectionless = format !== undefined && !isSectioned(format);
    if (r.section && !sectionless) (file[r.section] ??= {})[r.key] = r.value;
    else file[r.key] = r.value;
  }
  return out;
}

export function changeCount(setting: { changes?: Record<string, any> }): number {
  let n = 0;
  for (const values of Object.values(setting.changes ?? {})) {
    for (const v of Object.values(values ?? {})) n += isObj(v) ? Object.keys(v).length : 1;
  }
  return n;
}

/** The list with item `from` moved one place; unchanged at the ends. */
export function moveItem<T>(list: T[], from: number, by: -1 | 1): T[] {
  const to = from + by;
  const out = [...list];
  if (to < 0 || to >= out.length || from < 0 || from >= out.length) return out;
  [out[from], out[to]] = [out[to], out[from]];
  return out;
}

type Kind = "audio_settings" | "optional_settings";

/** Moves a setting between Audio and Optional, to the end of the other list. */
export function moveBetween(game: any, kind: Kind, index: number): void {
  const gc = game.game_config;
  const other: Kind = kind === "audio_settings" ? "optional_settings" : "audio_settings";
  const [item] = (gc[kind] as any[]).splice(index, 1);
  if (item === undefined) return;
  (gc[other] ??= []).push(item);
}

const rekey = <T>(o: Record<string, T>, from: string, to: string): Record<string, T> =>
  Object.fromEntries(Object.entries(o).map(([k, v]) => [k === from ? to : k, v]));

const settingsOf = (game: any): any[] => [
  ...(game.game_config?.audio_settings ?? []),
  ...(game.game_config?.optional_settings ?? []),
];

/** Renames a config file in the list and in every setting that changes it. */
export function renameFile(game: any, from: string, to: string): "renamed" | "exists" | "empty" {
  const name = to.trim();
  if (!name) return "empty";
  if (name === from) return "renamed";
  const files = game.game_config?.files ?? {};
  if (name in files) return "exists";
  game.game_config.files = rekey(files, from, name);
  for (const s of settingsOf(game)) if (s.changes && from in s.changes) s.changes = rekey(s.changes, from, name);
  return "renamed";
}

/** How many settings change this file. */
export const filesInUse = (game: any, file: string): number =>
  settingsOf(game).filter((s) => s.changes && file in s.changes).length;

export const unverifiedCount = (settings: { verified?: boolean }[]): number => settings.filter((s) => !s.verified).length;

/** What a verified setting changes was checked; editing it means it hasn't been any more.
 * True when this cleared the flag, so the window can say so. */
export function clearVerifiedOnEdit(setting: { verified?: boolean }, changedKey: string): boolean {
  if ((changedKey === "changes" || changedKey === "only_if") && setting.verified) {
    delete setting.verified;
    return true;
  }
  return false;
}

/** The rows to show for `changes`: the same rows when they already say the same thing (blank ones too), else rows made
 * fresh, so a rename or an undo made elsewhere isn't undone by the next edit here. */
export function syncRows(rows: ChangeRow[], changes: Record<string, any>, formatOf: (file: string) => string | undefined): ChangeRow[] {
  return JSON.stringify(sortKeys(rowsToChanges(rows, formatOf))) === JSON.stringify(sortKeys(changes ?? {}))
    ? rows
    : changesToRows(changes, formatOf);
}

const sortKeys = (v: any): any =>
  isObj(v) ? Object.fromEntries(Object.keys(v).sort().map((k) => [k, sortKeys(v[k])])) : v;

export type FileGroup = { file: string; groups: { section: string; rows: ChangeRow[] }[] };

/** The rows by file, then section, in the order first seen. The row objects are the ones passed in. */
export function groupRows(rows: ChangeRow[]): FileGroup[] {
  const files = new Map<string, Map<string, { section: string; rows: ChangeRow[] }>>();
  for (const r of rows) {
    const sections = files.get(r.file) ?? new Map<string, { section: string; rows: ChangeRow[] }>();
    files.set(r.file, sections);
    const key = `${r.fresh ?? ""}\u0000${r.section}`;
    const group = sections.get(key) ?? { section: r.section, rows: [] };
    sections.set(key, group);
    group.rows.push(r);
  }
  return [...files].map(([file, sections]) => ({ file, groups: [...sections.values()] }));
}
