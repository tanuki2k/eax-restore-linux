// A path as the field's name in layout.ts and strings.ts, with the game's own names (stores, files, positions) left out.

import type { Path } from "./paths";

export function fieldId(path: Path): string {
  if (path[0] === "stores" && path.length === 3) return `stores.${path[2]}`;
  if (path[0] === "game_config") {
    if (path[1] === "files") return `files.${path[3]}`;
    return `setting.${path.slice(3).join(".")}`;
  }
  return path.join(".");
}
