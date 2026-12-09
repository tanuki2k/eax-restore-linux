import { describe, expect, it } from "vitest";
import { acknowledge, due } from "./welcome";

const store = (initial: Record<string, string> = {}) => {
  const data = { ...initial };
  return { getItem: (k: string) => data[k] ?? null, setItem: (k: string, v: string) => void (data[k] = v) };
};

describe("due", () => {
  it("is due on a first launch", () => {
    expect(due(store(), "build:12")).toBe(true);
  });
  it("is not due again for the same build, but is for any other", () => {
    const s = store();
    acknowledge(s, "build:12");
    expect(due(s, "build:12")).toBe(false);
    expect(due(s, "build:13")).toBe(true);
    expect(due(s, "v:1.0.0")).toBe(true);
  });
  it("is due when storage can't be read, so the disclaimer is never skipped", () => {
    const broken = { getItem: () => { throw new Error("denied"); }, setItem: () => { throw new Error("denied"); } };
    expect(due(broken, "build:12")).toBe(true);
    expect(() => acknowledge(broken, "build:12")).not.toThrow();
  });
});
