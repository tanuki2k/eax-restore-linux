// Where a value sits in a game, how to read and change it, and how a
// problem the backend reports finds its field. A path is a list of keys, not
// a dotted string, so a config file called `options.ini` can't be misread.

import { human } from "./labels";

export type Path = (string | number)[];

type Obj = Record<string, unknown>;
const isObj = (v: unknown): v is Obj => typeof v === "object" && v !== null && !Array.isArray(v);

/** An empty value means "leave it out". Null isn't empty: in a setting's changes it means "remove this key". */
export function isEmpty(v: unknown): boolean {
  return v === undefined || v === "" || (Array.isArray(v) && v.length === 0) || (isObj(v) && Object.keys(v).length === 0);
}

function clone<T>(v: T): T {
  if (Array.isArray(v)) return v.map(clone) as T;
  if (isObj(v)) return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, clone(x)])) as T;
  return v;
}

/** What a setting changes, kept exactly (null, false and "" are real there); only files with nothing in them go. */
function pruneChanges(v: unknown): unknown {
  if (!isObj(v)) return v;
  const out: Obj = {};
  for (const [file, values] of Object.entries(v)) {
    if (isObj(values) && Object.keys(values).length > 0) out[file] = clone(values);
  }
  return out;
}

/** An empty store block is dropped, unless it is the only one: `{ non_store: {} }` is how a profile says it has a copy but no store. */
function pruneStores(v: unknown): unknown {
  if (!isObj(v)) return v;
  const kept = pruneValue(v) as Obj;
  if (Object.keys(kept).length > 0) return kept;
  return Object.fromEntries(Object.entries(v).filter(([, x]) => isObj(x)).map(([k]) => [k, {}]));
}

function pruneValue(v: unknown): unknown {
  if (Array.isArray(v)) return v.map(pruneValue).filter((x) => !isEmpty(x));
  if (isObj(v)) {
    const out: Obj = {};
    for (const [k, x] of Object.entries(v)) {
      const p = k === "changes" ? pruneChanges(x) : k === "stores" ? pruneStores(x) : pruneValue(x);
      // A setting's `changes` stays even when empty: the file always has it, so leaving it out would read as a change.
      if (!isEmpty(p) || (k === "changes" && isObj(p))) out[k] = p;
    }
    return out;
  }
  return v;
}

/** A copy without the empty values: what would be written. */
export function prune<T>(v: T): T {
  return pruneValue(v) as T;
}

export function getAt(root: unknown, path: Path): unknown {
  let cur: unknown = root;
  for (const k of path) {
    if (cur === null || typeof cur !== "object") return undefined;
    cur = (cur as Record<string | number, unknown>)[k];
  }
  return cur;
}

/** Sets a value. An empty one deletes the key instead (an array item stays, so a new blank row can exist);
 * `keep` stores it anyway, for a block that is there on purpose, such as an empty store entry. */
export function setAt(root: unknown, path: Path, value: unknown, opts: { keep?: boolean } = {}): void {
  if (path.length === 0) return;
  const parent = getAt(root, path.slice(0, -1));
  const key = path[path.length - 1];
  if (isEmpty(value) && !opts.keep) {
    if (isObj(parent)) delete parent[key as string];
    else if (Array.isArray(parent)) parent[key as number] = value;
    return;
  }
  let cur = root as Record<string | number, unknown>;
  for (let i = 0; i < path.length - 1; i++) {
    const k = path[i];
    if (cur[k] === undefined || cur[k] === null || typeof cur[k] !== "object") {
      cur[k] = typeof path[i + 1] === "number" ? [] : {};
    }
    cur = cur[k] as Record<string | number, unknown>;
  }
  cur[key] = value;
}

export function removeAt(root: unknown, path: Path): void {
  const parent = getAt(root, path.slice(0, -1));
  const key = path[path.length - 1];
  if (Array.isArray(parent)) parent.splice(key as number, 1);
  else if (isObj(parent)) delete parent[key as string];
}

/** "game_config/audio_settings/2/title: message" (the schema's form) or
 * "game_config.audio_settings[0].changes: message" (the editor's own rule),
 * as a path and a message. A missing required field points at that field. */
export function parseProblem(text: string): { path: Path; message: string } {
  const at = text.indexOf(": ");
  if (at <= 0) return { path: [], message: text };
  const head = text.slice(0, at);
  const message = text.slice(at + 2);
  let path: Path;
  // A file name may hold a space (`game_config/files/My Settings.ini/format`); prose with a space isn't a path.
  if (/^\(.*\)$/.test(head) || (/\s/.test(head) && !head.includes("/"))) path = [];
  else if (head.includes("/")) path = head.split("/").map((s) => (/^\d+$/.test(s) ? Number(s) : s));
  else if (/[.[]/.test(head)) {
    path = [...head.matchAll(/\[(\d+)\]|[^.[\]]+/g)].map((m) => (m[1] !== undefined ? Number(m[1]) : m[0]));
  } else path = [head];
  const required = message.match(/^["'](.+)["'] is a required property$/);
  if (required) path = [...path, required[1]];
  return { path, message };
}

/** A problem as the player reads it: the field's name, then what's wrong. A problem with the whole profile has no field to name. */
export function problemLine(text: string): string {
  const { path, message } = parseProblem(text);
  const keys = path.filter((k): k is string => typeof k === "string");
  const last = path[path.length - 1];
  if (keys.length === 0) return message;
  const label = human(keys[keys.length - 1]);
  return `${typeof last === "number" ? `${label}, item ${last + 1}` : label}: ${message}`;
}

export type Section = "general" | "eax" | "stores" | "patches" | "compat" | "openal" | "game";

/** The tab that holds a path. */
export function sectionOf(path: Path): Section {
  switch (path[0]) {
    case "eax":
    case "compatibility":
      return "eax";
    case "stores":
      return path[2] === "patches" ? "patches" : "stores";
    case "marker_files":
      return "stores";
    case "patches":
      return "patches";
    case "install":
      return String(path[1]).startsWith("alsoft") || path[2] === "expand_audio_limits" ? "openal" : "compat";
    case "game_config":
      return "game";
    default:
      return "general";
  }
}

/** One string per path, to mark an element so a problem can find it. */
export const pathKey = (path: Path): string => JSON.stringify(path);

/** JSON with the keys in a fixed order, to compare two games without the file's key order mattering. */
export function stableJson(v: unknown): string {
  const sort = (x: unknown): unknown =>
    Array.isArray(x)
      ? x.map(sort)
      : isObj(x)
        ? Object.fromEntries(Object.keys(x).sort().map((k) => [k, sort(x[k])]))
        : x;
  return JSON.stringify(sort(v));
}
