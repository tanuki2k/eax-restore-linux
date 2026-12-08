// Whether a field must be on screen: nothing that holds a value, a change or a problem is ever folded away.

import { getAt, isEmpty, pathKey, type Path } from "./paths";
import { isUnsaved } from "./unsaved";

type Seen = { game: unknown; saved: unknown; errors: Record<string, string>; reveal: Path | null };

const within = (inner: Path, outer: Path): boolean => outer.every((k, i) => inner[i] === k);

export function keeps(ctx: Seen, path: Path): boolean {
  const value = getAt(ctx.game, path);
  if (value !== false && !isEmpty(value)) return true;
  if (isUnsaved(ctx.game, ctx.saved, path)) return true;
  const prefix = pathKey(path).slice(0, -1);
  if (Object.keys(ctx.errors).some((k) => k === `${prefix}]` || k.startsWith(`${prefix},`))) return true;
  return ctx.reveal !== null && within(ctx.reveal, path);
}
