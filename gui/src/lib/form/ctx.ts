import type { Schema } from "../api";

/** What every field needs: the schema to read, the game to change, what was last saved, and what to do after a change. */
export interface FormCtx {
  root: Schema;
  game: Record<string, unknown>;
  /** The game as last saved, to mark what's different. */
  saved: Record<string, unknown>;
  /** Each field's problem text, by `pathKey`. */
  errors: Record<string, string>;
  /** A path the window is revealing, so a collapsed card around it can open. */
  reveal: (string | number)[] | null;
  change: () => void;
}
