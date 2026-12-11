const KEY = "eax-update-dismissed";

interface Storage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

/** Whether to show the banner: there's a newer build and the player hasn't already dismissed that one. */
export const offered = (id: string | null, dismissedId: string): boolean => id !== null && id !== dismissedId;

/** The build or version the player last dismissed, or "". */
export function dismissed(storage: Storage): string {
  try {
    return storage.getItem(KEY) ?? "";
  } catch {
    return "";
  }
}

export function dismiss(storage: Storage, id: string): void {
  try {
    storage.setItem(KEY, id);
  } catch {
    // It just comes back next time.
  }
}

/** "9.4 of 15.1 MB", or just "9.4 MB" when the total isn't known. */
export function sizeText(done: number, total: number | null): string {
  const mb = (n: number) => (n / 1_000_000).toFixed(1);
  return total ? `${mb(done)} of ${mb(total)} MB` : `${mb(done)} MB`;
}
