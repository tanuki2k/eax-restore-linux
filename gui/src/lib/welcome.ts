const KEY = "eax-welcome-seen";

interface Storage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

/** Whether the welcome dialog is due: this build isn't the one the player last acknowledged. */
export function due(storage: Storage, key: string): boolean {
  try {
    return storage.getItem(KEY) !== key;
  } catch {
    // Can't tell, so show it: the disclaimer mustn't depend on a working store.
    return true;
  }
}

export function acknowledge(storage: Storage, key: string): void {
  try {
    storage.setItem(KEY, key);
  } catch {
    // It just comes back next time.
  }
}
