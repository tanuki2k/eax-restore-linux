// Once closed, the Profile editor's tip stays closed.
const KEY = "editor-tip-dismissed";

export const tipDismissed = (storage: Pick<Storage, "getItem">): boolean => storage.getItem(KEY) === "yes";

export const dismissTip = (storage: Pick<Storage, "setItem">): void => storage.setItem(KEY, "yes");
