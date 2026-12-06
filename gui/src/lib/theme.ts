import { DEFAULT_THEME, THEMES } from "./themes";

export const SYSTEM = "system";
const KEY = "eax-theme";

interface Storage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

/** The saved choice: a theme id, or "system". Anything missing or unknown is the default look. */
export function loadChoice(storage: Storage): string {
  try {
    const saved = storage.getItem(KEY);
    if (saved === SYSTEM || THEMES.some((t) => t.id === saved)) return saved as string;
  } catch {
    // Storage can be blocked; the default look is fine.
  }
  return DEFAULT_THEME.id;
}

export function saveChoice(storage: Storage, choice: string): void {
  try {
    storage.setItem(KEY, choice);
  } catch {
    // The choice just won't outlast this run.
  }
}

/** The theme to draw with: following the system picks the default look in the dark and Profiler Light otherwise. */
export function resolveTheme(choice: string, systemDark: boolean): string {
  if (choice !== SYSTEM) return choice;
  return systemDark ? DEFAULT_THEME.id : "profiler-light";
}
