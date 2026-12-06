const KEY = "eax-update-dismissed";

interface Storage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

/** Whether to show the banner: there's a newer build and the player hasn't already dismissed it. */
export const offered = (build: number | null, dismissedBuild: number): boolean => build !== null && build > dismissedBuild;

/** The newest build the player dismissed, or 0. */
export function dismissed(storage: Storage): number {
  try {
    const n = Number(storage.getItem(KEY));
    return Number.isInteger(n) && n > 0 ? n : 0;
  } catch {
    return 0;
  }
}

export function dismiss(storage: Storage, build: number): void {
  try {
    storage.setItem(KEY, String(build));
  } catch {
    // It just comes back next time.
  }
}
