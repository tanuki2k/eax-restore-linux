const checked = new Set<string>();

/** For tests. */
export const resetCoverChecks = () => checked.clear();

/**
 * Looks for missing covers once per run of the app for a screen's list, then
 * reloads that list if any were saved. Looking can mean network lookups, so a
 * second visit doesn't repeat it, and a failure just leaves the plain covers.
 */
export async function checkCovers(scope: "library" | "editor", fetch: () => Promise<number>, reload: () => void | Promise<void>): Promise<void> {
  if (checked.has(scope)) return;
  checked.add(scope);
  try {
    if ((await fetch()) > 0) await reload();
  } catch {
    // The list already shows what it has.
  }
}
