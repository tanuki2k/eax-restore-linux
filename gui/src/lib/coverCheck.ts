const checked = new Set<string>();

/** For tests. */
export const resetCoverChecks = () => checked.clear();

/**
 * Looks for missing covers once per run of the app for a screen's list, then
 * reloads that list as covers arrive and once more when it ends, if any were saved. Looking can mean network lookups, so a
 * second visit doesn't repeat it, and a failure just leaves the plain covers.
 */
export async function checkCovers(
  scope: "library" | "editor",
  fetch: () => Promise<number>,
  reload: () => void | Promise<void>,
  every = 4000,
): Promise<void> {
  if (checked.has(scope)) return;
  checked.add(scope);
  // A first run can download a cover for every game, which takes a while, so the list is
  // refreshed along the way and the covers appear as they arrive.
  const timer = setInterval(() => void reload(), every);
  try {
    if ((await fetch()) > 0) await reload();
  } catch {
    // The list already shows what it has.
  } finally {
    clearInterval(timer);
  }
}
