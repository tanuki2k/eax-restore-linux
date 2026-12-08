import { describe, expect, it } from "vitest";
import { dismissTip, tipDismissed } from "./editorTip";

describe("the Profile editor's tip", () => {
  it("shows until it's dismissed, and then not again", () => {
    const kept = new Map<string, string>();
    const storage = { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v) };
    expect(tipDismissed(storage)).toBe(false);
    dismissTip(storage);
    expect(tipDismissed(storage)).toBe(true);
  });
});
