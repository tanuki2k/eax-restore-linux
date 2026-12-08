import type { Schema } from "../api";

export type Setting = {
  title?: string;
  reason?: string;
  follow_up?: string;
  changes?: Record<string, unknown>;
  only_if?: { stores?: string[]; speakers?: string | string[] };
  verified?: boolean;
};

/** A question to put to the person editing, drawn outside the page so a dialog is never boxed in by it. */
export type Question = { message: string; ok: string; onok: () => void };

/** What every field needs: the schema to read, the game to change, what was last saved, and what to do after a change. */
export interface FormCtx {
  root: Schema;
  game: Record<string, unknown>;
  /** The game as last saved, to mark what's different. */
  saved: Record<string, unknown>;
  /** Each field's problem text, by `pathKey`. */
  errors: Record<string, string>;
  /** A path the window is revealing, so whatever is folded or unselected around it can open. */
  reveal: (string | number)[] | null;
  /** True where an unsaved field is outlined as a whole, not just its input. */
  boxed: boolean;
  change: () => void;
  ask: (q: Question) => void;
}
