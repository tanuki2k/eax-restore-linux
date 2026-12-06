import { describe, expect, it } from "vitest";
import { dismiss, dismissed, offered } from "./update";

const store = (initial: Record<string, string> = {}) => {
  const data = { ...initial };
  return { getItem: (k: string) => data[k] ?? null, setItem: (k: string, v: string) => void (data[k] = v) };
};

describe("offered", () => {
  it("offers a build that is newer and not yet dismissed", () => {
    expect(offered(12, 0)).toBe(true);
    expect(offered(12, 11)).toBe(true);
  });
  it("offers nothing when there is no newer build or it was dismissed", () => {
    expect(offered(null, 0)).toBe(false);
    expect(offered(12, 12)).toBe(false);
    expect(offered(12, 15)).toBe(false);
  });
});

describe("dismissal", () => {
  it("is remembered per build, so a newer one is offered again", () => {
    const s = store();
    expect(dismissed(s)).toBe(0);
    dismiss(s, 12);
    expect(dismissed(s)).toBe(12);
    expect(offered(13, dismissed(s))).toBe(true);
  });
  it("copes with storage that throws or holds rubbish", () => {
    expect(dismissed(store({ "eax-update-dismissed": "abc" }))).toBe(0);
    const broken = { getItem: () => { throw new Error("denied"); }, setItem: () => { throw new Error("denied"); } };
    expect(dismissed(broken)).toBe(0);
    expect(() => dismiss(broken, 3)).not.toThrow();
  });
});
