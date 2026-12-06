import type { Schema } from "../api";

/** What every field needs: the schema to read, the game to change, and what to do after a change. */
export interface FormCtx {
  root: Schema;
  game: Record<string, unknown>;
  change: () => void;
}
