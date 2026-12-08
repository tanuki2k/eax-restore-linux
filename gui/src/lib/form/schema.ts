// Reading data/schema.json: following references, and which control a field
// gets. Kept apart from the components so the choice can be tested.
/* eslint-disable @typescript-eslint/no-explicit-any */

import type { Schema } from "../api";
import { LONG_TEXT } from "./labels";
import type { Path } from "./paths";

/** A schema node with its `$ref`s followed. A missing or dead reference gives an empty schema. */
export function resolveRef(root: Schema, s: Schema | undefined): Schema {
  let cur: any = s;
  let hops = 0;
  while (cur && cur.$ref && hops++ < 20) {
    cur = String(cur.$ref).slice(2).split("/").reduce((o: any, k: string) => o?.[k], root);
  }
  return cur ?? {};
}

export type FieldKind = "enum" | "boolean" | "integer" | "text" | "long" | "chips" | "cards" | "list" | "group" | "unsupported";

export function fieldKind(root: Schema, schema: Schema, key: string): FieldKind {
  const s = resolveRef(root, schema);
  if (s.enum) return "enum";
  switch (s.type) {
    case "boolean":
      return "boolean";
    case "integer":
      return "integer";
    case "string":
      return LONG_TEXT.test(key) ? "long" : "text";
    case "array": {
      const item = resolveRef(root, s.items);
      if (item.enum) return "chips";
      return item.type === "object" ? "cards" : "list";
    }
    case "object":
      return s.properties ? "group" : "unsupported";
    default:
      return "unsupported";
  }
}

/** What an enum's empty choice means for this field. */
export function noneLabel(path: Path, s: Schema): string {
  if (path.length === 1 && path[0] === "compatibility") return "Unknown (not checked yet)";
  if (path.length === 3 && path[0] === "stores" && path[2] === "compatibility") return "Same as Overview";
  if (s.default !== undefined) return `Default (${s.default})`;
  return "Not set";
}

/** A property of a schema node, with the references on the way followed. */
export function property(root: Schema, node: Schema | undefined, ...keys: string[]): Schema {
  let cur: Schema = node ?? root;
  for (const k of keys) cur = ((resolveRef(root, cur).properties as Record<string, Schema> | undefined)?.[k] ?? {}) as Schema;
  return cur;
}
