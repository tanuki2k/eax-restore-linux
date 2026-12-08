// Which fields differ from the saved game, one path per field the form shows.
/* eslint-disable @typescript-eslint/no-explicit-any */

import { getAt, isEmpty, prune, setAt, type Path } from "./paths";
import { isUnsaved } from "./unsaved";

const ticks = (game: any): string[] => game.install?.tweaks ?? [];

/** `install.tweaks` is one list ticked on two tabs, so each tick is compared on its own. */
export const tweakUnsaved = (game: any, saved: any, tweak: string): boolean =>
  ticks(game).includes(tweak) !== ticks(saved).includes(tweak);

export function revertTweak(game: any, saved: any, tweak: string): void {
  const was = ticks(saved);
  const now = ticks(game).filter((t) => t !== tweak);
  if (was.includes(tweak)) now.splice(Math.min(was.indexOf(tweak), now.length), 0, tweak);
  setAt(game, ["install", "tweaks"], now);
}

const keys = (a: unknown, b: unknown): string[] => [...new Set([...Object.keys((a ?? {}) as object), ...Object.keys((b ?? {}) as object)])];

export function unsavedFields(game: any, saved: any): Path[] {
  const out: Path[] = [];
  const check = (path: Path) => {
    // Blank and absent are the same thing: neither is written.
    if (isEmpty(prune(getAt(game, path))) && isEmpty(prune(getAt(saved, path)))) return;
    if (isUnsaved(game, saved, path)) out.push(path);
  };
  /** A block that was added or removed is one change; otherwise each of its fields is looked at. */
  const block = (path: Path) => {
    const a = getAt(game, path);
    const b = getAt(saved, path);
    if (a === undefined || b === undefined) {
      if (a !== b) out.push(path);
      return;
    }
    for (const k of keys(a, b)) check([...path, k]);
  };

  for (const k of keys(game, saved)) {
    if (!["$schema", "stores", "eax", "install", "game_config"].includes(k)) check([k]);
  }
  for (const k of keys(game.eax, saved.eax)) check(["eax", k]);
  for (const k of keys(game.stores, saved.stores)) block(["stores", k]);

  for (const t of new Set([...ticks(game), ...ticks(saved)])) {
    if (tweakUnsaved(game, saved, t)) out.push(["install", "tweaks", t]);
  }
  for (const g of keys(game.install?.alsoft_ini, saved.install?.alsoft_ini)) {
    for (const k of keys(game.install?.alsoft_ini?.[g], saved.install?.alsoft_ini?.[g])) check(["install", "alsoft_ini", g, k]);
  }
  check(["install", "alsoft_verified"]);

  for (const n of keys(game.game_config?.files, saved.game_config?.files)) block(["game_config", "files", n]);
  for (const list of ["audio_settings", "optional_settings"]) {
    const now: unknown[] = game.game_config?.[list] ?? [];
    const was: unknown[] = saved.game_config?.[list] ?? [];
    now.forEach((_, i) => block(["game_config", list, i]));
    if (was.length > now.length) out.push(["game_config", list]);
  }
  return out;
}
