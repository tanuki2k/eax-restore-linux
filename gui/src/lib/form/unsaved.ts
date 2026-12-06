// What differs from the saved game, and putting it back. Compared after
// pruning, so an empty box someone typed in and cleared isn't a change.
/* eslint-disable @typescript-eslint/no-explicit-any */

import { getAt, prune, removeAt, setAt, stableJson, type Path } from "./paths";

const same = (a: unknown, b: unknown): boolean => stableJson(prune(a)) === stableJson(prune(b));

export function isUnsaved(game: unknown, saved: unknown, path: Path): boolean {
  return !same(getAt(game, path), getAt(saved, path));
}

export const anyUnsaved = (game: unknown, saved: unknown): boolean => !same(game, saved);

const copy = <T>(v: T): T => (v === undefined ? v : JSON.parse(JSON.stringify(v)));

/** Puts the saved value back at a path, or takes the key or item out if it wasn't saved. */
export function revertAt(game: any, saved: any, path: Path): void {
  const was = getAt(saved, path);
  if (path.length === 0) {
    for (const k of Object.keys(game)) delete game[k];
    Object.assign(game, copy(was ?? {}));
    return;
  }
  if (was === undefined) removeAt(game, path);
  else setAt(game, path, copy(was), { keep: true });
}
